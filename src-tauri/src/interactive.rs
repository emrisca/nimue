use crate::parser::strip_ansi;
use crate::registry::split_command_string;
use crate::runner::{build_enriched_path, resolve_tool_executable};
use crate::storage::load_tools;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::process::Stdio;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, State};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::process::{ChildStdin, Command};
use tokio::sync::{oneshot, Mutex};
use uuid::Uuid;

pub struct InteractiveSession {
    pub stdin: ChildStdin,
    pub cancel_tx: Option<oneshot::Sender<()>>,
}

#[derive(Default)]
pub struct InteractiveState {
    pub sessions: Arc<Mutex<HashMap<String, InteractiveSession>>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InteractiveOutputEvent {
    pub session_id: String,
    pub stream: String,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InteractiveExitEvent {
    pub session_id: String,
    pub exit_code: Option<i32>,
}

#[tauri::command]
pub async fn start_interactive_command(
    app: AppHandle,
    state: State<'_, InteractiveState>,
    tool_id: String,
    args: Vec<String>,
) -> Result<String, String> {
    let tools = load_tools(&app)?;
    let tool = tools
        .into_iter()
        .find(|t| t.id == tool_id)
        .ok_or_else(|| format!("Unknown tool: {tool_id}"))?;

    let resolved_exe = resolve_tool_executable(&app, &tool);
    let (program, mut full_args) = split_command_string(&resolved_exe)?;
    full_args.extend(args);

    let session_id = Uuid::new_v4().to_string();

    let mut cmd = Command::new(&program);
    cmd.args(&full_args)
        .env("PATH", build_enriched_path())
        .env("PYTHONUNBUFFERED", "1")
        .env("NO_COLOR", "1")
        .env("TERM", "dumb")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);

    let mut child = cmd.spawn().map_err(|e| {
        format!(
            "Failed to launch interactive '{}' ({}): {}. Make sure it is installed in Tool Manager.",
            tool.name, program, e
        )
    })?;

    let stdin = child
        .stdin
        .take()
        .ok_or_else(|| "Failed to attach stdin to interactive process".to_string())?;
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();

    let (cancel_tx, mut cancel_rx) = oneshot::channel::<()>();
    {
        let mut sessions = state.sessions.lock().await;
        sessions.insert(
            session_id.clone(),
            InteractiveSession {
                stdin,
                cancel_tx: Some(cancel_tx),
            },
        );
    }

    let _ = app.emit(
        "interactive:output",
        InteractiveOutputEvent {
            session_id: session_id.clone(),
            stream: "system".to_string(),
            text: format!("$ {} {}\n", program, full_args.join(" ")),
        },
    );

    let sessions_map = state.sessions.clone();
    let app_handle = app.clone();
    let sid = session_id.clone();

    tokio::spawn(async move {
        // Read stdout in raw chunks so prompts without trailing newlines appear immediately
        let out_task = {
            let app_o = app_handle.clone();
            let sid_o = sid.clone();
            tokio::spawn(async move {
                if let Some(mut out) = stdout {
                    let mut buf = [0u8; 2048];
                    while let Ok(n) = out.read(&mut buf).await {
                        if n == 0 {
                            break;
                        }
                        let raw = String::from_utf8_lossy(&buf[..n]);
                        let clean = strip_ansi(&raw);
                        let _ = app_o.emit(
                            "interactive:output",
                            InteractiveOutputEvent {
                                session_id: sid_o.clone(),
                                stream: "stdout".to_string(),
                                text: clean,
                            },
                        );
                    }
                }
            })
        };

        let err_task = {
            let app_e = app_handle.clone();
            let sid_e = sid.clone();
            tokio::spawn(async move {
                if let Some(mut err) = stderr {
                    let mut buf = [0u8; 2048];
                    while let Ok(n) = err.read(&mut buf).await {
                        if n == 0 {
                            break;
                        }
                        let raw = String::from_utf8_lossy(&buf[..n]);
                        let clean = strip_ansi(&raw);
                        let _ = app_e.emit(
                            "interactive:output",
                            InteractiveOutputEvent {
                                session_id: sid_e.clone(),
                                stream: "stderr".to_string(),
                                text: clean,
                            },
                        );
                    }
                }
            })
        };

        let exit_code = tokio::select! {
            res = child.wait() => {
                res.ok().and_then(|s| s.code())
            }
            _ = &mut cancel_rx => {
                let _ = child.kill().await;
                let _ = child.wait().await;
                None
            }
        };

        let _ = tokio::time::timeout(std::time::Duration::from_secs(1), out_task).await;
        let _ = tokio::time::timeout(std::time::Duration::from_secs(1), err_task).await;

        sessions_map.lock().await.remove(&sid);

        let _ = app_handle.emit(
            "interactive:exit",
            InteractiveExitEvent {
                session_id: sid,
                exit_code,
            },
        );
    });

    Ok(session_id)
}

#[tauri::command]
pub async fn send_interactive_input(
    state: State<'_, InteractiveState>,
    session_id: String,
    input: String,
) -> Result<(), String> {
    let mut sessions = state.sessions.lock().await;
    let session = sessions
        .get_mut(&session_id)
        .ok_or_else(|| "Interactive session is not running".to_string())?;

    let payload = format!("{input}\n");
    session
        .stdin
        .write_all(payload.as_bytes())
        .await
        .map_err(|e| format!("Failed to write to stdin: {e}"))?;
    session
        .stdin
        .flush()
        .await
        .map_err(|e| format!("Failed to flush stdin: {e}"))?;
    Ok(())
}

#[tauri::command]
pub async fn stop_interactive_command(
    state: State<'_, InteractiveState>,
    session_id: String,
) -> Result<(), String> {
    let session = state.sessions.lock().await.remove(&session_id);
    if let Some(mut s) = session {
        if let Some(tx) = s.cancel_tx.take() {
            let _ = tx.send(());
        }
    }
    Ok(())
}
