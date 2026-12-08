import { useEffect } from "react";
import { Sidebar } from "./components/layout/Sidebar";
import { CommandPalette } from "./components/layout/CommandPalette";
import { NewScanView } from "./components/scan/NewScanView";
import { HistoryView } from "./components/history/HistoryView";
import { ToolManagerView } from "./components/manager/ToolManagerView";
import { SettingsView } from "./components/settings/SettingsView";
import { useNimueStore } from "./store/useNimueStore";
import {
  subscribeManagerEvents,
  subscribeScanEvents,
  subscribeUpdaterEvents,
} from "./lib/tauri";

export function App() {
  const {
    activeView,
    setActiveView,
    setCommandPaletteOpen,
    toggleTerminal,
    initialize,
    appendLog,
    appendResult,
    handleStatusEvent,
    handleCompleteEvent,
    appendUpdaterLog,
    handleUpdaterComplete,
    appendManagerLog,
  } = useNimueStore();

  // Initialize state and subscribe to Tauri streaming events
  useEffect(() => {
    void initialize();

    let active = true;
    let unlisteners: (() => void)[] = [];

    void Promise.all([
      subscribeScanEvents({
        onOutput: (ev) => appendLog(ev.scan_id, ev.entry),
        onResult: (ev) => appendResult(ev.scan_id, ev.result),
        onStatus: (ev) => handleStatusEvent(ev.scan_id, ev.status, ev.message),
        onComplete: (ev) =>
          handleCompleteEvent(ev.scan_id, ev.status, ev.duration_ms, ev.error),
      }),
      subscribeUpdaterEvents({
        onOutput: (ev) => appendUpdaterLog(ev.entry),
        onComplete: (ev) => handleUpdaterComplete(ev.tool_id, ev.status),
      }),
      subscribeManagerEvents({
        onOutput: (ev) => appendManagerLog(ev.entry),
        onStatus: () => {},
      }),
    ]).then(([scanFns, updaterFns, managerFns]) => {
      const all = [...scanFns, ...updaterFns, ...managerFns];
      if (active) {
        unlisteners = all;
      } else {
        all.forEach((fn) => fn());
      }
    });

    return () => {
      active = false;
      unlisteners.forEach((fn) => fn());
    };
  }, [
    initialize,
    appendLog,
    appendResult,
    handleStatusEvent,
    handleCompleteEvent,
    appendUpdaterLog,
    handleUpdaterComplete,
    appendManagerLog,
  ]);

  // Global keyboard shortcuts (Linear-style)
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const mod = e.metaKey || e.ctrlKey;
      if (!mod) return;

      if (e.key.toLowerCase() === "k") {
        e.preventDefault();
        setCommandPaletteOpen(!useNimueStore.getState().commandPaletteOpen);
      } else if (e.key === "1") {
        e.preventDefault();
        setActiveView("scan");
      } else if (e.key === "2") {
        e.preventDefault();
        setActiveView("history");
      } else if (e.key === "3") {
        e.preventDefault();
        setActiveView("manager");
      } else if (e.key === "4") {
        e.preventDefault();
        setActiveView("settings");
      } else if (e.key === "`") {
        e.preventDefault();
        toggleTerminal();
      }
    };

    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [setActiveView, setCommandPaletteOpen, toggleTerminal]);

  return (
    <div className="h-screen w-screen flex bg-bg text-white overflow-hidden">
      <Sidebar />
      <main className="flex-1 min-w-0 h-full flex flex-col overflow-hidden">
        {activeView === "scan" && <NewScanView />}
        {activeView === "history" && <HistoryView />}
        {activeView === "manager" && <ToolManagerView />}
        {activeView === "settings" && <SettingsView />}
      </main>
      <CommandPalette />
    </div>
  );
}

export default App;
