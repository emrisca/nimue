export type FlagKind = "boolean" | "number" | "string";

export type ParserType = "sherlock_line" | "regex_line" | "json_lines" | "csv_line";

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
}

export interface ToolDefinition {
  id: string;
  name: string;
  description: string;
  executable: string;
  default_args: string[];
  version_args: string[];
  target_placeholder: string;
  supported_flags: FlagDefinition[];
  parser_type: ParserType;
  parser_pattern?: string | null;
  docs_url?: string | null;
}

export interface ToolTestResult {
  success: boolean;
  command: string;
  output: string;
  error?: string | null;
}
