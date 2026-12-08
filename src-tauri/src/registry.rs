use crate::models::{FlagDefinition, FlagKind, ParserType, ToolDefinition};
use serde_json::json;

/// Returns the built-in default tool definitions.
/// Adding a new OSINT CLI tool only requires appending a ToolDefinition here
/// or adding an entry to `<app_data_dir>/tools.json`.
pub fn default_tools() -> Vec<ToolDefinition> {
    vec![ToolDefinition {
        id: "sherlock".to_string(),
        name: "Sherlock".to_string(),
        description: "Hunt down social media accounts by username across 400+ social networks."
            .to_string(),
        executable: "sherlock".to_string(),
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
            },
            FlagDefinition {
                id: "site".to_string(),
                label: "Specific Site".to_string(),
                flag: "--site".to_string(),
                kind: FlagKind::String,
                description: "Limit analysis to just the listed site (e.g. GitHub).".to_string(),
                default_value: Some(json!("")),
                placeholder: Some("GitHub".to_string()),
                min: None,
                max: None,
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
            },
        ],
        parser_type: ParserType::SherlockLine,
        parser_pattern: None,
        docs_url: Some("https://github.com/sherlock-project/sherlock".to_string()),
    }]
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
}
