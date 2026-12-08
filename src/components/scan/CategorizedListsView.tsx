import { useMemo, useState } from "react";
import {
  Check,
  Copy,
  Download,
  ExternalLink,
  Globe,
  Mail,
  Network,
  Search,
  Server,
} from "lucide-react";
import type { ScanResult } from "../../types/scan";
import { openExternalUrl } from "../../lib/tauri";
import { exportResults } from "../../lib/export";

interface CategorizedListsViewProps {
  results: ScanResult[];
  target: string;
  toolName: string;
  emptyMessage?: string;
}

const TABS = [
  { key: "emails", label: "Emails", icon: Mail },
  { key: "hosts", label: "Hosts / Subdomains", icon: Server },
  { key: "ips", label: "IPs", icon: Network },
  { key: "interesting_urls", label: "Interesting URLs", icon: Globe },
] as const;

type TabKey = (typeof TABS)[number]["key"];

export function CategorizedListsView({
  results,
  target,
  toolName,
  emptyMessage = "Enter a target domain above and run theHarvester to gather emails, hosts, IPs, and URLs.",
}: CategorizedListsViewProps) {
  const [activeTab, setActiveTab] = useState<TabKey>("emails");
  const [filter, setFilter] = useState("");
  const [copiedId, setCopiedId] = useState<string | null>(null);
  const [copiedAll, setCopiedAll] = useState(false);
  const [exportNotice, setExportNotice] = useState<string | null>(null);

  const grouped = useMemo(() => {
    const map: Record<TabKey, ScanResult[]> = {
      emails: [],
      hosts: [],
      ips: [],
      interesting_urls: [],
    };
    for (const r of results) {
      const cat = (r.category ?? "hosts") as TabKey;
      if (cat in map) {
        map[cat].push(r);
      } else {
        map.hosts.push(r);
      }
    }
    return map;
  }, [results]);

  const currentItems = useMemo(() => {
    const list = grouped[activeTab] ?? [];
    const q = filter.trim().toLowerCase();
    if (!q) return list;
    return list.filter((item) => item.url.toLowerCase().includes(q));
  }, [grouped, activeTab, filter]);

  const handleCopy = async (id: string, value: string) => {
    try {
      await navigator.clipboard.writeText(value);
      setCopiedId(id);
      setTimeout(() => setCopiedId((cur) => (cur === id ? null : cur)), 1500);
    } catch {
      // ignore
    }
  };

  const handleCopyAll = async () => {
    if (currentItems.length === 0) return;
    try {
      await navigator.clipboard.writeText(
        currentItems.map((i) => i.url).join("\n")
      );
      setCopiedAll(true);
      setTimeout(() => setCopiedAll(false), 1600);
    } catch {
      // ignore
    }
  };

  const handleExport = async (format: "json" | "csv") => {
    if (results.length === 0) return;
    try {
      const saved = await exportResults(format, target, toolName, results);
      if (saved) {
        setExportNotice(`Exported ${results.length} items (${format.toUpperCase()})`);
        setTimeout(() => setExportNotice(null), 2500);
      }
    } catch (err) {
      setExportNotice(`Export failed: ${String(err)}`);
      setTimeout(() => setExportNotice(null), 3000);
    }
  };

  return (
    <div className="flex-1 min-h-0 flex flex-col border border-border rounded-md bg-bg overflow-hidden">
      {/* Category Tabs */}
      <div className="h-10 px-2 flex items-center justify-between gap-2 border-b border-border bg-sidebar/60 shrink-0">
        <div className="flex items-center gap-1 overflow-x-auto">
          {TABS.map((tab) => {
            const Icon = tab.icon;
            const count = grouped[tab.key].length;
            const active = activeTab === tab.key;
            return (
              <button
                key={tab.key}
                type="button"
                onClick={() => setActiveTab(tab.key)}
                className={`h-7 px-2.5 rounded-md text-[12px] font-medium flex items-center gap-1.5 shrink-0 transition-colors duration-150 ${
                  active
                    ? "bg-white/[0.08] text-white"
                    : "text-muted hover:text-white hover:bg-white/[0.03]"
                }`}
              >
                <Icon
                  className={`w-3.5 h-3.5 ${active ? "text-brand" : "text-muted"}`}
                />
                <span>{tab.label}</span>
                <span
                  className={`px-1.5 py-0.5 rounded-sm font-mono text-[10px] leading-none ${
                    active && count > 0
                      ? "bg-brand/20 text-brand"
                      : "bg-white/[0.05] text-muted"
                  }`}
                >
                  {count}
                </span>
              </button>
            );
          })}
        </div>

        <div className="flex items-center gap-1.5 shrink-0">
          {exportNotice && (
            <span className="text-[12px] text-brand font-mono mr-1">
              {exportNotice}
            </span>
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

      {/* Filter + Copy All Bar */}
      <div className="h-9 px-3 flex items-center justify-between gap-3 border-b border-border bg-sidebar/30 shrink-0">
        <div className="flex items-center gap-2 flex-1 max-w-sm">
          <Search className="w-3.5 h-3.5 text-muted shrink-0" />
          <input
            type="text"
            value={filter}
            onChange={(e) => setFilter(e.target.value)}
            placeholder={`Filter ${TABS.find((t) => t.key === activeTab)?.label.toLowerCase()}...`}
            className="w-full bg-transparent text-[13px] text-white placeholder:text-muted outline-none"
          />
        </div>

        <button
          type="button"
          disabled={currentItems.length === 0}
          onClick={() => void handleCopyAll()}
          className="h-6 px-2.5 rounded-sm border border-border text-[11px] font-medium text-muted hover:text-white hover:bg-white/[0.04] disabled:opacity-40 disabled:pointer-events-none flex items-center gap-1.5 transition-colors duration-150"
        >
          {copiedAll ? (
            <>
              <Check className="w-3 h-3 text-found" />
              <span className="text-found">Copied {currentItems.length}</span>
            </>
          ) : (
            <>
              <Copy className="w-3 h-3" />
              <span>Copy All ({currentItems.length})</span>
            </>
          )}
        </button>
      </div>

      {/* Items List */}
      <div className="flex-1 overflow-y-auto divide-y divide-white/[0.04]">
        {currentItems.length === 0 ? (
          <div className="h-full min-h-[160px] flex flex-col items-center justify-center px-6 text-center">
            <Globe className="w-5 h-5 text-muted/60 mb-2" />
            <p className="text-[13px] text-muted">
              {results.length > 0
                ? `No items in this category${filter ? " matching your filter" : ""}.`
                : emptyMessage}
            </p>
          </div>
        ) : (
          currentItems.map((item) => {
            const isOpenable =
              item.url.startsWith("http://") || item.url.startsWith("https://");
            return (
              <div
                key={item.id}
                className="h-9 px-3 flex items-center justify-between gap-3 hover:bg-white/[0.03] transition-colors duration-100"
              >
                <div className="flex items-center gap-2 min-w-0">
                  <span className="w-1.5 h-1.5 rounded-sm bg-brand shrink-0" />
                  <span className="font-mono text-[13px] text-white truncate">
                    {item.url}
                  </span>
                </div>

                <div className="flex items-center gap-1 shrink-0">
                  <button
                    type="button"
                    onClick={() => void handleCopy(item.id, item.url)}
                    title="Copy"
                    className="h-6 w-6 rounded-sm flex items-center justify-center text-muted hover:text-white hover:bg-white/[0.06] transition-colors duration-150"
                  >
                    {copiedId === item.id ? (
                      <Check className="w-3.5 h-3.5 text-found" />
                    ) : (
                      <Copy className="w-3.5 h-3.5" />
                    )}
                  </button>
                  {isOpenable && (
                    <button
                      type="button"
                      onClick={() => void openExternalUrl(item.url)}
                      title="Open in Browser"
                      className="h-6 w-6 rounded-sm flex items-center justify-center text-muted hover:text-white hover:bg-white/[0.06] transition-colors duration-150"
                    >
                      <ExternalLink className="w-3.5 h-3.5" />
                    </button>
                  )}
                </div>
              </div>
            );
          })
        )}
      </div>
    </div>
  );
}
