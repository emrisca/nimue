use crate::models::{
    GhuntAuthStatus, InstallMethod, InstallSource, InstalledToolEntry, LogEntry,
    ManagerOutputEvent, ManagerOverview, ManagerStatusEvent, ManagerToolState, ToolManifest,
};
use crate::registry::split_command_string;
use crate::runner::build_enriched_path;
use crate::storage::{load_tools, load_updater_settings, save_tools};
use chrono::Utc;
use flate2::read::GzDecoder;
use reqwest::header::{ACCEPT, AUTHORIZATION, HeaderMap, HeaderValue, USER_AGENT};
use std::fs;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;
use tar::Archive;
use tauri::{AppHandle, Emitter, Manager};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;
use zip::ZipArchive;

fn tools_root_dir(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("Failed to resolve app data dir: {e}"))?
        .join("tools");
    fs::create_dir_all(&dir).map_err(|e| format!("Failed to create tools dir: {e}"))?;
    Ok(dir)
}

fn tools_bin_dir(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = tools_root_dir(app)?.join("bin");
    fs::create_dir_all(&dir).map_err(|e| format!("Failed to create tools/bin: {e}"))?;
    Ok(dir)
}

fn tools_venvs_dir(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = tools_root_dir(app)?.join("venvs");
    fs::create_dir_all(&dir).map_err(|e| format!("Failed to create tools/venvs: {e}"))?;
    Ok(dir)
}

fn tools_repos_dir(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = tools_root_dir(app)?.join("repos");
    fs::create_dir_all(&dir).map_err(|e| format!("Failed to create tools/repos: {e}"))?;
    Ok(dir)
}

fn manifest_file(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(tools_root_dir(app)?.join("manifest.json"))
}

pub fn load_manifest(app: &AppHandle) -> ToolManifest {
    let Ok(path) = manifest_file(app) else {
        return ToolManifest::default();
    };
    let Ok(raw) = fs::read_to_string(&path) else {
        return ToolManifest::default();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

pub fn save_manifest(app: &AppHandle, manifest: &ToolManifest) -> Result<(), String> {
    let path = manifest_file(app)?;
    let serialized = serde_json::to_string_pretty(manifest)
        .map_err(|e| format!("Failed to serialize manifest: {e}"))?;
    fs::write(&path, serialized).map_err(|e| format!("Failed to write manifest.json: {e}"))?;
    Ok(())
}

fn emit_log(app: &AppHandle, tool_id: &str, stream: &str, line: impl Into<String>) {
    let _ = app.emit(
        "manager:output",
        ManagerOutputEvent {
            tool_id: tool_id.to_string(),
            entry: LogEntry {
                timestamp: Utc::now().to_rfc3339(),
                stream: stream.to_string(),
                line: line.into(),
            },
        },
    );
}

fn emit_status(app: &AppHandle, tool_id: &str, status: &str, message: Option<String>) {
    let _ = app.emit(
        "manager:status",
        ManagerStatusEvent {
            tool_id: tool_id.to_string(),
            status: status.to_string(),
            message,
        },
    );
}

fn dir_size_bytes(path: &Path) -> u64 {
    if !path.exists() {
        return 0;
    }
    if path.is_file() {
        return path.metadata().map(|m| m.len()).unwrap_or(0);
    }
    let mut total = 0u64;
    if let Ok(entries) = fs::read_dir(path) {
        for entry in entries.flatten() {
            total = total.saturating_add(dir_size_bytes(&entry.path()));
        }
    }
    total
}

/// Resolves whether a program exists on the enriched PATH or as an absolute executable.
fn find_executable_on_path(program: &str) -> Option<PathBuf> {
    let p = Path::new(program);
    if p.is_absolute() {
        return if p.exists() { Some(p.to_path_buf()) } else { None };
    }
    let enriched = build_enriched_path();
    for dir in enriched.split(':') {
        if dir.is_empty() {
            continue;
        }
        let candidate = Path::new(dir).join(program);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

/// Selects the best GitHub Release asset name for the current OS & CPU architecture.
pub fn select_release_asset<'a>(
    assets: &'a [(String, String)],
    os: &str,
    arch: &str,
    binary_hint: &str,
) -> Option<(&'a str, &'a str)> {
    let os_tokens: &[&str] = match os {
        "macos" => &["macos", "darwin", "osx"],
        "linux" => &["linux"],
        "windows" => &["windows", "win64", "win"],
        _ => &[],
    };
    let arch_tokens: &[&str] = match arch {
        "aarch64" => &["arm64", "aarch64"],
        "x86_64" => &["amd64", "x86_64", "x64"],
        _ => &[],
    };

    let mut best: Option<(i32, &'a str, &'a str)> = None;
    let hint_lower = binary_hint.to_lowercase();

    for (name, url) in assets {
        let lower = name.to_lowercase();

        // Skip checksums, signatures, source tarballs, packages
        if lower.ends_with(".txt")
            || lower.ends_with(".sha256")
            || lower.ends_with(".sha512")
            || lower.ends_with(".sig")
            || lower.ends_with(".asc")
            || lower.ends_with(".deb")
            || lower.ends_with(".rpm")
            || lower.ends_with(".apk")
            || lower.ends_with(".sbom")
            || lower.ends_with(".json")
            || lower.contains("checksum")
        {
            continue;
        }

        let matches_os = os_tokens.iter().any(|t| lower.contains(t));
        let matches_arch = arch_tokens.iter().any(|t| lower.contains(t));
        let is_windows_exe = os == "windows" && lower.ends_with(".exe");

        // Reject assets clearly built for another OS
        let other_os: &[&str] = match os {
            "macos" => &["linux", "windows", "freebsd", "openbsd", ".exe"],
            "linux" => &["macos", "darwin", "windows", "freebsd", ".exe"],
            "windows" => &["linux", "macos", "darwin", "freebsd"],
            _ => &[],
        };
        if other_os.iter().any(|t| !t.is_empty() && lower.contains(t)) {
            continue;
        }

        // Reject assets clearly built for another CPU arch
        let other_arch: &[&str] = match arch {
            "aarch64" => &["amd64", "x86_64", "386", "i386", "armv6", "armv7"],
            "x86_64" => &["arm64", "aarch64", "386", "i386", "armv6", "armv7"],
            _ => &[],
        };
        if other_arch.iter().any(|t| lower.contains(t)) {
            continue;
        }

        if !matches_os && !is_windows_exe {
            continue;
        }

        let mut score = 0;
        if matches_os {
            score += 40;
        }
        if matches_arch {
            score += 40;
        } else if lower.contains("universal") || lower == format!("{hint_lower}_macos") {
            score += 30;
        } else {
            score += 10; // OS-only universal asset (e.g., yt-dlp_macos)
        }
        if lower.ends_with(".zip") || lower.ends_with(".tar.gz") || lower.ends_with(".tgz") {
            score += 15;
        } else if lower.starts_with(&hint_lower) {
            score += 20; // Direct standalone binary like `yt-dlp_macos`
        }

        if best.map_or(true, |(b_score, _, _)| score > b_score) {
            best = Some((score, name.as_str(), url.as_str()));
        }
    }

    best.map(|(_, n, u)| (n, u))
}

fn build_client(token: Option<&str>) -> Result<reqwest::Client, String> {
    let mut headers = HeaderMap::new();
    headers.insert(USER_AGENT, HeaderValue::from_static("Nimue-OSINT-Runner/0.1"));
    headers.insert(
        ACCEPT,
        HeaderValue::from_static("application/vnd.github+json"),
    );
    if let Some(tok) = token.map(str::trim).filter(|t| !t.is_empty()) {
        let auth_val = HeaderValue::from_str(&format!("Bearer {tok}"))
            .map_err(|_| "Invalid GitHub token".to_string())?;
        headers.insert(AUTHORIZATION, auth_val);
    }
    reqwest::Client::builder()
        .default_headers(headers)
        .timeout(Duration::from_secs(120))
        .build()
        .map_err(|e| format!("Failed to build HTTP client: {e}"))
}

async fn run_streaming_cmd(
    app: &AppHandle,
    tool_id: &str,
    program: &str,
    args: &[String],
    cwd: Option<&Path>,
) -> Result<(), String> {
    emit_log(
        app,
        tool_id,
        "stdout",
        format!("$ {} {}", program, args.join(" ")),
    );

    let mut cmd = Command::new(program);
    cmd.args(args)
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
        .map_err(|e| format!("Failed to spawn '{}': {e}", program))?;

    let stdout = child.stdout.take();
    let stderr = child.stderr.take();

    let app_o = app.clone();
    let tid_o = tool_id.to_string();
    let t_out = tokio::spawn(async move {
        if let Some(out) = stdout {
            let mut lines = BufReader::new(out).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                emit_log(&app_o, &tid_o, "stdout", line);
            }
        }
    });

    let app_e = app.clone();
    let tid_e = tool_id.to_string();
    let t_err = tokio::spawn(async move {
        if let Some(err) = stderr {
            let mut lines = BufReader::new(err).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                emit_log(&app_e, &tid_e, "stderr", line);
            }
        }
    });

    let status = child
        .wait()
        .await
        .map_err(|e| format!("Process wait error: {e}"))?;
    let _ = t_out.await;
    let _ = t_err.await;

    if !status.success() {
        return Err(format!(
            "Command '{}' exited with code {}",
            program,
            status
                .code()
                .map(|c| c.to_string())
                .unwrap_or_else(|| "unknown".to_string())
        ));
    }
    Ok(())
}

fn set_executable_permissions(path: &Path) -> Result<(), String> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(path)
            .map_err(|e| format!("Failed to stat binary: {e}"))?
            .permissions();
        perms.set_mode(0o755);
        fs::set_permissions(path, perms).map_err(|e| format!("Failed to chmod +x: {e}"))?;
    }
    Ok(())
}

fn extract_binary_from_zip(
    bytes: &[u8],
    binary_name: &str,
    dest_path: &Path,
) -> Result<(), String> {
    let reader = Cursor::new(bytes);
    let mut archive =
        ZipArchive::new(reader).map_err(|e| format!("Failed to open zip archive: {e}"))?;
    let target_lower = binary_name.to_lowercase();
    let target_exe = format!("{target_lower}.exe");

    for i in 0..archive.len() {
        let mut file = archive
            .by_index(i)
            .map_err(|e| format!("Failed to read zip entry: {e}"))?;
        if file.is_dir() {
            continue;
        }
        let file_name = Path::new(file.name())
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_lowercase();
        if file_name == target_lower || file_name == target_exe {
            let mut out = Vec::new();
            file.read_to_end(&mut out)
                .map_err(|e| format!("Failed to extract binary: {e}"))?;
            fs::write(dest_path, out).map_err(|e| format!("Failed to write binary: {e}"))?;
            set_executable_permissions(dest_path)?;
            return Ok(());
        }
    }
    Err(format!(
        "Could not find executable '{}' inside zip archive",
        binary_name
    ))
}

fn extract_binary_from_targz(
    bytes: &[u8],
    binary_name: &str,
    dest_path: &Path,
) -> Result<(), String> {
    let gz = GzDecoder::new(Cursor::new(bytes));
    let mut archive = Archive::new(gz);
    let target_lower = binary_name.to_lowercase();

    for entry in archive
        .entries()
        .map_err(|e| format!("Failed to read tar.gz entries: {e}"))?
    {
        let mut entry = entry.map_err(|e| format!("Failed to read tar entry: {e}"))?;
        let path = entry
            .path()
            .map_err(|e| format!("Invalid tar path: {e}"))?;
        let file_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_lowercase();
        if file_name == target_lower {
            let mut out = Vec::new();
            entry
                .read_to_end(&mut out)
                .map_err(|e| format!("Failed to extract tar binary: {e}"))?;
            fs::write(dest_path, out).map_err(|e| format!("Failed to write binary: {e}"))?;
            set_executable_permissions(dest_path)?;
            return Ok(());
        }
    }
    Err(format!(
        "Could not find executable '{}' inside tar.gz archive",
        binary_name
    ))
}

#[tauri::command]
pub fn list_tool_manager_status(app: AppHandle) -> Result<ManagerOverview, String> {
    let tools = load_tools(&app)?;
    let mut manifest = load_manifest(&app);
    let tools_dir = tools_root_dir(&app)?;
    let mut states = Vec::with_capacity(tools.len());

    // Prune stale managed entries whose files no longer exist
    manifest
        .entries
        .retain(|_, entry| entry.source == InstallSource::SystemPath || Path::new(&entry.executable_path).exists());

    for tool in &tools {
        if let Some(entry) = manifest.entries.get(&tool.id) {
            if Path::new(&entry.executable_path).exists() {
                states.push(ManagerToolState {
                    tool_id: tool.id.clone(),
                    installed: true,
                    source: Some(entry.source.clone()),
                    executable_path: Some(entry.executable_path.clone()),
                    size_bytes: entry.size_bytes,
                    installed_at: Some(entry.installed_at.clone()),
                });
                continue;
            }
        }

        // Check Nimue's managed tools/bin and tools/venvs directories directly
        let bin_name = tool
            .install_spec
            .as_ref()
            .and_then(|s| s.binary_name.as_deref())
            .unwrap_or(&tool.id);
        let managed_bin = tools_bin_dir(&app)?.join(if cfg!(windows) {
            format!("{bin_name}.exe")
        } else {
            bin_name.to_string()
        });
        let managed_venv_dir = tools_venvs_dir(&app)?.join(&tool.id);
        let managed_venv_bin = if cfg!(windows) {
            managed_venv_dir.join("Scripts").join(format!("{bin_name}.exe"))
        } else {
            managed_venv_dir.join("bin").join(bin_name)
        };

        if managed_bin.is_file() {
            let size = dir_size_bytes(&managed_bin);
            let path_str = managed_bin.to_string_lossy().to_string();
            states.push(ManagerToolState {
                tool_id: tool.id.clone(),
                installed: true,
                source: Some(InstallSource::Managed),
                executable_path: Some(path_str),
                size_bytes: size,
                installed_at: None,
            });
            continue;
        }
        if managed_venv_bin.is_file() {
            let size = dir_size_bytes(&managed_venv_dir);
            let path_str = managed_venv_bin.to_string_lossy().to_string();
            states.push(ManagerToolState {
                tool_id: tool.id.clone(),
                installed: true,
                source: Some(InstallSource::Managed),
                executable_path: Some(path_str),
                size_bytes: size,
                installed_at: None,
            });
            continue;
        }

        // Check if tool's configured executable is already available on system PATH / disk
        let detected = split_command_string(&tool.executable)
            .ok()
            .and_then(|(prog, _)| find_executable_on_path(&prog));

        if let Some(sys_path) = detected {
            states.push(ManagerToolState {
                tool_id: tool.id.clone(),
                installed: true,
                source: Some(InstallSource::SystemPath),
                executable_path: Some(sys_path.to_string_lossy().to_string()),
                size_bytes: 0,
                installed_at: None,
            });
        } else {
            states.push(ManagerToolState {
                tool_id: tool.id.clone(),
                installed: false,
                source: None,
                executable_path: None,
                size_bytes: 0,
                installed_at: None,
            });
        }
    }

    let total_size_bytes = dir_size_bytes(&tools_dir);

    Ok(ManagerOverview {
        tools_dir: tools_dir.to_string_lossy().to_string(),
        total_size_bytes,
        states,
    })
}

#[tauri::command]
pub async fn install_tool(app: AppHandle, tool_id: String) -> Result<ManagerOverview, String> {
    let mut tools = load_tools(&app)?;
    let tool = tools
        .iter()
        .find(|t| t.id == tool_id)
        .cloned()
        .ok_or_else(|| format!("Unknown tool: {tool_id}"))?;

    let spec = tool
        .install_spec
        .clone()
        .ok_or_else(|| format!("Tool '{}' does not have an automated install spec", tool.name))?;

    emit_status(
        &app,
        &tool_id,
        "installing",
        Some(format!("Installing {}...", tool.name)),
    );

    let result: Result<(String, Option<String>, u64), String> = match spec.method {
        InstallMethod::GithubRelease => {
            let repo = spec
                .github_repo
                .as_deref()
                .ok_or_else(|| "Missing github_repo in install spec".to_string())?;
            let bin_name = spec
                .binary_name
                .as_deref()
                .unwrap_or(&tool.id);

            let settings = load_updater_settings(&app)?;
            let client = build_client(settings.github_token.as_deref())?;
            let api_url = format!("https://api.github.com/repos/{repo}/releases/latest");
            emit_log(&app, &tool_id, "stdout", format!("Fetching release from {api_url}"));

            let resp = client
                .get(&api_url)
                .send()
                .await
                .map_err(|e| format!("GitHub API request failed: {e}"))?;
            if !resp.status().is_success() {
                return Err(format!(
                    "GitHub Releases API returned HTTP {}",
                    resp.status().as_u16()
                ));
            }
            let json: serde_json::Value = resp
                .json()
                .await
                .map_err(|e| format!("Invalid GitHub JSON: {e}"))?;
            let tag = json
                .get("tag_name")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());

            let assets: Vec<(String, String)> = json
                .get("assets")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|a| {
                            Some((
                                a.get("name")?.as_str()?.to_string(),
                                a.get("browser_download_url")?.as_str()?.to_string(),
                            ))
                        })
                        .collect()
                })
                .unwrap_or_default();

            let (asset_name, download_url) = select_release_asset(
                &assets,
                std::env::consts::OS,
                std::env::consts::ARCH,
                bin_name,
            )
            .ok_or_else(|| {
                format!(
                    "No compatible release asset found for {}/{} in {}",
                    std::env::consts::OS,
                    std::env::consts::ARCH,
                    repo
                )
            })?;

            emit_log(
                &app,
                &tool_id,
                "stdout",
                format!("Downloading {} ({})...", asset_name, tag.as_deref().unwrap_or("latest")),
            );

            let bytes = client
                .get(download_url)
                .send()
                .await
                .map_err(|e| format!("Download failed: {e}"))?
                .bytes()
                .await
                .map_err(|e| format!("Failed reading download stream: {e}"))?;

            let bin_dir = tools_bin_dir(&app)?;
            let dest_filename = if cfg!(windows) {
                format!("{bin_name}.exe")
            } else {
                bin_name.to_string()
            };
            let dest_path = bin_dir.join(&dest_filename);

            let lower = asset_name.to_lowercase();
            if lower.ends_with(".zip") {
                extract_binary_from_zip(&bytes, bin_name, &dest_path)?;
            } else if lower.ends_with(".tar.gz") || lower.ends_with(".tgz") {
                extract_binary_from_targz(&bytes, bin_name, &dest_path)?;
            } else {
                fs::write(&dest_path, &bytes)
                    .map_err(|e| format!("Failed to write binary: {e}"))?;
                set_executable_permissions(&dest_path)?;
            }

            let size = dir_size_bytes(&dest_path);
            emit_log(
                &app,
                &tool_id,
                "stdout",
                format!("Installed {} to {}", bin_name, dest_path.display()),
            );
            Ok((dest_path.to_string_lossy().to_string(), tag, size))
        }
        InstallMethod::PipVenv => {
            let pkg = spec
                .pip_package
                .as_deref()
                .unwrap_or(&tool.id);
            let bin_name = spec
                .binary_name
                .as_deref()
                .unwrap_or(&tool.id);

            let venv_dir = tools_venvs_dir(&app)?.join(&tool.id);
            if venv_dir.exists() {
                let _ = fs::remove_dir_all(&venv_dir);
            }

            let venv_str = venv_dir.to_string_lossy().to_string();
            let venv_python = if cfg!(windows) {
                venv_dir.join("Scripts").join("python.exe")
            } else {
                venv_dir.join("bin").join("python")
            };

            if find_executable_on_path("uv").is_some() {
                run_streaming_cmd(
                    &app,
                    &tool_id,
                    "uv",
                    &["venv".to_string(), venv_str.clone()],
                    None,
                )
                .await?;
                run_streaming_cmd(
                    &app,
                    &tool_id,
                    "uv",
                    &[
                        "pip".to_string(),
                        "install".to_string(),
                        "--python".to_string(),
                        venv_python.to_string_lossy().to_string(),
                        pkg.to_string(),
                    ],
                    None,
                )
                .await?;
            } else {
                run_streaming_cmd(
                    &app,
                    &tool_id,
                    "python3",
                    &["-m".to_string(), "venv".to_string(), venv_str.clone()],
                    None,
                )
                .await?;
                run_streaming_cmd(
                    &app,
                    &tool_id,
                    &venv_python.to_string_lossy(),
                    &[
                        "-m".to_string(),
                        "pip".to_string(),
                        "install".to_string(),
                        "--upgrade".to_string(),
                        pkg.to_string(),
                    ],
                    None,
                )
                .await?;
            }

            let exe_path = if cfg!(windows) {
                venv_dir.join("Scripts").join(format!("{bin_name}.exe"))
            } else {
                venv_dir.join("bin").join(bin_name)
            };

            let size = dir_size_bytes(&venv_dir);
            emit_log(
                &app,
                &tool_id,
                "stdout",
                format!("Installed {} into isolated venv {}", pkg, venv_dir.display()),
            );
            Ok((exe_path.to_string_lossy().to_string(), None, size))
        }
        InstallMethod::GitRepo => {
            let git_url = spec
                .git_url
                .as_deref()
                .ok_or_else(|| "Missing git_url in install spec".to_string())?;
            let repo_dir = tools_repos_dir(&app)?.join(&tool.id);
            if repo_dir.exists() {
                let _ = fs::remove_dir_all(&repo_dir);
            }
            run_streaming_cmd(
                &app,
                &tool_id,
                "git",
                &[
                    "clone".to_string(),
                    "--depth".to_string(),
                    "1".to_string(),
                    git_url.to_string(),
                    repo_dir.to_string_lossy().to_string(),
                ],
                None,
            )
            .await?;
            let size = dir_size_bytes(&repo_dir);
            Ok((tool.executable.clone(), None, size))
        }
        InstallMethod::SystemOnly => Err(format!(
            "{} must be installed via your system package manager (e.g. Homebrew).",
            tool.name
        )),
    };

    match result {
        Ok((exe_path, version, size_bytes)) => {
            // Persist managed executable into tools.json (quoted if path contains spaces) and manifest.json
            let stored_exe = if exe_path.contains(' ') {
                format!("\"{exe_path}\"")
            } else {
                exe_path.clone()
            };
            if let Some(t) = tools.iter_mut().find(|t| t.id == tool_id) {
                t.executable = stored_exe;
            }
            save_tools(&app, &tools)?;

            let mut manifest = load_manifest(&app);
            manifest.entries.insert(
                tool_id.clone(),
                InstalledToolEntry {
                    tool_id: tool_id.clone(),
                    source: InstallSource::Managed,
                    executable_path: exe_path,
                    version,
                    size_bytes,
                    installed_at: Utc::now().to_rfc3339(),
                },
            );
            save_manifest(&app, &manifest)?;

            emit_status(
                &app,
                &tool_id,
                "installed",
                Some(format!("{} installed successfully", tool.name)),
            );
            list_tool_manager_status(app)
        }
        Err(err) => {
            emit_log(&app, &tool_id, "stderr", &err);
            emit_status(&app, &tool_id, "error", Some(err.clone()));
            Err(err)
        }
    }
}

#[tauri::command]
pub async fn uninstall_tool(app: AppHandle, tool_id: String) -> Result<ManagerOverview, String> {
    let mut manifest = load_manifest(&app);
    let mut tools = load_tools(&app)?;
    let tool_opt = tools.iter().find(|t| t.id == tool_id).cloned();

    emit_status(
        &app,
        &tool_id,
        "uninstalling",
        Some(format!("Removing {}...", tool_id)),
    );

    let bin_name = tool_opt
        .as_ref()
        .and_then(|t| t.install_spec.as_ref())
        .and_then(|s| s.binary_name.as_deref())
        .unwrap_or(&tool_id)
        .to_string();

    // 1. Remove any Nimue-managed files (bin, venv, repo)
    if let Some(entry) = manifest.entries.remove(&tool_id) {
        if entry.source == InstallSource::Managed {
            let p = Path::new(&entry.executable_path);
            if p.is_file() && p.starts_with(tools_bin_dir(&app)?) {
                let _ = fs::remove_file(p);
                emit_log(
                    &app,
                    &tool_id,
                    "stdout",
                    format!("Deleted managed binary: {}", p.display()),
                );
            }
        }
        let _ = save_manifest(&app, &manifest);
    }

    let managed_bin = tools_bin_dir(&app)?.join(if cfg!(windows) {
        format!("{bin_name}.exe")
    } else {
        bin_name.clone()
    });
    if managed_bin.is_file() {
        let _ = fs::remove_file(&managed_bin);
        emit_log(
            &app,
            &tool_id,
            "stdout",
            format!("Deleted managed binary: {}", managed_bin.display()),
        );
    }

    let venv_dir = tools_venvs_dir(&app)?.join(&tool_id);
    if venv_dir.exists() {
        let _ = fs::remove_dir_all(&venv_dir);
        emit_log(
            &app,
            &tool_id,
            "stdout",
            format!("Deleted managed venv: {}", venv_dir.display()),
        );
    }

    let repo_dir = tools_repos_dir(&app)?.join(&tool_id);
    if repo_dir.exists() {
        let _ = fs::remove_dir_all(&repo_dir);
        emit_log(
            &app,
            &tool_id,
            "stdout",
            format!("Deleted managed repo: {}", repo_dir.display()),
        );
    }

    // 2. Also uninstall system-level installations (uv tool, Homebrew, or cloned GhostTrack)
    let home = std::env::var("HOME").unwrap_or_default();

    if tool_id == "ghosttrack" && !home.is_empty() {
        let gt_dir = Path::new(&home).join(".local/share/nimue/tools/GhostTrack");
        if gt_dir.exists() {
            let _ = fs::remove_dir_all(&gt_dir);
            emit_log(
                &app,
                &tool_id,
                "stdout",
                format!("Deleted GhostTrack directory: {}", gt_dir.display()),
            );
        }
    }

    // Check if installed via `uv tool` (`~/.local/share/uv/tools/<pkg>`)
    if !home.is_empty() && find_executable_on_path("uv").is_some() {
        let mut candidate_pkgs: Vec<String> = vec![tool_id.to_lowercase()];
        if let Some(pkg) = tool_opt
            .as_ref()
            .and_then(|t| t.updater.as_ref())
            .and_then(|u| u.package_name.as_deref())
        {
            candidate_pkgs.push(pkg.to_lowercase());
        }
        if let Some(pkg) = tool_opt
            .as_ref()
            .and_then(|t| t.install_spec.as_ref())
            .and_then(|s| s.pip_package.as_deref())
        {
            if !pkg.starts_with("git+") {
                candidate_pkgs.push(pkg.to_lowercase());
            }
        }
        candidate_pkgs.sort();
        candidate_pkgs.dedup();

        for pkg in candidate_pkgs {
            let uv_dir = Path::new(&home).join(".local/share/uv/tools").join(&pkg);
            if uv_dir.exists() {
                let _ = run_streaming_cmd(
                    &app,
                    &tool_id,
                    "uv",
                    &["tool".to_string(), "uninstall".to_string(), pkg],
                    None,
                )
                .await;
            }
        }
    }

    // Check if installed via Homebrew (`/opt/homebrew/` or `/usr/local/Cellar/`)
    if let Some(sys_path) = find_executable_on_path(&bin_name) {
        let resolved = fs::canonicalize(&sys_path).unwrap_or(sys_path);
        let resolved_str = resolved.to_string_lossy();
        if (resolved_str.contains("/opt/homebrew/") || resolved_str.contains("/usr/local/Cellar/"))
            && find_executable_on_path("brew").is_some()
        {
            let _ = run_streaming_cmd(
                &app,
                &tool_id,
                "brew",
                &["uninstall".to_string(), bin_name.clone()],
                None,
            )
            .await;
        }
    }

    // Reset executable back to bare default name so it no longer points to a removed path
    if let Some(default_tool) = crate::registry::default_tools()
        .into_iter()
        .find(|t| t.id == tool_id)
    {
        if let Some(t) = tools.iter_mut().find(|t| t.id == tool_id) {
            t.executable = default_tool.executable;
        }
        let _ = save_tools(&app, &tools);
    }

    emit_status(
        &app,
        &tool_id,
        "uninstalled",
        Some(format!("Removed {}", tool_id)),
    );
    list_tool_manager_status(app)
}

#[tauri::command]
pub fn wipe_all_managed_tools(app: AppHandle) -> Result<ManagerOverview, String> {
    let root = tools_root_dir(&app)?;
    if root.exists() {
        fs::remove_dir_all(&root).map_err(|e| format!("Failed to wipe tools dir: {e}"))?;
    }
    fs::create_dir_all(&root).map_err(|e| format!("Failed to recreate tools dir: {e}"))?;

    // Reset managed paths back to defaults
    let defaults = crate::registry::default_tools();
    let mut tools = load_tools(&app)?;
    for t in &mut tools {
        if let Some(def) = defaults.iter().find(|d| d.id == t.id) {
            if t.executable.contains("/tools/bin/") || t.executable.contains("/tools/venvs/") {
                t.executable = def.executable.clone();
            }
        }
    }
    let _ = save_tools(&app, &tools);

    list_tool_manager_status(app)
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct DetectedBrowser {
    pub id: String,
    pub label: String,
}

#[tauri::command]
pub fn detect_installed_browsers() -> Vec<DetectedBrowser> {
    let home = std::env::var("HOME").unwrap_or_default();

    #[cfg(target_os = "macos")]
    let candidates: Vec<(&str, &str, Vec<String>)> = vec![
        (
            "chrome",
            "Google Chrome",
            vec![
                "/Applications/Google Chrome.app".to_string(),
                format!("{home}/Applications/Google Chrome.app"),
                format!("{home}/Library/Application Support/Google/Chrome"),
            ],
        ),
        (
            "safari",
            "Safari",
            vec![
                "/Applications/Safari.app".to_string(),
                "/System/Volumes/Preboot/Cryptexes/App/System/Applications/Safari.app".to_string(),
                format!("{home}/Library/Safari"),
            ],
        ),
        (
            "firefox",
            "Firefox",
            vec![
                "/Applications/Firefox.app".to_string(),
                format!("{home}/Applications/Firefox.app"),
                format!("{home}/Library/Application Support/Firefox"),
            ],
        ),
        (
            "brave",
            "Brave Browser",
            vec![
                "/Applications/Brave Browser.app".to_string(),
                format!("{home}/Applications/Brave Browser.app"),
                format!("{home}/Library/Application Support/BraveSoftware/Brave-Browser"),
            ],
        ),
        (
            "edge",
            "Microsoft Edge",
            vec![
                "/Applications/Microsoft Edge.app".to_string(),
                format!("{home}/Applications/Microsoft Edge.app"),
                format!("{home}/Library/Application Support/Microsoft Edge"),
            ],
        ),
        (
            "chromium",
            "Chromium",
            vec![
                "/Applications/Chromium.app".to_string(),
                format!("{home}/Library/Application Support/Chromium"),
            ],
        ),
        (
            "opera",
            "Opera",
            vec![
                "/Applications/Opera.app".to_string(),
                format!("{home}/Library/Application Support/com.operasoftware.Opera"),
            ],
        ),
        (
            "vivaldi",
            "Vivaldi",
            vec![
                "/Applications/Vivaldi.app".to_string(),
                format!("{home}/Library/Application Support/Vivaldi"),
            ],
        ),
        (
            "whale",
            "Naver Whale",
            vec![
                "/Applications/Whale.app".to_string(),
                format!("{home}/Library/Application Support/Naver/Whale"),
            ],
        ),
    ];

    #[cfg(not(target_os = "macos"))]
    let candidates: Vec<(&str, &str, Vec<String>)> = vec![
        ("chrome", "Google Chrome", vec![format!("{home}/.config/google-chrome")]),
        ("firefox", "Firefox", vec![format!("{home}/.mozilla/firefox")]),
        ("brave", "Brave Browser", vec![format!("{home}/.config/BraveSoftware/Brave-Browser")]),
        ("chromium", "Chromium", vec![format!("{home}/.config/chromium")]),
        ("edge", "Microsoft Edge", vec![format!("{home}/.config/microsoft-edge")]),
        ("opera", "Opera", vec![format!("{home}/.config/opera")]),
        ("vivaldi", "Vivaldi", vec![format!("{home}/.config/vivaldi")]),
    ];

    candidates
        .into_iter()
        .filter(|(_, _, paths)| paths.iter().any(|p| Path::new(p).exists()))
        .map(|(id, label, _)| DetectedBrowser {
            id: id.to_string(),
            label: label.to_string(),
        })
        .collect()
}

#[tauri::command]
pub fn check_ghunt_auth() -> GhuntAuthStatus {
    let home = std::env::var("HOME").unwrap_or_default();
    let creds = Path::new(&home).join(".malfrats/ghunt/creds.m");
    let env_creds = std::env::var("GHUNT_CREDS")
        .ok()
        .map(|s| !s.trim().is_empty())
        .unwrap_or(false);
    GhuntAuthStatus {
        authenticated: creds.exists() || env_creds,
        creds_path: creds.to_string_lossy().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selects_correct_macos_arm64_assets() {
        let pd_assets = vec![
            ("subfinder_2.6.6_linux_amd64.zip".to_string(), "u1".to_string()),
            ("subfinder_2.6.6_macOS_arm64.zip".to_string(), "u2".to_string()),
            ("subfinder_2.6.6_macOS_amd64.zip".to_string(), "u3".to_string()),
            ("subfinder_2.6.6_checksums.txt".to_string(), "u4".to_string()),
        ];
        let picked = select_release_asset(&pd_assets, "macos", "aarch64", "subfinder").unwrap();
        assert_eq!(picked.0, "subfinder_2.6.6_macOS_arm64.zip");

        let ytdlp_assets = vec![
            ("yt-dlp_linux".to_string(), "u1".to_string()),
            ("yt-dlp_macos".to_string(), "u2".to_string()),
            ("yt-dlp.exe".to_string(), "u3".to_string()),
            ("SHA2-256SUMS".to_string(), "u4".to_string()),
        ];
        let picked_yt = select_release_asset(&ytdlp_assets, "macos", "aarch64", "yt-dlp").unwrap();
        assert_eq!(picked_yt.0, "yt-dlp_macos");
    }

    #[test]
    fn selects_correct_windows_x86_64_asset() {
        let th_assets = vec![
            ("trufflehog_3.82.0_darwin_arm64.tar.gz".to_string(), "u1".to_string()),
            ("trufflehog_3.82.0_windows_amd64.tar.gz".to_string(), "u2".to_string()),
            ("trufflehog_3.82.0_linux_amd64.tar.gz".to_string(), "u3".to_string()),
        ];
        let picked = select_release_asset(&th_assets, "windows", "x86_64", "trufflehog").unwrap();
        assert_eq!(picked.0, "trufflehog_3.82.0_windows_amd64.tar.gz");
    }
}
