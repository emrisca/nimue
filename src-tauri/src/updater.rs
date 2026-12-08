use crate::models::{
    LogEntry, ToolDefinition, ToolUpdateStatus, ToolUpdaterConfig, TrackMode, UpdateStrategyKind,
    UpdaterCompleteEvent, UpdaterOutputEvent,
};
use crate::registry::split_command_string;
use crate::runner::build_enriched_path;
use crate::storage::{
    load_tools, load_update_cache, load_updater_settings, save_update_cache,
};
use chrono::{DateTime, Duration as ChronoDuration, Utc};
use regex::Regex;
use reqwest::header::{ACCEPT, AUTHORIZATION, HeaderMap, HeaderValue, USER_AGENT};
use std::path::Path;
use std::process::Stdio;
use std::time::Duration;
use tauri::{AppHandle, Emitter};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;

const CACHE_TTL_MINUTES: i64 = 20;

fn build_github_client(token: Option<&str>) -> Result<reqwest::Client, String> {
    let mut headers = HeaderMap::new();
    headers.insert(USER_AGENT, HeaderValue::from_static("Nimue-OSINT-Runner/0.1"));
    headers.insert(
        ACCEPT,
        HeaderValue::from_static("application/vnd.github+json"),
    );
    if let Some(tok) = token.map(str::trim).filter(|t| !t.is_empty()) {
        let auth_val = HeaderValue::from_str(&format!("Bearer {tok}"))
            .map_err(|_| "Invalid GitHub token header value".to_string())?;
        headers.insert(AUTHORIZATION, auth_val);
    }

    reqwest::Client::builder()
        .default_headers(headers)
        .timeout(Duration::from_secs(15))
        .build()
        .map_err(|e| format!("Failed to initialize HTTP client: {e}"))
}

fn is_cache_fresh(status: &ToolUpdateStatus) -> bool {
    let Ok(checked) = DateTime::parse_from_rfc3339(&status.checked_at) else {
        return false;
    };
    Utc::now().signed_duration_since(checked.with_timezone(&Utc))
        < ChronoDuration::minutes(CACHE_TTL_MINUTES)
}

/// Normalizes a version tag like `"v0.16.2"` or `"release-12.96"` into `"0.16.2"` / `"12.96"`.
pub fn normalize_version(raw: &str) -> String {
    let trimmed = raw.trim();
    trimmed
        .trim_start_matches(['v', 'V'])
        .trim()
        .to_string()
}

/// Returns true if `remote` appears newer than `local` (or differs for commit SHAs).
pub fn is_update_available(
    local: Option<&str>,
    remote: Option<&str>,
    track_mode: &TrackMode,
) -> bool {
    let (Some(loc), Some(rem)) = (local, remote) else {
        return false;
    };
    let loc_n = normalize_version(loc);
    let rem_n = normalize_version(rem);
    if loc_n.is_empty() || rem_n.is_empty() {
        return false;
    }

    if *track_mode == TrackMode::Commit {
        return !loc_n.eq_ignore_ascii_case(&rem_n)
            && !rem_n.to_lowercase().starts_with(&loc_n.to_lowercase())
            && !loc_n.to_lowercase().starts_with(&rem_n.to_lowercase());
    }

    // Numeric semver / dotted-version comparison
    let parse_nums = |s: &str| -> Option<Vec<u64>> {
        let base = s.split(['-', '+']).next().unwrap_or(s);
        let parts: Option<Vec<u64>> = base.split('.').map(|p| p.parse::<u64>().ok()).collect();
        parts.filter(|v| !v.is_empty())
    };

    if let (Some(l_nums), Some(r_nums)) = (parse_nums(&loc_n), parse_nums(&rem_n)) {
        let max_len = l_nums.len().max(r_nums.len());
        for i in 0..max_len {
            let l = *l_nums.get(i).unwrap_or(&0);
            let r = *r_nums.get(i).unwrap_or(&0);
            if r > l {
                return true;
            }
            if r < l {
                return false;
            }
        }
        return false;
    }

    loc_n != rem_n
}

async fn detect_local_version(tool: &ToolDefinition, cfg: &ToolUpdaterConfig) -> Option<String> {
    let cmd_str = cfg.version_cmd.as_deref().filter(|s| !s.trim().is_empty());

    let (program, args) = if let Some(custom) = cmd_str {
        split_command_string(custom).ok()?
    } else {
        let (prog, mut base_args) = split_command_string(&tool.executable).ok()?;
        if tool.version_args.is_empty() {
            base_args.push("--version".to_string());
        } else {
            base_args.extend(tool.version_args.clone());
        }
        (prog, base_args)
    };

    let mut cmd = Command::new(&program);
    cmd.args(&args)
        .env("PATH", build_enriched_path())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    if let Some(ref repo_dir) = cfg.repo_dir {
        if !repo_dir.trim().is_empty() && Path::new(repo_dir).exists() {
            cmd.current_dir(repo_dir);
        }
    }

    let output = tokio::time::timeout(Duration::from_secs(8), cmd.output())
        .await
        .ok()?
        .ok()?;

    let combined = format!(
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );

    if let Ok(re) = Regex::new(&cfg.version_regex) {
        if let Some(caps) = re.captures(&combined) {
            if let Some(m) = caps.get(1).or_else(|| caps.get(0)) {
                return Some(m.as_str().trim().to_string());
            }
        }
    }

    combined
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .map(|s| s.chars().take(32).collect())
}

async fn fetch_remote_version(
    client: &reqwest::Client,
    cfg: &ToolUpdaterConfig,
) -> Result<(Option<String>, Option<String>, Option<String>), String> {
    let repo = cfg.repo.trim().trim_matches('/');
    if repo.is_empty() || !repo.contains('/') {
        return Err("Invalid GitHub repository format (expected owner/repo)".to_string());
    }

    match cfg.track_mode {
        TrackMode::Release => {
            let release_url = format!("https://api.github.com/repos/{repo}/releases/latest");
            let resp = client
                .get(&release_url)
                .send()
                .await
                .map_err(|e| format!("Network error: {e}"))?;

            if resp.status().is_success() {
                let json: serde_json::Value = resp
                    .json()
                    .await
                    .map_err(|e| format!("Invalid GitHub JSON: {e}"))?;
                let tag = json
                    .get("tag_name")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string());
                let html_url = json
                    .get("html_url")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string());
                let published = json
                    .get("published_at")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string());
                return Ok((tag, html_url, published));
            }

            if resp.status().as_u16() == 403 {
                return Err(
                    "GitHub API rate limit exceeded. Add a Personal Access Token in Settings."
                        .to_string(),
                );
            }

            // Fallback to Git tags for repos that tag releases without GitHub Releases (e.g., exiftool)
            let tags_url = format!("https://api.github.com/repos/{repo}/tags?per_page=1");
            let tag_resp = client
                .get(&tags_url)
                .send()
                .await
                .map_err(|e| format!("Network error: {e}"))?;

            if tag_resp.status().is_success() {
                let json: serde_json::Value = tag_resp
                    .json()
                    .await
                    .map_err(|e| format!("Invalid GitHub tags JSON: {e}"))?;
                if let Some(first) = json.as_array().and_then(|a| a.first()) {
                    let tag = first
                        .get("name")
                        .and_then(|v| v.as_str())
                        .map(|s| s.to_string());
                    let html_url = tag
                        .as_ref()
                        .map(|t| format!("https://github.com/{repo}/releases/tag/{t}"));
                    return Ok((tag, html_url, None));
                }
            }

            Err(format!(
                "No releases or tags found for {repo} (HTTP {})",
                resp.status().as_u16()
            ))
        }
        TrackMode::Commit => {
            let commits_url = format!("https://api.github.com/repos/{repo}/commits?per_page=1");
            let resp = client
                .get(&commits_url)
                .send()
                .await
                .map_err(|e| format!("Network error: {e}"))?;

            if resp.status().as_u16() == 403 {
                return Err(
                    "GitHub API rate limit exceeded. Add a Personal Access Token in Settings."
                        .to_string(),
                );
            }
            if !resp.status().is_success() {
                return Err(format!(
                    "Failed to fetch commits for {repo} (HTTP {})",
                    resp.status().as_u16()
                ));
            }

            let json: serde_json::Value = resp
                .json()
                .await
                .map_err(|e| format!("Invalid GitHub commits JSON: {e}"))?;
            let first = json
                .as_array()
                .and_then(|a| a.first())
                .ok_or_else(|| format!("No commits found for {repo}"))?;

            let short_sha = first
                .get("sha")
                .and_then(|v| v.as_str())
                .map(|s| s.chars().take(7).collect::<String>());
            let html_url = first
                .get("html_url")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());
            let date = first
                .get("commit")
                .and_then(|c| c.get("committer"))
                .and_then(|c| c.get("date"))
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());

            Ok((short_sha, html_url, date))
        }
    }
}

async fn check_single_tool(
    client: &reqwest::Client,
    tool: &ToolDefinition,
) -> ToolUpdateStatus {
    let checked_at = Utc::now().to_rfc3339();
    let Some(ref cfg) = tool.updater else {
        return ToolUpdateStatus {
            tool_id: tool.id.clone(),
            local_version: None,
            remote_version: None,
            remote_url: tool.docs_url.clone(),
            published_at: None,
            update_available: false,
            checked_at,
            from_cache: false,
            error: Some("No updater repository configured".to_string()),
        };
    };

    let (local_ver, remote_res) = tokio::join!(
        detect_local_version(tool, cfg),
        fetch_remote_version(client, cfg)
    );

    match remote_res {
        Ok((remote_ver, remote_url, published_at)) => {
            let update_available =
                is_update_available(local_ver.as_deref(), remote_ver.as_deref(), &cfg.track_mode);
            ToolUpdateStatus {
                tool_id: tool.id.clone(),
                local_version: local_ver,
                remote_version: remote_ver,
                remote_url,
                published_at,
                update_available,
                checked_at,
                from_cache: false,
                error: None,
            }
        }
        Err(err) => ToolUpdateStatus {
            tool_id: tool.id.clone(),
            local_version: local_ver,
            remote_version: None,
            remote_url: Some(format!("https://github.com/{}", cfg.repo)),
            published_at: None,
            update_available: false,
            checked_at,
            from_cache: false,
            error: Some(err),
        },
    }
}

/// Resolves the update command `(program, args, working_dir)` for a tool's configured strategy.
fn resolve_update_command(
    tool: &ToolDefinition,
    cfg: &ToolUpdaterConfig,
) -> Result<(String, Vec<String>, Option<String>), String> {
    match cfg.update_strategy {
        UpdateStrategyKind::PipPackage => {
            let pkg = cfg
                .package_name
                .as_deref()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or(&tool.id);
            let (prog, args) = resolve_python_upgrade_cmd(tool, pkg, false);
            Ok((prog, args, None))
        }
        UpdateStrategyKind::PipGit => {
            let git_url = format!("git+https://github.com/{}.git", cfg.repo.trim());
            let (prog, args) = resolve_python_upgrade_cmd(tool, &git_url, true);
            Ok((prog, args, None))
        }
        UpdateStrategyKind::GitPull => {
            let dir = cfg
                .repo_dir
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| {
                    "Local repository directory is required for git_pull strategy".to_string()
                })?;
            Ok((
                "git".to_string(),
                vec!["pull".to_string(), "--ff-only".to_string()],
                Some(dir.to_string()),
            ))
        }
        UpdateStrategyKind::CustomCmd => {
            let raw = cfg
                .custom_cmd
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| "Custom update command is empty".to_string())?;
            let (prog, args) = split_command_string(raw)?;
            Ok((prog, args, None))
        }
    }
}

/// Chooses the smartest Python upgrade invocation for the user's local setup:
/// 1. If the tool's executable points into a specific venv (`/path/to/venv/bin/...`), use that venv's python `-m pip install --upgrade`.
/// 2. If `uv` manages the tool (`~/.local/share/uv/tools/<pkg>`), use `uv tool upgrade <pkg>`.
/// 3. Otherwise fall back to `python3 -m pip install --upgrade <spec>`.
fn resolve_python_upgrade_cmd(
    tool: &ToolDefinition,
    spec: &str,
    is_git_url: bool,
) -> (String, Vec<String>) {
    if let Ok((prog, _)) = split_command_string(&tool.executable) {
        let p = Path::new(&prog);
        if p.is_absolute() {
            if prog.contains("python") {
                return (
                    prog,
                    vec![
                        "-m".to_string(),
                        "pip".to_string(),
                        "install".to_string(),
                        "--upgrade".to_string(),
                        spec.to_string(),
                    ],
                );
            }
            if let Some(parent) = p.parent() {
                let sibling_py3 = parent.join("python3");
                let sibling_py = parent.join("python");
                if sibling_py3.exists() {
                    return (
                        sibling_py3.to_string_lossy().to_string(),
                        vec![
                            "-m".to_string(),
                            "pip".to_string(),
                            "install".to_string(),
                            "--upgrade".to_string(),
                            spec.to_string(),
                        ],
                    );
                }
                if sibling_py.exists() {
                    return (
                        sibling_py.to_string_lossy().to_string(),
                        vec![
                            "-m".to_string(),
                            "pip".to_string(),
                            "install".to_string(),
                            "--upgrade".to_string(),
                            spec.to_string(),
                        ],
                    );
                }
            }
        }
    }

    // Detect uv-managed tool installs (`~/.local/share/uv/tools/<pkg>`)
    if !is_git_url {
        if let Ok(home) = std::env::var("HOME") {
            let uv_tool_dir = Path::new(&home)
                .join(".local/share/uv/tools")
                .join(spec.to_lowercase());
            if uv_tool_dir.exists() {
                return (
                    "uv".to_string(),
                    vec![
                        "tool".to_string(),
                        "upgrade".to_string(),
                        spec.to_string(),
                    ],
                );
            }
        }
    }

    (
        "python3".to_string(),
        vec![
            "-m".to_string(),
            "pip".to_string(),
            "install".to_string(),
            "--upgrade".to_string(),
            spec.to_string(),
        ],
    )
}

#[tauri::command]
pub async fn check_tool_updates(
    app: AppHandle,
    tool_ids: Option<Vec<String>>,
    force: Option<bool>,
) -> Result<Vec<ToolUpdateStatus>, String> {
    let tools = load_tools(&app)?;
    let settings = load_updater_settings(&app)?;
    let mut cache = load_update_cache(&app);
    let force_refresh = force.unwrap_or(false);

    let targets: Vec<ToolDefinition> = match tool_ids {
        Some(ids) if !ids.is_empty() => tools
            .into_iter()
            .filter(|t| ids.iter().any(|id| id == &t.id))
            .collect(),
        _ => tools,
    };

    let client = build_github_client(settings.github_token.as_deref())?;
    let mut results = Vec::with_capacity(targets.len());

    for tool in targets {
        if !force_refresh {
            if let Some(cached) = cache.get(&tool.id) {
                if is_cache_fresh(cached) && cached.error.is_none() {
                    let mut copy = cached.clone();
                    copy.from_cache = true;
                    results.push(copy);
                    continue;
                }
            }
        }

        let fresh = check_single_tool(&client, &tool).await;
        cache.insert(tool.id.clone(), fresh.clone());
        results.push(fresh);
    }

    let _ = save_update_cache(&app, &cache);
    Ok(results)
}

#[tauri::command]
pub fn get_cached_update_statuses(app: AppHandle) -> Result<Vec<ToolUpdateStatus>, String> {
    let cache = load_update_cache(&app);
    Ok(cache.into_values().collect())
}

#[tauri::command]
pub async fn run_tool_update(app: AppHandle, tool_id: String) -> Result<ToolUpdateStatus, String> {
    let tools = load_tools(&app)?;
    let tool = tools
        .into_iter()
        .find(|t| t.id == tool_id)
        .ok_or_else(|| format!("Unknown tool: {tool_id}"))?;

    let cfg = tool
        .updater
        .clone()
        .ok_or_else(|| format!("No updater configuration found for {}", tool.name))?;

    let (program, args, cwd) = resolve_update_command(&tool, &cfg)?;
    let cmd_display = format!("$ {} {}", program, args.join(" "));

    let _ = app.emit(
        "updater:output",
        UpdaterOutputEvent {
            tool_id: tool.id.clone(),
            entry: LogEntry {
                timestamp: Utc::now().to_rfc3339(),
                stream: "stdout".to_string(),
                line: cmd_display,
            },
        },
    );

    let mut cmd = Command::new(&program);
    cmd.args(&args)
        .env("PATH", build_enriched_path())
        .env("PYTHONUNBUFFERED", "1")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);

    if let Some(dir) = cwd {
        cmd.current_dir(dir);
    }

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Failed to start update command '{}': {e}", program))?;

    let stdout = child.stdout.take();
    let stderr = child.stderr.take();

    let app_out = app.clone();
    let tid_out = tool.id.clone();
    let stdout_task = tokio::spawn(async move {
        if let Some(out) = stdout {
            let mut lines = BufReader::new(out).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                let _ = app_out.emit(
                    "updater:output",
                    UpdaterOutputEvent {
                        tool_id: tid_out.clone(),
                        entry: LogEntry {
                            timestamp: Utc::now().to_rfc3339(),
                            stream: "stdout".to_string(),
                            line,
                        },
                    },
                );
            }
        }
    });

    let app_err = app.clone();
    let tid_err = tool.id.clone();
    let stderr_task = tokio::spawn(async move {
        if let Some(err) = stderr {
            let mut lines = BufReader::new(err).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                let _ = app_err.emit(
                    "updater:output",
                    UpdaterOutputEvent {
                        tool_id: tid_err.clone(),
                        entry: LogEntry {
                            timestamp: Utc::now().to_rfc3339(),
                            stream: "stderr".to_string(),
                            line,
                        },
                    },
                );
            }
        }
    });

    let exit = child
        .wait()
        .await
        .map_err(|e| format!("Update process wait failed: {e}"))?;
    let _ = stdout_task.await;
    let _ = stderr_task.await;

    let success = exit.success();
    let err_msg = if success {
        None
    } else {
        Some(format!(
            "Update exited with code {}",
            exit.code()
                .map(|c| c.to_string())
                .unwrap_or_else(|| "unknown".to_string())
        ))
    };

    // Re-check local version & update cache
    let new_local = detect_local_version(&tool, &cfg).await;
    let mut cache = load_update_cache(&app);
    let prev = cache.get(&tool.id).cloned();
    let remote_ver = prev.as_ref().and_then(|p| p.remote_version.clone());
    let remote_url = prev
        .as_ref()
        .and_then(|p| p.remote_url.clone())
        .or_else(|| Some(format!("https://github.com/{}", cfg.repo)));
    let published_at = prev.and_then(|p| p.published_at);

    let updated_status = ToolUpdateStatus {
        tool_id: tool.id.clone(),
        local_version: new_local.clone(),
        remote_version: remote_ver.clone(),
        remote_url,
        published_at,
        update_available: is_update_available(
            new_local.as_deref(),
            remote_ver.as_deref(),
            &cfg.track_mode,
        ),
        checked_at: Utc::now().to_rfc3339(),
        from_cache: false,
        error: err_msg.clone(),
    };

    cache.insert(tool.id.clone(), updated_status.clone());
    let _ = save_update_cache(&app, &cache);

    let _ = app.emit(
        "updater:complete",
        UpdaterCompleteEvent {
            tool_id: tool.id.clone(),
            success,
            status: updated_status.clone(),
            error: err_msg,
        },
    );

    Ok(updated_status)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_semver_versions_correctly() {
        assert!(!is_update_available(
            Some("0.16.2"),
            Some("v0.16.2"),
            &TrackMode::Release
        ));
        assert!(is_update_available(
            Some("0.16.2"),
            Some("v0.16.3"),
            &TrackMode::Release
        ));
        assert!(is_update_available(
            Some("0.6.7"),
            Some("0.10.0"),
            &TrackMode::Release
        ));
        assert!(!is_update_available(
            Some("1.2.0"),
            Some("1.1.9"),
            &TrackMode::Release
        ));
    }

    #[test]
    fn compares_commit_shas_correctly() {
        assert!(!is_update_available(
            Some("abc1234"),
            Some("abc1234567890"),
            &TrackMode::Commit
        ));
        assert!(is_update_available(
            Some("abc1234"),
            Some("def5678"),
            &TrackMode::Commit
        ));
    }
}
