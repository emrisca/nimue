import { useEffect, useMemo, useRef, useState } from "react";
import {
  Clock,
  Package,
  Radar,
  Search,
  Settings,
  Square,
  Terminal,
  Wrench,
} from "lucide-react";
import { useNimueStore } from "../../store/useNimueStore";

interface PaletteItem {
  id: string;
  label: string;
  subtitle?: string;
  section: string;
  icon: typeof Radar;
  shortcut?: string;
  action: () => void;
}

export function CommandPalette() {
  const {
    commandPaletteOpen,
    setCommandPaletteOpen,
    setActiveView,
    toggleTerminal,
    tools,
    setSelectedToolId,
    scanStatus,
    stopScan,
    history,
    loadHistoryRecord,
  } = useNimueStore();

  const [query, setQuery] = useState("");
  const [selectedIndex, setSelectedIndex] = useState(0);
  const inputRef = useRef<HTMLInputElement>(null);

  const items = useMemo<PaletteItem[]>(() => {
    const base: PaletteItem[] = [
      {
        id: "nav-scan",
        label: "New Scan",
        subtitle: "Launch an OSINT CLI scan",
        section: "Navigation",
        icon: Radar,
        shortcut: "⌘1",
        action: () => setActiveView("scan"),
      },
      {
        id: "nav-history",
        label: "Scan History",
        subtitle: "Browse, filter, and export saved scans",
        section: "Navigation",
        icon: Clock,
        shortcut: "⌘2",
        action: () => setActiveView("history"),
      },
      {
        id: "nav-manager",
        label: "Tool Manager",
        subtitle: "Install, update, or uninstall managed OSINT tools",
        section: "Navigation",
        icon: Package,
        shortcut: "⌘3",
        action: () => setActiveView("manager"),
      },
      {
        id: "nav-settings",
        label: "Tools & Settings",
        subtitle: "Configure executable paths and GitHub updater",
        section: "Navigation",
        icon: Settings,
        shortcut: "⌘4",
        action: () => setActiveView("settings"),
      },
      {
        id: "toggle-terminal",
        label: "Toggle Raw Terminal Drawer",
        subtitle: "Show or hide live stdout/stderr stream",
        section: "Actions",
        icon: Terminal,
        shortcut: "⌘`",
        action: () => toggleTerminal(),
      },
    ];

    if (scanStatus === "running") {
      base.unshift({
        id: "cancel-scan",
        label: "Cancel Active Scan",
        subtitle: "Terminate the running subprocess",
        section: "Actions",
        icon: Square,
        action: () => {
          void stopScan();
        },
      });
    }

    for (const tool of tools) {
      base.push({
        id: `tool-${tool.id}`,
        label: `Select Tool: ${tool.name}`,
        subtitle: tool.executable,
        section: "Tools",
        icon: Wrench,
        action: () => {
          setSelectedToolId(tool.id);
          setActiveView("scan");
        },
      });
    }

    for (const item of history.slice(0, 6)) {
      base.push({
        id: `hist-${item.id}`,
        label: `${item.target}`,
        subtitle: `${item.tool_name} · ${item.result_count} found`,
        section: "Recent Scans",
        icon: Clock,
        action: () => {
          setActiveView("history");
          void loadHistoryRecord(item.id);
        },
      });
    }

    return base;
  }, [
    history,
    loadHistoryRecord,
    scanStatus,
    setActiveView,
    setSelectedToolId,
    stopScan,
    toggleTerminal,
    tools,
  ]);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return items;
    return items.filter(
      (i) =>
        i.label.toLowerCase().includes(q) ||
        (i.subtitle && i.subtitle.toLowerCase().includes(q)) ||
        i.section.toLowerCase().includes(q)
    );
  }, [items, query]);

  useEffect(() => {
    if (commandPaletteOpen) {
      setQuery("");
      setSelectedIndex(0);
      requestAnimationFrame(() => inputRef.current?.focus());
    }
  }, [commandPaletteOpen]);

  useEffect(() => {
    setSelectedIndex(0);
  }, [query]);

  if (!commandPaletteOpen) return null;

  const runSelected = (idx: number) => {
    const item = filtered[idx];
    if (!item) return;
    setCommandPaletteOpen(false);
    item.action();
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-start justify-center pt-[14vh] bg-black/60"
      onClick={() => setCommandPaletteOpen(false)}
    >
      <div
        className="w-[480px] max-w-[92vw] bg-sidebar border border-border-strong rounded-lg shadow-modal overflow-hidden"
        onClick={(e) => e.stopPropagation()}
        onKeyDown={(e) => {
          if (e.key === "Escape") {
            e.preventDefault();
            setCommandPaletteOpen(false);
          } else if (e.key === "ArrowDown") {
            e.preventDefault();
            setSelectedIndex((i) => Math.min(filtered.length - 1, i + 1));
          } else if (e.key === "ArrowUp") {
            e.preventDefault();
            setSelectedIndex((i) => Math.max(0, i - 1));
          } else if (e.key === "Enter") {
            e.preventDefault();
            runSelected(selectedIndex);
          }
        }}
      >
        {/* Search Input */}
        <div className="h-11 px-3 flex items-center gap-2.5 border-b border-border">
          <Search className="w-4 h-4 text-muted shrink-0" />
          <input
            ref={inputRef}
            type="text"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="Type a command or search scans..."
            className="flex-1 bg-transparent text-[14px] text-white placeholder:text-muted outline-none"
          />
          <span className="kbd">ESC</span>
        </div>

        {/* Results list */}
        <div className="max-h-[340px] overflow-y-auto py-1.5">
          {filtered.length === 0 ? (
            <div className="px-4 py-8 text-center text-[13px] text-muted">
              No matching commands
            </div>
          ) : (
            filtered.map((item, idx) => {
              const Icon = item.icon;
              const highlighted = idx === selectedIndex;
              return (
                <button
                  key={item.id}
                  type="button"
                  onMouseEnter={() => setSelectedIndex(idx)}
                  onClick={() => runSelected(idx)}
                  className={`w-full h-9 px-3 flex items-center justify-between text-left transition-colors duration-100 ${
                    highlighted
                      ? "bg-white/[0.06] text-white"
                      : "text-white/90 hover:bg-white/[0.03]"
                  }`}
                >
                  <span className="flex items-center gap-2.5 min-w-0">
                    <Icon
                      className={`w-4 h-4 shrink-0 ${
                        highlighted ? "text-brand" : "text-muted"
                      }`}
                    />
                    <span className="text-[13px] font-medium truncate">
                      {item.label}
                    </span>
                    {item.subtitle && (
                      <span className="text-[12px] text-muted truncate font-mono">
                        {item.subtitle}
                      </span>
                    )}
                  </span>
                  <span className="flex items-center gap-2 shrink-0 ml-2">
                    <span className="text-[11px] text-muted">{item.section}</span>
                    {item.shortcut && <span className="kbd">{item.shortcut}</span>}
                  </span>
                </button>
              );
            })
          )}
        </div>
      </div>
    </div>
  );
}
