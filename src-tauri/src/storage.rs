use crate::models::{ScanRecord, ScanSummary, ToolDefinition, ToolUpdateStatus, UpdaterSettings};
use crate::registry::default_tools;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use tauri::{AppHandle, Manager};

/// Bump whenever built-in tool defaults (flags, default_args, parser, updater) change
/// so existing `tools.json` files reconcile automatically while preserving
/// user-configured executable paths and custom tools.
const TOOLS_SCHEMA_VERSION: u32 = 7;

#[derive(Debug, Serialize, Deserialize)]
struct ToolsConfigFile {
    schema_version: u32,
    tools: Vec<ToolDefinition>,
}

fn app_data_root(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("Failed to resolve app data directory: {e}"))?;
    fs::create_dir_all(&dir).map_err(|e| format!("Failed to create app data dir: {e}"))?;
    Ok(dir)
}

fn scans_dir(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app_data_root(app)?.join("scans");
    fs::create_dir_all(&dir).map_err(|e| format!("Failed to create scans dir: {e}"))?;
    Ok(dir)
}

fn tools_file(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(app_data_root(app)?.join("tools.json"))
}

pub fn temp_scans_root() -> PathBuf {
    std::env::temp_dir().join("nimue-scans")
}

/// Cleans up any leftover ephemeral scan working directories from a prior crash.
pub fn cleanup_stale_temp_dirs() {
    let root = temp_scans_root();
    if root.exists() {
        let _ = fs::remove_dir_all(&root);
    }
}

pub fn load_tools(app: &AppHandle) -> Result<Vec<ToolDefinition>, String> {
    let path = tools_file(app)?;
    if !path.exists() {
        let defaults = default_tools();
        save_tools(app, &defaults)?;
        return Ok(defaults);
    }

    let raw = fs::read_to_string(&path).map_err(|e| format!("Failed to read tools.json: {e}"))?;

    // Support both the versioned ToolsConfigFile format and legacy bare-array format
    let (mut schema_version, mut tools) =
        if let Ok(cfg) = serde_json::from_str::<ToolsConfigFile>(&raw) {
            (cfg.schema_version, cfg.tools)
        } else if let Ok(legacy) = serde_json::from_str::<Vec<ToolDefinition>>(&raw) {
            (1, legacy)
        } else {
            // Corrupted tools.json — reset cleanly to defaults
            let defaults = default_tools();
            save_tools(app, &defaults)?;
            return Ok(defaults);
        };

    if tools.is_empty() {
        tools = default_tools();
        save_tools(app, &tools)?;
        return Ok(tools);
    }

    // Automatically reconcile built-in tools when the schema version advances,
    // preserving the user's custom executable path and any custom-registered tools.
    if schema_version < TOOLS_SCHEMA_VERSION {
        let builtins = default_tools();
        for builtin in builtins {
            if let Some(existing) = tools.iter_mut().find(|t| t.id == builtin.id) {
                let user_executable = existing.executable.clone();
                *existing = builtin;
                if !user_executable.trim().is_empty() {
                    existing.executable = user_executable;
                }
            } else {
                tools.push(builtin);
            }
        }
        schema_version = TOOLS_SCHEMA_VERSION;
        let _ = save_tools_with_version(app, &tools, schema_version);
    }

    Ok(tools)
}

pub fn save_tools(app: &AppHandle, tools: &[ToolDefinition]) -> Result<(), String> {
    save_tools_with_version(app, tools, TOOLS_SCHEMA_VERSION)
}

fn save_tools_with_version(
    app: &AppHandle,
    tools: &[ToolDefinition],
    schema_version: u32,
) -> Result<(), String> {
    let path = tools_file(app)?;
    let payload = ToolsConfigFile {
        schema_version,
        tools: tools.to_vec(),
    };
    let serialized = serde_json::to_string_pretty(&payload)
        .map_err(|e| format!("Failed to serialize tools: {e}"))?;
    fs::write(&path, serialized).map_err(|e| format!("Failed to write tools.json: {e}"))?;
    Ok(())
}

pub fn save_scan(app: &AppHandle, record: &ScanRecord) -> Result<(), String> {
    let path = scans_dir(app)?.join(format!("{}.json", record.id));
    let serialized = serde_json::to_string_pretty(record)
        .map_err(|e| format!("Failed to serialize scan record: {e}"))?;
    fs::write(&path, serialized).map_err(|e| format!("Failed to save scan record: {e}"))?;
    Ok(())
}

pub fn list_scans(app: &AppHandle) -> Result<Vec<ScanSummary>, String> {
    let dir = scans_dir(app)?;
    let mut summaries: Vec<ScanSummary> = Vec::new();

    let entries = fs::read_dir(&dir).map_err(|e| format!("Failed to read scans dir: {e}"))?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("json") {
            continue;
        }
        match fs::read_to_string(&path)
            .ok()
            .and_then(|raw| serde_json::from_str::<ScanRecord>(&raw).ok())
        {
            Some(record) => summaries.push(ScanSummary::from(&record)),
            None => {
                // Remove corrupted/unreadable scan JSON so history stays clean
                let _ = fs::remove_file(&path);
            }
        }
    }

    summaries.sort_by(|a, b| b.started_at.cmp(&a.started_at));
    Ok(summaries)
}

pub fn get_scan(app: &AppHandle, scan_id: &str) -> Result<ScanRecord, String> {
    let sanitized = sanitize_id(scan_id)?;
    let path = scans_dir(app)?.join(format!("{sanitized}.json"));
    let raw = fs::read_to_string(&path).map_err(|e| format!("Scan not found: {e}"))?;
    serde_json::from_str(&raw).map_err(|e| format!("Failed to parse scan record: {e}"))
}

pub fn delete_scan(app: &AppHandle, scan_id: &str) -> Result<(), String> {
    let sanitized = sanitize_id(scan_id)?;
    let path = scans_dir(app)?.join(format!("{sanitized}.json"));
    if path.exists() {
        fs::remove_file(&path).map_err(|e| format!("Failed to delete scan: {e}"))?;
    }
    Ok(())
}

pub fn clear_all_scans(app: &AppHandle) -> Result<usize, String> {
    let dir = scans_dir(app)?;
    let mut removed = 0usize;
    let entries = fs::read_dir(&dir).map_err(|e| format!("Failed to read scans dir: {e}"))?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) == Some("json") && fs::remove_file(&path).is_ok()
        {
            removed += 1;
        }
    }
    Ok(removed)
}

pub fn get_data_directory(app: &AppHandle) -> Result<String, String> {
    Ok(app_data_root(app)?.to_string_lossy().to_string())
}

fn updater_settings_file(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(app_data_root(app)?.join("updater_settings.json"))
}

fn update_cache_file(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(app_data_root(app)?.join("update_cache.json"))
}

pub fn load_updater_settings(app: &AppHandle) -> Result<UpdaterSettings, String> {
    let path = updater_settings_file(app)?;
    if !path.exists() {
        return Ok(UpdaterSettings::default());
    }
    let raw = fs::read_to_string(&path)
        .map_err(|e| format!("Failed to read updater_settings.json: {e}"))?;
    Ok(serde_json::from_str(&raw).unwrap_or_default())
}

pub fn save_updater_settings(app: &AppHandle, settings: &UpdaterSettings) -> Result<(), String> {
    let path = updater_settings_file(app)?;
    let serialized = serde_json::to_string_pretty(settings)
        .map_err(|e| format!("Failed to serialize updater settings: {e}"))?;
    fs::write(&path, serialized)
        .map_err(|e| format!("Failed to write updater_settings.json: {e}"))?;
    Ok(())
}

pub fn load_update_cache(app: &AppHandle) -> HashMap<String, ToolUpdateStatus> {
    let Ok(path) = update_cache_file(app) else {
        return HashMap::new();
    };
    let Ok(raw) = fs::read_to_string(&path) else {
        return HashMap::new();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

pub fn save_update_cache(
    app: &AppHandle,
    cache: &HashMap<String, ToolUpdateStatus>,
) -> Result<(), String> {
    let path = update_cache_file(app)?;
    let serialized = serde_json::to_string_pretty(cache)
        .map_err(|e| format!("Failed to serialize update cache: {e}"))?;
    fs::write(&path, serialized).map_err(|e| format!("Failed to write update_cache.json: {e}"))?;
    Ok(())
}

fn sanitize_id(id: &str) -> Result<String, String> {
    if id.is_empty()
        || !id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err("Invalid scan id".to_string());
    }
    Ok(id.to_string())
}
