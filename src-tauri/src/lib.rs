mod interactive;
mod manager;
mod models;
mod parser;
mod registry;
mod runner;
mod storage;
mod updater;

use interactive::{
    send_interactive_input, start_interactive_command, stop_interactive_command, InteractiveState,
};

use manager::{
    check_ghunt_auth, detect_installed_browsers, install_tool, list_tool_manager_status,
    uninstall_tool, wipe_all_managed_tools,
};
use models::{ScanRecord, ScanSummary, ToolDefinition, UpdaterSettings};
use runner::{cancel_scan, run_tool_scan, test_tool_connection, RunnerState};
use tauri::{AppHandle, Manager, RunEvent};
use updater::{check_tool_updates, get_cached_update_statuses, run_tool_update};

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
fn clear_scan_history(app: AppHandle) -> Result<usize, String> {
    storage::clear_all_scans(&app)
}

#[tauri::command]
fn get_app_data_path(app: AppHandle) -> Result<String, String> {
    storage::get_data_directory(&app)
}

#[tauri::command]
fn get_updater_settings(app: AppHandle) -> Result<UpdaterSettings, String> {
    storage::load_updater_settings(&app)
}

#[tauri::command]
fn save_updater_settings(app: AppHandle, settings: UpdaterSettings) -> Result<UpdaterSettings, String> {
    storage::save_updater_settings(&app, &settings)?;
    Ok(settings)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Clean any orphaned temp scan directories from a previous crash
    storage::cleanup_stale_temp_dirs();

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .manage(RunnerState::default())
        .manage(InteractiveState::default())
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
            clear_scan_history,
            get_app_data_path,
            check_tool_updates,
            get_cached_update_statuses,
            run_tool_update,
            get_updater_settings,
            save_updater_settings,
            list_tool_manager_status,
            install_tool,
            uninstall_tool,
            wipe_all_managed_tools,
            check_ghunt_auth,
            detect_installed_browsers,
            start_interactive_command,
            send_interactive_input,
            stop_interactive_command,
        ])
        .build(tauri::generate_context!())
        .expect("error while building Nimue");

    app.run(|app_handle, event| {
        if let RunEvent::Exit = event {
            // Terminate any active scans and remove temp scan directories on app exit
            if let Some(state) = app_handle.try_state::<RunnerState>() {
                if let Ok(mut senders) = state.cancel_senders.try_lock() {
                    for (_, tx) in senders.drain() {
                        let _ = tx.send(());
                    }
                }
            }
            if let Some(istate) = app_handle.try_state::<InteractiveState>() {
                if let Ok(mut sessions) = istate.sessions.try_lock() {
                    for (_, mut s) in sessions.drain() {
                        if let Some(tx) = s.cancel_tx.take() {
                            let _ = tx.send(());
                        }
                    }
                }
            }
            storage::cleanup_stale_temp_dirs();
        }
    });
}
