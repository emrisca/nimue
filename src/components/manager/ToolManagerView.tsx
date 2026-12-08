import { useMemo, useState } from "react";
import {
  AlertTriangle,
  ArrowUpCircle,
  CheckCircle2,
  Download,
  HardDrive,
  Loader2,
  Package,
  RefreshCw,
  Settings,
  Trash2,
  X,
} from "lucide-react";
import { useNimueStore } from "../../store/useNimueStore";
import type { InstallMethod } from "../../types/tool";
import { TerminalDrawer } from "../scan/TerminalDrawer";

const CATEGORY_ORDER = [
  "Username",
  "Email",
  "Web & Domain",
  "Code & Leaks",
  "Media & Metadata",
  "Network",
  "General",
];

const QUICK_PACKS = [
  {
    id: "web-recon",
    label: "Web Recon Pack",
    subtitle: "Subfinder + httpx",
    tools: ["subfinder", "httpx"],
  },
  {
    id: "username-pack",
    label: "Username Pack",
    subtitle: "Sherlock + Maigret",
    tools: ["sherlock", "maigret"],
  },
  {
    id: "media-pack",
    label: "Media Archive Pack",
    subtitle: "yt-dlp + gallery-dl",
    tools: ["yt-dlp", "gallery-dl"],
  },
];

function formatBytes(bytes: number): string {
  if (bytes === 0) return "0 B";
  const units = ["B", "KB", "MB", "GB"];
  let val = bytes;
  let idx = 0;
  while (val >= 1024 && idx < units.length - 1) {
    val /= 1024;
    idx++;
  }
  return `${val.toFixed(idx === 0 ? 0 : 1)} ${units[idx]}`;
}

function methodLabel(method?: InstallMethod): string {
  switch (method) {
    case "github_release":
      return "Binary";
    case "pip_venv":
      return "Python Venv";
    case "git_repo":
      return "Git Repo";
    case "system_only":
      return "System Pkg";
    default:
      return "Custom";
  }
}

export function ToolManagerView() {
  const {
    tools,
    managerOverview,
    installingToolIds,
    managerLogs,
    managerLogsOpen,
    updateStatuses,
    updatingToolIds,
    refreshManager,
    installManagedTool,
    uninstallManagedTool,
    wipeManagedTools,
    triggerToolUpdate,
    setManagerLogsOpen,
    clearManagerLogs,
    setActiveView,
    setSelectedToolId,
  } = useNimueStore();

  const [wipeModalOpen, setWipeModalOpen] = useState(false);
  const [wiping, setWiping] = useState(false);
  const [removeTarget, setRemoveTarget] = useState<{
    id: string;
    name: string;
    source: string;
    path: string;
  } | null>(null);
  const [removing, setRemoving] = useState(false);

  const stateById = useMemo(() => {
    const map = new Map(
      (managerOverview?.states ?? []).map((s) => [s.tool_id, s])
    );
    return map;
  }, [managerOverview]);

  const grouped = useMemo(() => {
    const groups = new Map<string, typeof tools>();
    for (const t of tools) {
      const cat = t.category || "General";
      const list = groups.get(cat) ?? [];
      list.push(t);
      groups.set(cat, list);
    }
    return CATEGORY_ORDER.filter((c) => groups.has(c)).map((c) => ({
      category: c,
      items: groups.get(c)!,
    }));
  }, [tools]);

  const installedCount = useMemo(
    () => (managerOverview?.states ?? []).filter((s) => s.installed).length,
    [managerOverview]
  );

  const handleInstallPack = async (toolIds: string[]) => {
    for (const id of toolIds) {
      const st = stateById.get(id);
      if (!st?.installed) {
        await installManagedTool(id);
      }
    }
  };

  const handleWipeAll = async () => {
    setWiping(true);
    try {
      await wipeManagedTools();
      setWipeModalOpen(false);
    } finally {
      setWiping(false);
    }
  };

  const handleConfirmRemove = async () => {
    if (!removeTarget) return;
    setRemoving(true);
    setManagerLogsOpen(true);
    try {
      await uninstallManagedTool(removeTarget.id);
      setRemoveTarget(null);
    } finally {
      setRemoving(false);
    }
  };

  return (
    <div className="flex-1 min-w-0 h-full flex flex-col bg-bg overflow-hidden">
      {/* Merged Top Header */}
      <header
        data-tauri-drag-region
        className="h-11 px-6 flex items-center justify-between border-b border-border shrink-0 select-none"
      >
        <div data-tauri-drag-region className="flex items-center gap-3 min-w-0">
          <h1
            data-tauri-drag-region
            className="text-[15px] font-semibold tracking-tight text-white shrink-0"
          >
            Tool Manager
          </h1>
          <span
            data-tauri-drag-region
            className="text-[12px] text-muted truncate"
          >
            {installedCount} of {tools.length} tools ready · isolated in app
            data directory
          </span>
        </div>

        <button
          type="button"
          onClick={() => void refreshManager()}
          className="h-7 px-2.5 rounded-md border border-border text-[12px] text-muted hover:text-white hover:bg-white/[0.04] flex items-center gap-1.5 transition-colors duration-150"
        >
          <RefreshCw className="w-3.5 h-3.5" />
          <span>Refresh</span>
        </button>
      </header>

      <div className="flex-1 overflow-y-auto px-6 py-4 space-y-5">
        {/* Quick Install Packs */}
        <section className="space-y-2">
          <h2 className="text-[11px] font-medium uppercase tracking-wider text-muted">
            Quick Install Packs
          </h2>
          <div className="grid grid-cols-1 md:grid-cols-3 gap-2.5">
            {QUICK_PACKS.map((pack) => {
              const allInstalled = pack.tools.every(
                (id) => stateById.get(id)?.installed
              );
              const anyBusy = pack.tools.some((id) => installingToolIds[id]);
              return (
                <button
                  key={pack.id}
                  type="button"
                  disabled={allInstalled || anyBusy}
                  onClick={() => void handleInstallPack(pack.tools)}
                  className="p-3 rounded-md bg-sidebar border border-border hover:border-brand disabled:opacity-60 disabled:pointer-events-none text-left flex items-center justify-between gap-2 transition-colors duration-150"
                >
                  <div className="min-w-0">
                    <div className="text-[13px] font-medium text-white flex items-center gap-1.5">
                      <Package className="w-3.5 h-3.5 text-brand shrink-0" />
                      <span className="truncate">{pack.label}</span>
                    </div>
                    <div className="text-[11px] text-muted truncate mt-0.5">
                      {pack.subtitle}
                    </div>
                  </div>
                  <span
                    className={`px-2 py-0.5 rounded-sm text-[11px] font-medium shrink-0 ${
                      allInstalled
                        ? "bg-brand/15 text-brand"
                        : "bg-white/[0.06] text-white"
                    }`}
                  >
                    {allInstalled
                      ? "Installed"
                      : anyBusy
                      ? "Installing..."
                      : "Install"}
                  </span>
                </button>
              );
            })}
          </div>
        </section>

        {/* Categorized Catalog */}
        {grouped.map(({ category, items }) => (
          <section key={category} className="space-y-2">
            <h2 className="text-[11px] font-medium uppercase tracking-wider text-muted">
              {category}
            </h2>
            <div className="grid grid-cols-1 md:grid-cols-2 gap-2.5">
              {items.map((tool) => {
                const st = stateById.get(tool.id);
                const installed = Boolean(st?.installed);
                const isManaged = st?.source === "managed";
                const isInstalling = Boolean(installingToolIds[tool.id]);
                const isUpdating = Boolean(updatingToolIds[tool.id]);
                const updateStatus = updateStatuses[tool.id];
                const canAutoInstall =
                  tool.install_spec &&
                  tool.install_spec.method !== "system_only";

                return (
                  <div
                    key={tool.id}
                    className="p-3.5 rounded-md bg-sidebar border border-border flex flex-col justify-between gap-3"
                  >
                    <div className="space-y-1.5">
                      <div className="flex items-start justify-between gap-2">
                        <div className="flex items-center gap-2 flex-wrap">
                          <h3 className="text-[14px] font-semibold text-white">
                            {tool.name}
                          </h3>
                          <span className="font-mono text-[10px] px-1.5 py-0.5 rounded-sm bg-white/[0.05] text-muted">
                            {methodLabel(tool.install_spec?.method)}
                          </span>
                          {installed && (
                            <span className="inline-flex items-center gap-1 text-[10px] px-1.5 py-0.5 rounded-sm bg-brand/15 text-brand font-medium">
                              <CheckCircle2 className="w-2.5 h-2.5" />
                              {isManaged ? "Managed" : "System PATH"}
                            </span>
                          )}
                        </div>
                        {isManaged && st && st.size_bytes > 0 && (
                          <span className="font-mono text-[11px] text-muted shrink-0">
                            {formatBytes(st.size_bytes)}
                          </span>
                        )}
                      </div>

                      <p className="text-[12px] text-muted leading-relaxed">
                        {tool.description}
                      </p>
                    </div>

                    <div className="flex items-center justify-between gap-2 pt-2 border-t border-border/60">
                      <div className="flex items-center gap-1.5">
                        {installed ? (
                          <button
                            type="button"
                            onClick={() => {
                              setSelectedToolId(tool.id);
                              setActiveView("scan");
                            }}
                            className="h-7 px-2.5 rounded-md bg-white/[0.06] hover:bg-white/[0.1] text-[12px] font-medium text-white transition-colors duration-150"
                          >
                            Launch
                          </button>
                        ) : canAutoInstall ? (
                          <button
                            type="button"
                            disabled={isInstalling}
                            onClick={() => void installManagedTool(tool.id)}
                            className="h-7 px-3 rounded-md bg-brand hover:bg-brand-hover disabled:opacity-50 text-[12px] font-medium text-white flex items-center gap-1.5 transition-colors duration-150"
                          >
                            {isInstalling ? (
                              <Loader2 className="w-3.5 h-3.5 animate-spin" />
                            ) : (
                              <Download className="w-3.5 h-3.5" />
                            )}
                            <span>
                              {isInstalling ? "Installing..." : "Install"}
                            </span>
                          </button>
                        ) : (
                          <button
                            type="button"
                            onClick={() => setActiveView("settings")}
                            className="h-7 px-2.5 rounded-md border border-border text-[12px] text-muted hover:text-white hover:bg-white/[0.04] flex items-center gap-1.5"
                          >
                            <Settings className="w-3 h-3" />
                            <span>Use System Path</span>
                          </button>
                        )}

                        {installed && updateStatus?.update_available && (
                          <button
                            type="button"
                            disabled={isUpdating}
                            onClick={() => void triggerToolUpdate(tool.id)}
                            className="h-7 px-2.5 rounded-md bg-urgent/20 border border-urgent/50 text-urgent hover:bg-urgent/30 disabled:opacity-50 text-[12px] font-medium flex items-center gap-1 transition-colors duration-150"
                          >
                            {isUpdating ? (
                              <Loader2 className="w-3 h-3 animate-spin" />
                            ) : (
                              <ArrowUpCircle className="w-3 h-3" />
                            )}
                            <span>Update</span>
                          </button>
                        )}
                      </div>

                      <div className="flex items-center gap-1">
                        <button
                          type="button"
                          onClick={() => setActiveView("settings")}
                          title="Configure path & updater"
                          className="h-7 px-2 rounded-md text-[11px] text-muted hover:text-white hover:bg-white/[0.04] transition-colors duration-150"
                        >
                          Path
                        </button>
                        {installed && (
                          <button
                            type="button"
                            onClick={() =>
                              setRemoveTarget({
                                id: tool.id,
                                name: tool.name,
                                source: isManaged ? "Managed" : "System PATH",
                                path: st?.executable_path ?? tool.executable,
                              })
                            }
                            title={`Uninstall ${tool.name} from your computer`}
                            className="h-7 px-2 rounded-md text-[11px] text-muted hover:text-high hover:bg-white/[0.04] flex items-center gap-1 transition-colors duration-150"
                          >
                            <Trash2 className="w-3 h-3" />
                            <span>Remove</span>
                          </button>
                        )}
                      </div>
                    </div>
                  </div>
                );
              })}
            </div>
          </section>
        ))}

        {/* Storage & Cleanup Footer */}
        <section className="p-4 rounded-md bg-sidebar border border-border flex flex-col md:flex-row md:items-center justify-between gap-3">
          <div className="space-y-1 min-w-0">
            <div className="flex items-center gap-2 text-[13px] font-semibold text-white">
              <HardDrive className="w-4 h-4 text-brand" />
              <span>Managed Tool Storage</span>
              <span className="font-mono text-[12px] text-muted font-normal">
                {formatBytes(managerOverview?.total_size_bytes ?? 0)}
              </span>
            </div>
            {managerOverview?.tools_dir && (
              <div className="font-mono text-[11px] text-muted truncate">
                {managerOverview.tools_dir}
              </div>
            )}
          </div>

          <button
            type="button"
            onClick={() => setWipeModalOpen(true)}
            className="h-8 px-3 rounded-md border border-high/40 text-[12px] font-medium text-high hover:bg-high/10 flex items-center gap-1.5 shrink-0 transition-colors duration-150"
          >
            <Trash2 className="w-3.5 h-3.5" />
            <span>Clean Up / Delete All Managed Tools</span>
          </button>
        </section>
      </div>

      {/* Live Installer Logs Drawer */}
      {(managerLogs.length > 0 || managerLogsOpen) && (
        <TerminalDrawer
          logs={managerLogs}
          open={managerLogsOpen}
          onToggle={() => setManagerLogsOpen(!managerLogsOpen)}
          onClear={clearManagerLogs}
        />
      )}

      {/* Remove Single Tool Confirmation Modal */}
      {removeTarget && (
        <div
          className="fixed inset-0 z-50 flex items-center justify-center bg-black/60"
          onClick={() => !removing && setRemoveTarget(null)}
        >
          <div
            className="w-[440px] max-w-[92vw] bg-sidebar border border-border-strong rounded-lg shadow-modal overflow-hidden"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="h-11 px-4 flex items-center justify-between border-b border-border">
              <div className="flex items-center gap-2 text-[14px] font-semibold text-white">
                <AlertTriangle className="w-4 h-4 text-high" />
                <span>Remove {removeTarget.name}?</span>
              </div>
              <button
                type="button"
                disabled={removing}
                onClick={() => setRemoveTarget(null)}
                className="p-1 rounded-sm text-muted hover:text-white"
              >
                <X className="w-4 h-4" />
              </button>
            </div>
            <div className="p-4 space-y-3">
              <p className="text-[13px] text-muted leading-relaxed">
                This will uninstall{" "}
                <span className="text-white font-medium">
                  {removeTarget.name}
                </span>{" "}
                ({removeTarget.source}) from your computer.
              </p>
              <div className="px-2.5 py-1.5 rounded-md bg-bg border border-border font-mono text-[11px] text-muted break-all">
                {removeTarget.path}
              </div>
              <div className="flex justify-end gap-2 pt-1">
                <button
                  type="button"
                  disabled={removing}
                  onClick={() => setRemoveTarget(null)}
                  className="h-8 px-3 rounded-md border border-border text-[12px] text-muted hover:text-white"
                >
                  Cancel
                </button>
                <button
                  type="button"
                  disabled={removing}
                  onClick={() => void handleConfirmRemove()}
                  className="h-8 px-3 rounded-md bg-high hover:bg-high/90 disabled:opacity-50 text-[12px] font-medium text-white flex items-center gap-1.5"
                >
                  {removing && <Loader2 className="w-3.5 h-3.5 animate-spin" />}
                  <span>{removing ? "Removing..." : "Uninstall Tool"}</span>
                </button>
              </div>
            </div>
          </div>
        </div>
      )}

      {/* Wipe Confirmation Modal */}
      {wipeModalOpen && (
        <div
          className="fixed inset-0 z-50 flex items-center justify-center bg-black/60"
          onClick={() => setWipeModalOpen(false)}
        >
          <div
            className="w-[440px] max-w-[92vw] bg-sidebar border border-border-strong rounded-lg shadow-modal overflow-hidden"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="h-11 px-4 flex items-center justify-between border-b border-border">
              <div className="flex items-center gap-2 text-[14px] font-semibold text-white">
                <AlertTriangle className="w-4 h-4 text-high" />
                <span>Delete All Managed Tools?</span>
              </div>
              <button
                type="button"
                onClick={() => setWipeModalOpen(false)}
                className="p-1 rounded-sm text-muted hover:text-white"
              >
                <X className="w-4 h-4" />
              </button>
            </div>
            <div className="p-4 space-y-4">
              <p className="text-[13px] text-muted leading-relaxed">
                This permanently deletes Nimue's isolated{" "}
                <code className="font-mono text-white/80">tools/</code> folder (
                {formatBytes(managerOverview?.total_size_bytes ?? 0)}),
                including all downloaded binaries and virtual environments.
                System-installed tools on your PATH are untouched.
              </p>
              <div className="flex justify-end gap-2">
                <button
                  type="button"
                  onClick={() => setWipeModalOpen(false)}
                  className="h-8 px-3 rounded-md border border-border text-[12px] text-muted hover:text-white"
                >
                  Cancel
                </button>
                <button
                  type="button"
                  disabled={wiping}
                  onClick={() => void handleWipeAll()}
                  className="h-8 px-3 rounded-md bg-high hover:bg-high/90 disabled:opacity-50 text-[12px] font-medium text-white"
                >
                  {wiping ? "Deleting..." : "Delete All Managed Tools"}
                </button>
              </div>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
