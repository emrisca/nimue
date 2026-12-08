use crate::models::{
    InputType, LogEntry, ParserType, ResultView, ScanCompleteEvent, ScanOutputEvent, ScanRecord,
    ScanResult, ScanResultEvent, ScanStatus, ScanStatusEvent, ToolTestResult,
};
use crate::parser::{
    parse_exiftool_json, parse_ghunt_json, parse_ghosttrack_json, parse_harvester_json,
    parse_maigret_json, parse_output_line, parse_social_analyzer_json, parse_user_scanner_json,
    parse_ytdlp_json,
};
use crate::registry::split_command_string;
use crate::storage::{load_tools, save_scan, temp_scans_root};
use chrono::Utc;
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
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

/// Resolves a tool's executable: if the configured executable is a bare name
/// and a Nimue-managed binary exists in `<app_data_dir>/tools/bin` or
/// `<app_data_dir>/tools/venvs/<id>/bin`, prefer that managed binary.
pub fn resolve_tool_executable(app: &AppHandle, tool: &crate::models::ToolDefinition) -> String {
    if std::path::Path::new(&tool.executable).is_absolute() || tool.executable.contains(' ') {
        return tool.executable.clone();
    }
    if let Ok(app_dir) = app.path().app_data_dir() {
        let bin_name = tool
            .install_spec
            .as_ref()
            .and_then(|s| s.binary_name.as_deref())
            .unwrap_or(&tool.id);
        let managed_bin = app_dir.join("tools").join("bin").join(if cfg!(windows) {
            format!("{bin_name}.exe")
        } else {
            bin_name.to_string()
        });
        if managed_bin.is_file() {
            return format!("\"{}\"", managed_bin.to_string_lossy());
        }
        let managed_venv = app_dir
            .join("tools")
            .join("venvs")
            .join(&tool.id)
            .join(if cfg!(windows) { "Scripts" } else { "bin" })
            .join(if cfg!(windows) {
                format!("{bin_name}.exe")
            } else {
                bin_name.to_string()
            });
        if managed_venv.is_file() {
            return format!("\"{}\"", managed_venv.to_string_lossy());
        }
    }
    tool.executable.clone()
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

    let scan_id = Uuid::new_v4().to_string();
    let started_at = Utc::now().to_rfc3339();
    let start_instant = Instant::now();

    // Run each CLI tool inside an isolated ephemeral working directory so tools
    // never leave stray .txt/.csv/.json artifacts in the workspace or $HOME.
    let scan_tmp_dir = temp_scans_root().join(&scan_id);
    let _ = fs::create_dir_all(&scan_tmp_dir);

    let resolved_exe = resolve_tool_executable(&app, &tool);
    let (program, mut full_args) = split_command_string(&resolved_exe)?;
    full_args.extend(tool.default_args.clone());

    // Extract internal mode flags and sanitize tool-specific flag interactions
    let mut trufflehog_mode: Option<String> = None;
    let mut ytdlp_mode: Option<String> = None;
    let mut gallery_mode: Option<String> = None;

    let mut cleaned_args: Vec<String> = Vec::with_capacity(args.len());
    {
        let mut i = 0;
        let skip_top_ports = tool.id == "naabu" && args.iter().any(|a| a == "-p");
        let skip_top_sites =
            tool.id == "maigret" && args.iter().any(|a| a == "-a" || a == "--all-sites");

        while i < args.len() {
            let a = &args[i];
            if a == "--th-mode" && i + 1 < args.len() {
                trufflehog_mode = Some(args[i + 1].clone());
                i += 2;
                continue;
            }
            if a == "--yt-mode" && i + 1 < args.len() {
                ytdlp_mode = Some(args[i + 1].clone());
                i += 2;
                continue;
            }
            if a == "--gdl-mode" && i + 1 < args.len() {
                gallery_mode = Some(args[i + 1].clone());
                i += 2;
                continue;
            }
            if skip_top_ports && a == "-top-ports" && i + 1 < args.len() {
                i += 2;
                continue;
            }
            if skip_top_sites && a == "--top-sites" && i + 1 < args.len() {
                i += 2;
                continue;
            }
            cleaned_args.push(a.clone());
            i += 1;
        }
    }

    // Tool-specific argument assembly for TruffleHog, yt-dlp, gallery-dl, httpx
    let mut stdin_payload: Option<String> = None;
    let mut output_file_path: Option<PathBuf> = None;

    if tool.id == "trufflehog" {
        let mode = trufflehog_mode.as_deref().unwrap_or("github-repo");
        match mode {
            "github-org" => {
                full_args.push("github".to_string());
                full_args.push(format!("--org={trimmed_target}"));
            }
            "filesystem" => {
                full_args.push("filesystem".to_string());
                full_args.push(trimmed_target.clone());
            }
            _ => {
                full_args.push("github".to_string());
                full_args.push(format!("--repo={trimmed_target}"));
            }
        }
        full_args.extend(cleaned_args);
    } else if tool.id == "yt-dlp" {
        let mode = ytdlp_mode.as_deref().unwrap_or("metadata");
        if mode == "metadata" {
            full_args.push("--dump-json".to_string());
            full_args.push("--no-download".to_string());
        }
        full_args.extend(cleaned_args);
        full_args.push(trimmed_target.clone());
    } else if tool.id == "gallery-dl" {
        let mode = gallery_mode.as_deref().unwrap_or("inspect");
        if mode == "inspect" {
            full_args.push("-g".to_string());
        }
        full_args.extend(cleaned_args);
        full_args.push(trimmed_target.clone());
    } else if tool.id == "httpx" {
        full_args.extend(cleaned_args);
        let lines: Vec<&str> = trimmed_target
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .collect();
        if lines.len() > 1 {
            stdin_payload = Some(format!("{}\n", lines.join("\n")));
        } else {
            full_args.push("-u".to_string());
            full_args.push(trimmed_target.clone());
        }
    } else {
        full_args.extend(cleaned_args);

        // Optional output directory flag (e.g. Maigret `--folderoutput <scan_tmp_dir>`)
        if let Some(ref dir_flag) = tool.output_dir_flag {
            full_args.push(dir_flag.clone());
            full_args.push(scan_tmp_dir.to_string_lossy().to_string());
        }

        // Optional output file flag (e.g. theHarvester `-f`, user-scanner `-o`, ghunt `--json`)
        if let Some(ref out_flag) = tool.output_file_flag {
            let filename = tool
                .output_file_name
                .clone()
                .unwrap_or_else(|| "report.json".to_string());
            let path = scan_tmp_dir.join(filename);
            full_args.push(out_flag.clone());
            full_args.push(path.to_string_lossy().to_string());
            output_file_path = Some(path);
        }

        // Append target argument(s): either with target_flag or positional.
        if tool.input_type == InputType::File {
            let paths: Vec<String> = trimmed_target
                .lines()
                .map(|l| l.trim().to_string())
                .filter(|l| !l.is_empty())
                .collect();
            if let Some(ref flag) = tool.target_flag {
                for p in paths {
                    full_args.push(flag.clone());
                    full_args.push(p);
                }
            } else {
                full_args.extend(paths);
            }
        } else if let Some(ref flag) = tool.target_flag {
            full_args.push(flag.clone());
            full_args.push(trimmed_target.clone());
        } else {
            full_args.push(trimmed_target.clone());
        }
    }

    let mut cmd = Command::new(&program);
    cmd.args(&full_args)
        .current_dir(&scan_tmp_dir)
        .env("PATH", build_enriched_path())
        .env("PYTHONUNBUFFERED", "1")
        .stdin(if stdin_payload.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);

    let mut child = cmd.spawn().map_err(|e| {
        let _ = fs::remove_dir_all(&scan_tmp_dir);
        format!(
            "Failed to launch '{}' ({}): {}. Install it in Tool Manager or check Settings.",
            tool.name, program, e
        )
    })?;

    // Pipe multiline targets into stdin if needed (e.g. httpx)
    if let Some(payload) = stdin_payload {
        if let Some(mut child_stdin) = child.stdin.take() {
            tokio::spawn(async move {
                let _ = child_stdin.write_all(payload.as_bytes()).await;
                let _ = child_stdin.shutdown().await;
            });
        }
    }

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
    // GhostTrack dynamically switches to UrlTable when invoked with `--mode username`
    let result_view = if tool.id == "ghosttrack"
        && full_args
            .windows(2)
            .any(|w| w[0] == "--mode" && w[1].eq_ignore_ascii_case("username"))
    {
        ResultView::UrlTable
    } else {
        tool.result_view.clone()
    };
    let recorded_args = full_args.clone();

    tokio::spawn(async move {
        let logs: Arc<Mutex<Vec<LogEntry>>> = Arc::new(Mutex::new(Vec::new()));
        let results: Arc<Mutex<Vec<ScanResult>>> = Arc::new(Mutex::new(Vec::new()));
        let stdout_buf: Arc<Mutex<String>> = Arc::new(Mutex::new(String::new()));

        // Stream stdout line by line
        let stdout_task = {
            let app_out = app_handle.clone();
            let scan_id_out = scan_id_bg.clone();
            let logs_out = logs.clone();
            let results_out = results.clone();
            let buf_out = stdout_buf.clone();
            let p_type = parser_type.clone();
            let p_pat = parser_pattern.clone();

            tokio::spawn(async move {
                if let Some(out) = stdout {
                    let mut lines = BufReader::new(out).lines();
                    while let Ok(Some(line)) = lines.next_line().await {
                        {
                            let mut b = buf_out.lock().await;
                            b.push_str(&line);
                            b.push('\n');
                        }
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

        // Batch structured parsers run before cleaning up scan_tmp_dir
        if !was_canceled {
            let batch_results: Vec<ScanResult> = match parser_type {
                ParserType::ExiftoolJson => {
                    let raw = stdout_buf.lock().await.clone();
                    parse_exiftool_json(&raw)
                }
                ParserType::HarvesterJson => {
                    read_report_json(&output_file_path)
                        .map(|raw| parse_harvester_json(&raw))
                        .unwrap_or_default()
                }
                ParserType::UserScannerJson => {
                    if let Some(raw) = read_report_json(&output_file_path) {
                        parse_user_scanner_json(&raw)
                    } else {
                        let raw = stdout_buf.lock().await.clone();
                        parse_user_scanner_json(&raw)
                    }
                }
                ParserType::MaigretJson => {
                    read_maigret_reports(&scan_tmp_dir, &trimmed_target)
                }
                ParserType::GhosttrackJson => {
                    let raw = stdout_buf.lock().await.clone();
                    parse_ghosttrack_json(&raw)
                }
                ParserType::SocialAnalyzerJson => {
                    let raw = stdout_buf.lock().await.clone();
                    parse_social_analyzer_json(&raw)
                }
                ParserType::YtdlpJson => {
                    let raw = stdout_buf.lock().await.clone();
                    parse_ytdlp_json(&raw)
                }
                ParserType::GhuntJson => {
                    read_report_json(&output_file_path)
                        .map(|raw| parse_ghunt_json(&raw))
                        .unwrap_or_default()
                }
                _ => Vec::new(),
            };

            if !batch_results.is_empty() {
                let mut res_guard = results.lock().await;
                for item in batch_results {
                    let _ = app_handle.emit(
                        "scan:result",
                        ScanResultEvent {
                            scan_id: scan_id_bg.clone(),
                            result: item.clone(),
                        },
                    );
                    res_guard.push(item);
                }
            }
        }

        // Always remove the ephemeral working directory once parsing is done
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
            result_view,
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

/// Reads a generated JSON report file from `<output_path>` or `<output_path>.json`
/// (tools like theHarvester append `.json` to the `-f` basename automatically).
fn read_report_json(output_path: &Option<PathBuf>) -> Option<String> {
    let base = output_path.as_ref()?;
    if base.exists() {
        if let Ok(content) = fs::read_to_string(base) {
            return Some(content);
        }
    }
    let with_json = PathBuf::from(format!("{}.json", base.to_string_lossy()));
    if with_json.exists() {
        if let Ok(content) = fs::read_to_string(&with_json) {
            return Some(content);
        }
    }
    None
}

/// Reads all Maigret `--json simple` report files (`report_*_simple.json`) generated
/// inside `scan_tmp_dir` (supporting recursive scans that produce multiple report files).
fn read_maigret_reports(dir: &PathBuf, queried_username: &str) -> Vec<ScanResult> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut all = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) == Some("json") {
            if let Ok(raw) = fs::read_to_string(&path) {
                all.extend(parse_maigret_json(&raw, queried_username));
            }
        }
    }
    all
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
        .unwrap_or_else(|| resolve_tool_executable(&app, &tool));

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
