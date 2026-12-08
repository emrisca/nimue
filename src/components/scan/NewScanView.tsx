import { useEffect, useMemo, useRef, useState } from "react";
import {
  AlertCircle,
  CheckCircle2,
  ChevronDown,
  ChevronRight,
  Clock,
  FileUp,
  FolderOpen,
  KeyRound,
  Loader2,
  Package,
  Play,
  SlidersHorizontal,
  Square,
  X,
  XCircle,
} from "lucide-react";
import { useNimueStore } from "../../store/useNimueStore";
import { formatDuration, parseExtraArgs } from "../../lib/format";
import {
  checkGhuntAuth,
  detectInstalledBrowsers,
  pickDirectory,
  pickTargetFiles,
  subscribeFileDrop,
} from "../../lib/tauri";
import type { GhuntAuthStatus } from "../../types/tool";
import { ResultPanel } from "./ResultPanel";
import { TerminalDrawer } from "./TerminalDrawer";
import { InteractiveAuthModal } from "./InteractiveAuthModal";

function basename(path: string): string {
  const parts = path.split(/[\\/]/);
  return parts[parts.length - 1] || path;
}

export function NewScanView() {
  const {
    tools,
    selectedToolId,
    setSelectedToolId,
    setActiveView,
    managerOverview,
    prefillTarget,
    consumePrefillTarget,
    scanStatus,
    scanStartedAt,
    scanDurationMs,
    scanError,
    activeScanId,
    activeTarget,
    activeToolName,
    activeResultView,
    results,
    logs,
    terminalOpen,
    toggleTerminal,
    startScan,
    stopScan,
    clearActiveScan,
  } = useNimueStore();

  const installedTools = useMemo(() => {
    if (!managerOverview) return tools;
    const installedIds = new Set(
      managerOverview.states.filter((s) => s.installed).map((s) => s.tool_id)
    );
    const list = tools.filter((t) => installedIds.has(t.id));
    return list;
  }, [tools, managerOverview]);

  const selectedTool = useMemo(
    () =>
      installedTools.find((t) => t.id === selectedToolId) ??
      installedTools[0] ??
      tools[0],
    [installedTools, tools, selectedToolId]
  );

  const isFileTool = selectedTool?.input_type === "file";
  const isMultilineTool = Boolean(selectedTool?.multiline_input);

  const [target, setTarget] = useState("");
  const [selectedFiles, setSelectedFiles] = useState<string[]>([]);
  const [dragActive, setDragActive] = useState(false);
  const [optionsOpen, setOptionsOpen] = useState(false);
  const [ghuntAuth, setGhuntAuth] = useState<GhuntAuthStatus | null>(null);
  const [authModalOpen, setAuthModalOpen] = useState(false);
  const [installedBrowsers, setInstalledBrowsers] = useState<
    { id: string; label: string }[] | null
  >(null);
  const [flagValues, setFlagValues] = useState<
    Record<string, boolean | number | string>
  >({});
  const [extraFlags, setExtraFlags] = useState("");
  const [elapsedMs, setElapsedMs] = useState(0);
  const inputRef = useRef<HTMLInputElement>(null);

  // Detect installed yt-dlp-supported browsers when a tool exposes `cookies_from_browser`
  useEffect(() => {
    const hasBrowserFlag = selectedTool?.supported_flags.some(
      (f) => f.id === "cookies_from_browser"
    );
    if (!hasBrowserFlag) return;
    void detectInstalledBrowsers()
      .then((list) => setInstalledBrowsers(list))
      .catch(() => setInstalledBrowsers(null));
  }, [selectedTool]);

  // Check GHunt session auth whenever GHunt is selected
  useEffect(() => {
    if (selectedTool?.id !== "ghunt") {
      setGhuntAuth(null);
      return;
    }
    void checkGhuntAuth()
      .then(setGhuntAuth)
      .catch(() => setGhuntAuth(null));
  }, [selectedTool?.id]);

  // Consume prefilled target (e.g. from Maigret Recursive Discoveries banner)
  useEffect(() => {
    if (prefillTarget) {
      setTarget(prefillTarget);
      consumePrefillTarget();
      requestAnimationFrame(() => inputRef.current?.focus());
    }
  }, [prefillTarget, consumePrefillTarget]);

  // Initialize default flag values when switching tools
  useEffect(() => {
    if (!selectedTool) return;
    const defaults: Record<string, boolean | number | string> = {};
    for (const f of selectedTool.supported_flags) {
      if (f.default_value !== undefined && f.default_value !== null) {
        defaults[f.id] = f.default_value;
      } else if (f.kind === "boolean") {
        defaults[f.id] = false;
      } else {
        defaults[f.id] = "";
      }
    }
    setFlagValues(defaults);
  }, [selectedTool]);

  // Native Tauri drag-and-drop for file-input tools (e.g. ExifTool)
  useEffect(() => {
    if (!isFileTool) {
      setDragActive(false);
      return;
    }
    let mounted = true;
    let unlisten: (() => void) | null = null;

    void subscribeFileDrop({
      onEnter: () => mounted && setDragActive(true),
      onLeave: () => mounted && setDragActive(false),
      onDrop: (paths) => {
        if (!mounted) return;
        setSelectedFiles((prev) => {
          const merged = new Set([...prev, ...paths]);
          return Array.from(merged);
        });
      },
    }).then((fn) => {
      if (mounted) {
        unlisten = fn;
      } else {
        fn?.();
      }
    });

    return () => {
      mounted = false;
      unlisten?.();
    };
  }, [isFileTool]);

  // Live elapsed timer
  useEffect(() => {
    if (scanStatus !== "running" || !scanStartedAt) {
      if (scanDurationMs !== null) {
        setElapsedMs(scanDurationMs);
      }
      return;
    }
    setElapsedMs(Date.now() - scanStartedAt);
    const id = setInterval(() => {
      setElapsedMs(Date.now() - scanStartedAt);
    }, 500);
    return () => clearInterval(id);
  }, [scanStatus, scanStartedAt, scanDurationMs]);

  const builtArgs = useMemo(() => {
    if (!selectedTool) return [];
    const args: string[] = [];
    for (const f of selectedTool.supported_flags) {
      const val = flagValues[f.id];
      if (f.kind === "boolean") {
        if (val === true) {
          args.push(...f.flag.split(/\s+/).filter(Boolean));
        }
      } else if (f.kind === "number") {
        if (val !== "" && val !== undefined && !Number.isNaN(Number(val))) {
          args.push(f.flag, String(val));
        }
      } else if (f.kind === "string" || f.kind === "select") {
        const s = String(val ?? "").trim();
        if (s.length > 0) {
          args.push(f.flag, s);
        }
      }
    }
    if (extraFlags.trim().length > 0) {
      args.push(...parseExtraArgs(extraFlags));
    }
    return args;
  }, [selectedTool, flagValues, extraFlags]);

  const effectiveTarget = isFileTool
    ? selectedFiles.join("\n")
    : target.trim();

  const commandPreview = useMemo(() => {
    if (!selectedTool) return "";
    const parts = [
      selectedTool.executable,
      ...selectedTool.default_args,
      ...builtArgs,
    ];
    if (selectedTool.output_dir_flag) {
      parts.push(selectedTool.output_dir_flag, "<tmp>");
    }
    if (selectedTool.output_file_flag) {
      parts.push(
        selectedTool.output_file_flag,
        `<tmp>/${selectedTool.output_file_name || "report.json"}`
      );
    }
    if (selectedTool.target_flag) {
      parts.push(selectedTool.target_flag);
    }
    if (isFileTool) {
      parts.push(
        selectedFiles.length > 0
          ? selectedFiles.map(basename).join(" ")
          : "<file_path>"
      );
    } else {
      parts.push(target.trim() || "<target>");
    }
    return parts.join(" ");
  }, [selectedTool, builtArgs, isFileTool, selectedFiles, target]);

  const isRunning = scanStatus === "running";

  const handleBrowseFiles = async () => {
    const picked = await pickTargetFiles();
    if (picked.length > 0) {
      setSelectedFiles((prev) => Array.from(new Set([...prev, ...picked])));
    }
  };

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!selectedTool) return;
    if (isRunning) {
      await stopScan();
      return;
    }
    if (!effectiveTarget) {
      if (isFileTool) {
        await handleBrowseFiles();
      } else {
        inputRef.current?.focus();
      }
      return;
    }
    await startScan(selectedTool.id, effectiveTarget, builtArgs);
  };

  const inlineModeFlag = useMemo(() => {
    if (!selectedTool) return null;
    if (
      selectedTool.id === "ghosttrack" ||
      selectedTool.id === "trufflehog" ||
      selectedTool.id === "yt-dlp" ||
      selectedTool.id === "gallery-dl"
    ) {
      return selectedTool.supported_flags.find(
        (f) => f.id === "mode" && f.kind === "select"
      ) ?? null;
    }
    return null;
  }, [selectedTool]);

  const inlineModeValue = inlineModeFlag
    ? String(flagValues.mode || inlineModeFlag.default_value || "")
    : null;

  const ghosttrackMode =
    selectedTool?.id === "ghosttrack" ? inlineModeValue : null;

  const dynamicPlaceholder = useMemo(() => {
    if (ghosttrackMode === "ip") return "Enter IP address (e.g. 8.8.8.8)";
    if (ghosttrackMode === "phone")
      return "Enter phone number (e.g. +14155552671)";
    if (ghosttrackMode === "username") return "Enter username (e.g. octocat)";
    if (selectedTool?.id === "trufflehog") {
      if (inlineModeValue === "github-org")
        return "Enter GitHub organization name (e.g. my-org)";
      if (inlineModeValue === "filesystem")
        return "Enter local directory path (e.g. /path/to/repo)";
    }
    return selectedTool?.target_placeholder ?? "Enter target identifier...";
  }, [ghosttrackMode, selectedTool, inlineModeValue]);

  const currentResultView =
    activeScanId || results.length > 0
      ? activeResultView
      : ghosttrackMode === "username"
      ? "url_table"
      : selectedTool?.result_view ?? "url_table";

  return (
    <div className="flex-1 min-w-0 h-full flex flex-col bg-bg overflow-hidden">
      {/* Top Header (drag region merged with macOS title bar) */}
      <header
        data-tauri-drag-region
        className="h-11 px-6 flex items-center justify-between border-b border-border shrink-0 select-none"
      >
        <div data-tauri-drag-region className="flex items-center gap-3 min-w-0">
          <h1
            data-tauri-drag-region
            className="text-[15px] font-semibold tracking-tight text-white shrink-0"
          >
            New Scan
          </h1>
          <span
            data-tauri-drag-region
            className="text-[12px] text-muted truncate"
          >
            {selectedTool?.description}
          </span>
        </div>

        <div className="flex items-center gap-3 text-[12px] shrink-0">
          {scanStatus !== "idle" && (
            <div className="flex items-center gap-2 font-mono">
              <StatusBadge status={scanStatus} />
              <span className="text-muted flex items-center gap-1">
                <Clock className="w-3 h-3" />
                {formatDuration(elapsedMs)}
              </span>
              <span className="text-white">{results.length} items</span>
              {!isRunning && (
                <button
                  type="button"
                  onClick={clearActiveScan}
                  className="ml-1 px-2 py-0.5 rounded-sm border border-border font-sans text-[11px] text-muted hover:text-white hover:bg-white/[0.04] transition-colors duration-150"
                >
                  Clear
                </button>
              )}
            </div>
          )}
        </div>
      </header>

      {/* Main Workspace */}
      <div className="flex-1 min-h-0 flex flex-col px-6 py-4 gap-3 overflow-hidden">
        {/* Zero-tools onboarding banner */}
        {managerOverview && installedTools.length === 0 && (
          <div className="px-4 py-3 rounded-md bg-brand/10 border border-brand/40 flex items-center justify-between gap-3 shrink-0">
            <div className="flex items-center gap-2.5">
              <Package className="w-4 h-4 text-brand shrink-0" />
              <span className="text-[13px] text-white">
                No OSINT tools are installed yet. Install standalone binaries or
                isolated Python tools in one click.
              </span>
            </div>
            <button
              type="button"
              onClick={() => setActiveView("manager")}
              className="h-7 px-3 rounded-md bg-brand hover:bg-brand-hover text-[12px] font-medium text-white shrink-0"
            >
              Open Tool Manager
            </button>
          </div>
        )}

        {/* GHunt Authentication Status Banner */}
        {selectedTool?.id === "ghunt" && ghuntAuth && (
          <div
            className={`px-3 py-2 rounded-md border flex items-center justify-between gap-3 text-[12px] shrink-0 ${
              ghuntAuth.authenticated
                ? "bg-brand/10 border-brand/30 text-white"
                : "bg-urgent/10 border-urgent/40 text-urgent"
            }`}
          >
            <div className="flex items-center gap-2 min-w-0">
              <KeyRound className="w-4 h-4 shrink-0" />
              {ghuntAuth.authenticated ? (
                <span>
                  GHunt session authenticated (
                  <code className="font-mono text-white/80">creds.m</code>{" "}
                  found)
                </span>
              ) : (
                <span className="truncate">
                  GHunt requires a one-time login session before scanning Google
                  emails.
                </span>
              )}
            </div>
            <div className="flex items-center gap-1.5 shrink-0">
              <button
                type="button"
                onClick={() => setAuthModalOpen(true)}
                className={`h-6 px-2.5 rounded-sm text-[11px] font-medium transition-colors duration-150 ${
                  ghuntAuth.authenticated
                    ? "border border-border text-muted hover:text-white hover:bg-white/[0.06]"
                    : "bg-brand hover:bg-brand-hover text-white"
                }`}
              >
                {ghuntAuth.authenticated
                  ? "Re-authenticate"
                  : "Authenticate (Terminal)"}
              </button>
              <button
                type="button"
                onClick={() =>
                  void checkGhuntAuth()
                    .then(setGhuntAuth)
                    .catch(() => {})
                }
                className="h-6 px-2 rounded-sm border border-current/30 text-[11px] hover:bg-white/[0.06]"
              >
                Re-check
              </button>
            </div>
          </div>
        )}

        {/* Target & Action Bar */}
        <form onSubmit={handleSubmit} className="space-y-2 shrink-0">
          <div className="flex items-start gap-2">
            {/* Tool Selector (installed tools only + quick link to Tool Manager) */}
            <div className="flex items-center gap-1 shrink-0">
              <select
                value={selectedTool?.id ?? ""}
                disabled={isRunning || installedTools.length === 0}
                onChange={(e) => {
                  if (e.target.value === "__install_more__") {
                    setActiveView("manager");
                    return;
                  }
                  setSelectedToolId(e.target.value);
                }}
                aria-label="Select OSINT tool"
                className="h-9 px-2.5 rounded-md bg-surface border border-border text-[13px] font-medium text-white outline-none focus:border-brand disabled:opacity-50 transition-colors duration-150"
              >
                {installedTools.map((t) => (
                  <option
                    key={t.id}
                    value={t.id}
                    className="bg-sidebar text-white"
                  >
                    {t.name}
                  </option>
                ))}
                <option
                  value="__install_more__"
                  className="bg-sidebar text-brand"
                >
                  + Install more tools...
                </option>
              </select>
            </div>

            {/* Inline Mode Selector (GhostTrack, TruffleHog, yt-dlp, gallery-dl) */}
            {inlineModeFlag && inlineModeValue && (
              <select
                value={inlineModeValue}
                disabled={isRunning}
                onChange={(e) =>
                  setFlagValues((prev) => ({ ...prev, mode: e.target.value }))
                }
                aria-label={inlineModeFlag.label}
                className="h-9 px-2.5 rounded-md bg-surface border border-border text-[13px] font-medium text-white outline-none focus:border-brand disabled:opacity-50 transition-colors duration-150 shrink-0"
              >
                {(inlineModeFlag.options ?? []).map((opt) => (
                  <option
                    key={opt}
                    value={opt}
                    className="bg-sidebar text-white"
                  >
                    {opt}
                  </option>
                ))}
              </select>
            )}

            {/* Generalized Input: File Dropzone vs Multiline Textarea vs Single-line Text */}
            {isFileTool ? (
              <div
                onClick={() => !isRunning && void handleBrowseFiles()}
                className={`flex-1 min-w-0 min-h-9 px-3 py-1.5 rounded-md border border-dashed flex items-center justify-between gap-2 cursor-pointer transition-colors duration-150 ${
                  dragActive
                    ? "border-brand bg-brand/10"
                    : "border-border-strong bg-sidebar hover:border-brand/60"
                } ${isRunning ? "opacity-60 pointer-events-none" : ""}`}
              >
                <div className="flex items-center gap-2 min-w-0 flex-wrap">
                  <FileUp className="w-4 h-4 text-brand shrink-0" />
                  {selectedFiles.length === 0 ? (
                    <span className="text-[13px] text-muted truncate">
                      {selectedTool?.target_placeholder ||
                        "Drop file(s) here or click Browse File"}
                    </span>
                  ) : (
                    selectedFiles.map((filePath) => (
                      <span
                        key={filePath}
                        onClick={(e) => e.stopPropagation()}
                        title={filePath}
                        className="inline-flex items-center gap-1 px-2 py-0.5 rounded-sm bg-surface border border-border font-mono text-[12px] text-white max-w-[260px]"
                      >
                        <span className="truncate">{basename(filePath)}</span>
                        <button
                          type="button"
                          onClick={() =>
                            setSelectedFiles((prev) =>
                              prev.filter((p) => p !== filePath)
                            )
                          }
                          className="text-muted hover:text-high shrink-0"
                        >
                          <X className="w-3 h-3" />
                        </button>
                      </span>
                    ))
                  )}
                </div>

                <button
                  type="button"
                  onClick={(e) => {
                    e.stopPropagation();
                    void handleBrowseFiles();
                  }}
                  className="h-6 px-2 rounded-sm border border-border text-[11px] font-medium text-muted hover:text-white hover:bg-white/[0.04] flex items-center gap-1 shrink-0"
                >
                  <FolderOpen className="w-3 h-3" />
                  <span>Browse</span>
                </button>
              </div>
            ) : isMultilineTool ? (
              <textarea
                rows={target.includes("\n") ? 3 : 1}
                value={target}
                disabled={isRunning}
                onChange={(e) => setTarget(e.target.value)}
                placeholder={dynamicPlaceholder}
                className="flex-1 min-h-9 px-3 py-1.5 rounded-md bg-sidebar border border-border text-[13px] text-white placeholder:text-muted outline-none focus:border-brand disabled:opacity-60 font-mono resize-y transition-colors duration-150"
              />
            ) : (
              <input
                ref={inputRef}
                type="text"
                value={target}
                disabled={isRunning}
                onChange={(e) => setTarget(e.target.value)}
                placeholder={dynamicPlaceholder}
                className="flex-1 h-9 px-3 rounded-md bg-sidebar border border-border text-[14px] text-white placeholder:text-muted outline-none focus:border-brand disabled:opacity-60 font-mono transition-colors duration-150"
              />
            )}

            {/* Options Toggle */}
            <button
              type="button"
              onClick={() => setOptionsOpen((v) => !v)}
              className={`h-9 px-3 rounded-md border text-[13px] font-medium flex items-center gap-1.5 shrink-0 transition-colors duration-150 ${
                optionsOpen
                  ? "bg-white/[0.06] border-border-strong text-white"
                  : "bg-transparent border-border text-muted hover:text-white hover:bg-white/[0.03]"
              }`}
            >
              <SlidersHorizontal className="w-3.5 h-3.5" />
              <span>Options</span>
              {optionsOpen ? (
                <ChevronDown className="w-3.5 h-3.5" />
              ) : (
                <ChevronRight className="w-3.5 h-3.5" />
              )}
            </button>

            {/* Start / Cancel Primary Action */}
            {isRunning ? (
              <button
                type="submit"
                className="h-9 px-4 rounded-md bg-high hover:bg-high/90 text-white text-[13px] font-medium flex items-center gap-1.5 shrink-0 transition-colors duration-150"
              >
                <Square className="w-3.5 h-3.5 fill-current" />
                <span>Cancel Scan</span>
              </button>
            ) : (
              <button
                type="submit"
                disabled={!effectiveTarget}
                className="h-9 px-4 rounded-md bg-brand hover:bg-brand-hover disabled:opacity-40 disabled:pointer-events-none text-white text-[13px] font-medium flex items-center gap-1.5 shrink-0 transition-colors duration-150"
              >
                <Play className="w-3.5 h-3.5 fill-current" />
                <span>Start Scan</span>
              </button>
            )}
          </div>

          {/* Collapsible Flag Controls */}
          {optionsOpen && selectedTool && (
            <div className="p-3 rounded-md bg-sidebar border border-border space-y-3">
              <div className="grid grid-cols-1 md:grid-cols-3 gap-3">
                {selectedTool.supported_flags.map((flag) => (
                  <div key={flag.id} className="space-y-1">
                    {flag.kind === "boolean" ? (
                      <label className="flex items-start gap-2 pt-1 cursor-pointer select-none">
                        <input
                          type="checkbox"
                          disabled={isRunning}
                          checked={Boolean(flagValues[flag.id])}
                          onChange={(e) =>
                            setFlagValues((prev) => ({
                              ...prev,
                              [flag.id]: e.target.checked,
                            }))
                          }
                          className="mt-0.5 accent-brand rounded-sm"
                        />
                        <span>
                          <span className="block text-[12px] font-medium text-white">
                            {flag.label}{" "}
                            <span className="font-mono text-muted">
                              {flag.flag}
                            </span>
                          </span>
                          <span className="block text-[11px] text-muted">
                            {flag.description}
                          </span>
                        </span>
                      </label>
                    ) : flag.kind === "select" ? (
                      <>
                        <label className="flex items-center justify-between text-[12px] font-medium text-white">
                          <span>{flag.label}</span>
                          <span className="font-mono text-[11px] text-muted">
                            {flag.flag}
                          </span>
                        </label>
                        <select
                          disabled={isRunning}
                          value={String(flagValues[flag.id] ?? "")}
                          onChange={(e) =>
                            setFlagValues((prev) => ({
                              ...prev,
                              [flag.id]: e.target.value,
                            }))
                          }
                          className="w-full h-8 px-2 rounded-md bg-bg border border-border text-[13px] font-mono text-white outline-none focus:border-brand transition-colors duration-150"
                        >
                          {flag.id === "cookies_from_browser" &&
                          installedBrowsers !== null ? (
                            <>
                              <option value="" className="bg-sidebar text-white">
                                None
                              </option>
                              {installedBrowsers.map((b) => (
                                <option
                                  key={b.id}
                                  value={b.id}
                                  className="bg-sidebar text-white"
                                >
                                  {b.label} ({b.id})
                                </option>
                              ))}
                            </>
                          ) : (
                            (flag.options ?? []).map((opt) => (
                              <option
                                key={opt}
                                value={opt}
                                className="bg-sidebar text-white"
                              >
                                {opt === "" ? "None" : opt}
                              </option>
                            ))
                          )}
                        </select>
                      </>
                    ) : (
                      <>
                        <label className="flex items-center justify-between text-[12px] font-medium text-white">
                          <span>{flag.label}</span>
                          <span className="font-mono text-[11px] text-muted">
                            {flag.flag}
                          </span>
                        </label>
                        <div className="flex items-center gap-1.5">
                          <input
                            type={flag.kind === "number" ? "number" : "text"}
                            min={flag.min ?? undefined}
                            max={flag.max ?? undefined}
                            disabled={isRunning}
                            value={String(flagValues[flag.id] ?? "")}
                            placeholder={flag.placeholder ?? ""}
                            onChange={(e) =>
                              setFlagValues((prev) => ({
                                ...prev,
                                [flag.id]:
                                  flag.kind === "number"
                                    ? e.target.value === ""
                                      ? ""
                                      : Number(e.target.value)
                                    : e.target.value,
                              }))
                            }
                            className="flex-1 h-8 px-2.5 rounded-md bg-bg border border-border text-[13px] font-mono text-white placeholder:text-muted/60 outline-none focus:border-brand transition-colors duration-150"
                          />
                          {flag.id === "download_dir" && (
                            <button
                              type="button"
                              disabled={isRunning}
                              onClick={async () => {
                                const dir = await pickDirectory(
                                  "Select Archive Destination Folder"
                                );
                                if (dir) {
                                  setFlagValues((prev) => ({
                                    ...prev,
                                    [flag.id]: dir,
                                  }));
                                }
                              }}
                              className="h-8 px-2 rounded-md border border-border text-[11px] text-muted hover:text-white hover:bg-white/[0.04] shrink-0"
                            >
                              Browse
                            </button>
                          )}
                        </div>
                        {(flag.id === "top_sites" || flag.id === "top") && (
                          <div className="flex items-center gap-1 pt-0.5">
                            {(flag.id === "top_sites"
                              ? [100, 500, 1000]
                              : [50, 100, 250]
                            ).map((preset) => (
                              <button
                                key={preset}
                                type="button"
                                disabled={isRunning}
                                onClick={() =>
                                  setFlagValues((prev) => ({
                                    ...prev,
                                    [flag.id]: preset,
                                    ...(flag.id === "top_sites"
                                      ? { all_sites: false }
                                      : {}),
                                  }))
                                }
                                className={`px-1.5 py-0.5 rounded-sm font-mono text-[10px] border transition-colors duration-150 ${
                                  Number(flagValues[flag.id]) === preset &&
                                  !flagValues.all_sites
                                    ? "bg-brand/20 border-brand/50 text-brand"
                                    : "border-border text-muted hover:text-white"
                                }`}
                              >
                                {preset}
                              </button>
                            ))}
                          </div>
                        )}
                      </>
                    )}
                  </div>
                ))}

                {/* Extra custom flags */}
                <div className="space-y-1">
                  <label className="flex items-center justify-between text-[12px] font-medium text-white">
                    <span>Extra CLI Flags</span>
                    <span className="font-mono text-[11px] text-muted">
                      raw
                    </span>
                  </label>
                  <input
                    type="text"
                    disabled={isRunning}
                    value={extraFlags}
                    onChange={(e) => setExtraFlags(e.target.value)}
                    placeholder="--verbose"
                    className="w-full h-8 px-2.5 rounded-md bg-bg border border-border text-[13px] font-mono text-white placeholder:text-muted/60 outline-none focus:border-brand transition-colors duration-150"
                  />
                </div>
              </div>

              {/* Command Preview */}
              <div className="pt-2 border-t border-border flex items-center justify-between gap-2 text-[12px]">
                <span className="text-muted shrink-0">Command:</span>
                <code className="flex-1 font-mono text-[12px] text-white/80 truncate">
                  {commandPreview}
                </code>
              </div>
            </div>
          )}
        </form>

        {/* Error Banner */}
        {scanError && (
          <div className="px-3 py-2 rounded-md bg-high/10 border border-high/30 flex items-center justify-between gap-3 text-[13px] text-high shrink-0">
            <span className="flex items-center gap-2 min-w-0">
              <AlertCircle className="w-4 h-4 shrink-0" />
              <span className="truncate">{scanError}</span>
            </span>
            {!isRunning && (
              <button
                type="button"
                onClick={clearActiveScan}
                className="text-[12px] underline shrink-0 hover:text-white"
              >
                Dismiss
              </button>
            )}
          </div>
        )}

        {/* Generalized Results Panel */}
        <ResultPanel
          resultView={currentResultView}
          results={results}
          target={activeTarget || effectiveTarget}
          toolName={activeToolName || selectedTool?.name || "scan"}
          emptyMessage={
            isRunning
              ? `Running ${activeToolName} on "${basename(activeTarget)}"...`
              : isFileTool
              ? "Drop or select a local file above and click Start Scan."
              : "Enter a target above and press Enter or Start Scan."
          }
        />
      </div>

      {/* Collapsible Raw Terminal Drawer */}
      <TerminalDrawer
        logs={logs}
        open={terminalOpen}
        onToggle={toggleTerminal}
      />

      {/* Isolated Interactive Auth Terminal (GHunt login) */}
      <InteractiveAuthModal
        open={authModalOpen}
        toolId="ghunt"
        args={["login"]}
        title="GHunt Interactive Auth Terminal"
        hint="Type 1 for GHunt Companion browser extension (port 60067), or 2 to paste base64-encoded cookies, then press Enter."
        onClose={() => setAuthModalOpen(false)}
        onComplete={() => {
          void checkGhuntAuth()
            .then(setGhuntAuth)
            .catch(() => {});
        }}
      />
    </div>
  );
}

function StatusBadge({ status }: { status: string }) {
  if (status === "running") {
    return (
      <span className="inline-flex items-center gap-1.5 px-2 py-0.5 rounded-sm bg-brand/15 text-brand text-[11px] font-medium">
        <Loader2 className="w-3 h-3 animate-spin" />
        Running
      </span>
    );
  }
  if (status === "completed") {
    return (
      <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded-sm bg-brand/15 text-brand text-[11px] font-medium">
        <CheckCircle2 className="w-3 h-3" />
        Completed
      </span>
    );
  }
  if (status === "canceled") {
    return (
      <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded-sm bg-canceled/30 text-muted text-[11px] font-medium">
        <XCircle className="w-3 h-3" />
        Canceled
      </span>
    );
  }
  return (
    <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded-sm bg-high/15 text-high text-[11px] font-medium">
      <AlertCircle className="w-3 h-3" />
      Failed
    </span>
  );
}
