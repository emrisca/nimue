use crate::models::{
    LogEntry, ScanCompleteEvent, ScanOutputEvent, ScanRecord, ScanResult, ScanResultEvent,
    ScanStatus, ScanStatusEvent, ToolTestResult,
};
use crate::parser::parse_output_line;
use crate::registry::split_command_string;
use crate::storage::{load_tools, save_scan, temp_scans_root};
use chrono::Utc;
use std::collections::HashMap;
use std::fs;
use std::process::Stdio;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, State};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;
use tokio::sync::{oneshot, Mutex};
use uuid::Uuid;

pub struct RunnerState {
    /// Active scan cancellation channels keyed by scan_id.
    /// Sending on the oneshot immediately kills the running subprocess.
    pub cancel_senders: Arc<Mutex<HashMap<String, oneshot::Sender<()>>>>,
}

impl Default for RunnerState {
    fn default() -> Self {
        Self {
            cancel_senders: Arc::new(Mutex::new(HashMap::new())),
        }
    }
}

/// Builds a PATH string that includes common macOS / Linux developer bin paths
/// so GUI-launched Tauri apps can find Homebrew, pipx, uv, and cargo tools.
pub fn build_enriched_path() -> String {
    let current = std::env::var("PATH").unwrap_or_default();
    let home = std::env::var("HOME").unwrap_or_default();
    let mut extras = vec![
        "/opt/homebrew/bin".to_string(),
        "/usr/local/bin".to_string(),
    ];
    if !home.is_empty() {
        extras.push(format!("{home}/.local/bin"));
        extras.push(format!("{home}/.cargo/bin"));
        extras.push(format!("{home}/Library/Python/3.12/bin"));
        extras.push(format!("{home}/Library/Python/3.11/bin"));
        extras.push(format!("{home}/Library/Python/3.13/bin"));
    }

    let mut combined: Vec<String> = current
        .split(':')
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
        .collect();
    for extra in extras {
        if !combined.iter().any(|p| p == &extra) {
            combined.push(extra);
        }
    }
    combined.join(":")
}

#[tauri::command]
pub async fn run_tool_scan(
    app: AppHandle,
    state: State<'_, RunnerState>,
    tool_id: String,
    target: String,
    args: Vec<String>,
) -> Result<String, String> {
    let trimmed_target = target.trim().to_string();
    if trimmed_target.is_empty() {
        return Err("Target cannot be empty".to_string());
    }

    let tools = load_tools(&app)?;
    let tool = tools
        .into_iter()
        .find(|t| t.id == tool_id)
        .ok_or_else(|| format!("Unknown tool: {tool_id}"))?;

    let (program, mut full_args) = split_command_string(&tool.executable)?;
    full_args.extend(tool.default_args.clone());
    full_args.extend(args.clone());
    full_args.push(trimmed_target.clone());

    let scan_id = Uuid::new_v4().to_string();
    let started_at = Utc::now().to_rfc3339();
    let start_instant = Instant::now();

    // Run each CLI tool inside an isolated ephemeral working directory so tools
    // never leave stray .txt/.csv/.json artifacts in the workspace or $HOME.
    let scan_tmp_dir = temp_scans_root().join(&scan_id);
    let _ = fs::create_dir_all(&scan_tmp_dir);

    let mut cmd = Command::new(&program);
    cmd.args(&full_args)
        .current_dir(&scan_tmp_dir)
        .env("PATH", build_enriched_path())
        .env("PYTHONUNBUFFERED", "1")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);

    let mut child = cmd.spawn().map_err(|e| {
        let _ = fs::remove_dir_all(&scan_tmp_dir);
        format!(
            "Failed to launch '{}' ({}): {}. Check the tool path in Settings.",
            tool.name, program, e
        )
    })?;

    let stdout = child.stdout.take();
    let stderr = child.stderr.take();

    let (cancel_tx, mut cancel_rx) = oneshot::channel::<()>();
    {
        let mut senders = state.cancel_senders.lock().await;
        senders.insert(scan_id.clone(), cancel_tx);
    }

    let _ = app.emit(
        "scan:status",
        ScanStatusEvent {
            scan_id: scan_id.clone(),
            status: ScanStatus::Running,
            message: Some(format!("Running {} {}", program, full_args.join(" "))),
        },
    );

    let cancel_map = state.cancel_senders.clone();
    let app_handle = app.clone();
    let scan_id_bg = scan_id.clone();
    let parser_type = tool.parser_type.clone();
    let parser_pattern = tool.parser_pattern.clone();
    let tool_name = tool.name.clone();
    let recorded_args = full_args.clone();

    tokio::spawn(async move {
        let logs: Arc<Mutex<Vec<LogEntry>>> = Arc::new(Mutex::new(Vec::new()));
        let results: Arc<Mutex<Vec<ScanResult>>> = Arc::new(Mutex::new(Vec::new()));

        // Stream stdout line by line
        let stdout_task = {
            let app_out = app_handle.clone();
            let scan_id_out = scan_id_bg.clone();
            let logs_out = logs.clone();
            let results_out = results.clone();
            let p_type = parser_type.clone();
            let p_pat = parser_pattern.clone();

            tokio::spawn(async move {
                if let Some(out) = stdout {
                    let mut lines = BufReader::new(out).lines();
                    while let Ok(Some(line)) = lines.next_line().await {
                        let entry = LogEntry {
                            timestamp: Utc::now().to_rfc3339(),
                            stream: "stdout".to_string(),
                            line: line.clone(),
                        };
                        logs_out.lock().await.push(entry.clone());
                        let _ = app_out.emit(
                            "scan:output",
                            ScanOutputEvent {
                                scan_id: scan_id_out.clone(),
                                entry,
                            },
                        );

                        if let Some(parsed) = parse_output_line(&p_type, p_pat.as_deref(), &line) {
                            results_out.lock().await.push(parsed.clone());
                            let _ = app_out.emit(
                                "scan:result",
                                ScanResultEvent {
                                    scan_id: scan_id_out.clone(),
                                    result: parsed,
                                },
                            );
                        }
                    }
                }
            })
        };

        // Stream stderr line by line
        let stderr_task = {
            let app_err = app_handle.clone();
            let scan_id_err = scan_id_bg.clone();
            let logs_err = logs.clone();

            tokio::spawn(async move {
                if let Some(err) = stderr {
                    let mut lines = BufReader::new(err).lines();
                    while let Ok(Some(line)) = lines.next_line().await {
                        let entry = LogEntry {
                            timestamp: Utc::now().to_rfc3339(),
                            stream: "stderr".to_string(),
                            line,
                        };
                        logs_err.lock().await.push(entry.clone());
                        let _ = app_err.emit(
                            "scan:output",
                            ScanOutputEvent {
                                scan_id: scan_id_err.clone(),
                                entry,
                            },
                        );
                    }
                }
            })
        };

        let mut was_canceled = false;
        let mut exit_code: Option<i32> = None;
        let mut error_msg: Option<String> = None;

        tokio::select! {
            wait_res = child.wait() => {
                match wait_res {
                    Ok(status) => {
                        exit_code = status.code();
                        if !status.success() {
                            error_msg = Some(format!(
                                "Process exited with code {}",
                                exit_code.map(|c| c.to_string()).unwrap_or_else(|| "unknown".to_string())
                            ));
                        }
                    }
                    Err(e) => {
                        error_msg = Some(format!("Process wait error: {e}"));
                    }
                }
            }
            _ = &mut cancel_rx => {
                was_canceled = true;
                let _ = child.kill().await;
                let _ = child.wait().await;
            }
        }

        // Wait briefly for stream readers to flush remaining buffered lines
        let _ = tokio::time::timeout(Duration::from_secs(2), stdout_task).await;
        let _ = tokio::time::timeout(Duration::from_secs(2), stderr_task).await;

        cancel_map.lock().await.remove(&scan_id_bg);

        // Always remove the ephemeral working directory once the subprocess exits
        let _ = fs::remove_dir_all(&scan_tmp_dir);

        let duration_ms = start_instant.elapsed().as_millis() as u64;
        let completed_at = Utc::now().to_rfc3339();
        let final_status = if was_canceled {
            ScanStatus::Canceled
        } else if error_msg.is_some() {
            ScanStatus::Failed
        } else {
            ScanStatus::Completed
        };

        let final_results = results.lock().await.clone();
        let final_logs = logs.lock().await.clone();
        let result_count = final_results.len();

        let record = ScanRecord {
            id: scan_id_bg.clone(),
            tool_id,
            tool_name,
            target: trimmed_target,
            args: recorded_args,
            status: final_status.clone(),
            started_at,
            completed_at: Some(completed_at),
            duration_ms: Some(duration_ms),
            results: final_results,
            logs: final_logs,
            exit_code,
            error: error_msg.clone(),
        };

        let _ = save_scan(&app_handle, &record);

        let _ = app_handle.emit(
            "scan:status",
            ScanStatusEvent {
                scan_id: scan_id_bg.clone(),
                status: final_status.clone(),
                message: error_msg.clone(),
            },
        );

        let _ = app_handle.emit(
            "scan:complete",
            ScanCompleteEvent {
                scan_id: scan_id_bg,
                status: final_status,
                exit_code,
                duration_ms,
                result_count,
                error: error_msg,
            },
        );
    });

    Ok(scan_id)
}

#[tauri::command]
pub async fn cancel_scan(
    app: AppHandle,
    state: State<'_, RunnerState>,
    scan_id: String,
) -> Result<bool, String> {
    let sender = state.cancel_senders.lock().await.remove(&scan_id);
    if let Some(tx) = sender {
        let _ = tx.send(());
        let _ = app.emit(
            "scan:status",
            ScanStatusEvent {
                scan_id,
                status: ScanStatus::Canceled,
                message: Some("Scan canceled by user".to_string()),
            },
        );
        Ok(true)
    } else {
        Ok(false)
    }
}

#[tauri::command]
pub async fn test_tool_connection(
    app: AppHandle,
    tool_id: String,
    executable_override: Option<String>,
) -> Result<ToolTestResult, String> {
    let tools = load_tools(&app)?;
    let tool = tools
        .into_iter()
        .find(|t| t.id == tool_id)
        .ok_or_else(|| format!("Unknown tool: {tool_id}"))?;

    let exe_str = executable_override
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(tool.executable);

    let (program, mut args) = split_command_string(&exe_str)?;
    if tool.version_args.is_empty() {
        args.push("--version".to_string());
    } else {
        args.extend(tool.version_args);
    }

    let command_display = format!("{} {}", program, args.join(" "));

    let mut cmd = Command::new(&program);
    cmd.args(&args)
        .env("PATH", build_enriched_path())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    match tokio::time::timeout(Duration::from_secs(10), cmd.output()).await {
        Ok(Ok(output)) => {
            let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            let combined = match (stdout.is_empty(), stderr.is_empty()) {
                (false, false) => format!("{stdout}\n{stderr}"),
                (false, true) => stdout,
                (true, false) => stderr,
                (true, true) => "(no output)".to_string(),
            };

            Ok(ToolTestResult {
                success: output.status.success(),
                command: command_display,
                output: combined,
                error: if output.status.success() {
                    None
                } else {
                    Some(format!(
                        "Exited with code {}",
                        output
                            .status
                            .code()
                            .map(|c| c.to_string())
                            .unwrap_or_else(|| "unknown".to_string())
                    ))
                },
            })
        }
        Ok(Err(e)) => Ok(ToolTestResult {
            success: false,
            command: command_display,
            output: String::new(),
            error: Some(format!("Could not execute '{}': {e}", program)),
        }),
        Err(_) => Ok(ToolTestResult {
            success: false,
            command: command_display,
            output: String::new(),
            error: Some("Timed out after 10 seconds".to_string()),
        }),
    }
}
