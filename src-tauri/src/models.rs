use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FlagKind {
    Boolean,
    Number,
    String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FlagDefinition {
    pub id: String,
    pub label: String,
    pub flag: String,
    pub kind: FlagKind,
    pub description: String,
    #[serde(default)]
    pub default_value: Option<serde_json::Value>,
    #[serde(default)]
    pub placeholder: Option<String>,
    #[serde(default)]
    pub min: Option<f64>,
    #[serde(default)]
    pub max: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ParserType {
    SherlockLine,
    RegexLine,
    JsonLines,
    CsvLine,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolDefinition {
    pub id: String,
    pub name: String,
    pub description: String,
    pub executable: String,
    #[serde(default)]
    pub default_args: Vec<String>,
    #[serde(default)]
    pub version_args: Vec<String>,
    pub target_placeholder: String,
    pub supported_flags: Vec<FlagDefinition>,
    pub parser_type: ParserType,
    #[serde(default)]
    pub parser_pattern: Option<String>,
    #[serde(default)]
    pub docs_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ScanStatus {
    Running,
    Completed,
    Canceled,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanResult {
    pub id: String,
    pub site: String,
    pub url: String,
    pub status: String,
    #[serde(default)]
    pub metadata: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogEntry {
    pub timestamp: String,
    pub stream: String,
    pub line: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanRecord {
    pub id: String,
    pub tool_id: String,
    pub tool_name: String,
    pub target: String,
    pub args: Vec<String>,
    pub status: ScanStatus,
    pub started_at: String,
    #[serde(default)]
    pub completed_at: Option<String>,
    #[serde(default)]
    pub duration_ms: Option<u64>,
    pub results: Vec<ScanResult>,
    pub logs: Vec<LogEntry>,
    #[serde(default)]
    pub exit_code: Option<i32>,
    #[serde(default)]
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanSummary {
    pub id: String,
    pub tool_id: String,
    pub tool_name: String,
    pub target: String,
    pub status: ScanStatus,
    pub started_at: String,
    pub completed_at: Option<String>,
    pub duration_ms: Option<u64>,
    pub result_count: usize,
    pub error: Option<String>,
}

impl From<&ScanRecord> for ScanSummary {
    fn from(r: &ScanRecord) -> Self {
        Self {
            id: r.id.clone(),
            tool_id: r.tool_id.clone(),
            tool_name: r.tool_name.clone(),
            target: r.target.clone(),
            status: r.status.clone(),
            started_at: r.started_at.clone(),
            completed_at: r.completed_at.clone(),
            duration_ms: r.duration_ms,
            result_count: r.results.len(),
            error: r.error.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanOutputEvent {
    pub scan_id: String,
    pub entry: LogEntry,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanResultEvent {
    pub scan_id: String,
    pub result: ScanResult,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanStatusEvent {
    pub scan_id: String,
    pub status: ScanStatus,
    pub message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanCompleteEvent {
    pub scan_id: String,
    pub status: ScanStatus,
    pub exit_code: Option<i32>,
    pub duration_ms: u64,
    pub result_count: usize,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolTestResult {
    pub success: bool,
    pub command: String,
    pub output: String,
    pub error: Option<String>,
}
