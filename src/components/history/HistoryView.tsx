import { useMemo, useState } from "react";
import {
  AlertCircle,
  ArrowLeft,
  CheckCircle2,
  Clock,
  RefreshCw,
  Search,
  Trash2,
  XCircle,
} from "lucide-react";
import { useNimueStore } from "../../store/useNimueStore";
import { formatDuration, formatTimestamp } from "../../lib/format";
import { ResultPanel } from "../scan/ResultPanel";
import { TerminalDrawer } from "../scan/TerminalDrawer";

export function HistoryView() {
  const {
    history,
    historyLoading,
    selectedHistoryRecord,
    refreshHistory,
    loadHistoryRecord,
    deleteHistoryRecord,
    clearAllHistory,
    clearSelectedHistory,
  } = useNimueStore();

  const [query, setQuery] = useState("");
  const [logsOpen, setLogsOpen] = useState(false);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return history;
    return history.filter(
      (h) =>
        h.target.toLowerCase().includes(q) ||
        h.tool_name.toLowerCase().includes(q) ||
        h.status.toLowerCase().includes(q)
    );
  }, [history, query]);

  if (selectedHistoryRecord) {
    return (
      <div className="flex-1 min-w-0 h-full flex flex-col bg-bg overflow-hidden">
        <header
          data-tauri-drag-region
          className="h-11 px-6 flex items-center justify-between border-b border-border shrink-0 select-none"
        >
          <div className="flex items-center gap-3 min-w-0">
            <button
              type="button"
              onClick={clearSelectedHistory}
              className="h-7 px-2 rounded-md text-muted hover:text-white hover:bg-white/[0.04] flex items-center gap-1.5 text-[13px] transition-colors duration-150"
            >
              <ArrowLeft className="w-3.5 h-3.5" />
              <span>History</span>
            </button>
            <span className="text-border">/</span>
            <span className="font-mono text-[14px] font-medium text-white truncate">
              {selectedHistoryRecord.target}
            </span>
            <span className="px-1.5 py-0.5 rounded-sm bg-white/[0.06] text-[11px] text-muted">
              {selectedHistoryRecord.tool_name}
            </span>
          </div>

          <div className="flex items-center gap-3 text-[12px] font-mono text-muted">
            <span>{formatTimestamp(selectedHistoryRecord.started_at)}</span>
            {selectedHistoryRecord.duration_ms !== undefined &&
              selectedHistoryRecord.duration_ms !== null && (
                <span>{formatDuration(selectedHistoryRecord.duration_ms)}</span>
              )}
            <span className="text-white">
              {selectedHistoryRecord.results.length} found
            </span>
            <button
              type="button"
              onClick={() => void deleteHistoryRecord(selectedHistoryRecord.id)}
              title="Delete scan record"
              className="p-1.5 rounded-sm text-muted hover:text-high hover:bg-white/[0.04] transition-colors duration-150"
            >
              <Trash2 className="w-3.5 h-3.5" />
            </button>
          </div>
        </header>

        <div className="flex-1 min-h-0 flex flex-col px-6 py-4 gap-3 overflow-hidden">
          <div className="px-3 py-2 rounded-md bg-sidebar border border-border font-mono text-[12px] text-muted truncate shrink-0">
            $ {selectedHistoryRecord.tool_id} {selectedHistoryRecord.args.join(" ")}
          </div>

          <ResultPanel
            resultView={selectedHistoryRecord.result_view ?? "url_table"}
            results={selectedHistoryRecord.results}
            target={selectedHistoryRecord.target}
            toolName={selectedHistoryRecord.tool_name}
            emptyMessage="This scan completed with 0 results."
          />
        </div>

        <TerminalDrawer
          logs={selectedHistoryRecord.logs}
          open={logsOpen}
          onToggle={() => setLogsOpen((v) => !v)}
        />
      </div>
    );
  }

  return (
    <div className="flex-1 min-w-0 h-full flex flex-col bg-bg overflow-hidden">
      <header
        data-tauri-drag-region
        className="h-11 px-6 flex items-center justify-between border-b border-border shrink-0 select-none"
      >
        <div data-tauri-drag-region className="flex items-center gap-3">
          <h1
            data-tauri-drag-region
            className="text-[15px] font-semibold tracking-tight text-white"
          >
            Scan History
          </h1>
          <span className="font-mono text-[12px] text-muted">
            {history.length} saved
          </span>
        </div>

        <div className="flex items-center gap-2">
          {history.length > 0 && (
            <button
              type="button"
              onClick={() => void clearAllHistory()}
              className="h-7 px-2.5 rounded-md border border-border text-[12px] text-muted hover:text-high hover:border-high/40 hover:bg-white/[0.04] flex items-center gap-1.5 transition-colors duration-150"
            >
              <Trash2 className="w-3.5 h-3.5" />
              <span>Clear All</span>
            </button>
          )}
          <button
            type="button"
            onClick={() => void refreshHistory()}
            className="h-7 px-2.5 rounded-md border border-border text-[12px] text-muted hover:text-white hover:bg-white/[0.04] flex items-center gap-1.5 transition-colors duration-150"
          >
            <RefreshCw
              className={`w-3.5 h-3.5 ${historyLoading ? "animate-spin" : ""}`}
            />
            <span>Refresh</span>
          </button>
        </div>
      </header>

      <div className="flex-1 min-h-0 flex flex-col px-6 py-4 gap-3 overflow-hidden">
        {/* Search bar */}
        <div className="h-9 px-3 rounded-md bg-sidebar border border-border flex items-center gap-2 shrink-0">
          <Search className="w-3.5 h-3.5 text-muted" />
          <input
            type="text"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="Search past scans by target, tool, or status..."
            className="flex-1 bg-transparent text-[13px] text-white placeholder:text-muted outline-none"
          />
        </div>

        {/* History table */}
        <div className="flex-1 min-h-0 border border-border rounded-md overflow-hidden flex flex-col">
          <div className="h-8 px-3 grid grid-cols-[24px_1fr_110px_90px_90px_140px_40px] items-center gap-3 border-b border-border text-[11px] font-medium uppercase tracking-wider text-muted bg-sidebar/40 shrink-0">
            <span />
            <span>Target</span>
            <span>Tool</span>
            <span>Found</span>
            <span>Duration</span>
            <span>Date</span>
            <span />
          </div>

          <div className="flex-1 overflow-y-auto divide-y divide-white/[0.04]">
            {filtered.length === 0 ? (
              <div className="h-full min-h-[180px] flex flex-col items-center justify-center text-center px-6">
                <Clock className="w-5 h-5 text-muted/60 mb-2" />
                <p className="text-[13px] text-muted">
                  {history.length === 0
                    ? "No completed scans yet. Completed scans are automatically saved locally."
                    : "No scans match your search."}
                </p>
              </div>
            ) : (
              filtered.map((item) => (
                <div
                  key={item.id}
                  onClick={() => void loadHistoryRecord(item.id)}
                  className="h-9 px-3 grid grid-cols-[24px_1fr_110px_90px_90px_140px_40px] items-center gap-3 hover:bg-white/[0.03] cursor-pointer transition-colors duration-100 group"
                >
                  <StatusIcon status={item.status} />
                  <span className="font-mono text-[13px] text-white truncate">
                    {item.target}
                  </span>
                  <span className="text-[12px] text-muted truncate">
                    {item.tool_name}
                  </span>
                  <span className="font-mono text-[12px] text-white">
                    {item.result_count}
                  </span>
                  <span className="font-mono text-[12px] text-muted">
                    {item.duration_ms != null
                      ? formatDuration(item.duration_ms)
                      : "—"}
                  </span>
                  <span className="text-[12px] text-muted truncate">
                    {formatTimestamp(item.started_at)}
                  </span>
                  <div className="flex justify-end">
                    <button
                      type="button"
                      onClick={(e) => {
                        e.stopPropagation();
                        void deleteHistoryRecord(item.id);
                      }}
                      title="Delete scan"
                      className="h-6 w-6 rounded-sm flex items-center justify-center text-muted opacity-0 group-hover:opacity-100 hover:text-high hover:bg-white/[0.06] transition-all duration-150"
                    >
                      <Trash2 className="w-3.5 h-3.5" />
                    </button>
                  </div>
                </div>
              ))
            )}
          </div>
        </div>
      </div>
    </div>
  );
}

function StatusIcon({ status }: { status: string }) {
  if (status === "completed") {
    return <CheckCircle2 className="w-4 h-4 text-brand" />;
  }
  if (status === "canceled") {
    return <XCircle className="w-4 h-4 text-canceled" />;
  }
  if (status === "failed") {
    return <AlertCircle className="w-4 h-4 text-high" />;
  }
  return <Clock className="w-4 h-4 text-urgent" />;
}
