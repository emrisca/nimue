use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FlagKind {
    Boolean,
    Number,
    String,
    Select,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum InputType {
    #[default]
    Text,
    File,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum ResultView {
    #[default]
    UrlTable,
    CategorizedLists,
    KeyValueTable,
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
    #[serde(default)]
    pub options: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ParserType {
    SherlockLine,
    RegexLine,
    JsonLines,
    CsvLine,
    ExiftoolJson,
    HarvesterJson,
    UserScannerJson,
    MaigretJson,
    GhosttrackJson,
    SocialAnalyzerJson,
    SubfinderJsonl,
    HttpxJsonl,
    NaabuJsonl,
    TruffleHogJsonl,
    YtdlpJson,
    GalleryDlLine,
    GhuntJson,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum InstallSource {
    Managed,
    SystemPath,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum InstallMethod {
    GithubRelease,
    PipVenv,
    GitRepo,
    SystemOnly,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolInstallSpec {
    pub method: InstallMethod,
    #[serde(default)]
    pub github_repo: Option<String>,
    #[serde(default)]
    pub binary_name: Option<String>,
    #[serde(default)]
    pub pip_package: Option<String>,
    #[serde(default)]
    pub git_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstalledToolEntry {
    pub tool_id: String,
    pub source: InstallSource,
    pub executable_path: String,
    #[serde(default)]
    pub version: Option<String>,
    pub size_bytes: u64,
    pub installed_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ToolManifest {
    pub entries: std::collections::HashMap<String, InstalledToolEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManagerToolState {
    pub tool_id: String,
    pub installed: bool,
    pub source: Option<InstallSource>,
    pub executable_path: Option<String>,
    pub size_bytes: u64,
    pub installed_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManagerOverview {
    pub tools_dir: String,
    pub total_size_bytes: u64,
    pub states: Vec<ManagerToolState>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManagerOutputEvent {
    pub tool_id: String,
    pub entry: LogEntry,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManagerStatusEvent {
    pub tool_id: String,
    pub status: String,
    pub message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GhuntAuthStatus {
    pub authenticated: bool,
    pub creds_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TrackMode {
    Release,
    Commit,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum UpdateStrategyKind {
    PipPackage,
    PipGit,
    GitPull,
    CustomCmd,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolUpdaterConfig {
    pub repo: String,
    pub track_mode: TrackMode,
    #[serde(default)]
    pub version_cmd: Option<String>,
    #[serde(default = "default_version_regex")]
    pub version_regex: String,
    pub update_strategy: UpdateStrategyKind,
    #[serde(default)]
    pub package_name: Option<String>,
    #[serde(default)]
    pub repo_dir: Option<String>,
    #[serde(default)]
    pub custom_cmd: Option<String>,
}

fn default_version_regex() -> String {
    r"(\d+\.\d+(?:\.\d+)*)".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolDefinition {
    pub id: String,
    pub name: String,
    pub description: String,
    #[serde(default = "default_tool_category")]
    pub category: String,
    pub executable: String,
    #[serde(default)]
    pub input_type: InputType,
    #[serde(default)]
    pub multiline_input: bool,
    #[serde(default)]
    pub result_view: ResultView,
    #[serde(default)]
    pub target_flag: Option<String>,
    #[serde(default)]
    pub output_file_flag: Option<String>,
    #[serde(default)]
    pub output_file_name: Option<String>,
    #[serde(default)]
    pub output_dir_flag: Option<String>,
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
    #[serde(default)]
    pub updater: Option<ToolUpdaterConfig>,
    #[serde(default)]
    pub install_spec: Option<ToolInstallSpec>,
}

fn default_tool_category() -> String {
    "General".to_string()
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
    pub category: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub confidence: Option<f64>,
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
    #[serde(default)]
    pub result_view: ResultView,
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
    #[serde(default)]
    pub result_view: ResultView,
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
            result_view: r.result_view.clone(),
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolUpdateStatus {
    pub tool_id: String,
    pub local_version: Option<String>,
    pub remote_version: Option<String>,
    pub remote_url: Option<String>,
    #[serde(default)]
    pub published_at: Option<String>,
    pub update_available: bool,
    pub checked_at: String,
    #[serde(default)]
    pub from_cache: bool,
    #[serde(default)]
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct UpdaterSettings {
    #[serde(default)]
    pub github_token: Option<String>,
    #[serde(default)]
    pub check_on_startup: bool,
    #[serde(default)]
    pub last_startup_check: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdaterOutputEvent {
    pub tool_id: String,
    pub entry: LogEntry,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdaterCompleteEvent {
    pub tool_id: String,
    pub success: bool,
    pub status: ToolUpdateStatus,
    pub error: Option<String>,
}
