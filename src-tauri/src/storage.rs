use crate::models::{ScanRecord, ScanSummary, ToolDefinition};
use crate::registry::default_tools;
use std::fs;
use std::path::PathBuf;
use tauri::{AppHandle, Manager};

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

pub fn load_tools(app: &AppHandle) -> Result<Vec<ToolDefinition>, String> {
    let path = tools_file(app)?;
    if !path.exists() {
        let defaults = default_tools();
        save_tools(app, &defaults)?;
        return Ok(defaults);
    }

    let raw = fs::read_to_string(&path).map_err(|e| format!("Failed to read tools.json: {e}"))?;
    let mut tools: Vec<ToolDefinition> =
        serde_json::from_str(&raw).map_err(|e| format!("Failed to parse tools.json: {e}"))?;

    // Ensure built-in tools exist if tools.json is empty
    if tools.is_empty() {
        tools = default_tools();
        save_tools(app, &tools)?;
        return Ok(tools);
    }

    // Migrate deprecated Sherlock <0.16 flags (--no-txt, --tor) from older tools.json files
    let mut migrated = false;
    for tool in &mut tools {
        if tool.id == "sherlock" {
            if tool.default_args.iter().any(|a| a == "--no-txt") {
                tool.default_args.retain(|a| a != "--no-txt");
                if !tool.default_args.iter().any(|a| a == "--no-color") {
                    tool.default_args.push("--no-color".to_string());
                }
                migrated = true;
            }
            if tool.supported_flags.iter().any(|f| f.flag == "--tor") {
                if let Some(default_sherlock) = default_tools().into_iter().find(|t| t.id == "sherlock") {
                    tool.supported_flags = default_sherlock.supported_flags;
                    migrated = true;
                }
            }
        }
    }
    if migrated {
        let _ = save_tools(app, &tools);
    }

    Ok(tools)
}

pub fn save_tools(app: &AppHandle, tools: &[ToolDefinition]) -> Result<(), String> {
    let path = tools_file(app)?;
    let serialized = serde_json::to_string_pretty(tools)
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
        if let Ok(raw) = fs::read_to_string(&path) {
            if let Ok(record) = serde_json::from_str::<ScanRecord>(&raw) {
                summaries.push(ScanSummary::from(&record));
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

pub fn get_data_directory(app: &AppHandle) -> Result<String, String> {
    Ok(app_data_root(app)?.to_string_lossy().to_string())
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
