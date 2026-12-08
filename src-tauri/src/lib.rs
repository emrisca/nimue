mod models;
mod parser;
mod registry;
mod runner;
mod storage;

use models::{ScanRecord, ScanSummary, ToolDefinition};
use runner::{cancel_scan, run_tool_scan, test_tool_connection, RunnerState};
use tauri::AppHandle;

#[tauri::command]
fn list_tools(app: AppHandle) -> Result<Vec<ToolDefinition>, String> {
    storage::load_tools(&app)
}

#[tauri::command]
fn update_tool(app: AppHandle, tool: ToolDefinition) -> Result<Vec<ToolDefinition>, String> {
    let mut tools = storage::load_tools(&app)?;
    if let Some(existing) = tools.iter_mut().find(|t| t.id == tool.id) {
        *existing = tool;
    } else {
        tools.push(tool);
    }
    storage::save_tools(&app, &tools)?;
    Ok(tools)
}

#[tauri::command]
fn delete_tool(app: AppHandle, tool_id: String) -> Result<Vec<ToolDefinition>, String> {
    let mut tools = storage::load_tools(&app)?;
    if tools.len() <= 1 {
        return Err("Cannot remove the last remaining tool".to_string());
    }
    tools.retain(|t| t.id != tool_id);
    storage::save_tools(&app, &tools)?;
    Ok(tools)
}

#[tauri::command]
fn reset_tools(app: AppHandle) -> Result<Vec<ToolDefinition>, String> {
    let defaults = registry::default_tools();
    storage::save_tools(&app, &defaults)?;
    Ok(defaults)
}

#[tauri::command]
fn list_scan_history(app: AppHandle) -> Result<Vec<ScanSummary>, String> {
    storage::list_scans(&app)
}

#[tauri::command]
fn get_scan_record(app: AppHandle, scan_id: String) -> Result<ScanRecord, String> {
    storage::get_scan(&app, &scan_id)
}

#[tauri::command]
fn delete_scan_record(app: AppHandle, scan_id: String) -> Result<(), String> {
    storage::delete_scan(&app, &scan_id)
}

#[tauri::command]
fn get_app_data_path(app: AppHandle) -> Result<String, String> {
    storage::get_data_directory(&app)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .manage(RunnerState::default())
        .invoke_handler(tauri::generate_handler![
            run_tool_scan,
            cancel_scan,
            test_tool_connection,
            list_tools,
            update_tool,
            delete_tool,
            reset_tools,
            list_scan_history,
            get_scan_record,
            delete_scan_record,
            get_app_data_path,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Nimue");
}
