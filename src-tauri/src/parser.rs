use crate::models::{ParserType, ScanResult};
use regex::Regex;
use std::sync::OnceLock;
use uuid::Uuid;

fn ansi_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\x1B\[[0-9;]*[a-zA-Z]").expect("valid ANSI regex"))
}

fn sherlock_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    // Matches Sherlock's live stdout format:
    //   [+] GitHub: https://www.github.com/username
    //   [+] X (Twitter): https://x.com/username
    RE.get_or_init(|| {
        Regex::new(r"^\[\+\]\s+([^:]+):\s+(https?://\S+)").expect("valid sherlock regex")
    })
}

pub fn strip_ansi(input: &str) -> String {
    ansi_regex().replace_all(input, "").to_string()
}

pub fn parse_output_line(
    parser_type: &ParserType,
    custom_pattern: Option<&str>,
    raw_line: &str,
) -> Option<ScanResult> {
    let clean = strip_ansi(raw_line);
    let trimmed = clean.trim();
    if trimmed.is_empty() {
        return None;
    }

    match parser_type {
        ParserType::SherlockLine => parse_sherlock_line(trimmed),
        ParserType::RegexLine => parse_regex_line(custom_pattern, trimmed),
        ParserType::JsonLines => parse_json_line(trimmed),
        ParserType::CsvLine => parse_csv_line(trimmed),
    }
}

fn parse_sherlock_line(line: &str) -> Option<ScanResult> {
    let caps = sherlock_regex().captures(line)?;
    let site = caps.get(1)?.as_str().trim().to_string();
    let url = caps.get(2)?.as_str().trim().to_string();
    Some(ScanResult {
        id: Uuid::new_v4().to_string(),
        site,
        url,
        status: "Found".to_string(),
        metadata: None,
    })
}

fn parse_regex_line(pattern: Option<&str>, line: &str) -> Option<ScanResult> {
    let pat = pattern?;
    let re = Regex::new(pat).ok()?;
    let caps = re.captures(line)?;
    let site = caps
        .name("site")
        .or_else(|| caps.get(1))?
        .as_str()
        .trim()
        .to_string();
    let url = caps
        .name("url")
        .or_else(|| caps.get(2))?
        .as_str()
        .trim()
        .to_string();
    let status = caps
        .name("status")
        .map(|m| m.as_str().trim().to_string())
        .unwrap_or_else(|| "Found".to_string());

    Some(ScanResult {
        id: Uuid::new_v4().to_string(),
        site,
        url,
        status,
        metadata: None,
    })
}

fn parse_json_line(line: &str) -> Option<ScanResult> {
    let val: serde_json::Value = serde_json::from_str(line).ok()?;
    let obj = val.as_object()?;
    let site = obj
        .get("site")
        .or_else(|| obj.get("name"))
        .and_then(|v| v.as_str())?
        .to_string();
    let url = obj
        .get("url")
        .or_else(|| obj.get("url_user"))
        .and_then(|v| v.as_str())?
        .to_string();
    let status = obj
        .get("status")
        .and_then(|v| v.as_str())
        .unwrap_or("Found")
        .to_string();

    Some(ScanResult {
        id: Uuid::new_v4().to_string(),
        site,
        url,
        status,
        metadata: None,
    })
}

fn parse_csv_line(line: &str) -> Option<ScanResult> {
    // Expects Sherlock-style CSV: username,name,url_main,url_user,exists,http_status,...
    let cols: Vec<&str> = line.split(',').collect();
    if cols.len() >= 5 {
        let exists = cols[4].trim().trim_matches('"');
        if exists.eq_ignore_ascii_case("Claimed") || exists.eq_ignore_ascii_case("Found") {
            let site = cols[1].trim().trim_matches('"').to_string();
            let url = cols[3].trim().trim_matches('"').to_string();
            if url.starts_with("http://") || url.starts_with("https://") {
                return Some(ScanResult {
                    id: Uuid::new_v4().to_string(),
                    site,
                    url,
                    status: "Found".to_string(),
                    metadata: None,
                });
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_sherlock_found_line() {
        let line = "[+] GitHub: https://www.github.com/octocat";
        let res = parse_output_line(&ParserType::SherlockLine, None, line).unwrap();
        assert_eq!(res.site, "GitHub");
        assert_eq!(res.url, "https://www.github.com/octocat");
        assert_eq!(res.status, "Found");
    }

    #[test]
    fn parses_sherlock_line_with_ansi_colors() {
        let line = "\x1b[37;1m[\x1b[32;1m+\x1b[37;1m]\x1b[32;1m Reddit:\x1b[0m https://www.reddit.com/user/octocat";
        let res = parse_output_line(&ParserType::SherlockLine, None, line).unwrap();
        assert_eq!(res.site, "Reddit");
        assert_eq!(res.url, "https://www.reddit.com/user/octocat");
    }

    #[test]
    fn ignores_non_matching_sherlock_lines() {
        assert!(parse_output_line(
            &ParserType::SherlockLine,
            None,
            "[*] Checking username octocat on:"
        )
        .is_none());
        assert!(parse_output_line(
            &ParserType::SherlockLine,
            None,
            "[-] Twitter: Not Found!"
        )
        .is_none());
    }

    #[test]
    fn parses_custom_regex_line() {
        let pattern = r"^FOUND\s+(?P<site>\S+)\s+(?P<url>https?://\S+)";
        let res = parse_output_line(
            &ParserType::RegexLine,
            Some(pattern),
            "FOUND Mastodon https://mastodon.social/@user",
        )
        .unwrap();
        assert_eq!(res.site, "Mastodon");
        assert_eq!(res.url, "https://mastodon.social/@user");
    }

    #[test]
    fn parses_json_line() {
        let line = r#"{"site":"GitLab","url":"https://gitlab.com/octocat","status":"Found"}"#;
        let res = parse_output_line(&ParserType::JsonLines, None, line).unwrap();
        assert_eq!(res.site, "GitLab");
        assert_eq!(res.url, "https://gitlab.com/octocat");
    }

    #[test]
    fn parses_live_sherlock_016_output_transcript() {
        let transcript = [
            "[*] Checking username ironman1alex on:",
            "",
            "[+] 7Cups: https://www.7cups.com/@ironman1alex",
            "[+] F3.cool: https://f3.cool/ironman1alex/",
            "[+] Houzz: https://houzz.com/user/ironman1alex",
            "[+] Minecraft: https://api.mojang.com/users/profiles/minecraft/ironman1alex",
            "[+] Snapchat: https://www.snapchat.com/add/ironman1alex",
            "",
            "[*] Search completed with 5 results",
            "Try OSINTSearch: https://osintsearch.org",
        ];

        let parsed: Vec<ScanResult> = transcript
            .iter()
            .filter_map(|line| parse_output_line(&ParserType::SherlockLine, None, line))
            .collect();

        assert_eq!(parsed.len(), 5);
        assert_eq!(parsed[0].site, "7Cups");
        assert_eq!(parsed[1].site, "F3.cool");
        assert_eq!(parsed[2].site, "Houzz");
        assert_eq!(parsed[3].site, "Minecraft");
        assert_eq!(parsed[4].site, "Snapchat");
        assert_eq!(parsed[4].url, "https://www.snapchat.com/add/ironman1alex");
    }
}
