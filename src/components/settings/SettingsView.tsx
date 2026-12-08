import { useEffect, useState } from "react";
import {
  CheckCircle2,
  FolderOpen,
  Loader2,
  Plus,
  RotateCcw,
  Save,
  Terminal,
  Trash2,
  X,
  XCircle,
} from "lucide-react";
import { useNimueStore } from "../../store/useNimueStore";
import type {
  InputType,
  ParserType,
  ResultView,
  ToolDefinition,
  ToolTestResult,
} from "../../types/tool";
import { pickExecutableFile, testToolConnection } from "../../lib/tauri";

const TOOL_PRESETS: Record<string, ToolDefinition> = {
  maigret: {
    id: "maigret",
    name: "Maigret",
    description: "Collect a dossier on a person by username across 3000+ sites.",
    executable: "maigret",
    input_type: "text",
    result_view: "url_table",
    default_args: ["--no-progressbar"],
    version_args: ["--version"],
    target_placeholder: "Enter username (e.g. johndoe)",
    supported_flags: [
      {
        id: "timeout",
        label: "Timeout (s)",
        flag: "--timeout",
        kind: "number",
        description: "Time in seconds to wait for response.",
        default_value: 10,
        placeholder: "10",
        min: 1,
        max: 120,
      },
      {
        id: "top_sites",
        label: "Top Sites Limit",
        flag: "--top-sites",
        kind: "number",
        description: "Count of top sites to check.",
        default_value: 500,
        placeholder: "500",
        min: 10,
        max: 3000,
      },
      {
        id: "all_sites",
        label: "Check All Sites",
        flag: "-a",
        kind: "boolean",
        description: "Use all sites for scan.",
        default_value: false,
      },
    ],
    parser_type: "sherlock_line",
    docs_url: "https://github.com/soxoj/maigret",
  },
  holehe: {
    id: "holehe",
    name: "Holehe",
    description: "Check if an email address is attached to accounts on 120+ sites.",
    executable: "holehe",
    input_type: "text",
    result_view: "url_table",
    default_args: ["--only-used", "--no-color"],
    version_args: ["--help"],
    target_placeholder: "Enter email (e.g. user@example.com)",
    supported_flags: [
      {
        id: "timeout",
        label: "Timeout (s)",
        flag: "-T",
        kind: "number",
        description: "Max request timeout in seconds.",
        default_value: 10,
        placeholder: "10",
        min: 1,
        max: 60,
      },
    ],
    parser_type: "regex_line",
    parser_pattern: "^\\[\\+\\]\\s+(?P<site>\\S+)",
    docs_url: "https://github.com/megadose/holehe",
  },
};

export function SettingsView() {
  const {
    tools,
    appDataPath,
    saveToolConfig,
    removeToolConfig,
    resetToolConfigs,
  } = useNimueStore();

  const [drafts, setDrafts] = useState<Record<string, ToolDefinition>>({});
  const [testingId, setTestingId] = useState<string | null>(null);
  const [testResults, setTestResults] = useState<
    Record<string, ToolTestResult>
  >({});
  const [savedId, setSavedId] = useState<string | null>(null);
  const [addModalOpen, setAddModalOpen] = useState(false);

  // Add tool modal form state
  const [newId, setNewId] = useState("");
  const [newName, setNewName] = useState("");
  const [newDesc, setNewDesc] = useState("");
  const [newExe, setNewExe] = useState("");
  const [newDefaultArgs, setNewDefaultArgs] = useState("");
  const [newInputType, setNewInputType] = useState<InputType>("text");
  const [newResultView, setNewResultView] = useState<ResultView>("url_table");
  const [newParser, setNewParser] = useState<ParserType>("sherlock_line");
  const [newPattern, setNewPattern] = useState("");

  useEffect(() => {
    const next: Record<string, ToolDefinition> = {};
    for (const t of tools) {
      next[t.id] = { ...t };
    }
    setDrafts(next);
  }, [tools]);

  const handleFieldChange = (
    toolId: string,
    patch: Partial<ToolDefinition>
  ) => {
    setDrafts((prev) => ({
      ...prev,
      [toolId]: { ...prev[toolId], ...patch },
    }));
  };

  const handlePickExecutable = async (toolId: string) => {
    const picked = await pickExecutableFile();
    if (picked) {
      handleFieldChange(toolId, { executable: picked });
    }
  };

  const handleSave = async (toolId: string) => {
    const draft = drafts[toolId];
    if (!draft) return;
    await saveToolConfig(draft);
    setSavedId(toolId);
    setTimeout(() => setSavedId((cur) => (cur === toolId ? null : cur)), 1800);
  };

  const handleTest = async (toolId: string) => {
    const draft = drafts[toolId];
    if (!draft) return;
    setTestingId(toolId);
    try {
      const res = await testToolConnection(toolId, draft.executable);
      setTestResults((prev) => ({ ...prev, [toolId]: res }));
    } catch (err) {
      setTestResults((prev) => ({
        ...prev,
        [toolId]: {
          success: false,
          command: draft.executable,
          output: "",
          error: String(err),
        },
      }));
    } finally {
      setTestingId(null);
    }
  };

  const handleAddPreset = async (presetKey: string) => {
    const preset = TOOL_PRESETS[presetKey];
    if (!preset) return;
    await saveToolConfig(preset);
    setAddModalOpen(false);
  };

  const handleAddCustomTool = async (e: React.FormEvent) => {
    e.preventDefault();
    const id = newId.trim().toLowerCase().replace(/[^a-z0-9_-]/g, "");
    if (!id || !newName.trim() || !newExe.trim()) return;

    await saveToolConfig({
      id,
      name: newName.trim(),
      description: newDesc.trim() || "Custom OSINT CLI tool",
      executable: newExe.trim(),
      input_type: newInputType,
      result_view: newResultView,
      default_args: newDefaultArgs
        .split(/\s+/)
        .filter((s) => s.length > 0),
      version_args: ["--version"],
      target_placeholder:
        newInputType === "file"
          ? "Drop file(s) here or click Browse File"
          : "Enter target identifier...",
      supported_flags: [],
      parser_type: newParser,
      parser_pattern: newParser === "regex_line" ? newPattern.trim() || null : null,
    });

    setNewId("");
    setNewName("");
    setNewDesc("");
    setNewExe("");
    setNewDefaultArgs("");
    setNewInputType("text");
    setNewResultView("url_table");
    setNewParser("sherlock_line");
    setNewPattern("");
    setAddModalOpen(false);
  };

  return (
    <div className="flex-1 min-w-0 h-full flex flex-col bg-bg overflow-hidden">
      <header
        data-tauri-drag-region
        className="h-11 px-6 flex items-center justify-between border-b border-border shrink-0 select-none"
      >
        <div data-tauri-drag-region className="flex items-center gap-3 min-w-0">
          <h1
            data-tauri-drag-region
            className="text-[15px] font-semibold tracking-tight text-white shrink-0"
          >
            Tools & Settings
          </h1>
          <span
            data-tauri-drag-region
            className="text-[12px] text-muted truncate"
          >
            Configure local executables, Python venvs, and verify CLI connections
          </span>
        </div>

        <div className="flex items-center gap-2 shrink-0">
          <button
            type="button"
            onClick={() => setAddModalOpen(true)}
            className="h-7 px-2.5 rounded-md bg-brand hover:bg-brand-hover text-[12px] font-medium text-white flex items-center gap-1.5 transition-colors duration-150"
          >
            <Plus className="w-3.5 h-3.5" />
            <span>Add Tool</span>
          </button>

          <button
            type="button"
            onClick={() => void resetToolConfigs()}
            className="h-7 px-2.5 rounded-md border border-border text-[12px] text-muted hover:text-white hover:bg-white/[0.04] flex items-center gap-1.5 transition-colors duration-150"
          >
            <RotateCcw className="w-3.5 h-3.5" />
            <span>Reset Defaults</span>
          </button>
        </div>
      </header>

      <div className="flex-1 overflow-y-auto px-6 py-4 space-y-4">
        {/* Tool cards */}
        {tools.map((tool) => {
          const draft = drafts[tool.id] ?? tool;
          const testRes = testResults[tool.id];
          const isTesting = testingId === tool.id;

          return (
            <section
              key={tool.id}
              className="p-4 rounded-md bg-sidebar border border-border space-y-3"
            >
              <div className="flex items-start justify-between gap-4">
                <div>
                  <div className="flex items-center gap-2">
                    <h2 className="text-[15px] font-semibold text-white">
                      {tool.name}
                    </h2>
                    <span className="font-mono text-[11px] px-1.5 py-0.5 rounded-sm bg-white/[0.05] text-muted">
                      {tool.id}
                    </span>
                    <span className="font-mono text-[11px] px-1.5 py-0.5 rounded-sm bg-white/[0.05] text-muted">
                      input: {tool.input_type}
                    </span>
                    <span className="font-mono text-[11px] px-1.5 py-0.5 rounded-sm bg-white/[0.05] text-muted">
                      view: {tool.result_view}
                    </span>
                    <span className="font-mono text-[11px] px-1.5 py-0.5 rounded-sm bg-white/[0.05] text-muted">
                      parser: {tool.parser_type}
                    </span>
                  </div>
                  <p className="text-[13px] text-muted mt-0.5">
                    {tool.description}
                  </p>
                </div>

                <div className="flex items-center gap-2 shrink-0">
                  <button
                    type="button"
                    disabled={isTesting}
                    onClick={() => void handleTest(tool.id)}
                    className="h-8 px-3 rounded-md border border-border text-[12px] font-medium text-white hover:bg-white/[0.04] disabled:opacity-50 flex items-center gap-1.5 transition-colors duration-150"
                  >
                    {isTesting ? (
                      <Loader2 className="w-3.5 h-3.5 animate-spin" />
                    ) : (
                      <Terminal className="w-3.5 h-3.5 text-brand" />
                    )}
                    <span>Test Connection</span>
                  </button>

                  <button
                    type="button"
                    onClick={() => void handleSave(tool.id)}
                    className="h-8 px-3 rounded-md bg-brand hover:bg-brand-hover text-[12px] font-medium text-white flex items-center gap-1.5 transition-colors duration-150"
                  >
                    <Save className="w-3.5 h-3.5" />
                    <span>{savedId === tool.id ? "Saved" : "Save"}</span>
                  </button>

                  {tools.length > 1 && (
                    <button
                      type="button"
                      onClick={() => void removeToolConfig(tool.id)}
                      title={`Remove ${tool.name}`}
                      className="h-8 w-8 rounded-md border border-border flex items-center justify-center text-muted hover:text-high hover:bg-white/[0.04] transition-colors duration-150"
                    >
                      <Trash2 className="w-3.5 h-3.5" />
                    </button>
                  )}
                </div>
              </div>

              {/* Executable path */}
              <div className="space-y-1">
                <label className="block text-[12px] font-medium text-white">
                  Executable Path or Command
                </label>
                <div className="flex items-center gap-2">
                  <input
                    type="text"
                    value={draft.executable}
                    onChange={(e) =>
                      handleFieldChange(tool.id, { executable: e.target.value })
                    }
                    placeholder="sherlock | /path/to/venv/bin/sherlock | python3 -m sherlock"
                    className="flex-1 h-8 px-2.5 rounded-md bg-bg border border-border font-mono text-[13px] text-white placeholder:text-muted/60 outline-none focus:border-brand transition-colors duration-150"
                  />
                  <button
                    type="button"
                    onClick={() => void handlePickExecutable(tool.id)}
                    className="h-8 px-2.5 rounded-md border border-border text-[12px] text-muted hover:text-white hover:bg-white/[0.04] flex items-center gap-1.5 transition-colors duration-150"
                  >
                    <FolderOpen className="w-3.5 h-3.5" />
                    <span>Browse</span>
                  </button>
                </div>
                <p className="text-[11px] text-muted">
                  Supports a binary on PATH, an absolute venv binary path, or a
                  module invocation like{" "}
                  <code className="font-mono text-white/80">
                    /path/to/venv/bin/python -m sherlock
                  </code>
                  .
                </p>
              </div>

              {/* Default args */}
              <div className="space-y-1">
                <label className="block text-[12px] font-medium text-white">
                  Default Arguments (space-separated)
                </label>
                <input
                  type="text"
                  value={draft.default_args.join(" ")}
                  onChange={(e) =>
                    handleFieldChange(tool.id, {
                      default_args: e.target.value
                        .split(/\s+/)
                        .filter((s) => s.length > 0),
                    })
                  }
                  className="w-full h-8 px-2.5 rounded-md bg-bg border border-border font-mono text-[13px] text-white outline-none focus:border-brand transition-colors duration-150"
                />
              </div>

              {/* Test connection output */}
              {testRes && (
                <div
                  className={`p-3 rounded-md border font-mono text-[12px] space-y-1 ${
                    testRes.success
                      ? "bg-brand/10 border-brand/30 text-white"
                      : "bg-high/10 border-high/30 text-high"
                  }`}
                >
                  <div className="flex items-center gap-2 font-sans text-[12px] font-medium">
                    {testRes.success ? (
                      <CheckCircle2 className="w-4 h-4 text-brand" />
                    ) : (
                      <XCircle className="w-4 h-4 text-high" />
                    )}
                    <span>
                      {testRes.success
                        ? "Executable verified"
                        : testRes.error || "Verification failed"}
                    </span>
                  </div>
                  <div className="text-muted text-[11px]">
                    $ {testRes.command}
                  </div>
                  {testRes.output && (
                    <pre className="whitespace-pre-wrap break-all text-white/90 pt-1">
                      {testRes.output}
                    </pre>
                  )}
                </div>
              )}
            </section>
          );
        })}

        {/* Local Storage Info */}
        <section className="p-4 rounded-md bg-sidebar border border-border space-y-2">
          <h2 className="text-[14px] font-semibold text-white">
            Local Storage & Tool Registry
          </h2>
          <p className="text-[13px] text-muted">
            Nimue stores scan history and custom tool definitions locally as
            JSON. You can add tools above or edit{" "}
            <code className="font-mono text-white/80">tools.json</code> directly
            in your app data directory (see{" "}
            <code className="font-mono text-white/80">docs/ADDING_TOOLS.md</code>
            ).
          </p>
          {appDataPath && (
            <div className="px-2.5 py-1.5 rounded-md bg-bg border border-border font-mono text-[12px] text-muted break-all">
              {appDataPath}
            </div>
          )}
        </section>
      </div>

      {/* Add Tool Modal */}
      {addModalOpen && (
        <div
          className="fixed inset-0 z-50 flex items-center justify-center bg-black/60"
          onClick={() => setAddModalOpen(false)}
        >
          <div
            className="w-[480px] max-w-[92vw] bg-sidebar border border-border-strong rounded-lg shadow-modal overflow-hidden"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="h-11 px-4 flex items-center justify-between border-b border-border">
              <h2 className="text-[14px] font-semibold text-white">
                Register OSINT CLI Tool
              </h2>
              <button
                type="button"
                onClick={() => setAddModalOpen(false)}
                className="p-1 rounded-sm text-muted hover:text-white hover:bg-white/[0.04]"
              >
                <X className="w-4 h-4" />
              </button>
            </div>

            <div className="p-4 space-y-4">
              {/* Quick Presets */}
              <div className="space-y-1.5">
                <span className="text-[11px] font-medium uppercase tracking-wider text-muted">
                  Quick Presets
                </span>
                <div className="grid grid-cols-2 gap-2">
                  {Object.entries(TOOL_PRESETS).map(([key, preset]) => (
                    <button
                      key={key}
                      type="button"
                      onClick={() => void handleAddPreset(key)}
                      className="p-2.5 rounded-md bg-bg border border-border hover:border-brand text-left transition-colors duration-150"
                    >
                      <div className="text-[13px] font-medium text-white">
                        + {preset.name}
                      </div>
                      <div className="text-[11px] text-muted truncate mt-0.5">
                        {preset.description}
                      </div>
                    </button>
                  ))}
                </div>
              </div>

              <div className="border-t border-border pt-3">
                <span className="text-[11px] font-medium uppercase tracking-wider text-muted">
                  Custom CLI Tool
                </span>
                <form onSubmit={handleAddCustomTool} className="mt-2 space-y-2.5">
                  <div className="grid grid-cols-2 gap-2">
                    <input
                      type="text"
                      required
                      value={newId}
                      onChange={(e) => setNewId(e.target.value)}
                      placeholder="id (e.g. social-analyzer)"
                      className="h-8 px-2.5 rounded-md bg-bg border border-border font-mono text-[12px] text-white placeholder:text-muted/60 outline-none focus:border-brand"
                    />
                    <input
                      type="text"
                      required
                      value={newName}
                      onChange={(e) => setNewName(e.target.value)}
                      placeholder="Display Name"
                      className="h-8 px-2.5 rounded-md bg-bg border border-border text-[13px] text-white placeholder:text-muted/60 outline-none focus:border-brand"
                    />
                  </div>
                  <input
                    type="text"
                    required
                    value={newExe}
                    onChange={(e) => setNewExe(e.target.value)}
                    placeholder="Executable (e.g. maigret or python3 -m tool)"
                    className="w-full h-8 px-2.5 rounded-md bg-bg border border-border font-mono text-[12px] text-white placeholder:text-muted/60 outline-none focus:border-brand"
                  />
                  <input
                    type="text"
                    value={newDefaultArgs}
                    onChange={(e) => setNewDefaultArgs(e.target.value)}
                    placeholder="Default args (optional, space-separated)"
                    className="w-full h-8 px-2.5 rounded-md bg-bg border border-border font-mono text-[12px] text-white placeholder:text-muted/60 outline-none focus:border-brand"
                  />
                  <input
                    type="text"
                    value={newDesc}
                    onChange={(e) => setNewDesc(e.target.value)}
                    placeholder="Short description"
                    className="w-full h-8 px-2.5 rounded-md bg-bg border border-border text-[13px] text-white placeholder:text-muted/60 outline-none focus:border-brand"
                  />
                  <div className="grid grid-cols-2 gap-2">
                    <select
                      value={newInputType}
                      onChange={(e) => setNewInputType(e.target.value as InputType)}
                      className="h-8 px-2 rounded-md bg-bg border border-border text-[12px] text-white outline-none focus:border-brand"
                    >
                      <option value="text">input: text (username/domain/email)</option>
                      <option value="file">input: file (drag & drop)</option>
                    </select>
                    <select
                      value={newResultView}
                      onChange={(e) => setNewResultView(e.target.value as ResultView)}
                      className="h-8 px-2 rounded-md bg-bg border border-border text-[12px] text-white outline-none focus:border-brand"
                    >
                      <option value="url_table">view: url_table</option>
                      <option value="categorized_lists">view: categorized_lists</option>
                      <option value="key_value_table">view: key_value_table</option>
                    </select>
                  </div>
                  <div className="grid grid-cols-2 gap-2">
                    <select
                      value={newParser}
                      onChange={(e) => setNewParser(e.target.value as ParserType)}
                      className="h-8 px-2 rounded-md bg-bg border border-border text-[12px] text-white outline-none focus:border-brand"
                    >
                      <option value="sherlock_line">sherlock_line ([+] Site: URL)</option>
                      <option value="exiftool_json">exiftool_json (ExifTool -j -G)</option>
                      <option value="harvester_json">harvester_json (theHarvester JSON)</option>
                      <option value="user_scanner_json">user_scanner_json (User Scanner JSON)</option>
                      <option value="regex_line">regex_line (custom regex)</option>
                      <option value="json_lines">json_lines</option>
                      <option value="csv_line">csv_line</option>
                    </select>
                    {newParser === "regex_line" && (
                      <input
                        type="text"
                        value={newPattern}
                        onChange={(e) => setNewPattern(e.target.value)}
                        placeholder="(?P<site>...) (?P<url>...)"
                        className="h-8 px-2.5 rounded-md bg-bg border border-border font-mono text-[12px] text-white placeholder:text-muted/60 outline-none focus:border-brand"
                      />
                    )}
                  </div>
                  <div className="flex justify-end gap-2 pt-2">
                    <button
                      type="button"
                      onClick={() => setAddModalOpen(false)}
                      className="h-8 px-3 rounded-md border border-border text-[12px] text-muted hover:text-white"
                    >
                      Cancel
                    </button>
                    <button
                      type="submit"
                      className="h-8 px-3 rounded-md bg-brand hover:bg-brand-hover text-[12px] font-medium text-white"
                    >
                      Save Tool
                    </button>
                  </div>
                </form>
              </div>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
