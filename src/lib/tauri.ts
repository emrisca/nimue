import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { openUrl } from "@tauri-apps/plugin-opener";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import type {
  GhuntAuthStatus,
  ManagerOutputEvent,
  ManagerOverview,
  ManagerStatusEvent,
  ToolDefinition,
  ToolTestResult,
  ToolUpdateStatus,
  UpdaterCompleteEvent,
  UpdaterOutputEvent,
  UpdaterSettings,
} from "../types/tool";
import type {
  ScanCompleteEvent,
  ScanOutputEvent,
  ScanRecord,
  ScanResultEvent,
  ScanStatusEvent,
  ScanSummary,
} from "../types/scan";

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export async function runToolScan(
  toolId: string,
  target: string,
  args: string[]
): Promise<string> {
  return invoke<string>("run_tool_scan", {
    toolId,
    target,
    args,
  });
}

export async function cancelScan(scanId: string): Promise<boolean> {
  return invoke<boolean>("cancel_scan", { scanId });
}

export async function testToolConnection(
  toolId: string,
  executableOverride?: string
): Promise<ToolTestResult> {
  return invoke<ToolTestResult>("test_tool_connection", {
    toolId,
    executableOverride: executableOverride ?? null,
  });
}

export async function listTools(): Promise<ToolDefinition[]> {
  return invoke<ToolDefinition[]>("list_tools");
}

export async function updateTool(tool: ToolDefinition): Promise<ToolDefinition[]> {
  return invoke<ToolDefinition[]>("update_tool", { tool });
}

export async function deleteTool(toolId: string): Promise<ToolDefinition[]> {
  return invoke<ToolDefinition[]>("delete_tool", { toolId });
}

export async function resetTools(): Promise<ToolDefinition[]> {
  return invoke<ToolDefinition[]>("reset_tools");
}

export async function listScanHistory(): Promise<ScanSummary[]> {
  return invoke<ScanSummary[]>("list_scan_history");
}

export async function getScanRecord(scanId: string): Promise<ScanRecord> {
  return invoke<ScanRecord>("get_scan_record", { scanId });
}

export async function deleteScanRecord(scanId: string): Promise<void> {
  return invoke<void>("delete_scan_record", { scanId });
}

export async function clearScanHistory(): Promise<number> {
  return invoke<number>("clear_scan_history");
}

export async function getAppDataPath(): Promise<string> {
  return invoke<string>("get_app_data_path");
}

export async function checkToolUpdates(
  toolIds?: string[],
  force?: boolean
): Promise<ToolUpdateStatus[]> {
  return invoke<ToolUpdateStatus[]>("check_tool_updates", {
    toolIds: toolIds ?? null,
    force: force ?? false,
  });
}

export async function getCachedUpdateStatuses(): Promise<ToolUpdateStatus[]> {
  return invoke<ToolUpdateStatus[]>("get_cached_update_statuses");
}

export async function runToolUpdate(toolId: string): Promise<ToolUpdateStatus> {
  return invoke<ToolUpdateStatus>("run_tool_update", { toolId });
}

export async function getUpdaterSettings(): Promise<UpdaterSettings> {
  return invoke<UpdaterSettings>("get_updater_settings");
}

export async function saveUpdaterSettings(
  settings: UpdaterSettings
): Promise<UpdaterSettings> {
  return invoke<UpdaterSettings>("save_updater_settings", { settings });
}

export async function subscribeUpdaterEvents(handlers: {
  onOutput: (event: UpdaterOutputEvent) => void;
  onComplete: (event: UpdaterCompleteEvent) => void;
}): Promise<UnlistenFn[]> {
  if (!isTauriRuntime()) return [];
  return Promise.all([
    listen<UpdaterOutputEvent>("updater:output", (e) => handlers.onOutput(e.payload)),
    listen<UpdaterCompleteEvent>("updater:complete", (e) =>
      handlers.onComplete(e.payload)
    ),
  ]);
}

export async function openExternalUrl(url: string): Promise<void> {
  if (isTauriRuntime()) {
    await openUrl(url);
  } else {
    window.open(url, "_blank", "noopener,noreferrer");
  }
}

export async function pickExecutableFile(): Promise<string | null> {
  if (!isTauriRuntime()) return null;
  const selected = await openDialog({
    multiple: false,
    directory: false,
    title: "Select Tool Executable or Python Binary",
  });
  return typeof selected === "string" ? selected : null;
}

export async function pickTargetFiles(): Promise<string[]> {
  if (!isTauriRuntime()) return [];
  const selected = await openDialog({
    multiple: true,
    directory: false,
    title: "Select File(s) to Inspect",
  });
  if (!selected) return [];
  return Array.isArray(selected) ? selected : [selected];
}

export async function pickDirectory(title = "Select Destination Folder"): Promise<string | null> {
  if (!isTauriRuntime()) return null;
  const selected = await openDialog({
    multiple: false,
    directory: true,
    title,
  });
  return typeof selected === "string" ? selected : null;
}

export async function listToolManagerStatus(): Promise<ManagerOverview> {
  return invoke<ManagerOverview>("list_tool_manager_status");
}

export async function installTool(toolId: string): Promise<ManagerOverview> {
  return invoke<ManagerOverview>("install_tool", { toolId });
}

export async function uninstallTool(toolId: string): Promise<ManagerOverview> {
  return invoke<ManagerOverview>("uninstall_tool", { toolId });
}

export async function wipeAllManagedTools(): Promise<ManagerOverview> {
  return invoke<ManagerOverview>("wipe_all_managed_tools");
}

export async function checkGhuntAuth(): Promise<GhuntAuthStatus> {
  return invoke<GhuntAuthStatus>("check_ghunt_auth");
}

export async function detectInstalledBrowsers(): Promise<
  { id: string; label: string }[]
> {
  if (!isTauriRuntime()) return [];
  return invoke<{ id: string; label: string }[]>("detect_installed_browsers");
}

export async function startInteractiveCommand(
  toolId: string,
  args: string[]
): Promise<string> {
  return invoke<string>("start_interactive_command", { toolId, args });
}

export async function sendInteractiveInput(
  sessionId: string,
  input: string
): Promise<void> {
  return invoke<void>("send_interactive_input", { sessionId, input });
}

export async function stopInteractiveCommand(sessionId: string): Promise<void> {
  return invoke<void>("stop_interactive_command", { sessionId });
}

export async function subscribeInteractiveEvents(handlers: {
  onOutput: (event: { session_id: string; stream: string; text: string }) => void;
  onExit: (event: { session_id: string; exit_code: number | null }) => void;
}): Promise<UnlistenFn[]> {
  if (!isTauriRuntime()) return [];
  return Promise.all([
    listen<{ session_id: string; stream: string; text: string }>(
      "interactive:output",
      (e) => handlers.onOutput(e.payload)
    ),
    listen<{ session_id: string; exit_code: number | null }>(
      "interactive:exit",
      (e) => handlers.onExit(e.payload)
    ),
  ]);
}

export async function subscribeManagerEvents(handlers: {
  onOutput: (event: ManagerOutputEvent) => void;
  onStatus: (event: ManagerStatusEvent) => void;
}): Promise<UnlistenFn[]> {
  if (!isTauriRuntime()) return [];
  return Promise.all([
    listen<ManagerOutputEvent>("manager:output", (e) => handlers.onOutput(e.payload)),
    listen<ManagerStatusEvent>("manager:status", (e) => handlers.onStatus(e.payload)),
  ]);
}

export async function subscribeFileDrop(handlers: {
  onEnter?: () => void;
  onLeave?: () => void;
  onDrop: (paths: string[]) => void;
}): Promise<UnlistenFn | null> {
  if (!isTauriRuntime()) return null;
  try {
    return await getCurrentWebview().onDragDropEvent((event) => {
      if (event.payload.type === "over" || event.payload.type === "enter") {
        handlers.onEnter?.();
      } else if (event.payload.type === "leave") {
        handlers.onLeave?.();
      } else if (event.payload.type === "drop") {
        handlers.onLeave?.();
        if (event.payload.paths.length > 0) {
          handlers.onDrop(event.payload.paths);
        }
      }
    });
  } catch {
    return null;
  }
}

export async function subscribeScanEvents(handlers: {
  onOutput: (event: ScanOutputEvent) => void;
  onResult: (event: ScanResultEvent) => void;
  onStatus: (event: ScanStatusEvent) => void;
  onComplete: (event: ScanCompleteEvent) => void;
}): Promise<UnlistenFn[]> {
  if (!isTauriRuntime()) return [];
  return Promise.all([
    listen<ScanOutputEvent>("scan:output", (e) => handlers.onOutput(e.payload)),
    listen<ScanResultEvent>("scan:result", (e) => handlers.onResult(e.payload)),
    listen<ScanStatusEvent>("scan:status", (e) => handlers.onStatus(e.payload)),
    listen<ScanCompleteEvent>("scan:complete", (e) => handlers.onComplete(e.payload)),
  ]);
}
