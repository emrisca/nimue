use crate::models::{
    FlagDefinition, FlagKind, InputType, ParserType, ResultView, ToolDefinition,
    ToolUpdaterConfig, TrackMode, UpdateStrategyKind,
};
use serde_json::json;

/// Resolves the default GhostTrack bridge executable command using the user's
/// local GhostTrack venv (if present) and Nimue's `scripts/ghosttrack_bridge.py`.
fn default_ghosttrack_executable() -> (String, Option<String>) {
    let home = std::env::var("HOME").unwrap_or_default();
    let repo_dir = if !home.is_empty() {
        format!("{home}/.local/share/nimue/tools/GhostTrack")
    } else {
        String::new()
    };

    let venv_py = format!("{repo_dir}/.venv/bin/python");
    let python = if !repo_dir.is_empty() && std::path::Path::new(&venv_py).exists() {
        venv_py
    } else {
        "python3".to_string()
    };

    let bridge_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .map(|p| p.join("scripts").join("ghosttrack_bridge.py"))
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|| "scripts/ghosttrack_bridge.py".to_string());

    let exe = format!("\"{python}\" \"{bridge_path}\"");
    let repo_opt = if repo_dir.is_empty() {
        None
    } else {
        Some(repo_dir)
    };
    (exe, repo_opt)
}

/// Returns the built-in default tool definitions.
/// Adding a new OSINT CLI tool only requires appending a ToolDefinition here
/// or adding an entry via Settings / `<app_data_dir>/tools.json`.
pub fn default_tools() -> Vec<ToolDefinition> {
    vec![
        ToolDefinition {
            id: "sherlock".to_string(),
            name: "Sherlock".to_string(),
            description:
                "Hunt down social media accounts by username across 400+ social networks."
                    .to_string(),
            executable: "sherlock".to_string(),
            input_type: InputType::Text,
            result_view: ResultView::UrlTable,
            target_flag: None,
            output_file_flag: None,
            output_file_name: None,
            output_dir_flag: None,
            default_args: vec!["--print-found".to_string(), "--no-color".to_string()],
            version_args: vec!["--version".to_string()],
            target_placeholder: "Enter username (e.g. johndoe)".to_string(),
            supported_flags: vec![
                FlagDefinition {
                    id: "timeout".to_string(),
                    label: "Request Timeout (s)".to_string(),
                    flag: "--timeout".to_string(),
                    kind: FlagKind::Number,
                    description: "Time (in seconds) to wait for response to requests.".to_string(),
                    default_value: Some(json!(10)),
                    placeholder: Some("10".to_string()),
                    min: Some(1.0),
                    max: Some(120.0),
                    options: None,
                },
                FlagDefinition {
                    id: "nsfw".to_string(),
                    label: "Include NSFW Sites".to_string(),
                    flag: "--nsfw".to_string(),
                    kind: FlagKind::Boolean,
                    description: "Include checking of NSFW sites from default list.".to_string(),
                    default_value: Some(json!(false)),
                    placeholder: None,
                    min: None,
                    max: None,
                    options: None,
                },
                FlagDefinition {
                    id: "proxy".to_string(),
                    label: "Proxy URL".to_string(),
                    flag: "--proxy".to_string(),
                    kind: FlagKind::String,
                    description: "Make requests over a proxy (e.g. socks5://127.0.0.1:1080)."
                        .to_string(),
                    default_value: Some(json!("")),
                    placeholder: Some("socks5://127.0.0.1:1080".to_string()),
                    min: None,
                    max: None,
                    options: None,
                },
                FlagDefinition {
                    id: "site".to_string(),
                    label: "Specific Site".to_string(),
                    flag: "--site".to_string(),
                    kind: FlagKind::String,
                    description: "Limit analysis to just the listed site (e.g. GitHub)."
                        .to_string(),
                    default_value: Some(json!("")),
                    placeholder: Some("GitHub".to_string()),
                    min: None,
                    max: None,
                    options: None,
                },
                FlagDefinition {
                    id: "local".to_string(),
                    label: "Use Local Manifest".to_string(),
                    flag: "--local".to_string(),
                    kind: FlagKind::Boolean,
                    description: "Force use of local data.json file instead of remote fetch."
                        .to_string(),
                    default_value: Some(json!(false)),
                    placeholder: None,
                    min: None,
                    max: None,
                    options: None,
                },
            ],
            parser_type: ParserType::SherlockLine,
            parser_pattern: None,
            docs_url: Some("https://github.com/sherlock-project/sherlock".to_string()),
            updater: Some(ToolUpdaterConfig {
                repo: "sherlock-project/sherlock".to_string(),
                track_mode: TrackMode::Release,
                version_cmd: None,
                version_regex: r"(\d+\.\d+(?:\.\d+)*)".to_string(),
                update_strategy: UpdateStrategyKind::PipPackage,
                package_name: Some("sherlock-project".to_string()),
                repo_dir: None,
                custom_cmd: None,
            }),
        },
        ToolDefinition {
            id: "exiftool".to_string(),
            name: "ExifTool".to_string(),
            description:
                "Extract EXIF, GPS, XMP, and filesystem metadata from local images, PDFs, and media."
                    .to_string(),
            executable: "exiftool".to_string(),
            input_type: InputType::File,
            result_view: ResultView::KeyValueTable,
            target_flag: None,
            output_file_flag: None,
            output_file_name: None,
            output_dir_flag: None,
            default_args: vec!["-j".to_string(), "-G".to_string()],
            version_args: vec!["-ver".to_string()],
            target_placeholder: "Drop file(s) here or click Browse File".to_string(),
            supported_flags: vec![
                FlagDefinition {
                    id: "duplicates_unknown".to_string(),
                    label: "Include Duplicate & Unknown Tags".to_string(),
                    flag: "-a -u".to_string(),
                    kind: FlagKind::Boolean,
                    description: "Allow duplicate tags (-a) and extract unknown tags (-u)."
                        .to_string(),
                    default_value: Some(json!(false)),
                    placeholder: None,
                    min: None,
                    max: None,
                    options: None,
                },
                FlagDefinition {
                    id: "decimal_gps".to_string(),
                    label: "Decimal GPS Coordinates".to_string(),
                    flag: "-n".to_string(),
                    kind: FlagKind::Boolean,
                    description: "Output raw numeric values (decimal degrees for GPS)."
                        .to_string(),
                    default_value: Some(json!(false)),
                    placeholder: None,
                    min: None,
                    max: None,
                    options: None,
                },
            ],
            parser_type: ParserType::ExiftoolJson,
            parser_pattern: None,
            docs_url: Some("https://github.com/exiftool/exiftool".to_string()),
            updater: Some(ToolUpdaterConfig {
                repo: "exiftool/exiftool".to_string(),
                track_mode: TrackMode::Release,
                version_cmd: None,
                version_regex: r"(\d+\.\d+(?:\.\d+)*)".to_string(),
                update_strategy: UpdateStrategyKind::CustomCmd,
                package_name: None,
                repo_dir: None,
                custom_cmd: Some("brew upgrade exiftool".to_string()),
            }),
        },
        ToolDefinition {
            id: "theHarvester".to_string(),
            name: "theHarvester".to_string(),
            description:
                "Gather emails, subdomains, hosts, IPs, and URLs for a target domain from public sources."
                    .to_string(),
            executable: "theHarvester".to_string(),
            input_type: InputType::Text,
            result_view: ResultView::CategorizedLists,
            target_flag: Some("-d".to_string()),
            output_file_flag: Some("-f".to_string()),
            output_file_name: Some("harvester_report".to_string()),
            output_dir_flag: None,
            default_args: vec![],
            version_args: vec!["--help".to_string()],
            target_placeholder: "Enter target domain (e.g. example.com)".to_string(),
            supported_flags: vec![
                FlagDefinition {
                    id: "sources".to_string(),
                    label: "Data Sources".to_string(),
                    flag: "-b".to_string(),
                    kind: FlagKind::String,
                    description:
                        "Comma-separated passive sources (e.g. crtsh,rapiddns,hackertarget or all)."
                            .to_string(),
                    default_value: Some(json!(
                        "bing,duckduckgo,crtsh,hackertarget,rapiddns,subdomaincenter"
                    )),
                    placeholder: Some(
                        "bing,duckduckgo,crtsh,hackertarget,rapiddns,subdomaincenter".to_string(),
                    ),
                    min: None,
                    max: None,
                    options: None,
                },
                FlagDefinition {
                    id: "limit".to_string(),
                    label: "Result Limit".to_string(),
                    flag: "-l".to_string(),
                    kind: FlagKind::Number,
                    description: "Limit the number of search results per source.".to_string(),
                    default_value: Some(json!(500)),
                    placeholder: Some("500".to_string()),
                    min: Some(10.0),
                    max: Some(5000.0),
                    options: None,
                },
                FlagDefinition {
                    id: "dns_lookup".to_string(),
                    label: "DNS Lookup".to_string(),
                    flag: "-n".to_string(),
                    kind: FlagKind::Boolean,
                    description: "Perform a DNS resolution query on discovered hosts.".to_string(),
                    default_value: Some(json!(false)),
                    placeholder: None,
                    min: None,
                    max: None,
                    options: None,
                },
                FlagDefinition {
                    id: "dns_brute".to_string(),
                    label: "DNS Brute-Force".to_string(),
                    flag: "-c".to_string(),
                    kind: FlagKind::Boolean,
                    description: "Perform a DNS brute force on the domain.".to_string(),
                    default_value: Some(json!(false)),
                    placeholder: None,
                    min: None,
                    max: None,
                    options: None,
                },
            ],
            parser_type: ParserType::HarvesterJson,
            parser_pattern: None,
            docs_url: Some("https://github.com/laramies/theHarvester".to_string()),
            updater: Some(ToolUpdaterConfig {
                repo: "laramies/theHarvester".to_string(),
                track_mode: TrackMode::Release,
                version_cmd: None,
                version_regex: r"(\d+\.\d+(?:\.\d+)*)".to_string(),
                update_strategy: UpdateStrategyKind::PipPackage,
                package_name: Some("theHarvester".to_string()),
                repo_dir: None,
                custom_cmd: None,
            }),
        },
        ToolDefinition {
            id: "user-scanner".to_string(),
            name: "User Scanner".to_string(),
            description:
                "Discover registered accounts associated with an email address across platforms."
                    .to_string(),
            executable: "user-scanner".to_string(),
            input_type: InputType::Text,
            result_view: ResultView::UrlTable,
            target_flag: Some("-e".to_string()),
            output_file_flag: Some("-o".to_string()),
            output_file_name: Some("user_scanner_report.json".to_string()),
            output_dir_flag: None,
            default_args: vec!["-f".to_string(), "json".to_string()],
            version_args: vec!["--help".to_string()],
            target_placeholder: "Enter email address (e.g. target@example.com)".to_string(),
            supported_flags: vec![
                FlagDefinition {
                    id: "verbose".to_string(),
                    label: "Verbose Output".to_string(),
                    flag: "-v".to_string(),
                    kind: FlagKind::Boolean,
                    description: "Display URLs and detailed live request logs.".to_string(),
                    default_value: Some(json!(false)),
                    placeholder: None,
                    min: None,
                    max: None,
                    options: None,
                },
                FlagDefinition {
                    id: "proxy".to_string(),
                    label: "Proxy File".to_string(),
                    flag: "-P".to_string(),
                    kind: FlagKind::String,
                    description: "Path to a proxy list file for routing requests.".to_string(),
                    default_value: Some(json!("")),
                    placeholder: Some("/path/to/proxies.txt".to_string()),
                    min: None,
                    max: None,
                    options: None,
                },
                FlagDefinition {
                    id: "category".to_string(),
                    label: "Category Filter".to_string(),
                    flag: "-c".to_string(),
                    kind: FlagKind::String,
                    description: "Limit scan to a specific platform category (optional)."
                        .to_string(),
                    default_value: Some(json!("")),
                    placeholder: Some("social".to_string()),
                    min: None,
                    max: None,
                    options: None,
                },
            ],
            parser_type: ParserType::UserScannerJson,
            parser_pattern: None,
            docs_url: Some("https://github.com/kaifcodec/user-scanner".to_string()),
            updater: Some(ToolUpdaterConfig {
                repo: "kaifcodec/user-scanner".to_string(),
                track_mode: TrackMode::Release,
                version_cmd: None,
                version_regex: r"(\d+\.\d+(?:\.\d+)*)".to_string(),
                update_strategy: UpdateStrategyKind::PipPackage,
                package_name: Some("user-scanner".to_string()),
                repo_dir: None,
                custom_cmd: None,
            }),
        },
        ToolDefinition {
            id: "maigret".to_string(),
            name: "Maigret".to_string(),
            description:
                "Deep username OSINT across 2,500+ sites with profile metadata extraction and recursive search."
                    .to_string(),
            executable: "maigret".to_string(),
            input_type: InputType::Text,
            result_view: ResultView::UrlTable,
            target_flag: None,
            output_file_flag: None,
            output_file_name: None,
            output_dir_flag: Some("--folderoutput".to_string()),
            default_args: vec![
                "--no-color".to_string(),
                "--no-progressbar".to_string(),
                "--no-autoupdate".to_string(),
                "--json".to_string(),
                "simple".to_string(),
            ],
            version_args: vec!["--version".to_string()],
            target_placeholder: "Enter username (e.g. octocat)".to_string(),
            supported_flags: vec![
                FlagDefinition {
                    id: "top_sites".to_string(),
                    label: "Top Sites Limit".to_string(),
                    flag: "--top-sites".to_string(),
                    kind: FlagKind::Number,
                    description: "Count of top sites ranked by popularity (default 500)."
                        .to_string(),
                    default_value: Some(json!(500)),
                    placeholder: Some("500".to_string()),
                    min: Some(10.0),
                    max: Some(16000.0),
                    options: None,
                },
                FlagDefinition {
                    id: "all_sites".to_string(),
                    label: "All Sites".to_string(),
                    flag: "-a".to_string(),
                    kind: FlagKind::Boolean,
                    description: "Search all sites in the Maigret database (overrides Top Sites)."
                        .to_string(),
                    default_value: Some(json!(false)),
                    placeholder: None,
                    min: None,
                    max: None,
                    options: None,
                },
                FlagDefinition {
                    id: "tags".to_string(),
                    label: "Tags Filter".to_string(),
                    flag: "--tags".to_string(),
                    kind: FlagKind::String,
                    description: "Comma-separated site tags (e.g. coding,gaming,photo,us)."
                        .to_string(),
                    default_value: Some(json!("")),
                    placeholder: Some("coding,gaming,photo,us".to_string()),
                    min: None,
                    max: None,
                    options: None,
                },
                FlagDefinition {
                    id: "timeout".to_string(),
                    label: "Timeout (s)".to_string(),
                    flag: "--timeout".to_string(),
                    kind: FlagKind::Number,
                    description: "Time in seconds to wait for response per site.".to_string(),
                    default_value: Some(json!(10)),
                    placeholder: Some("10".to_string()),
                    min: Some(1.0),
                    max: Some(120.0),
                    options: None,
                },
                FlagDefinition {
                    id: "no_recursion".to_string(),
                    label: "Disable Recursion".to_string(),
                    flag: "--no-recursion".to_string(),
                    kind: FlagKind::Boolean,
                    description: "Prevent automatically scanning newly discovered usernames."
                        .to_string(),
                    default_value: Some(json!(false)),
                    placeholder: None,
                    min: None,
                    max: None,
                    options: None,
                },
                FlagDefinition {
                    id: "proxy".to_string(),
                    label: "Proxy URL".to_string(),
                    flag: "--proxy".to_string(),
                    kind: FlagKind::String,
                    description: "Route requests over a proxy (e.g. socks5://127.0.0.1:1080)."
                        .to_string(),
                    default_value: Some(json!("")),
                    placeholder: Some("socks5://127.0.0.1:1080".to_string()),
                    min: None,
                    max: None,
                    options: None,
                },
            ],
            parser_type: ParserType::MaigretJson,
            parser_pattern: None,
            docs_url: Some("https://github.com/soxoj/maigret".to_string()),
            updater: Some(ToolUpdaterConfig {
                repo: "soxoj/maigret".to_string(),
                track_mode: TrackMode::Release,
                version_cmd: None,
                version_regex: r"(\d+\.\d+(?:\.\d+)*)".to_string(),
                update_strategy: UpdateStrategyKind::PipPackage,
                package_name: Some("maigret".to_string()),
                repo_dir: None,
                custom_cmd: None,
            }),
        },
        {
            let (gt_exe, gt_repo) = default_ghosttrack_executable();
            let mut gt_version_args = vec!["--version".to_string()];
            if let Some(ref r) = gt_repo {
                gt_version_args.push("--repo".to_string());
                gt_version_args.push(r.clone());
            }
            ToolDefinition {
                id: "ghosttrack".to_string(),
                name: "GhostTrack".to_string(),
                description:
                    "IP geolocation, phone number intelligence, and username lookup via non-interactive bridge."
                        .to_string(),
                executable: gt_exe,
                input_type: InputType::Text,
                result_view: ResultView::KeyValueTable,
                target_flag: Some("--target".to_string()),
                output_file_flag: None,
                output_file_name: None,
                output_dir_flag: None,
                default_args: vec![],
                version_args: gt_version_args,
                target_placeholder: "Enter IP address (e.g. 8.8.8.8)".to_string(),
                supported_flags: vec![
                    FlagDefinition {
                        id: "mode".to_string(),
                        label: "Lookup Mode".to_string(),
                        flag: "--mode".to_string(),
                        kind: FlagKind::Select,
                        description: "Select IP geolocation, phone lookup, or username tracker."
                            .to_string(),
                        default_value: Some(json!("ip")),
                        placeholder: None,
                        min: None,
                        max: None,
                        options: Some(vec![
                            "ip".to_string(),
                            "phone".to_string(),
                            "username".to_string(),
                        ]),
                    },
                    FlagDefinition {
                        id: "region".to_string(),
                        label: "Default Phone Region".to_string(),
                        flag: "--region".to_string(),
                        kind: FlagKind::String,
                        description:
                            "ISO-2 country code for phone numbers without a + prefix (e.g. US, GB, ID)."
                                .to_string(),
                        default_value: Some(json!("US")),
                        placeholder: Some("US".to_string()),
                        min: None,
                        max: None,
                        options: None,
                    },
                ],
                parser_type: ParserType::GhosttrackJson,
                parser_pattern: None,
                docs_url: Some("https://github.com/HunxByts/GhostTrack".to_string()),
                updater: Some(ToolUpdaterConfig {
                    repo: "HunxByts/GhostTrack".to_string(),
                    track_mode: TrackMode::Commit,
                    version_cmd: Some("git rev-parse --short HEAD".to_string()),
                    version_regex: r"([0-9a-f]{7,40})".to_string(),
                    update_strategy: UpdateStrategyKind::GitPull,
                    package_name: None,
                    repo_dir: gt_repo,
                    custom_cmd: None,
                }),
            }
        },
        ToolDefinition {
            id: "social-analyzer".to_string(),
            name: "Social Analyzer".to_string(),
            description:
                "Confidence-scored username & profile discovery with metadata extraction across ~1,000 sites."
                    .to_string(),
            executable: "social-analyzer".to_string(),
            input_type: InputType::Text,
            result_view: ResultView::UrlTable,
            target_flag: Some("--username".to_string()),
            output_file_flag: None,
            output_file_name: None,
            output_dir_flag: None,
            default_args: vec!["--output".to_string(), "json".to_string()],
            version_args: vec!["--help".to_string()],
            target_placeholder: "Enter username (e.g. octocat)".to_string(),
            supported_flags: vec![
                FlagDefinition {
                    id: "mode".to_string(),
                    label: "Analysis Mode".to_string(),
                    flag: "--mode".to_string(),
                    kind: FlagKind::Select,
                    description: "Fast HTTP checks vs. slower deeper analysis.".to_string(),
                    default_value: Some(json!("fast")),
                    placeholder: None,
                    min: None,
                    max: None,
                    options: Some(vec![
                        "fast".to_string(),
                        "slow".to_string(),
                        "special".to_string(),
                    ]),
                },
                FlagDefinition {
                    id: "metadata".to_string(),
                    label: "Extract Metadata".to_string(),
                    flag: "--metadata".to_string(),
                    kind: FlagKind::Boolean,
                    description: "Extract OpenGraph, Twitter Card, and page metadata tags."
                        .to_string(),
                    default_value: Some(json!(true)),
                    placeholder: None,
                    min: None,
                    max: None,
                    options: None,
                },
                FlagDefinition {
                    id: "filter".to_string(),
                    label: "Result Filter".to_string(),
                    flag: "--filter".to_string(),
                    kind: FlagKind::Select,
                    description: "Filter detected profiles by confidence tier.".to_string(),
                    default_value: Some(json!("good")),
                    placeholder: None,
                    min: None,
                    max: None,
                    options: Some(vec![
                        "good".to_string(),
                        "maybe".to_string(),
                        "all".to_string(),
                    ]),
                },
                FlagDefinition {
                    id: "top".to_string(),
                    label: "Top Sites Limit".to_string(),
                    flag: "--top".to_string(),
                    kind: FlagKind::Number,
                    description: "Limit scan to the top N ranked websites for faster results."
                        .to_string(),
                    default_value: Some(json!(100)),
                    placeholder: Some("100".to_string()),
                    min: Some(5.0),
                    max: Some(1000.0),
                    options: None,
                },
            ],
            parser_type: ParserType::SocialAnalyzerJson,
            parser_pattern: None,
            docs_url: Some("https://github.com/qeeqbox/social-analyzer".to_string()),
            updater: Some(ToolUpdaterConfig {
                repo: "qeeqbox/social-analyzer".to_string(),
                track_mode: TrackMode::Release,
                version_cmd: None,
                version_regex: r"(\d+\.\d+(?:\.\d+)*)".to_string(),
                update_strategy: UpdateStrategyKind::PipPackage,
                package_name: Some("social-analyzer".to_string()),
                repo_dir: None,
                custom_cmd: None,
            }),
        },
    ]
}

/// Splits a configurable executable string (such as `sherlock`,
/// `/path/to/venv/bin/sherlock`, or `python3 -m sherlock`) into
/// `(program, prefix_args)`. Respects simple single/double quotes.
pub fn split_command_string(input: &str) -> Result<(String, Vec<String>), String> {
    let mut parts: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut in_single = false;
    let mut in_double = false;
    let mut escaped = false;

    for ch in input.trim().chars() {
        if escaped {
            current.push(ch);
            escaped = false;
            continue;
        }
        match ch {
            '\\' if !in_single => escaped = true,
            '\'' if !in_double => in_single = !in_single,
            '"' if !in_single => in_double = !in_double,
            c if c.is_whitespace() && !in_single && !in_double => {
                if !current.is_empty() {
                    parts.push(std::mem::take(&mut current));
                }
            }
            c => current.push(c),
        }
    }

    if in_single || in_double {
        return Err("Unterminated quote in executable command".to_string());
    }
    if !current.is_empty() {
        parts.push(current);
    }

    if parts.is_empty() {
        return Err("Executable command cannot be empty".to_string());
    }

    let program = parts.remove(0);
    Ok((program, parts))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_simple_executable() {
        let (prog, args) = split_command_string("sherlock").unwrap();
        assert_eq!(prog, "sherlock");
        assert!(args.is_empty());
    }

    #[test]
    fn splits_python_module_command() {
        let (prog, args) = split_command_string("python3 -m sherlock").unwrap();
        assert_eq!(prog, "python3");
        assert_eq!(args, vec!["-m", "sherlock"]);
    }

    #[test]
    fn splits_quoted_path_with_spaces() {
        let (prog, args) =
            split_command_string("\"/Users/me/My Tools/venv/bin/python\" -m sherlock").unwrap();
        assert_eq!(prog, "/Users/me/My Tools/venv/bin/python");
        assert_eq!(args, vec!["-m", "sherlock"]);
    }

    #[test]
    fn default_tools_includes_all_four_osint_tools() {
        let tools = default_tools();
        let ids: Vec<&str> = tools.iter().map(|t| t.id.as_str()).collect();
        assert!(ids.contains(&"sherlock"));
        assert!(ids.contains(&"exiftool"));
        assert!(ids.contains(&"theHarvester"));
        assert!(ids.contains(&"user-scanner"));
        assert!(ids.contains(&"maigret"));
        assert!(ids.contains(&"ghosttrack"));
        assert!(ids.contains(&"social-analyzer"));
    }
}
