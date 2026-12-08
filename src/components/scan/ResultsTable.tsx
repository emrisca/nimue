import { useMemo, useState } from "react";
import {
  ArrowUpDown,
  Check,
  ChevronDown,
  ChevronRight,
  Copy,
  Download,
  ExternalLink,
  Globe,
  Search,
  Sparkles,
} from "lucide-react";
import type { MaigretProfileMetadata, ScanResult } from "../../types/scan";
import { openExternalUrl } from "../../lib/tauri";
import { exportResults } from "../../lib/export";
import { useNimueStore } from "../../store/useNimueStore";

interface ResultsTableProps {
  results: ScanResult[];
  target: string;
  toolName: string;
  emptyMessage?: string;
}

function isFoundStatus(status: string): boolean {
  const s = status.trim().toLowerCase();
  return (
    s === "found" ||
    s === "registered" ||
    s === "taken" ||
    s === "claimed" ||
    s === "exists" ||
    s === "verified" ||
    s === "unverified" ||
    s.startsWith("open") ||
    /^[1-5]\d\d$/.test(s)
  );
}

function statusBadgeStyle(status: string): string {
  const s = status.trim().toLowerCase();
  if (s === "verified" || s.startsWith("2")) {
    return "bg-found/15 text-found";
  }
  if (s.startsWith("3") || s === "found" || s === "registered" || s === "claimed" || s.startsWith("open")) {
    return "bg-brand/15 text-brand";
  }
  if (s.startsWith("4") || s === "maybe" || s === "unverified") {
    return "bg-urgent/15 text-urgent";
  }
  if (s.startsWith("5")) {
    return "bg-high/15 text-high";
  }
  return "bg-canceled/30 text-muted";
}

function parseProfileMetadata(
  raw?: string | null
): MaigretProfileMetadata | null {
  if (!raw) return null;
  try {
    const parsed = JSON.parse(raw) as MaigretProfileMetadata;
    if (
      parsed &&
      typeof parsed === "object" &&
      (parsed.ids || parsed.links || parsed.discovered_usernames)
    ) {
      return parsed;
    }
    return null;
  } catch {
    return null;
  }
}

export function ResultsTable({
  results,
  target,
  toolName,
  emptyMessage = "No profiles discovered yet. Start a scan to stream live matches.",
}: ResultsTableProps) {
  const prefillScan = useNimueStore((s) => s.prefillScan);

  const [filter, setFilter] = useState("");
  const [selectedTag, setSelectedTag] = useState<string>("All");
  const [showAllChecked, setShowAllChecked] = useState(false);
  const [confidenceSort, setConfidenceSort] = useState<"desc" | "asc">("desc");
  const [expandedIds, setExpandedIds] = useState<Record<string, boolean>>({});
  const [copiedId, setCopiedId] = useState<string | null>(null);
  const [exportNotice, setExportNotice] = useState<string | null>(null);

  const parsedMetaById = useMemo(() => {
    const map = new Map<string, MaigretProfileMetadata>();
    for (const r of results) {
      const m = parseProfileMetadata(r.metadata);
      if (m) map.set(r.id, m);
    }
    return map;
  }, [results]);

  // Collect alternate usernames discovered by Maigret
  const discoveredUsernames = useMemo(() => {
    const targetLower = target.trim().toLowerCase();
    const seen = new Set<string>();
    for (const m of parsedMetaById.values()) {
      for (const u of m.discovered_usernames ?? []) {
        const trimmed = u.trim();
        if (trimmed && trimmed.toLowerCase() !== targetLower) {
          seen.add(trimmed);
        }
      }
    }
    return Array.from(seen).sort();
  }, [parsedMetaById, target]);

  // Collect tag counts for quick filter pills
  const tagCounts = useMemo(() => {
    const counts = new Map<string, number>();
    for (const r of results) {
      for (const t of r.tags ?? []) {
        counts.set(t, (counts.get(t) ?? 0) + 1);
      }
    }
    return Array.from(counts.entries())
      .sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0]))
      .slice(0, 14);
  }, [results]);

  const hasNonFound = useMemo(
    () => results.some((r) => !isFoundStatus(r.status)),
    [results]
  );

  const hasCategoriesOrTags = useMemo(
    () => results.some((r) => Boolean(r.category) || (r.tags?.length ?? 0) > 0),
    [results]
  );

  const hasConfidence = useMemo(
    () => results.some((r) => r.confidence !== undefined && r.confidence !== null),
    [results]
  );

  const filtered = useMemo(() => {
    const q = filter.trim().toLowerCase();
    const list = results.filter((r) => {
      if (hasNonFound && !showAllChecked && !isFoundStatus(r.status)) {
        return false;
      }
      if (selectedTag !== "All") {
        const rowTags = r.tags ?? [];
        if (!rowTags.includes(selectedTag) && r.category !== selectedTag) {
          return false;
        }
      }
      if (!q) return true;
      return (
        r.site.toLowerCase().includes(q) ||
        r.url.toLowerCase().includes(q) ||
        r.status.toLowerCase().includes(q) ||
        (r.category && r.category.toLowerCase().includes(q)) ||
        (r.tags && r.tags.some((t) => t.toLowerCase().includes(q)))
      );
    });

    if (hasConfidence) {
      return [...list].sort((a, b) => {
        const ca = a.confidence ?? -1;
        const cb = b.confidence ?? -1;
        return confidenceSort === "desc" ? cb - ca : ca - cb;
      });
    }
    return list;
  }, [
    results,
    filter,
    selectedTag,
    hasNonFound,
    showAllChecked,
    hasConfidence,
    confidenceSort,
  ]);

  const toggleExpand = (id: string) => {
    setExpandedIds((prev) => ({ ...prev, [id]: !prev[id] }));
  };

  const handleCopy = async (id: string, value: string) => {
    try {
      await navigator.clipboard.writeText(value);
      setCopiedId(id);
      setTimeout(() => setCopiedId((cur) => (cur === id ? null : cur)), 1500);
    } catch {
      // Clipboard may be unavailable in restricted contexts
    }
  };

  const handleExport = async (format: "json" | "csv") => {
    if (filtered.length === 0) return;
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

  const gridCols =
    hasCategoriesOrTags && hasConfidence
      ? "grid-cols-[165px_120px_1fr_86px_84px_64px]"
      : hasConfidence
      ? "grid-cols-[175px_1fr_86px_84px_64px]"
      : hasCategoriesOrTags
      ? "grid-cols-[175px_130px_1fr_96px_68px]"
      : "grid-cols-[180px_1fr_100px_68px]";

  return (
    <div className="flex-1 min-h-0 flex flex-col gap-2.5 overflow-hidden">
      {/* Recursive Discoveries Banner (Maigret alternate usernames) */}
      {discoveredUsernames.length > 0 && (
        <div className="px-3 py-2 rounded-md bg-brand/10 border border-brand/40 flex items-center justify-between gap-3 shrink-0">
          <div className="flex items-center gap-2 min-w-0 flex-wrap">
            <Sparkles className="w-4 h-4 text-brand shrink-0" />
            <span className="text-[12px] font-medium text-white shrink-0">
              Discovered Alternate Usernames:
            </span>
            {discoveredUsernames.slice(0, 8).map((uname) => (
              <button
                key={uname}
                type="button"
                onClick={() => prefillScan("maigret", uname)}
                title={`Pre-fill new Maigret scan for "${uname}"`}
                className="h-6 px-2 rounded-sm bg-brand/20 hover:bg-brand text-[11px] font-mono text-white flex items-center gap-1 transition-colors duration-150"
              >
                <span>{uname}</span>
                <span className="font-sans text-[10px] opacity-80">Scan →</span>
              </button>
            ))}
          </div>
        </div>
      )}

      <div className="flex-1 min-h-0 flex flex-col border border-border rounded-md bg-bg overflow-hidden">
        {/* Toolbar */}
        <div className="h-10 px-3 flex items-center justify-between gap-3 border-b border-border bg-sidebar/60 shrink-0">
          <div className="flex items-center gap-2 flex-1 max-w-sm">
            <Search className="w-3.5 h-3.5 text-muted shrink-0" />
            <input
              type="text"
              value={filter}
              onChange={(e) => setFilter(e.target.value)}
              placeholder="Filter sites, tags, or URLs..."
              className="w-full bg-transparent text-[13px] text-white placeholder:text-muted outline-none"
            />
            {(filter || selectedTag !== "All" || (hasNonFound && !showAllChecked)) && (
              <span className="font-mono text-[11px] text-muted shrink-0">
                {filtered.length}/{results.length}
              </span>
            )}
          </div>

          <div className="flex items-center gap-3">
            {toolName.toLowerCase() === "subfinder" && filtered.length > 0 && (
              <button
                type="button"
                onClick={() =>
                  prefillScan(
                    "httpx",
                    filtered.map((r) => r.site).join("\n")
                  )
                }
                className="h-7 px-2.5 rounded-md bg-brand hover:bg-brand-hover text-[12px] font-medium text-white flex items-center gap-1.5 transition-colors duration-150"
              >
                <span>Probe Live Hosts with httpx →</span>
              </button>
            )}
            {hasNonFound && (
              <label className="flex items-center gap-1.5 text-[12px] text-muted hover:text-white cursor-pointer select-none">
                <input
                  type="checkbox"
                  checked={showAllChecked}
                  onChange={(e) => setShowAllChecked(e.target.checked)}
                  className="accent-brand rounded-sm"
                />
                <span>Show all checked</span>
              </label>
            )}
            {exportNotice && (
              <span className="text-[12px] text-brand font-mono">{exportNotice}</span>
            )}
            <div className="flex items-center gap-1.5">
              <button
                type="button"
                disabled={filtered.length === 0}
                onClick={() => void handleExport("json")}
                className="h-7 px-2.5 rounded-md border border-border text-[12px] font-medium text-muted hover:text-white hover:bg-white/[0.04] disabled:opacity-40 disabled:pointer-events-none flex items-center gap-1.5 transition-colors duration-150"
              >
                <Download className="w-3.5 h-3.5" />
                <span>JSON</span>
              </button>
              <button
                type="button"
                disabled={filtered.length === 0}
                onClick={() => void handleExport("csv")}
                className="h-7 px-2.5 rounded-md border border-border text-[12px] font-medium text-muted hover:text-white hover:bg-white/[0.04] disabled:opacity-40 disabled:pointer-events-none flex items-center gap-1.5 transition-colors duration-150"
              >
                <Download className="w-3.5 h-3.5" />
                <span>CSV</span>
              </button>
            </div>
          </div>
        </div>

        {/* Tag Filter Pills (Maigret) */}
        {tagCounts.length > 0 && (
          <div className="px-3 py-1.5 flex items-center gap-1.5 overflow-x-auto border-b border-border bg-sidebar/30 shrink-0">
            <button
              type="button"
              onClick={() => setSelectedTag("All")}
              className={`h-6 px-2 rounded-sm text-[11px] font-medium shrink-0 transition-colors duration-150 ${
                selectedTag === "All"
                  ? "bg-brand/20 text-brand"
                  : "text-muted hover:text-white hover:bg-white/[0.04]"
              }`}
            >
              All ({results.length})
            </button>
            {tagCounts.map(([tag, count]) => (
              <button
                key={tag}
                type="button"
                onClick={() => setSelectedTag(tag)}
                className={`h-6 px-2 rounded-sm text-[11px] font-medium shrink-0 transition-colors duration-150 ${
                  selectedTag === tag
                    ? "bg-brand/20 text-brand"
                    : "text-muted hover:text-white hover:bg-white/[0.04]"
                }`}
              >
                {tag} <span className="font-mono opacity-75">{count}</span>
              </button>
            ))}
          </div>
        )}

        {/* Column Header */}
        <div
          className={`h-8 px-3 grid ${gridCols} items-center gap-3 border-b border-border text-[11px] font-medium uppercase tracking-wider text-muted bg-sidebar/20 shrink-0`}
        >
          <span>Site Name</span>
          {hasCategoriesOrTags && <span>Tags / Category</span>}
          <span>Profile URL</span>
          {hasConfidence && (
            <button
              type="button"
              onClick={() =>
                setConfidenceSort((s) => (s === "desc" ? "asc" : "desc"))
              }
              className="flex items-center gap-1 hover:text-white transition-colors duration-150 text-left uppercase"
              title="Sort by confidence score"
            >
              <span>Rate</span>
              <ArrowUpDown className="w-3 h-3" />
            </button>
          )}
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
            filtered.map((row) => {
              const found = isFoundStatus(row.status);
              const hasUrl =
                row.url.startsWith("http://") || row.url.startsWith("https://");
              const meta = parsedMetaById.get(row.id);
              const metaEntries = meta?.ids ? Object.entries(meta.ids) : [];
              const hasExpandableMeta =
                metaEntries.length > 0 || (meta?.links?.length ?? 0) > 0;
              const isExpanded = Boolean(expandedIds[row.id]);
              const displayTags =
                row.tags && row.tags.length > 0
                  ? row.tags.slice(0, 2)
                  : row.category
                  ? [row.category]
                  : [];

              return (
                <div key={row.id}>
                  <div
                    onClick={() => hasExpandableMeta && toggleExpand(row.id)}
                    className={`h-9 px-3 grid ${gridCols} items-center gap-3 hover:bg-white/[0.03] transition-colors duration-100 group ${
                      hasExpandableMeta ? "cursor-pointer" : ""
                    }`}
                  >
                    {/* Site Name */}
                    <div className="flex items-center gap-2 min-w-0">
                      {hasExpandableMeta ? (
                        isExpanded ? (
                          <ChevronDown className="w-3.5 h-3.5 text-brand shrink-0" />
                        ) : (
                          <ChevronRight className="w-3.5 h-3.5 text-muted shrink-0" />
                        )
                      ) : (
                        <span
                          className={`w-1.5 h-1.5 rounded-sm shrink-0 ${
                            found ? "bg-brand" : "bg-canceled"
                          }`}
                        />
                      )}
                      <span className="text-[13px] font-medium text-white truncate">
                        {row.site}
                      </span>
                      {metaEntries.length > 0 && (
                        <span className="font-mono text-[10px] px-1 py-0.5 rounded-sm bg-brand/15 text-brand shrink-0">
                          {metaEntries.length}
                        </span>
                      )}
                    </div>

                    {/* Tags / Category */}
                    {hasCategoriesOrTags && (
                      <div className="flex items-center gap-1 min-w-0 overflow-hidden">
                        {displayTags.length > 0 ? (
                          displayTags.map((t) => (
                            <span
                              key={t}
                              className="inline-flex items-center px-1.5 py-0.5 rounded-sm text-[11px] font-mono bg-white/[0.05] text-muted truncate"
                            >
                              {t}
                            </span>
                          ))
                        ) : (
                          <span className="text-[11px] text-muted/50">—</span>
                        )}
                      </div>
                    )}

                    {/* Profile URL */}
                    {hasUrl ? (
                      <button
                        type="button"
                        onClick={(e) => {
                          e.stopPropagation();
                          void openExternalUrl(row.url);
                        }}
                        title={`Open ${row.url}`}
                        className="text-left font-mono text-[13px] text-muted hover:text-white truncate flex items-center gap-1.5 min-w-0 transition-colors duration-150"
                      >
                        <span className="truncate">{row.url}</span>
                        <ExternalLink className="w-3 h-3 shrink-0 opacity-0 group-hover:opacity-100 transition-opacity duration-150" />
                      </button>
                    ) : (
                      <span className="font-mono text-[12px] text-muted/60 truncate">
                        {row.url || "—"}
                      </span>
                    )}

                    {/* Confidence / Rate % (Social Analyzer) */}
                    {hasConfidence && (
                      <div>
                        {row.confidence !== undefined &&
                        row.confidence !== null ? (
                          <span
                            className={`inline-flex items-center px-1.5 py-0.5 rounded-sm font-mono text-[11px] font-medium ${
                              row.confidence >= 80
                                ? "bg-found/15 text-found"
                                : row.confidence >= 50
                                ? "bg-urgent/15 text-urgent"
                                : "bg-white/[0.06] text-muted"
                            }`}
                          >
                            {Math.round(row.confidence)}%
                          </span>
                        ) : (
                          <span className="text-[11px] text-muted/50">—</span>
                        )}
                      </div>
                    )}

                    {/* Status */}
                    <div>
                      <span
                        className={`inline-flex items-center px-1.5 py-0.5 rounded-sm text-[11px] font-medium ${statusBadgeStyle(
                          row.status
                        )}`}
                      >
                        {row.status}
                      </span>
                    </div>

                    {/* Actions */}
                    <div
                      className="flex items-center justify-end gap-1"
                      onClick={(e) => e.stopPropagation()}
                    >
                      {row.url && (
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
                      )}
                      {hasUrl && (
                        <button
                          type="button"
                          onClick={() => void openExternalUrl(row.url)}
                          title="Open in Browser"
                          className="h-6 w-6 rounded-sm flex items-center justify-center text-muted hover:text-white hover:bg-white/[0.06] transition-colors duration-150"
                        >
                          <ExternalLink className="w-3.5 h-3.5" />
                        </button>
                      )}
                    </div>
                  </div>

                  {/* Expanded Metadata Drawer (Maigret profile ids & links) */}
                  {hasExpandableMeta && isExpanded && (
                    <div className="px-6 py-3 bg-sidebar/70 border-t border-border/60 space-y-2">
                      <div className="grid grid-cols-1 md:grid-cols-2 gap-x-6 gap-y-1.5">
                        {metaEntries.map(([key, val]) => {
                          const valIsUrl =
                            val.startsWith("http://") ||
                            val.startsWith("https://");
                          const copyKey = `${row.id}-${key}`;
                          return (
                            <div
                              key={key}
                              className="flex items-start justify-between gap-2 py-0.5 border-b border-white/[0.04]"
                            >
                              <span className="font-mono text-[11px] text-muted shrink-0">
                                {key}
                              </span>
                              <div className="flex items-center gap-1.5 min-w-0">
                                {valIsUrl ? (
                                  <button
                                    type="button"
                                    onClick={() => void openExternalUrl(val)}
                                    className="font-mono text-[12px] text-brand hover:underline truncate text-right"
                                  >
                                    {val}
                                  </button>
                                ) : (
                                  <span className="font-mono text-[12px] text-white/90 break-all text-right">
                                    {val}
                                  </span>
                                )}
                                <button
                                  type="button"
                                  onClick={() => void handleCopy(copyKey, val)}
                                  title={`Copy ${key}`}
                                  className="p-0.5 rounded-sm text-muted hover:text-white shrink-0"
                                >
                                  {copiedId === copyKey ? (
                                    <Check className="w-3 h-3 text-found" />
                                  ) : (
                                    <Copy className="w-3 h-3" />
                                  )}
                                </button>
                              </div>
                            </div>
                          );
                        })}
                      </div>

                      {meta?.links && meta.links.length > 0 && (
                        <div className="pt-1 flex items-center gap-2 flex-wrap">
                          <span className="font-mono text-[11px] text-muted">
                            links:
                          </span>
                          {meta.links.map((link) => (
                            <button
                              key={link}
                              type="button"
                              onClick={() => void openExternalUrl(link)}
                              className="px-1.5 py-0.5 rounded-sm bg-white/[0.05] hover:bg-white/[0.09] font-mono text-[11px] text-brand flex items-center gap-1"
                            >
                              <span className="truncate max-w-[260px]">
                                {link}
                              </span>
                              <ExternalLink className="w-2.5 h-2.5 shrink-0" />
                            </button>
                          ))}
                        </div>
                      )}
                    </div>
                  )}
                </div>
              );
            })
          )}
        </div>
      </div>
    </div>
  );
}
