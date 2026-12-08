import { useMemo, useState } from "react";
import {
  Check,
  Copy,
  Download,
  ExternalLink,
  FileSearch,
  MapPin,
  Search,
} from "lucide-react";
import type { ScanResult } from "../../types/scan";
import { openExternalUrl } from "../../lib/tauri";
import { exportResults } from "../../lib/export";

interface KeyValueTableViewProps {
  results: ScanResult[];
  target: string;
  toolName: string;
  emptyMessage?: string;
}

const COMMON_FS_TAGS = new Set([
  "FileName",
  "Directory",
  "FilePermissions",
  "SourceFile",
  "ExifToolVersion",
  "FileModifyDate",
  "FileAccessDate",
  "FileInodeChangeDate",
]);

/**
 * Parses either decimal degrees ("37.7749" / "-122.4194") or ExifTool DMS
 * ("37 deg 46' 29.64\" N" or "37° 46' 29.64\" N") into a signed decimal degree number.
 */
function parseCoordinate(raw: string): number | null {
  const trimmed = raw.trim();
  if (!trimmed) return null;

  // Plain decimal (optionally with N/S/E/W suffix)
  const decMatch = trimmed.match(/^(-?\d+(?:\.\d+)?)\s*([NSEW])?$/i);
  if (decMatch) {
    let val = parseFloat(decMatch[1]);
    const dir = decMatch[2]?.toUpperCase();
    if (dir === "S" || dir === "W") val = -Math.abs(val);
    return Number.isFinite(val) ? val : null;
  }

  // ExifTool DMS: `37 deg 46' 29.64" N` or `37° 46' 29.64" N`
  const dmsMatch = trimmed.match(
    /(-?\d+(?:\.\d+)?)\s*(?:deg|°)\s*(\d+(?:\.\d+)?)'\s*(\d+(?:\.\d+)?)"?\s*([NSEW])?/i
  );
  if (dmsMatch) {
    const deg = Math.abs(parseFloat(dmsMatch[1]));
    const min = parseFloat(dmsMatch[2]);
    const sec = parseFloat(dmsMatch[3]);
    const dir = dmsMatch[4]?.toUpperCase();
    let val = deg + min / 60 + sec / 3600;
    if (dir === "S" || dir === "W" || dmsMatch[1].startsWith("-")) val = -val;
    return Number.isFinite(val) ? val : null;
  }

  return null;
}

function extractGpsCoordinates(
  results: ScanResult[]
): { lat: number; lon: number; display: string; mapsUrl: string } | null {
  const buildResult = (lat: number, lon: number) => ({
    lat,
    lon,
    display: `${lat.toFixed(6)}, ${lon.toFixed(6)}`,
    mapsUrl: `https://www.google.com/maps?q=${lat.toFixed(6)},${lon.toFixed(6)}`,
  });

  const latRow = results.find(
    (r) => r.site === "GPSLatitude" || r.site.endsWith(":GPSLatitude")
  );
  const lonRow = results.find(
    (r) => r.site === "GPSLongitude" || r.site.endsWith(":GPSLongitude")
  );

  if (latRow && lonRow) {
    let lat = parseCoordinate(latRow.url);
    let lon = parseCoordinate(lonRow.url);
    const latRef = results.find((r) => r.site === "GPSLatitudeRef")?.url;
    const lonRef = results.find((r) => r.site === "GPSLongitudeRef")?.url;
    if (lat !== null && latRef && /south|^s$/i.test(latRef.trim())) {
      lat = -Math.abs(lat);
    }
    if (lon !== null && lonRef && /west|^w$/i.test(lonRef.trim())) {
      lon = -Math.abs(lon);
    }
    if (lat !== null && lon !== null) {
      return buildResult(lat, lon);
    }
  }

  // Handle Composite:GPSPosition or QuickTime:GPSCoordinates (2 or 3 comma/space-separated parts)
  const posRow = results.find(
    (r) =>
      r.site === "GPSPosition" ||
      r.site.endsWith(":GPSPosition") ||
      r.site === "GPSCoordinates" ||
      r.site.endsWith(":GPSCoordinates")
  );
  if (posRow) {
    const commaParts = posRow.url.split(",").map((s) => s.trim());
    if (commaParts.length >= 2) {
      const lat = parseCoordinate(commaParts[0]);
      const lon = parseCoordinate(commaParts[1]);
      if (lat !== null && lon !== null) {
        return buildResult(lat, lon);
      }
    }
    const spaceParts = posRow.url.trim().split(/\s+/);
    if (spaceParts.length >= 2) {
      const lat = parseCoordinate(spaceParts[0]);
      const lon = parseCoordinate(spaceParts[1]);
      if (lat !== null && lon !== null) {
        return buildResult(lat, lon);
      }
    }
  }

  return null;
}

export function KeyValueTableView({
  results,
  target,
  toolName,
  emptyMessage = "Drop or select a local file above and run ExifTool to inspect metadata.",
}: KeyValueTableViewProps) {
  const [filter, setFilter] = useState("");
  const [selectedGroup, setSelectedGroup] = useState<string>("All");
  const [hideFsTags, setHideFsTags] = useState(true);
  const [copiedId, setCopiedId] = useState<string | null>(null);
  const [exportNotice, setExportNotice] = useState<string | null>(null);

  const gps = useMemo(() => extractGpsCoordinates(results), [results]);

  // Prepend a clickable Google Maps row under GPS whenever coordinates exist
  const enrichedResults = useMemo(() => {
    if (!gps) return results;
    const mapsRow: ScanResult = {
      id: "__gps_google_maps__",
      site: "GoogleMapsLink",
      url: gps.mapsUrl,
      status: "Metadata",
      category: "GPS",
    };
    return [mapsRow, ...results];
  }, [results, gps]);

  const groups = useMemo(() => {
    const counts = new Map<string, number>();
    for (const r of enrichedResults) {
      if (hideFsTags && COMMON_FS_TAGS.has(r.site)) continue;
      const g = r.category || "General";
      counts.set(g, (counts.get(g) ?? 0) + 1);
    }
    return Array.from(counts.entries()).sort((a, b) => a[0].localeCompare(b[0]));
  }, [enrichedResults, hideFsTags]);

  const filtered = useMemo(() => {
    const q = filter.trim().toLowerCase();
    return enrichedResults.filter((r) => {
      if (hideFsTags && COMMON_FS_TAGS.has(r.site)) return false;
      const g = r.category || "General";
      if (selectedGroup !== "All" && g !== selectedGroup) return false;
      if (!q) return true;
      return (
        r.site.toLowerCase().includes(q) ||
        r.url.toLowerCase().includes(q) ||
        g.toLowerCase().includes(q)
      );
    });
  }, [enrichedResults, filter, selectedGroup, hideFsTags]);

  const handleCopy = async (id: string, value: string) => {
    try {
      await navigator.clipboard.writeText(value);
      setCopiedId(id);
      setTimeout(() => setCopiedId((cur) => (cur === id ? null : cur)), 1500);
    } catch {
      // ignore
    }
  };

  const handleExport = async (format: "json" | "csv") => {
    if (filtered.length === 0) return;
    try {
      const saved = await exportResults(format, target, toolName, filtered);
      if (saved) {
        setExportNotice(`Exported ${filtered.length} tags (${format.toUpperCase()})`);
        setTimeout(() => setExportNotice(null), 2500);
      }
    } catch (err) {
      setExportNotice(`Export failed: ${String(err)}`);
      setTimeout(() => setExportNotice(null), 3000);
    }
  };

  return (
    <div className="flex-1 min-h-0 flex flex-col gap-2.5 overflow-hidden">
      {/* GPS Coordinates Banner */}
      {gps && (
        <div className="px-3 py-2 rounded-md bg-brand/10 border border-brand/40 flex items-center justify-between gap-3 shrink-0">
          <div className="flex items-center gap-2.5 min-w-0 flex-wrap">
            <MapPin className="w-4 h-4 text-brand shrink-0" />
            <span className="text-[12px] font-medium text-white shrink-0">
              GPS Coordinates Detected
            </span>
            <span className="font-mono text-[12px] text-muted shrink-0">
              {gps.display}
            </span>
            <button
              type="button"
              onClick={() => void openExternalUrl(gps.mapsUrl)}
              className="font-mono text-[12px] text-brand hover:underline truncate max-w-[320px]"
              title={gps.mapsUrl}
            >
              {gps.mapsUrl}
            </button>
          </div>
          <div className="flex items-center gap-1.5 shrink-0">
            <button
              type="button"
              onClick={() => void handleCopy("__gps_banner__", gps.mapsUrl)}
              title="Copy Google Maps Link"
              className="h-7 px-2 rounded-md border border-brand/40 text-[12px] text-white hover:bg-brand/20 flex items-center gap-1 transition-colors duration-150"
            >
              {copiedId === "__gps_banner__" ? (
                <Check className="w-3.5 h-3.5 text-found" />
              ) : (
                <Copy className="w-3.5 h-3.5" />
              )}
              <span>Copy Link</span>
            </button>
            <button
              type="button"
              onClick={() => void openExternalUrl(gps.mapsUrl)}
              className="h-7 px-3 rounded-md bg-brand hover:bg-brand-hover text-[12px] font-medium text-white flex items-center gap-1.5 shrink-0 transition-colors duration-150"
            >
              <span>Open in Google Maps</span>
              <ExternalLink className="w-3 h-3" />
            </button>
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
              placeholder="Search metadata keys or values..."
              className="w-full bg-transparent text-[13px] text-white placeholder:text-muted outline-none"
            />
          </div>

          <div className="flex items-center gap-3">
            <label className="flex items-center gap-1.5 text-[12px] text-muted hover:text-white cursor-pointer select-none">
              <input
                type="checkbox"
                checked={hideFsTags}
                onChange={(e) => setHideFsTags(e.target.checked)}
                className="accent-brand rounded-sm"
              />
              <span>Hide filesystem tags</span>
            </label>

            {exportNotice && (
              <span className="text-[12px] text-brand font-mono">
                {exportNotice}
              </span>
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

        {/* Group filter pills */}
        {groups.length > 0 && (
          <div className="px-3 py-1.5 flex items-center gap-1.5 overflow-x-auto border-b border-border bg-sidebar/30 shrink-0">
            <button
              type="button"
              onClick={() => setSelectedGroup("All")}
              className={`h-6 px-2 rounded-sm text-[11px] font-medium shrink-0 transition-colors duration-150 ${
                selectedGroup === "All"
                  ? "bg-brand/20 text-brand"
                  : "text-muted hover:text-white hover:bg-white/[0.04]"
              }`}
            >
              All ({groups.reduce((acc, [, n]) => acc + n, 0)})
            </button>
            {groups.map(([group, count]) => (
              <button
                key={group}
                type="button"
                onClick={() => setSelectedGroup(group)}
                className={`h-6 px-2 rounded-sm text-[11px] font-medium shrink-0 transition-colors duration-150 ${
                  selectedGroup === group
                    ? "bg-brand/20 text-brand"
                    : "text-muted hover:text-white hover:bg-white/[0.04]"
                }`}
              >
                {group} <span className="font-mono opacity-75">{count}</span>
              </button>
            ))}
          </div>
        )}

        {/* Column Header */}
        <div className="h-8 px-3 grid grid-cols-[110px_220px_1fr_40px] items-center gap-3 border-b border-border text-[11px] font-medium uppercase tracking-wider text-muted bg-sidebar/20 shrink-0">
          <span>Group</span>
          <span>Tag</span>
          <span>Value</span>
          <span className="text-right">Copy</span>
        </div>

        {/* Rows */}
        <div className="flex-1 overflow-y-auto divide-y divide-white/[0.04]">
          {filtered.length === 0 ? (
            <div className="h-full min-h-[160px] flex flex-col items-center justify-center px-6 text-center">
              <FileSearch className="w-5 h-5 text-muted/60 mb-2" />
              <p className="text-[13px] text-muted">
                {results.length > 0
                  ? "No metadata tags match your filter."
                  : emptyMessage}
              </p>
            </div>
          ) : (
            filtered.map((row) => (
              <div
                key={row.id}
                className="h-9 px-3 grid grid-cols-[110px_220px_1fr_40px] items-center gap-3 hover:bg-white/[0.03] transition-colors duration-100"
              >
                <span className="inline-flex items-center px-1.5 py-0.5 rounded-sm text-[11px] font-mono bg-white/[0.05] text-muted w-fit truncate max-w-full">
                  {row.category || "General"}
                </span>
                <span
                  className="text-[13px] font-medium text-white truncate"
                  title={row.site}
                >
                  {row.site}
                </span>
                {row.url.startsWith("http://") ||
                row.url.startsWith("https://") ? (
                  <button
                    type="button"
                    onClick={() => void openExternalUrl(row.url)}
                    title={`Open ${row.url}`}
                    className="text-left font-mono text-[13px] text-brand hover:underline truncate flex items-center gap-1.5 min-w-0"
                  >
                    <span className="truncate">{row.url}</span>
                    <ExternalLink className="w-3 h-3 shrink-0" />
                  </button>
                ) : (
                  <span
                    className="font-mono text-[13px] text-muted truncate"
                    title={row.url}
                  >
                    {row.url}
                  </span>
                )}
                <div className="flex justify-end">
                  <button
                    type="button"
                    onClick={() => void handleCopy(row.id, row.url)}
                    title="Copy value"
                    className="h-6 w-6 rounded-sm flex items-center justify-center text-muted hover:text-white hover:bg-white/[0.06] transition-colors duration-150"
                  >
                    {copiedId === row.id ? (
                      <Check className="w-3.5 h-3.5 text-found" />
                    ) : (
                      <Copy className="w-3.5 h-3.5" />
                    )}
                  </button>
                </div>
              </div>
            ))
          )}
        </div>
      </div>
    </div>
  );
}
