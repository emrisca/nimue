import { useEffect, useRef, useState } from "react";
import { ChevronDown, ChevronUp, Terminal, Trash2 } from "lucide-react";
import type { LogEntry } from "../../types/scan";
import { formatLogTime } from "../../lib/format";

interface TerminalDrawerProps {
  logs: LogEntry[];
  open: boolean;
  onToggle: () => void;
  onClear?: () => void;
}

export function TerminalDrawer({
  logs,
  open,
  onToggle,
  onClear,
}: TerminalDrawerProps) {
  const [autoScroll, setAutoScroll] = useState(true);
  const bottomRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (open && autoScroll) {
      bottomRef.current?.scrollIntoView({ behavior: "instant" });
    }
  }, [logs.length, open, autoScroll]);

  return (
    <div className="border-t border-border bg-sidebar shrink-0">
      {/* Drawer Header */}
      <div className="h-9 px-3 flex items-center justify-between select-none">
        <button
          type="button"
          onClick={onToggle}
          className="flex items-center gap-2 text-[12px] font-medium text-muted hover:text-white transition-colors duration-150"
        >
          <Terminal className="w-3.5 h-3.5 text-brand" />
          <span>Raw CLI Output</span>
          <span className="font-mono text-[11px] px-1.5 py-0.5 rounded-sm bg-white/[0.05] text-muted">
            {logs.length} lines
          </span>
          {open ? (
            <ChevronDown className="w-3.5 h-3.5" />
          ) : (
            <ChevronUp className="w-3.5 h-3.5" />
          )}
        </button>

        {open && (
          <div className="flex items-center gap-2">
            <label className="flex items-center gap-1.5 text-[11px] text-muted cursor-pointer">
              <input
                type="checkbox"
                checked={autoScroll}
                onChange={(e) => setAutoScroll(e.target.checked)}
                className="accent-brand rounded-sm"
              />
              <span>Auto-scroll</span>
            </label>
            {onClear && logs.length > 0 && (
              <button
                type="button"
                onClick={onClear}
                title="Clear logs"
                className="p-1 rounded-sm text-muted hover:text-white hover:bg-white/[0.05] transition-colors duration-150"
              >
                <Trash2 className="w-3.5 h-3.5" />
              </button>
            )}
          </div>
        )}
      </div>

      {/* Log Stream */}
      {open && (
        <div className="h-48 overflow-y-auto px-3 py-2 bg-[#050506] border-t border-border font-mono text-[13px] leading-[1.5]">
          {logs.length === 0 ? (
            <div className="text-muted text-[12px]">
              Waiting for subprocess output...
            </div>
          ) : (
            logs.map((entry, idx) => {
              const isErr = entry.stream === "stderr";
              const isMatch = entry.line.includes("[+]");
              return (
                <div
                  key={`${entry.timestamp}-${idx}`}
                  className="flex items-start gap-2.5 hover:bg-white/[0.02] px-1 rounded-sm"
                >
                  <span className="text-muted/60 text-[11px] shrink-0 pt-[1px] select-none">
                    {formatLogTime(entry.timestamp)}
                  </span>
                  <span
                    className={`break-all whitespace-pre-wrap ${
                      isErr
                        ? "text-high"
                        : isMatch
                        ? "text-white"
                        : "text-muted"
                    }`}
                  >
                    {entry.line}
                  </span>
                </div>
              );
            })
          )}
          <div ref={bottomRef} />
        </div>
      )}
    </div>
  );
}
