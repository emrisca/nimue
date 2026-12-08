import type { ResultView } from "./tool";

export type ScanStatus = "running" | "completed" | "canceled" | "failed";

export interface MaigretProfileMetadata {
  ids: Record<string, string>;
  links?: string[];
  discovered_usernames?: string[];
  http_status?: number | null;
  rank?: number | null;
}

export interface ScanResult {
  id: string;
  site: string;
  url: string;
  status: string;
  category?: string | null;
  tags?: string[];
  confidence?: number | null;
  metadata?: string | null;
}

export interface LogEntry {
  timestamp: string;
  stream: "stdout" | "stderr" | string;
  line: string;
}

export interface ScanRecord {
  id: string;
  tool_id: string;
  tool_name: string;
  result_view: ResultView;
  target: string;
  args: string[];
  status: ScanStatus;
  started_at: string;
  completed_at?: string | null;
  duration_ms?: number | null;
  results: ScanResult[];
  logs: LogEntry[];
  exit_code?: number | null;
  error?: string | null;
}

export interface ScanSummary {
  id: string;
  tool_id: string;
  tool_name: string;
  result_view: ResultView;
  target: string;
  status: ScanStatus;
  started_at: string;
  completed_at?: string | null;
  duration_ms?: number | null;
  result_count: number;
  error?: string | null;
}

export interface ScanOutputEvent {
  scan_id: string;
  entry: LogEntry;
}

export interface ScanResultEvent {
  scan_id: string;
  result: ScanResult;
}

export interface ScanStatusEvent {
  scan_id: string;
  status: ScanStatus;
  message?: string | null;
}

export interface ScanCompleteEvent {
  scan_id: string;
  status: ScanStatus;
  exit_code?: number | null;
  duration_ms: number;
  result_count: number;
  error?: string | null;
}
