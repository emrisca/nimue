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
  | "social_analyzer_json";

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
  executable: string;
  input_type: InputType;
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
