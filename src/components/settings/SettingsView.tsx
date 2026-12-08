import { useEffect, useState } from "react";
import {
  CheckCircle2,
  FolderOpen,
  Loader2,
  RotateCcw,
  Save,
  Terminal,
  XCircle,
} from "lucide-react";
import { useNimueStore } from "../../store/useNimueStore";
import type { ToolDefinition, ToolTestResult } from "../../types/tool";
import { pickExecutableFile, testToolConnection } from "../../lib/tauri";

export function SettingsView() {
  const { tools, appDataPath, saveToolConfig, resetToolConfigs } =
    useNimueStore();

  const [drafts, setDrafts] = useState<Record<string, ToolDefinition>>({});
  const [testingId, setTestingId] = useState<string | null>(null);
  const [testResults, setTestResults] = useState<
    Record<string, ToolTestResult>
  >({});
  const [savedId, setSavedId] = useState<string | null>(null);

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

  return (
    <div className="flex-1 min-w-0 h-full flex flex-col bg-bg overflow-hidden">
      <header className="h-12 px-6 flex items-center justify-between border-b border-border shrink-0">
        <div className="flex items-center gap-3">
          <h1 className="text-[16px] font-semibold tracking-tight text-white">
            Tools & Settings
          </h1>
          <span className="text-[12px] text-muted">
            Configure local executables, Python venvs, and verify CLI connections
          </span>
        </div>

        <button
          type="button"
          onClick={() => void resetToolConfigs()}
          className="h-7 px-2.5 rounded-md border border-border text-[12px] text-muted hover:text-white hover:bg-white/[0.04] flex items-center gap-1.5 transition-colors duration-150"
        >
          <RotateCcw className="w-3.5 h-3.5" />
          <span>Reset Defaults</span>
        </button>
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
            JSON. To register additional CLI tools (such as Maigret or Holehe),
            edit <code className="font-mono text-white/80">tools.json</code> in
            your app data directory or see{" "}
            <code className="font-mono text-white/80">docs/ADDING_TOOLS.md</code>.
          </p>
          {appDataPath && (
            <div className="px-2.5 py-1.5 rounded-md bg-bg border border-border font-mono text-[12px] text-muted break-all">
              {appDataPath}
            </div>
          )}
        </section>
      </div>
    </div>
  );
}
