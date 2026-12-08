import { create } from "zustand";
import type {
  ManagerOverview,
  ResultView,
  ToolDefinition,
  ToolUpdateStatus,
  UpdaterSettings,
} from "../types/tool";
import type { LogEntry, ScanRecord, ScanResult, ScanStatus, ScanSummary } from "../types/scan";
import * as tauri from "../lib/tauri";

export type NavView = "scan" | "history" | "manager" | "settings";

const FALLBACK_SHERLOCK: ToolDefinition = {
  id: "sherlock",
  name: "Sherlock",
  description: "Hunt down social media accounts by username across 400+ social networks.",
  executable: "sherlock",
  input_type: "text",
  result_view: "url_table",
  default_args: ["--print-found", "--no-color"],
  version_args: ["--version"],
  target_placeholder: "Enter username (e.g. johndoe)",
  supported_flags: [
    {
      id: "timeout",
      label: "Request Timeout (s)",
      flag: "--timeout",
      kind: "number",
      description: "Time (in seconds) to wait for response to requests.",
      default_value: 10,
      placeholder: "10",
      min: 1,
      max: 120,
    },
    {
      id: "nsfw",
      label: "Include NSFW Sites",
      flag: "--nsfw",
      kind: "boolean",
      description: "Include checking of NSFW sites from default list.",
      default_value: false,
    },
    {
      id: "proxy",
      label: "Proxy URL",
      flag: "--proxy",
      kind: "string",
      description: "Make requests over a proxy (e.g. socks5://127.0.0.1:1080).",
      default_value: "",
      placeholder: "socks5://127.0.0.1:1080",
    },
    {
      id: "site",
      label: "Specific Site",
      flag: "--site",
      kind: "string",
      description: "Limit analysis to just the listed site (e.g. GitHub).",
      default_value: "",
      placeholder: "GitHub",
    },
    {
      id: "local",
      label: "Use Local Manifest",
      flag: "--local",
      kind: "boolean",
      description: "Force use of local data.json file instead of remote fetch.",
      default_value: false,
    },
  ],
  parser_type: "sherlock_line",
  docs_url: "https://github.com/sherlock-project/sherlock",
};

interface NimueState {
  activeView: NavView;
  commandPaletteOpen: boolean;
  terminalOpen: boolean;

  tools: ToolDefinition[];
  selectedToolId: string;
  prefillTarget: string | null;
  appDataPath: string;

  // Active scan state
  activeScanId: string | null;
  activeTarget: string;
  activeToolName: string;
  activeResultView: ResultView;
  scanStatus: ScanStatus | "idle";
  scanStartedAt: number | null;
  scanDurationMs: number | null;
  scanError: string | null;
  results: ScanResult[];
  logs: LogEntry[];

  // History state
  history: ScanSummary[];
  selectedHistoryRecord: ScanRecord | null;
  historyLoading: boolean;

  // Updater state
  updateStatuses: Record<string, ToolUpdateStatus>;
  updaterSettings: UpdaterSettings;
  checkingUpdates: boolean;
  updatingToolIds: Record<string, boolean>;
  updaterLogs: LogEntry[];
  updaterLogsOpen: boolean;

  // Tool Manager state
  managerOverview: ManagerOverview | null;
  installingToolIds: Record<string, boolean>;
  managerLogs: LogEntry[];
  managerLogsOpen: boolean;

  // Actions
  setActiveView: (view: NavView) => void;
  setCommandPaletteOpen: (open: boolean) => void;
  setTerminalOpen: (open: boolean) => void;
  toggleTerminal: () => void;
  setSelectedToolId: (toolId: string) => void;
  prefillScan: (toolId: string, target: string) => void;
  consumePrefillTarget: () => void;

  initialize: () => Promise<void>;
  refreshHistory: () => Promise<void>;
  loadHistoryRecord: (scanId: string) => Promise<void>;
  deleteHistoryRecord: (scanId: string) => Promise<void>;
  clearAllHistory: () => Promise<void>;
  clearSelectedHistory: () => void;

  saveToolConfig: (tool: ToolDefinition) => Promise<void>;
  removeToolConfig: (toolId: string) => Promise<void>;
  resetToolConfigs: () => Promise<void>;

  // Updater actions
  checkUpdates: (force?: boolean, toolIds?: string[]) => Promise<void>;
  triggerToolUpdate: (toolId: string) => Promise<void>;
  triggerUpdateAll: () => Promise<void>;
  saveUpdaterSettings: (settings: UpdaterSettings) => Promise<void>;
  setUpdaterLogsOpen: (open: boolean) => void;
  clearUpdaterLogs: () => void;
  appendUpdaterLog: (entry: LogEntry) => void;
  handleUpdaterComplete: (toolId: string, status: ToolUpdateStatus) => void;

  // Tool Manager actions
  refreshManager: () => Promise<void>;
  installManagedTool: (toolId: string) => Promise<void>;
  uninstallManagedTool: (toolId: string) => Promise<void>;
  wipeManagedTools: () => Promise<void>;
  setManagerLogsOpen: (open: boolean) => void;
  clearManagerLogs: () => void;
  appendManagerLog: (entry: LogEntry) => void;

  startScan: (toolId: string, target: string, args: string[]) => Promise<void>;
  stopScan: () => Promise<void>;
  clearActiveScan: () => void;

  // Internal event handlers
  appendLog: (scanId: string, entry: LogEntry) => void;
  appendResult: (scanId: string, result: ScanResult) => void;
  handleStatusEvent: (scanId: string, status: ScanStatus, message?: string | null) => void;
  handleCompleteEvent: (
    scanId: string,
    status: ScanStatus,
    durationMs: number,
    error?: string | null
  ) => void;
}

export const useNimueStore = create<NimueState>((set, get) => ({
  activeView: "scan",
  commandPaletteOpen: false,
  terminalOpen: false,

  tools: [FALLBACK_SHERLOCK],
  selectedToolId: "sherlock",
  prefillTarget: null,
  appDataPath: "",

  activeScanId: null,
  activeTarget: "",
  activeToolName: "Sherlock",
  activeResultView: "url_table",
  scanStatus: "idle",
  scanStartedAt: null,
  scanDurationMs: null,
  scanError: null,
  results: [],
  logs: [],

  history: [],
  selectedHistoryRecord: null,
  historyLoading: false,

  updateStatuses: {},
  updaterSettings: { github_token: null, check_on_startup: false, last_startup_check: null },
  checkingUpdates: false,
  updatingToolIds: {},
  updaterLogs: [],
  updaterLogsOpen: false,

  managerOverview: null,
  installingToolIds: {},
  managerLogs: [],
  managerLogsOpen: false,

  setActiveView: (view) => set({ activeView: view }),
  setCommandPaletteOpen: (open) => set({ commandPaletteOpen: open }),
  setTerminalOpen: (open) => set({ terminalOpen: open }),
  toggleTerminal: () => set((s) => ({ terminalOpen: !s.terminalOpen })),
  setSelectedToolId: (toolId) => set({ selectedToolId: toolId }),
  prefillScan: (toolId, target) =>
    set({
      selectedToolId: toolId,
      prefillTarget: target,
      activeView: "scan",
    }),
  consumePrefillTarget: () => set({ prefillTarget: null }),

  initialize: async () => {
    if (!tauri.isTauriRuntime()) {
      set({ tools: [FALLBACK_SHERLOCK], selectedToolId: "sherlock" });
      return;
    }
    try {
      const [tools, history, dataPath, cachedStatuses, updaterSettings, managerOverview] =
        await Promise.all([
          tauri.listTools(),
          tauri.listScanHistory(),
          tauri.getAppDataPath(),
          tauri.getCachedUpdateStatuses(),
          tauri.getUpdaterSettings(),
          tauri.listToolManagerStatus(),
        ]);
      const statusMap: Record<string, ToolUpdateStatus> = {};
      for (const st of cachedStatuses) {
        statusMap[st.tool_id] = st;
      }
      const firstInstalled =
        managerOverview.states.find((s) => s.installed)?.tool_id ??
        tools[0]?.id ??
        "sherlock";
      set({
        tools: tools.length > 0 ? tools : [FALLBACK_SHERLOCK],
        selectedToolId: firstInstalled,
        history,
        appDataPath: dataPath,
        updateStatuses: statusMap,
        updaterSettings,
        managerOverview,
      });

      // Optional throttled startup update check (at most once per 24h)
      if (updaterSettings.check_on_startup) {
        const last = updaterSettings.last_startup_check
          ? new Date(updaterSettings.last_startup_check).getTime()
          : 0;
        const oneDayMs = 24 * 60 * 60 * 1000;
        if (Date.now() - last > oneDayMs) {
          void get().checkUpdates(false);
          void tauri.saveUpdaterSettings({
            ...updaterSettings,
            last_startup_check: new Date().toISOString(),
          });
        }
      }
    } catch (err) {
      console.error("Failed to initialize Nimue state:", err);
    }
  },

  refreshHistory: async () => {
    if (!tauri.isTauriRuntime()) return;
    set({ historyLoading: true });
    try {
      const history = await tauri.listScanHistory();
      set({ history, historyLoading: false });
    } catch {
      set({ historyLoading: false });
    }
  },

  loadHistoryRecord: async (scanId) => {
    if (!tauri.isTauriRuntime()) return;
    try {
      const record = await tauri.getScanRecord(scanId);
      set({ selectedHistoryRecord: record });
    } catch (err) {
      console.error("Failed to load scan record:", err);
    }
  },

  deleteHistoryRecord: async (scanId) => {
    if (!tauri.isTauriRuntime()) return;
    await tauri.deleteScanRecord(scanId);
    const currentSelected = get().selectedHistoryRecord;
    set((s) => ({
      history: s.history.filter((h) => h.id !== scanId),
      selectedHistoryRecord: currentSelected?.id === scanId ? null : currentSelected,
    }));
  },

  clearAllHistory: async () => {
    if (!tauri.isTauriRuntime()) {
      set({ history: [], selectedHistoryRecord: null });
      return;
    }
    await tauri.clearScanHistory();
    set({ history: [], selectedHistoryRecord: null });
  },

  clearSelectedHistory: () => set({ selectedHistoryRecord: null }),

  saveToolConfig: async (tool) => {
    if (!tauri.isTauriRuntime()) {
      set((s) => {
        const exists = s.tools.some((t) => t.id === tool.id);
        return {
          tools: exists
            ? s.tools.map((t) => (t.id === tool.id ? tool : t))
            : [...s.tools, tool],
        };
      });
      return;
    }
    const updated = await tauri.updateTool(tool);
    set({ tools: updated });
  },

  removeToolConfig: async (toolId) => {
    if (!tauri.isTauriRuntime()) {
      set((s) => {
        if (s.tools.length <= 1) return s;
        const next = s.tools.filter((t) => t.id !== toolId);
        return {
          tools: next,
          selectedToolId:
            s.selectedToolId === toolId ? next[0].id : s.selectedToolId,
        };
      });
      return;
    }
    const updated = await tauri.deleteTool(toolId);
    set((s) => ({
      tools: updated,
      selectedToolId:
        s.selectedToolId === toolId ? updated[0]?.id ?? "" : s.selectedToolId,
    }));
  },

  resetToolConfigs: async () => {
    if (!tauri.isTauriRuntime()) {
      set({ tools: [FALLBACK_SHERLOCK], selectedToolId: "sherlock" });
      return;
    }
    const defaults = await tauri.resetTools();
    set({ tools: defaults, selectedToolId: defaults[0]?.id ?? "sherlock" });
  },

  checkUpdates: async (force = false, toolIds) => {
    if (!tauri.isTauriRuntime()) return;
    set({ checkingUpdates: true });
    try {
      const statuses = await tauri.checkToolUpdates(toolIds, force);
      set((s) => {
        const next = { ...s.updateStatuses };
        for (const st of statuses) {
          next[st.tool_id] = st;
        }
        return { updateStatuses: next, checkingUpdates: false };
      });
    } catch (err) {
      console.error("Failed to check tool updates:", err);
      set({ checkingUpdates: false });
    }
  },

  triggerToolUpdate: async (toolId) => {
    if (!tauri.isTauriRuntime()) return;
    set((s) => ({
      updatingToolIds: { ...s.updatingToolIds, [toolId]: true },
      updaterLogsOpen: true,
    }));
    try {
      const status = await tauri.runToolUpdate(toolId);
      set((s) => ({
        updateStatuses: { ...s.updateStatuses, [toolId]: status },
        updatingToolIds: { ...s.updatingToolIds, [toolId]: false },
      }));
    } catch (err) {
      set((s) => ({
        updatingToolIds: { ...s.updatingToolIds, [toolId]: false },
        updaterLogs: [
          ...s.updaterLogs,
          {
            timestamp: new Date().toISOString(),
            stream: "stderr",
            line: `[${toolId}] ${String(err)}`,
          },
        ],
      }));
    }
  },

  triggerUpdateAll: async () => {
    const outdated = Object.values(get().updateStatuses)
      .filter((st) => st.update_available)
      .map((st) => st.tool_id);
    for (const id of outdated) {
      await get().triggerToolUpdate(id);
    }
  },

  saveUpdaterSettings: async (settings) => {
    if (!tauri.isTauriRuntime()) {
      set({ updaterSettings: settings });
      return;
    }
    const saved = await tauri.saveUpdaterSettings(settings);
    set({ updaterSettings: saved });
  },

  setUpdaterLogsOpen: (open) => set({ updaterLogsOpen: open }),
  clearUpdaterLogs: () => set({ updaterLogs: [] }),
  appendUpdaterLog: (entry) =>
    set((s) => ({ updaterLogs: [...s.updaterLogs, entry] })),
  handleUpdaterComplete: (toolId, status) =>
    set((s) => ({
      updateStatuses: { ...s.updateStatuses, [toolId]: status },
      updatingToolIds: { ...s.updatingToolIds, [toolId]: false },
    })),

  refreshManager: async () => {
    if (!tauri.isTauriRuntime()) return;
    try {
      const [managerOverview, tools] = await Promise.all([
        tauri.listToolManagerStatus(),
        tauri.listTools(),
      ]);
      set({ managerOverview, tools });
    } catch (err) {
      console.error("Failed to refresh tool manager:", err);
    }
  },

  installManagedTool: async (toolId) => {
    if (!tauri.isTauriRuntime()) return;
    set((s) => ({
      installingToolIds: { ...s.installingToolIds, [toolId]: true },
      managerLogsOpen: true,
    }));
    try {
      const overview = await tauri.installTool(toolId);
      const tools = await tauri.listTools();
      set((s) => ({
        managerOverview: overview,
        tools,
        installingToolIds: { ...s.installingToolIds, [toolId]: false },
      }));
    } catch (err) {
      set((s) => ({
        installingToolIds: { ...s.installingToolIds, [toolId]: false },
        managerLogs: [
          ...s.managerLogs,
          {
            timestamp: new Date().toISOString(),
            stream: "stderr",
            line: `[${toolId}] ${String(err)}`,
          },
        ],
      }));
    }
  },

  uninstallManagedTool: async (toolId) => {
    if (!tauri.isTauriRuntime()) return;
    const overview = await tauri.uninstallTool(toolId);
    const tools = await tauri.listTools();
    set({ managerOverview: overview, tools });
  },

  wipeManagedTools: async () => {
    if (!tauri.isTauriRuntime()) return;
    const overview = await tauri.wipeAllManagedTools();
    const tools = await tauri.listTools();
    set({ managerOverview: overview, tools });
  },

  setManagerLogsOpen: (open) => set({ managerLogsOpen: open }),
  clearManagerLogs: () => set({ managerLogs: [] }),
  appendManagerLog: (entry) =>
    set((s) => ({ managerLogs: [...s.managerLogs, entry] })),

  startScan: async (toolId, target, args) => {
    const tool = get().tools.find((t) => t.id === toolId);
    const modeIdx = args.indexOf("--mode");
    const isGhosttrackUsername =
      toolId === "ghosttrack" &&
      modeIdx !== -1 &&
      args[modeIdx + 1]?.toLowerCase() === "username";
    const resolvedView: ResultView = isGhosttrackUsername
      ? "url_table"
      : tool?.result_view ?? "url_table";

    set({
      activeTarget: target,
      activeToolName: tool?.name ?? toolId,
      activeResultView: resolvedView,
      scanStatus: "running",
      scanStartedAt: Date.now(),
      scanDurationMs: null,
      scanError: null,
      results: [],
      logs: [],
    });

    if (!tauri.isTauriRuntime()) {
      set({
        scanStatus: "failed",
        scanError: "Desktop Tauri runtime required to spawn local CLI tools.",
      });
      return;
    }

    try {
      const scanId = await tauri.runToolScan(toolId, target, args);
      set({ activeScanId: scanId });
    } catch (err) {
      const message = typeof err === "string" ? err : String(err);
      set({
        activeScanId: null,
        scanStatus: "failed",
        scanError: message,
        logs: [
          {
            timestamp: new Date().toISOString(),
            stream: "stderr",
            line: message,
          },
        ],
      });
    }
  },

  stopScan: async () => {
    const scanId = get().activeScanId;
    if (!scanId || !tauri.isTauriRuntime()) return;
    try {
      await tauri.cancelScan(scanId);
    } catch (err) {
      console.error("Failed to cancel scan:", err);
    }
  },

  clearActiveScan: () => {
    if (get().scanStatus === "running") return;
    set({
      activeScanId: null,
      activeTarget: "",
      scanStatus: "idle",
      scanStartedAt: null,
      scanDurationMs: null,
      scanError: null,
      results: [],
      logs: [],
    });
  },

  appendLog: (scanId, entry) => {
    const activeId = get().activeScanId;
    if (activeId && activeId !== scanId) return;
    set((s) => ({ logs: [...s.logs, entry] }));
  },

  appendResult: (scanId, result) => {
    const activeId = get().activeScanId;
    if (activeId && activeId !== scanId) return;
    set((s) => ({ results: [...s.results, result] }));
  },

  handleStatusEvent: (scanId, status, message) => {
    const activeId = get().activeScanId;
    if (activeId && activeId !== scanId) return;
    set((s) => ({
      scanStatus: status,
      scanError: status === "failed" ? message ?? s.scanError : s.scanError,
    }));
  },

  handleCompleteEvent: (scanId, status, durationMs, error) => {
    const activeId = get().activeScanId;
    if (activeId && activeId !== scanId) return;
    set({
      scanStatus: status,
      scanDurationMs: durationMs,
      scanError: error ?? null,
    });
    void get().refreshHistory();
  },
}));
