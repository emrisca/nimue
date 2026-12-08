import { useEffect, useRef, useState } from "react";
import { CornerDownLeft, RotateCcw, Terminal, X } from "lucide-react";
import {
  sendInteractiveInput,
  startInteractiveCommand,
  stopInteractiveCommand,
  subscribeInteractiveEvents,
} from "../../lib/tauri";

interface InteractiveAuthModalProps {
  open: boolean;
  toolId: string;
  args: string[];
  title: string;
  hint?: string;
  onClose: () => void;
  onComplete?: () => void;
}

interface OutputChunk {
  id: number;
  stream: string;
  text: string;
}

export function InteractiveAuthModal({
  open,
  toolId,
  args,
  title,
  hint,
  onClose,
  onComplete,
}: InteractiveAuthModalProps) {
  const [sessionId, setSessionId] = useState<string | null>(null);
  const [running, setRunning] = useState(false);
  const [exitCode, setExitCode] = useState<number | null>(null);
  const [chunks, setChunks] = useState<OutputChunk[]>([]);
  const [input, setInput] = useState("");
  const [error, setError] = useState<string | null>(null);

  const sessionIdRef = useRef<string | null>(null);
  const nextIdRef = useRef(1);
  const bottomRef = useRef<HTMLDivElement>(null);
  const inputRef = useRef<HTMLInputElement>(null);

  const appendChunk = (stream: string, text: string) => {
    setChunks((prev) => [
      ...prev,
      { id: nextIdRef.current++, stream, text },
    ]);
  };

  const launch = async () => {
    // Stop any previous session first
    if (sessionIdRef.current) {
      await stopInteractiveCommand(sessionIdRef.current).catch(() => {});
      sessionIdRef.current = null;
      setSessionId(null);
    }
    setChunks([]);
    setExitCode(null);
    setError(null);
    setRunning(true);

    try {
      const sid = await startInteractiveCommand(toolId, args);
      sessionIdRef.current = sid;
      setSessionId(sid);
      requestAnimationFrame(() => inputRef.current?.focus());
    } catch (err) {
      setRunning(false);
      setError(String(err));
    }
  };

  useEffect(() => {
    if (!open) return;

    let active = true;
    let unlisteners: (() => void)[] = [];

    void subscribeInteractiveEvents({
      onOutput: (ev) => {
        if (!active) return;
        if (sessionIdRef.current && ev.session_id !== sessionIdRef.current) {
          return;
        }
        appendChunk(ev.stream, ev.text);
      },
      onExit: (ev) => {
        if (!active) return;
        if (sessionIdRef.current && ev.session_id !== sessionIdRef.current) {
          return;
        }
        setRunning(false);
        setExitCode(ev.exit_code);
        sessionIdRef.current = null;
        setSessionId(null);
        onComplete?.();
      },
    }).then((fns) => {
      if (active) {
        unlisteners = fns;
        void launch();
      } else {
        fns.forEach((fn) => fn());
      }
    });

    return () => {
      active = false;
      unlisteners.forEach((fn) => fn());
      if (sessionIdRef.current) {
        void stopInteractiveCommand(sessionIdRef.current).catch(() => {});
        sessionIdRef.current = null;
      }
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open, toolId]);

  useEffect(() => {
    bottomRef.current?.scrollIntoView({ behavior: "instant" });
  }, [chunks.length]);

  if (!open) return null;

  const handleSend = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!sessionId || !running) return;
    const toSend = input;
    setInput("");
    appendChunk("input", `${toSend}\n`);
    try {
      await sendInteractiveInput(sessionId, toSend);
    } catch (err) {
      setError(String(err));
    }
    inputRef.current?.focus();
  };

  const handleClose = async () => {
    if (sessionIdRef.current) {
      await stopInteractiveCommand(sessionIdRef.current).catch(() => {});
      sessionIdRef.current = null;
    }
    onComplete?.();
    onClose();
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/70"
      onClick={() => void handleClose()}
    >
      <div
        className="w-[680px] max-w-[94vw] bg-sidebar border border-border-strong rounded-lg shadow-modal overflow-hidden flex flex-col"
        onClick={(e) => e.stopPropagation()}
      >
        {/* Header */}
        <div className="h-11 px-4 flex items-center justify-between border-b border-border shrink-0">
          <div className="flex items-center gap-2">
            <Terminal className="w-4 h-4 text-brand" />
            <h2 className="text-[14px] font-semibold text-white">{title}</h2>
            <span
              className={`px-1.5 py-0.5 rounded-sm font-mono text-[10px] ${
                running
                  ? "bg-brand/15 text-brand"
                  : exitCode === 0
                  ? "bg-found/15 text-found"
                  : "bg-canceled/30 text-muted"
              }`}
            >
              {running
                ? "Running"
                : exitCode === 0
                ? "Exited (0)"
                : exitCode !== null
                ? `Exited (${exitCode})`
                : "Stopped"}
            </span>
          </div>

          <div className="flex items-center gap-1.5">
            <button
              type="button"
              onClick={() => void launch()}
              title="Restart session"
              className="h-7 px-2 rounded-md border border-border text-[11px] text-muted hover:text-white hover:bg-white/[0.04] flex items-center gap-1"
            >
              <RotateCcw className="w-3 h-3" />
              <span>Restart</span>
            </button>
            <button
              type="button"
              onClick={() => void handleClose()}
              className="p-1 rounded-sm text-muted hover:text-white hover:bg-white/[0.04]"
            >
              <X className="w-4 h-4" />
            </button>
          </div>
        </div>

        {/* Isolated Terminal Output */}
        <div
          onClick={() => inputRef.current?.focus()}
          className="h-[340px] overflow-y-auto px-4 py-3 bg-[#050506] font-mono text-[13px] leading-[1.55] select-text cursor-text"
        >
          {chunks.length === 0 && !error && (
            <div className="text-muted text-[12px]">
              Starting interactive session...
            </div>
          )}
          <pre className="whitespace-pre-wrap break-words m-0 font-mono">
            {chunks.map((c) => (
              <span
                key={c.id}
                className={
                  c.stream === "stderr"
                    ? "text-high"
                    : c.stream === "input"
                    ? "text-brand"
                    : c.stream === "system"
                    ? "text-muted"
                    : "text-white/90"
                }
              >
                {c.text}
              </span>
            ))}
          </pre>
          {error && (
            <div className="mt-2 text-high text-[12px]">{error}</div>
          )}
          <div ref={bottomRef} />
        </div>

        {/* Typable Stdin Bar */}
        <form
          onSubmit={handleSend}
          className="px-3 py-2.5 border-t border-border bg-sidebar space-y-1.5"
        >
          <div className="flex items-center gap-2">
            <span className="font-mono text-[13px] text-brand select-none">
              &gt;
            </span>
            <input
              ref={inputRef}
              type="text"
              value={input}
              disabled={!running}
              onChange={(e) => setInput(e.target.value)}
              placeholder={
                running
                  ? "Type response or paste cookies and press Enter..."
                  : "Session ended — click Restart or Close"
              }
              className="flex-1 h-8 px-2.5 rounded-md bg-bg border border-border font-mono text-[13px] text-white placeholder:text-muted/60 outline-none focus:border-brand disabled:opacity-50"
            />
            <button
              type="submit"
              disabled={!running}
              className="h-8 px-3 rounded-md bg-brand hover:bg-brand-hover disabled:opacity-40 text-[12px] font-medium text-white flex items-center gap-1.5 transition-colors duration-150"
            >
              <span>Send</span>
              <CornerDownLeft className="w-3.5 h-3.5" />
            </button>
          </div>
          {hint && <p className="text-[11px] text-muted px-4">{hint}</p>}
        </form>
      </div>
    </div>
  );
}
