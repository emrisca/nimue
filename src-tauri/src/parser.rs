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
        // Batch / structured JSON parsers run once the tool completes
        ParserType::ExiftoolJson
        | ParserType::HarvesterJson
        | ParserType::UserScannerJson
        | ParserType::MaigretJson => None,
    }
}

/// Parses `exiftool -j -G <file...>` JSON array output into Key/Value `ScanResult` rows.
/// Each key like `"EXIF:Make"` is split into `category = Some("EXIF")` and `site = "Make"`,
/// with `url` holding the stringified value.
pub fn parse_exiftool_json(raw: &str) -> Vec<ScanResult> {
    let Ok(val) = serde_json::from_str::<serde_json::Value>(raw.trim()) else {
        return Vec::new();
    };
    let Some(items) = val.as_array() else {
        return Vec::new();
    };

    let multiple = items.len() > 1;
    let mut results = Vec::new();

    for item in items {
        let Some(obj) = item.as_object() else {
            continue;
        };
        let source_file = obj
            .get("SourceFile")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());

        for (raw_key, v) in obj {
            let value_str = match v {
                serde_json::Value::String(s) => s.clone(),
                serde_json::Value::Number(n) => n.to_string(),
                serde_json::Value::Bool(b) => b.to_string(),
                serde_json::Value::Array(arr) => arr
                    .iter()
                    .map(|el| match el {
                        serde_json::Value::String(s) => s.clone(),
                        other => other.to_string(),
                    })
                    .collect::<Vec<_>>()
                    .join(", "),
                serde_json::Value::Null => continue,
                other => other.to_string(),
            };

            let (group, tag) = match raw_key.split_once(':') {
                Some((g, t)) => (g.to_string(), t.to_string()),
                None => ("General".to_string(), raw_key.clone()),
            };

            results.push(ScanResult {
                id: Uuid::new_v4().to_string(),
                site: tag,
                url: value_str,
                status: "Metadata".to_string(),
                category: Some(group),
                tags: Vec::new(),
                metadata: if multiple { source_file.clone() } else { None },
            });
        }
    }

    results
}

/// Parses `theHarvester -f <report>` JSON output into categorized `ScanResult` rows.
/// Categories: `emails`, `hosts`, `ips`, `interesting_urls` (plus `asns` if present).
pub fn parse_harvester_json(raw: &str) -> Vec<ScanResult> {
    let Ok(val) = serde_json::from_str::<serde_json::Value>(raw.trim()) else {
        return Vec::new();
    };
    let Some(obj) = val.as_object() else {
        return Vec::new();
    };

    let sections = [
        ("emails", "Emails"),
        ("hosts", "Hosts / Subdomains"),
        ("ips", "IPs"),
        ("interesting_urls", "Interesting URLs"),
        ("asns", "ASNs"),
    ];

    let mut results = Vec::new();
    for (key, label) in sections {
        if let Some(arr) = obj.get(key).and_then(|v| v.as_array()) {
            for item in arr {
                let text = match item {
                    serde_json::Value::String(s) => s.trim().to_string(),
                    serde_json::Value::Number(n) => n.to_string(),
                    other => other.to_string(),
                };
                if text.is_empty() {
                    continue;
                }
                results.push(ScanResult {
                    id: Uuid::new_v4().to_string(),
                    site: label.to_string(),
                    url: text,
                    status: "Found".to_string(),
                    category: Some(key.to_string()),
                    tags: Vec::new(),
                    metadata: None,
                });
            }
        }
    }

    results
}

/// Parses `user-scanner -e <email> -f json` output (JSON array, wrapped object, or JSONL).
pub fn parse_user_scanner_json(raw: &str) -> Vec<ScanResult> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }

    // Try full JSON parse first (array or object with "results"/"data")
    if let Ok(val) = serde_json::from_str::<serde_json::Value>(trimmed) {
        if let Some(arr) = val.as_array() {
            return arr
                .iter()
                .filter_map(user_scanner_obj_to_result)
                .collect();
        }
        if let Some(obj) = val.as_object() {
            for list_key in ["results", "data", "accounts", "sites"] {
                if let Some(arr) = obj.get(list_key).and_then(|v| v.as_array()) {
                    return arr
                        .iter()
                        .filter_map(user_scanner_obj_to_result)
                        .collect();
                }
            }
            if let Some(single) = user_scanner_obj_to_result(&val) {
                return vec![single];
            }
        }
    }

    // Fallback: newline-delimited JSON objects mixed with console lines
    trimmed
        .lines()
        .filter_map(|line| {
            let clean = strip_ansi(line);
            let t = clean.trim();
            if !t.starts_with('{') {
                return None;
            }
            let val: serde_json::Value = serde_json::from_str(t).ok()?;
            user_scanner_obj_to_result(&val)
        })
        .collect()
}

fn user_scanner_obj_to_result(val: &serde_json::Value) -> Option<ScanResult> {
    let obj = val.as_object()?;
    let site = obj
        .get("site_name")
        .or_else(|| obj.get("site"))
        .or_else(|| obj.get("platform"))
        .or_else(|| obj.get("module"))
        .or_else(|| obj.get("name"))
        .and_then(|v| v.as_str())?
        .trim()
        .to_string();

    if site.is_empty() {
        return None;
    }

    let url = obj
        .get("url")
        .or_else(|| obj.get("profile_url"))
        .or_else(|| obj.get("link"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();

    let status = obj
        .get("status")
        .and_then(|v| {
            if let Some(s) = v.as_str() {
                Some(s.trim().to_string())
            } else if let Some(b) = v.as_bool() {
                Some(if b { "Registered" } else { "Not Registered" }.to_string())
            } else {
                None
            }
        })
        .or_else(|| {
            obj.get("found")
                .or_else(|| obj.get("exists"))
                .and_then(|v| v.as_bool())
                .map(|b| if b { "Registered" } else { "Not Registered" }.to_string())
        })
        .unwrap_or_else(|| "Unknown".to_string());

    let category = obj
        .get("category")
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    let metadata = obj
        .get("extra")
        .and_then(|v| v.as_object())
        .filter(|m| !m.is_empty())
        .map(|m| {
            let mut ids_map = serde_json::Map::new();
            for (k, v) in m {
                let text = match v {
                    serde_json::Value::String(s) => s.trim().to_string(),
                    serde_json::Value::Number(n) => n.to_string(),
                    serde_json::Value::Bool(b) => b.to_string(),
                    other => other.to_string(),
                };
                if !text.is_empty() {
                    ids_map.insert(k.clone(), serde_json::Value::String(text));
                }
            }
            serde_json::json!({ "ids": ids_map }).to_string()
        });

    Some(ScanResult {
        id: Uuid::new_v4().to_string(),
        site,
        url,
        status,
        category,
        tags: Vec::new(),
        metadata,
    })
}

/// Parses Maigret's `--json simple` report (`report_<username>_simple.json`).
/// Extracts site name, profile URL, status, tags, rich `ids` metadata,
/// external links, and any alternate discovered usernames for recursive search.
pub fn parse_maigret_json(raw: &str, queried_username: &str) -> Vec<ScanResult> {
    let Ok(val) = serde_json::from_str::<serde_json::Value>(raw.trim()) else {
        return Vec::new();
    };
    let Some(map) = val.as_object() else {
        return Vec::new();
    };

    let queried_lower = queried_username.trim().to_lowercase();
    let mut ranked: Vec<(u64, ScanResult)> = Vec::new();

    for (site_key, entry) in map {
        let Some(obj) = entry.as_object() else {
            continue;
        };

        let status_obj = obj.get("status").and_then(|v| v.as_object());
        let site_name = status_obj
            .and_then(|s| s.get("site_name"))
            .and_then(|v| v.as_str())
            .unwrap_or(site_key)
            .trim()
            .to_string();

        let url = status_obj
            .and_then(|s| s.get("url"))
            .and_then(|v| v.as_str())
            .or_else(|| obj.get("url_user").and_then(|v| v.as_str()))
            .unwrap_or("")
            .trim()
            .to_string();

        let status_str = status_obj
            .and_then(|s| s.get("status"))
            .and_then(|v| v.as_str())
            .unwrap_or("Claimed")
            .trim()
            .to_string();

        // Collect tags from `status.tags` or `site.tags`
        let mut tags: Vec<String> = status_obj
            .and_then(|s| s.get("tags"))
            .and_then(|v| v.as_array())
            .or_else(|| {
                obj.get("site")
                    .and_then(|s| s.get("tags"))
                    .and_then(|v| v.as_array())
            })
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_str().map(|s| s.trim().to_string()))
                    .filter(|s| !s.is_empty())
                    .collect()
            })
            .unwrap_or_default();
        tags.sort();
        tags.dedup();

        let primary_category = tags.first().cloned();

        // Extract `status.ids` key-value metadata
        let mut ids_map = serde_json::Map::new();
        if let Some(ids_obj) = status_obj
            .and_then(|s| s.get("ids"))
            .and_then(|v| v.as_object())
        {
            for (k, v) in ids_obj {
                if k == "_extractor" {
                    continue;
                }
                let text = match v {
                    serde_json::Value::String(s) => s.trim().to_string(),
                    serde_json::Value::Number(n) => n.to_string(),
                    serde_json::Value::Bool(b) => b.to_string(),
                    serde_json::Value::Array(arr) => arr
                        .iter()
                        .map(|el| match el {
                            serde_json::Value::String(s) => s.clone(),
                            other => other.to_string(),
                        })
                        .collect::<Vec<_>>()
                        .join(", "),
                    serde_json::Value::Null => continue,
                    other => other.to_string(),
                };
                if !text.is_empty() {
                    ids_map.insert(k.clone(), serde_json::Value::String(text));
                }
            }
        }

        // Extract `ids_links`
        let links: Vec<String> = obj
            .get("ids_links")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_str().map(|s| s.trim().to_string()))
                    .filter(|s| !s.is_empty())
                    .collect()
            })
            .unwrap_or_default();

        // Extract alternate discovered usernames from `ids_usernames` (plus `ids.username`)
        let mut discovered_usernames: Vec<String> = Vec::new();
        if let Some(u_map) = obj.get("ids_usernames").and_then(|v| v.as_object()) {
            for (uname, _) in u_map {
                let trimmed = uname.trim();
                if !trimmed.is_empty() && trimmed.to_lowercase() != queried_lower {
                    discovered_usernames.push(trimmed.to_string());
                }
            }
        }
        if let Some(id_uname) = ids_map.get("username").and_then(|v| v.as_str()) {
            let trimmed = id_uname.trim();
            if !trimmed.is_empty()
                && trimmed.to_lowercase() != queried_lower
                && !discovered_usernames.iter().any(|u| u.eq_ignore_ascii_case(trimmed))
            {
                discovered_usernames.push(trimmed.to_string());
            }
        }
        discovered_usernames.sort();
        discovered_usernames.dedup();

        let http_status = obj.get("http_status").and_then(|v| v.as_i64());
        let rank = obj.get("rank").and_then(|v| v.as_u64()).unwrap_or(u64::MAX);

        let metadata_json = if !ids_map.is_empty()
            || !links.is_empty()
            || !discovered_usernames.is_empty()
        {
            Some(
                serde_json::json!({
                    "ids": ids_map,
                    "links": links,
                    "discovered_usernames": discovered_usernames,
                    "http_status": http_status,
                    "rank": if rank == u64::MAX { None } else { Some(rank) },
                })
                .to_string(),
            )
        } else {
            None
        };

        ranked.push((
            rank,
            ScanResult {
                id: Uuid::new_v4().to_string(),
                site: site_name,
                url,
                status: status_str,
                category: primary_category,
                tags,
                metadata: metadata_json,
            },
        ));
    }

    ranked.sort_by_key(|(rank, _)| *rank);
    ranked.into_iter().map(|(_, res)| res).collect()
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
        category: None,
        tags: Vec::new(),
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
        .or_else(|| caps.get(2))
        .map(|m| m.as_str().trim().to_string())
        .unwrap_or_else(|| site.clone());
    let status = caps
        .name("status")
        .map(|m| m.as_str().trim().to_string())
        .unwrap_or_else(|| "Found".to_string());

    Some(ScanResult {
        id: Uuid::new_v4().to_string(),
        site,
        url,
        status,
        category: None,
        tags: Vec::new(),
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
    let category = obj
        .get("category")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());

    Some(ScanResult {
        id: Uuid::new_v4().to_string(),
        site,
        url,
        status,
        category,
        tags: Vec::new(),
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
                    category: None,
                    tags: Vec::new(),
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
        assert_eq!(parsed[4].site, "Snapchat");
    }

    #[test]
    fn parses_exiftool_json_with_groups_and_gps() {
        let json = r#"[{
            "SourceFile": "/tmp/photo.jpg",
            "File:FileName": "photo.jpg",
            "EXIF:Make": "Apple",
            "EXIF:Model": "iPhone 15 Pro",
            "GPS:GPSLatitude": "37 deg 46' 29.64\" N",
            "GPS:GPSLongitude": "122 deg 25' 9.84\" W"
        }]"#;
        let rows = parse_exiftool_json(json);
        assert_eq!(rows.len(), 6);
        let make = rows.iter().find(|r| r.site == "Make").unwrap();
        assert_eq!(make.category.as_deref(), Some("EXIF"));
        assert_eq!(make.url, "Apple");
        let lat = rows.iter().find(|r| r.site == "GPSLatitude").unwrap();
        assert_eq!(lat.category.as_deref(), Some("GPS"));
    }

    #[test]
    fn parses_harvester_json_categories() {
        let json = r#"{
            "emails": ["admin@example.com", "sec@example.com"],
            "hosts": ["api.example.com", "cdn.example.com:93.184.216.34"],
            "ips": ["93.184.216.34"],
            "interesting_urls": ["https://example.com/login"]
        }"#;
        let rows = parse_harvester_json(json);
        assert_eq!(rows.len(), 6);
        assert_eq!(
            rows.iter().filter(|r| r.category.as_deref() == Some("emails")).count(),
            2
        );
        assert_eq!(
            rows.iter().filter(|r| r.category.as_deref() == Some("hosts")).count(),
            2
        );
        assert_eq!(
            rows.iter().filter(|r| r.category.as_deref() == Some("ips")).count(),
            1
        );
        assert_eq!(
            rows.iter()
                .filter(|r| r.category.as_deref() == Some("interesting_urls"))
                .count(),
            1
        );
    }

    #[test]
    fn parses_user_scanner_json_array() {
        let json = r#"[
            {"site_name": "GitHub", "category": "Developer", "status": "Registered", "url": "https://github.com/test"},
            {"site_name": "Spotify", "category": "Music", "status": "Not Registered", "url": ""}
        ]"#;
        let rows = parse_user_scanner_json(json);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].site, "GitHub");
        assert_eq!(rows[0].category.as_deref(), Some("Developer"));
        assert_eq!(rows[0].status, "Registered");
        assert_eq!(rows[1].status, "Not Registered");
    }

    #[test]
    fn parses_maigret_simple_json_with_metadata_and_discovered_usernames() {
        let json = r#"{
            "GitHub": {
                "username": "octocat",
                "url_user": "https://github.com/octocat",
                "ids_usernames": {"octocat_alt": "username", "octocat": "username"},
                "ids_links": ["https://github.blog"],
                "status": {
                    "username": "octocat",
                    "site_name": "GitHub",
                    "url": "https://github.com/octocat",
                    "status": "Claimed",
                    "ids": {
                        "uid": "583231",
                        "fullname": "The Octocat",
                        "location": "San Francisco",
                        "follower_count": "25573",
                        "_extractor": "GitHub"
                    },
                    "tags": ["coding", "business"]
                },
                "http_status": 200,
                "rank": 10
            }
        }"#;
        let rows = parse_maigret_json(json, "octocat");
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].site, "GitHub");
        assert_eq!(rows[0].url, "https://github.com/octocat");
        assert_eq!(rows[0].status, "Claimed");
        assert_eq!(rows[0].tags, vec!["business", "coding"]);
        let meta: serde_json::Value =
            serde_json::from_str(rows[0].metadata.as_deref().unwrap()).unwrap();
        assert_eq!(meta["ids"]["fullname"], "The Octocat");
        assert!(meta["ids"].get("_extractor").is_none());
        assert_eq!(meta["discovered_usernames"][0], "octocat_alt");
    }
}
