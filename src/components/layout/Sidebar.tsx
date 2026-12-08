import { useState } from "react";
import {
  ChevronDown,
  ChevronRight,
  Clock,
  Command,
  Package,
  Radar,
  Settings,
  Terminal,
  Wrench,
} from "lucide-react";
import { useNimueStore, type NavView } from "../../store/useNimueStore";

export function Sidebar() {
  const {
    activeView,
    setActiveView,
    setCommandPaletteOpen,
    tools,
    selectedToolId,
    setSelectedToolId,
    managerOverview,
    history,
    scanStatus,
    results,
    terminalOpen,
    toggleTerminal,
  } = useNimueStore();

  const [workspaceOpen, setWorkspaceOpen] = useState(true);
  const [toolsOpen, setToolsOpen] = useState(true);

  const navItems: {
    id: NavView;
    label: string;
    icon: typeof Radar;
    shortcut: string;
    badge?: string | number;
  }[] = [
    {
      id: "scan",
      label: "New Scan",
      icon: Radar,
      shortcut: "⌘1",
      badge: scanStatus === "running" ? `${results.length}` : undefined,
    },
    {
      id: "history",
      label: "History",
      icon: Clock,
      shortcut: "⌘2",
      badge: history.length > 0 ? history.length : undefined,
    },
    {
      id: "manager",
      label: "Tool Manager",
      icon: Package,
      shortcut: "⌘3",
      badge: managerOverview
        ? `${managerOverview.states.filter((s) => s.installed).length}/${tools.length}`
        : undefined,
    },
    {
      id: "settings",
      label: "Settings",
      icon: Settings,
      shortcut: "⌘4",
    },
  ];

  return (
    <aside className="w-[240px] shrink-0 h-full bg-sidebar border-r border-border flex flex-col select-none">
      {/* Brand header — merges cleanly with macOS Overlay traffic lights */}
      <div
        data-tauri-drag-region
        className="h-11 pl-[78px] pr-3 flex items-center justify-between border-b border-border"
      >
        <div
          data-tauri-drag-region
          className="flex items-center gap-2 pointer-events-none"
        >
          <div className="w-5 h-5 rounded-sm bg-brand flex items-center justify-center text-[11px] font-semibold text-white tracking-tight">
            N
          </div>
          <span className="text-[14px] font-semibold tracking-tight text-white">
            Nimue
          </span>
        </div>

        <button
          type="button"
          onClick={() => setCommandPaletteOpen(true)}
          title="Command Palette (⌘K)"
          className="flex items-center gap-1 px-1.5 py-1 rounded-sm text-muted hover:text-white hover:bg-white/[0.04] transition-colors duration-150"
        >
          <Command className="w-3.5 h-3.5" />
          <span className="font-mono text-[10px]">K</span>
        </button>
      </div>

      {/* Navigation sections */}
      <div className="flex-1 overflow-y-auto py-3 px-2 space-y-4">
        {/* Workspace section */}
        <div>
          <button
            type="button"
            onClick={() => setWorkspaceOpen((v) => !v)}
            className="w-full flex items-center gap-1 px-2 py-1 text-[11px] font-medium uppercase tracking-wider text-muted hover:text-white transition-colors duration-150"
          >
            {workspaceOpen ? (
              <ChevronDown className="w-3 h-3" />
            ) : (
              <ChevronRight className="w-3 h-3" />
            )}
            <span>Workspace</span>
          </button>

          {workspaceOpen && (
            <nav className="mt-1 space-y-0.5">
              {navItems.map((item) => {
                const Icon = item.icon;
                const active = activeView === item.id;
                return (
                  <button
                    key={item.id}
                    type="button"
                    onClick={() => setActiveView(item.id)}
                    className={`w-full h-8 px-2 rounded-md flex items-center justify-between text-[13px] transition-colors duration-150 ${
                      active
                        ? "bg-white/[0.06] text-white font-medium"
                        : "text-muted hover:text-white hover:bg-white/[0.03]"
                    }`}
                  >
                    <span className="flex items-center gap-2 min-w-0">
                      <Icon
                        className={`w-4 h-4 shrink-0 ${
                          active ? "text-brand" : "text-muted"
                        }`}
                      />
                      <span className="truncate">{item.label}</span>
                    </span>
                    <span className="flex items-center gap-1.5">
                      {item.badge !== undefined && (
                        <span
                          className={`px-1.5 py-0.5 rounded-sm font-mono text-[10px] leading-none ${
                            item.id === "scan" && scanStatus === "running"
                              ? "bg-brand/20 text-brand"
                              : "bg-white/[0.06] text-muted"
                          }`}
                        >
                          {item.badge}
                        </span>
                      )}
                      <span className="kbd">{item.shortcut}</span>
                    </span>
                  </button>
                );
              })}
            </nav>
          )}
        </div>

        {/* Registered tools section */}
        <div>
          <button
            type="button"
            onClick={() => setToolsOpen((v) => !v)}
            className="w-full flex items-center gap-1 px-2 py-1 text-[11px] font-medium uppercase tracking-wider text-muted hover:text-white transition-colors duration-150"
          >
            {toolsOpen ? (
              <ChevronDown className="w-3 h-3" />
            ) : (
              <ChevronRight className="w-3 h-3" />
            )}
            <span>Registered Tools</span>
          </button>

          {toolsOpen && (
            <div className="mt-1 space-y-0.5">
              {tools.map((tool) => {
                const isSelected = selectedToolId === tool.id;
                return (
                  <button
                    key={tool.id}
                    type="button"
                    onClick={() => {
                      setSelectedToolId(tool.id);
                      setActiveView("scan");
                    }}
                    className={`w-full h-8 px-2 rounded-md flex items-center justify-between text-[13px] transition-colors duration-150 ${
                      isSelected && activeView === "scan"
                        ? "bg-white/[0.05] text-white"
                        : "text-muted hover:text-white hover:bg-white/[0.03]"
                    }`}
                  >
                    <span className="flex items-center gap-2 min-w-0">
                      <Wrench className="w-3.5 h-3.5 shrink-0 text-muted" />
                      <span className="truncate">{tool.name}</span>
                    </span>
                    <span className="font-mono text-[10px] text-muted truncate max-w-[76px]">
                      {tool.id}
                    </span>
                  </button>
                );
              })}
            </div>
          )}
        </div>
      </div>

      {/* Footer status / terminal toggle */}
      <div className="p-2 border-t border-border space-y-1">
        <button
          type="button"
          onClick={toggleTerminal}
          className={`w-full h-8 px-2 rounded-md flex items-center justify-between text-[12px] transition-colors duration-150 ${
            terminalOpen
              ? "bg-white/[0.06] text-white"
              : "text-muted hover:text-white hover:bg-white/[0.03]"
          }`}
        >
          <span className="flex items-center gap-2">
            <Terminal className="w-3.5 h-3.5" />
            <span>Raw Terminal</span>
          </span>
          <span className="kbd">⌘`</span>
        </button>

        <div className="px-2 py-1 flex items-center justify-between text-[11px] text-muted">
          <span className="flex items-center gap-1.5">
            <span
              className={`w-1.5 h-1.5 rounded-sm ${
                scanStatus === "running"
                  ? "bg-brand animate-pulse"
                  : scanStatus === "failed"
                  ? "bg-high"
                  : "bg-canceled"
              }`}
            />
            <span>
              {scanStatus === "running"
                ? "Scan active"
                : scanStatus === "failed"
                ? "Last scan failed"
                : "Runner idle"}
            </span>
          </span>
          <span className="font-mono text-[10px]">local</span>
        </div>
      </div>
    </aside>
  );
}
