import { useMemo, useState } from "react";
import {
  Check,
  Copy,
  Download,
  ExternalLink,
  Globe,
  Search,
} from "lucide-react";
import type { ScanResult } from "../../types/scan";
import { openExternalUrl } from "../../lib/tauri";
import { exportResults } from "../../lib/export";

interface ResultsTableProps {
  results: ScanResult[];
  target: string;
  toolName: string;
  emptyMessage?: string;
}

export function ResultsTable({
  results,
  target,
  toolName,
  emptyMessage = "No profiles discovered yet. Start a scan to stream live matches.",
}: ResultsTableProps) {
  const [filter, setFilter] = useState("");
  const [copiedId, setCopiedId] = useState<string | null>(null);
  const [exportNotice, setExportNotice] = useState<string | null>(null);

  const filtered = useMemo(() => {
    const q = filter.trim().toLowerCase();
    if (!q) return results;
    return results.filter(
      (r) =>
        r.site.toLowerCase().includes(q) ||
        r.url.toLowerCase().includes(q) ||
        r.status.toLowerCase().includes(q)
    );
  }, [results, filter]);

  const handleCopy = async (id: string, url: string) => {
    try {
      await navigator.clipboard.writeText(url);
      setCopiedId(id);
      setTimeout(() => setCopiedId((cur) => (cur === id ? null : cur)), 1500);
    } catch {
      // Clipboard may be unavailable in restricted contexts
    }
  };

  const handleExport = async (format: "json" | "csv") => {
    if (results.length === 0) return;
    try {
      const saved = await exportResults(format, target, toolName, filtered);
      if (saved) {
        setExportNotice(`Exported ${filtered.length} rows (${format.toUpperCase()})`);
        setTimeout(() => setExportNotice(null), 2500);
      }
    } catch (err) {
      setExportNotice(`Export failed: ${String(err)}`);
      setTimeout(() => setExportNotice(null), 3000);
    }
  };

  return (
    <div className="flex-1 min-h-0 flex flex-col border border-border rounded-md bg-bg overflow-hidden">
      {/* Toolbar */}
      <div className="h-10 px-3 flex items-center justify-between gap-3 border-b border-border bg-sidebar/60 shrink-0">
        <div className="flex items-center gap-2 flex-1 max-w-sm">
          <Search className="w-3.5 h-3.5 text-muted shrink-0" />
          <input
            type="text"
            value={filter}
            onChange={(e) => setFilter(e.target.value)}
            placeholder="Filter sites or URLs..."
            className="w-full bg-transparent text-[13px] text-white placeholder:text-muted outline-none"
          />
          {filter && (
            <span className="font-mono text-[11px] text-muted shrink-0">
              {filtered.length}/{results.length}
            </span>
          )}
        </div>

        <div className="flex items-center gap-2">
          {exportNotice && (
            <span className="text-[12px] text-brand font-mono">{exportNotice}</span>
          )}
          <button
            type="button"
            disabled={results.length === 0}
            onClick={() => void handleExport("json")}
            className="h-7 px-2.5 rounded-md border border-border text-[12px] font-medium text-muted hover:text-white hover:bg-white/[0.04] disabled:opacity-40 disabled:pointer-events-none flex items-center gap-1.5 transition-colors duration-150"
          >
            <Download className="w-3.5 h-3.5" />
            <span>JSON</span>
          </button>
          <button
            type="button"
            disabled={results.length === 0}
            onClick={() => void handleExport("csv")}
            className="h-7 px-2.5 rounded-md border border-border text-[12px] font-medium text-muted hover:text-white hover:bg-white/[0.04] disabled:opacity-40 disabled:pointer-events-none flex items-center gap-1.5 transition-colors duration-150"
          >
            <Download className="w-3.5 h-3.5" />
            <span>CSV</span>
          </button>
        </div>
      </div>

      {/* Column Header */}
      <div className="h-8 px-3 grid grid-cols-[180px_1fr_92px_68px] items-center gap-3 border-b border-border text-[11px] font-medium uppercase tracking-wider text-muted bg-sidebar/30 shrink-0">
        <span>Site Name</span>
        <span>Profile URL</span>
        <span>Status</span>
        <span className="text-right">Actions</span>
      </div>

      {/* Rows */}
      <div className="flex-1 overflow-y-auto divide-y divide-white/[0.04]">
        {filtered.length === 0 ? (
          <div className="h-full min-h-[160px] flex flex-col items-center justify-center px-6 text-center">
            <Globe className="w-5 h-5 text-muted/60 mb-2" />
            <p className="text-[13px] text-muted">
              {results.length > 0 ? "No sites match your filter." : emptyMessage}
            </p>
          </div>
        ) : (
          filtered.map((row) => (
            <div
              key={row.id}
              className="h-9 px-3 grid grid-cols-[180px_1fr_92px_68px] items-center gap-3 hover:bg-white/[0.03] transition-colors duration-100 group"
            >
              {/* Site Name */}
              <div className="flex items-center gap-2 min-w-0">
                <span className="w-1.5 h-1.5 rounded-sm bg-brand shrink-0" />
                <span className="text-[13px] font-medium text-white truncate">
                  {row.site}
                </span>
              </div>

              {/* Profile URL */}
              <button
                type="button"
                onClick={() => void openExternalUrl(row.url)}
                title={`Open ${row.url}`}
                className="text-left font-mono text-[13px] text-muted hover:text-white truncate flex items-center gap-1.5 min-w-0 transition-colors duration-150"
              >
                <span className="truncate">{row.url}</span>
                <ExternalLink className="w-3 h-3 shrink-0 opacity-0 group-hover:opacity-100 transition-opacity duration-150" />
              </button>

              {/* Status */}
              <div>
                <span className="inline-flex items-center px-1.5 py-0.5 rounded-sm text-[11px] font-medium bg-brand/15 text-brand">
                  {row.status}
                </span>
              </div>

              {/* Actions */}
              <div className="flex items-center justify-end gap-1">
                <button
                  type="button"
                  onClick={() => void handleCopy(row.id, row.url)}
                  title="Copy URL"
                  className="h-6 w-6 rounded-sm flex items-center justify-center text-muted hover:text-white hover:bg-white/[0.06] transition-colors duration-150"
                >
                  {copiedId === row.id ? (
                    <Check className="w-3.5 h-3.5 text-found" />
                  ) : (
                    <Copy className="w-3.5 h-3.5" />
                  )}
                </button>
                <button
                  type="button"
                  onClick={() => void openExternalUrl(row.url)}
                  title="Open in Browser"
                  className="h-6 w-6 rounded-sm flex items-center justify-center text-muted hover:text-white hover:bg-white/[0.06] transition-colors duration-150"
                >
                  <ExternalLink className="w-3.5 h-3.5" />
                </button>
              </div>
            </div>
          ))
        )}
      </div>
    </div>
  );
}
