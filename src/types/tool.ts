export type FlagKind = "boolean" | "number" | "string" | "select";

export type InputType = "text" | "file";

export type ResultView = "url_table" | "categorized_lists" | "key_value_table";

export type ParserType =
  | "sherlock_line"
  | "regex_line"
  | "json_lines"
  | "csv_line"
  | "exiftool_json"
  | "harvester_json"
  | "user_scanner_json"
  | "maigret_json"
  | "ghosttrack_json"
  | "social_analyzer_json"
  | "subfinder_jsonl"
  | "httpx_jsonl"
  | "naabu_jsonl"
  | "truffle_hog_jsonl"
  | "ytdlp_json"
  | "gallery_dl_line"
  | "ghunt_json";

export type InstallSource = "managed" | "system_path";
export type InstallMethod =
  | "github_release"
  | "pip_venv"
  | "git_repo"
  | "system_only";

export interface ToolInstallSpec {
  method: InstallMethod;
  github_repo?: string | null;
  binary_name?: string | null;
  pip_package?: string | null;
  git_url?: string | null;
}

export interface ManagerToolState {
  tool_id: string;
  installed: boolean;
  source?: InstallSource | null;
  executable_path?: string | null;
  size_bytes: number;
  installed_at?: string | null;
}

export interface ManagerOverview {
  tools_dir: string;
  total_size_bytes: number;
  states: ManagerToolState[];
}

export interface ManagerOutputEvent {
  tool_id: string;
  entry: {
    timestamp: string;
    stream: string;
    line: string;
  };
}

export interface ManagerStatusEvent {
  tool_id: string;
  status: string;
  message?: string | null;
}

export interface GhuntAuthStatus {
  authenticated: boolean;
  creds_path: string;
}

export interface FlagDefinition {
  id: string;
  label: string;
  flag: string;
  kind: FlagKind;
  description: string;
  default_value?: boolean | number | string | null;
  placeholder?: string | null;
  min?: number | null;
  max?: number | null;
  options?: string[] | null;
}

export type TrackMode = "release" | "commit";

export type UpdateStrategyKind =
  | "pip_package"
  | "pip_git"
  | "git_pull"
  | "custom_cmd";

export interface ToolUpdaterConfig {
  repo: string;
  track_mode: TrackMode;
  version_cmd?: string | null;
  version_regex: string;
  update_strategy: UpdateStrategyKind;
  package_name?: string | null;
  repo_dir?: string | null;
  custom_cmd?: string | null;
}

export interface ToolDefinition {
  id: string;
  name: string;
  description: string;
  category?: string;
  executable: string;
  input_type: InputType;
  multiline_input?: boolean;
  result_view: ResultView;
  target_flag?: string | null;
  output_file_flag?: string | null;
  output_file_name?: string | null;
  output_dir_flag?: string | null;
  default_args: string[];
  version_args: string[];
  target_placeholder: string;
  supported_flags: FlagDefinition[];
  parser_type: ParserType;
  parser_pattern?: string | null;
  docs_url?: string | null;
  updater?: ToolUpdaterConfig | null;
  install_spec?: ToolInstallSpec | null;
}

export interface ToolTestResult {
  success: boolean;
  command: string;
  output: string;
  error?: string | null;
}

export interface ToolUpdateStatus {
  tool_id: string;
  local_version?: string | null;
  remote_version?: string | null;
  remote_url?: string | null;
  published_at?: string | null;
  update_available: boolean;
  checked_at: string;
  from_cache: boolean;
  error?: string | null;
}

export interface UpdaterSettings {
  github_token?: string | null;
  check_on_startup: boolean;
  last_startup_check?: string | null;
}

export interface UpdaterOutputEvent {
  tool_id: string;
  entry: {
    timestamp: string;
    stream: string;
    line: string;
  };
}

export interface UpdaterCompleteEvent {
  tool_id: string;
  success: boolean;
  status: ToolUpdateStatus;
  error?: string | null;
}
