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
        ParserType::SubfinderJsonl => parse_subfinder_line(trimmed),
        ParserType::HttpxJsonl => parse_httpx_line(trimmed),
        ParserType::NaabuJsonl => parse_naabu_line(trimmed),
        ParserType::TruffleHogJsonl => parse_trufflehog_line(trimmed),
        ParserType::GalleryDlLine => parse_gallery_dl_line(trimmed),
        // Batch / structured JSON parsers run once the tool completes
        ParserType::ExiftoolJson
        | ParserType::HarvesterJson
        | ParserType::UserScannerJson
        | ParserType::MaigretJson
        | ParserType::GhosttrackJson
        | ParserType::SocialAnalyzerJson
        | ParserType::YtdlpJson
        | ParserType::GhuntJson => None,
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
                confidence: None,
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
                    confidence: None,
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
        confidence: None,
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
                confidence: None,
                metadata: metadata_json,
            },
        ));
    }

    ranked.sort_by_key(|(rank, _)| *rank);
    ranked.into_iter().map(|(_, res)| res).collect()
}

/// Parses `scripts/ghosttrack_bridge.py` JSON output for `ip`, `phone`, and `username` modes.
pub fn parse_ghosttrack_json(raw: &str) -> Vec<ScanResult> {
    let trimmed = raw.trim();
    // Locate the JSON object in case any log lines preceded it
    let json_slice = match trimmed.find('{') {
        Some(idx) => &trimmed[idx..],
        None => return Vec::new(),
    };

    let Ok(val) = serde_json::from_str::<serde_json::Value>(json_slice) else {
        return Vec::new();
    };
    let mode = val.get("mode").and_then(|v| v.as_str()).unwrap_or("ip");
    let Some(items) = val.get("items").and_then(|v| v.as_array()) else {
        return Vec::new();
    };

    if mode == "username" {
        return items
            .iter()
            .filter_map(|item| {
                let obj = item.as_object()?;
                let site = obj.get("site")?.as_str()?.trim().to_string();
                let url = obj.get("url")?.as_str()?.trim().to_string();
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
                    category: None,
                    tags: Vec::new(),
                    confidence: None,
                    metadata: None,
                })
            })
            .collect();
    }

    // `ip` or `phone` -> Key/Value rows
    items
        .iter()
        .filter_map(|item| {
            let obj = item.as_object()?;
            let group = obj
                .get("group")
                .and_then(|v| v.as_str())
                .unwrap_or("General")
                .to_string();
            let key = obj.get("key")?.as_str()?.trim().to_string();
            let value = obj.get("value")?.as_str()?.trim().to_string();
            Some(ScanResult {
                id: Uuid::new_v4().to_string(),
                site: key,
                url: value,
                status: "Metadata".to_string(),
                category: Some(group),
                tags: Vec::new(),
                confidence: None,
                metadata: None,
            })
        })
        .collect()
}

/// Parses `social-analyzer --output json` output (`{"detected": [...]}`).
/// Extracts hostname-derived site name, profile link, confidence rate (0..100),
/// status (`good`/`maybe`), category, and OpenGraph/page metadata.
pub fn parse_social_analyzer_json(raw: &str) -> Vec<ScanResult> {
    let trimmed = raw.trim();
    let json_slice = match trimmed.find('{') {
        Some(idx) => &trimmed[idx..],
        None => return Vec::new(),
    };

    let Ok(val) = serde_json::from_str::<serde_json::Value>(json_slice) else {
        return Vec::new();
    };
    let Some(detected) = val.get("detected").and_then(|v| v.as_array()) else {
        return Vec::new();
    };

    let mut parsed: Vec<(f64, u64, ScanResult)> = Vec::new();

    for item in detected {
        let Some(obj) = item.as_object() else {
            continue;
        };
        let url = obj
            .get("link")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        if url.is_empty() {
            continue;
        }

        let site = derive_site_from_url(&url);

        let raw_status = obj
            .get("status")
            .and_then(|v| v.as_str())
            .unwrap_or("good")
            .trim();
        let status = match raw_status.to_lowercase().as_str() {
            "good" => "Found".to_string(),
            "maybe" => "Maybe".to_string(),
            "bad" => "Not Found".to_string(),
            other => other.to_string(),
        };

        // Parse rate like `"%100.0"` or `"75.5%"` or `100.0`
        let confidence: Option<f64> = obj.get("rate").and_then(|v| {
            if let Some(n) = v.as_f64() {
                Some(n)
            } else if let Some(s) = v.as_str() {
                let cleaned = s.replace('%', "").trim().to_string();
                cleaned.parse::<f64>().ok()
            } else {
                None
            }
        });

        let category = obj
            .get("type")
            .and_then(|v| v.as_str())
            .map(|s| s.trim())
            .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("unavailable"))
            .map(|s| s.split('>').last().unwrap_or(s).trim().to_string());

        let rank = obj.get("rank").and_then(|v| v.as_u64()).unwrap_or(u64::MAX);

        // Build metadata ids map from title, language, country, and `metadata` array
        let mut ids_map = serde_json::Map::new();
        for field in ["title", "language", "country"] {
            if let Some(s) = obj.get(field).and_then(|v| v.as_str()) {
                let t = s.trim();
                if !t.is_empty()
                    && !t.eq_ignore_ascii_case("unavailable")
                    && !t.eq_ignore_ascii_case("filtered")
                {
                    ids_map.insert(field.to_string(), serde_json::Value::String(t.to_string()));
                }
            }
        }
        if let Some(meta_arr) = obj.get("metadata").and_then(|v| v.as_array()) {
            for m in meta_arr {
                if let Some(m_obj) = m.as_object() {
                    let key = m_obj
                        .get("property")
                        .or_else(|| m_obj.get("name"))
                        .and_then(|v| v.as_str())
                        .map(str::trim)
                        .filter(|s| !s.is_empty());
                    let content = m_obj
                        .get("content")
                        .and_then(|v| v.as_str())
                        .map(str::trim)
                        .filter(|s| !s.is_empty());
                    if let (Some(k), Some(c)) = (key, content) {
                        ids_map.insert(k.to_string(), serde_json::Value::String(c.to_string()));
                    }
                }
            }
        }

        let metadata = if !ids_map.is_empty() {
            Some(
                serde_json::json!({
                    "ids": ids_map,
                    "rank": if rank == u64::MAX { None } else { Some(rank) },
                })
                .to_string(),
            )
        } else {
            None
        };

        let conf_sort = confidence.unwrap_or(0.0);
        parsed.push((
            conf_sort,
            rank,
            ScanResult {
                id: Uuid::new_v4().to_string(),
                site,
                url,
                status,
                category,
                tags: Vec::new(),
                confidence,
                metadata,
            },
        ));
    }

    // Sort highest confidence first, then lowest Alexa/site rank
    parsed.sort_by(|a, b| {
        b.0.partial_cmp(&a.0)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.1.cmp(&b.1))
    });
    parsed.into_iter().map(|(_, _, r)| r).collect()
}

fn derive_site_from_url(url: &str) -> String {
    let without_scheme = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .unwrap_or(url);
    let host = without_scheme
        .split('/')
        .next()
        .unwrap_or(without_scheme)
        .strip_prefix("www.")
        .unwrap_or(without_scheme.split('/').next().unwrap_or(without_scheme));
    host.to_string()
}

/// Parses `subfinder -json -silent` JSONL lines (`{"host":"api.example.com","source":"crtsh"}`).
fn parse_subfinder_line(line: &str) -> Option<ScanResult> {
    if !line.starts_with('{') {
        return None;
    }
    let val: serde_json::Value = serde_json::from_str(line).ok()?;
    let obj = val.as_object()?;
    let host = obj.get("host")?.as_str()?.trim().to_string();
    if host.is_empty() {
        return None;
    }
    let source = obj
        .get("source")
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    Some(ScanResult {
        id: Uuid::new_v4().to_string(),
        site: host.clone(),
        url: format!("https://{host}"),
        status: "Found".to_string(),
        category: source,
        tags: Vec::new(),
        confidence: None,
        metadata: None,
    })
}

/// Parses `httpx -json -silent -title -status-code -tech-detect -ip` JSONL lines.
fn parse_httpx_line(line: &str) -> Option<ScanResult> {
    if !line.starts_with('{') {
        return None;
    }
    let val: serde_json::Value = serde_json::from_str(line).ok()?;
    let obj = val.as_object()?;
    let url = obj.get("url")?.as_str()?.trim().to_string();
    if url.is_empty() {
        return None;
    }
    let status_code = obj
        .get("status_code")
        .and_then(|v| v.as_i64())
        .map(|c| c.to_string())
        .unwrap_or_else(|| "Live".to_string());
    let title = obj
        .get("title")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string());
    let host_ip = obj
        .get("host")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string());
    let tech: Vec<String> = obj
        .get("tech")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(|s| s.trim().to_string()))
                .filter(|s| !s.is_empty())
                .collect()
        })
        .unwrap_or_default();

    let mut ids_map = serde_json::Map::new();
    if let Some(ref t) = title {
        ids_map.insert("title".to_string(), serde_json::Value::String(t.clone()));
    }
    if let Some(ref ip) = host_ip {
        ids_map.insert("ip".to_string(), serde_json::Value::String(ip.clone()));
    }
    if !tech.is_empty() {
        ids_map.insert(
            "tech".to_string(),
            serde_json::Value::String(tech.join(", ")),
        );
    }
    if let Some(ws) = obj.get("webserver").and_then(|v| v.as_str()) {
        ids_map.insert(
            "webserver".to_string(),
            serde_json::Value::String(ws.to_string()),
        );
    }

    let site_label = title
        .clone()
        .unwrap_or_else(|| derive_site_from_url(&url));

    Some(ScanResult {
        id: Uuid::new_v4().to_string(),
        site: site_label,
        url,
        status: status_code,
        category: host_ip,
        tags: tech,
        confidence: None,
        metadata: if !ids_map.is_empty() {
            Some(serde_json::json!({ "ids": ids_map }).to_string())
        } else {
            None
        },
    })
}

/// Parses `naabu -json -silent` JSONL lines (`{"host":"...","ip":"...","port":443,"protocol":"tcp"}`).
fn parse_naabu_line(line: &str) -> Option<ScanResult> {
    if !line.starts_with('{') {
        return None;
    }
    let val: serde_json::Value = serde_json::from_str(line).ok()?;
    let obj = val.as_object()?;
    let port = obj.get("port")?.as_u64()?;
    let host = obj
        .get("host")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let ip = obj
        .get("ip")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let protocol = obj
        .get("protocol")
        .and_then(|v| v.as_str())
        .unwrap_or("tcp")
        .trim()
        .to_uppercase();

    let display_host = if !host.is_empty() { host.clone() } else { ip.clone() };
    let mut ids_map = serde_json::Map::new();
    if !host.is_empty() {
        ids_map.insert("host".to_string(), serde_json::Value::String(host));
    }
    if !ip.is_empty() {
        ids_map.insert("ip".to_string(), serde_json::Value::String(ip.clone()));
    }
    ids_map.insert("port".to_string(), serde_json::Value::String(port.to_string()));
    ids_map.insert("protocol".to_string(), serde_json::Value::String(protocol.clone()));

    Some(ScanResult {
        id: Uuid::new_v4().to_string(),
        site: format!("{display_host}:{port}"),
        url: if !ip.is_empty() {
            format!("{ip}:{port}")
        } else {
            format!("{display_host}:{port}")
        },
        status: format!("Open ({protocol})"),
        category: Some(format!("Port {port}")),
        tags: vec![protocol.to_lowercase()],
        confidence: None,
        metadata: Some(serde_json::json!({ "ids": ids_map }).to_string()),
    })
}

fn mask_secret(raw: &str) -> String {
    let chars: Vec<char> = raw.trim().chars().collect();
    if chars.len() <= 8 {
        return "••••••••".to_string();
    }
    let prefix: String = chars[..4].iter().collect();
    let suffix: String = chars[chars.len() - 4..].iter().collect();
    format!("{prefix}••••••••{suffix}")
}

/// Parses `trufflehog --json` JSONL findings, masking raw secrets in the main table
/// while preserving details in the expandable metadata drawer.
fn parse_trufflehog_line(line: &str) -> Option<ScanResult> {
    if !line.starts_with('{') {
        return None;
    }
    let val: serde_json::Value = serde_json::from_str(line).ok()?;
    let obj = val.as_object()?;
    let detector = obj.get("DetectorName")?.as_str()?.trim().to_string();
    if detector.is_empty() {
        return None;
    }
    let verified = obj
        .get("Verified")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let raw_secret = obj
        .get("Raw")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let masked = mask_secret(&raw_secret);

    // Extract SourceMetadata.Data.<Git|Github|Filesystem>.{file,commit,repository,link}
    let mut file_path = String::new();
    let mut commit = String::new();
    let mut repo = String::new();
    let mut link = String::new();

    if let Some(data_obj) = obj
        .get("SourceMetadata")
        .and_then(|s| s.get("Data"))
        .and_then(|d| d.as_object())
    {
        for (_, src_val) in data_obj {
            if let Some(src_obj) = src_val.as_object() {
                if let Some(f) = src_obj.get("file").and_then(|v| v.as_str()) {
                    file_path = f.to_string();
                }
                if let Some(c) = src_obj.get("commit").and_then(|v| v.as_str()) {
                    commit = c.chars().take(10).collect();
                }
                if let Some(r) = src_obj.get("repository").and_then(|v| v.as_str()) {
                    repo = r.to_string();
                }
                if let Some(l) = src_obj.get("link").and_then(|v| v.as_str()) {
                    link = l.to_string();
                }
            }
        }
    }

    let mut ids_map = serde_json::Map::new();
    ids_map.insert(
        "detector".to_string(),
        serde_json::Value::String(detector.clone()),
    );
    ids_map.insert(
        "verified".to_string(),
        serde_json::Value::String(verified.to_string()),
    );
    if !file_path.is_empty() {
        ids_map.insert("file".to_string(), serde_json::Value::String(file_path.clone()));
    }
    if !commit.is_empty() {
        ids_map.insert("commit".to_string(), serde_json::Value::String(commit));
    }
    if !repo.is_empty() {
        ids_map.insert("repository".to_string(), serde_json::Value::String(repo));
    }
    if !raw_secret.is_empty() {
        ids_map.insert(
            "secret_preview".to_string(),
            serde_json::Value::String(masked.clone()),
        );
        ids_map.insert("raw_secret".to_string(), serde_json::Value::String(raw_secret));
    }

    let url_or_preview = if !link.is_empty() {
        link
    } else if !file_path.is_empty() {
        format!("{file_path} ({masked})")
    } else {
        masked
    };

    Some(ScanResult {
        id: Uuid::new_v4().to_string(),
        site: detector,
        url: url_or_preview,
        status: if verified {
            "Verified".to_string()
        } else {
            "Unverified".to_string()
        },
        category: if !file_path.is_empty() {
            Some(file_path)
        } else {
            None
        },
        tags: vec![if verified { "verified" } else { "unverified" }.to_string()],
        confidence: None,
        metadata: Some(serde_json::json!({ "ids": ids_map }).to_string()),
    })
}

/// Parses `gallery-dl -g <url>` output lines (direct media URLs).
fn parse_gallery_dl_line(line: &str) -> Option<ScanResult> {
    let trimmed = line.trim();
    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        let host = derive_site_from_url(trimmed);
        return Some(ScanResult {
            id: Uuid::new_v4().to_string(),
            site: host,
            url: trimmed.to_string(),
            status: "Found".to_string(),
            category: Some("Media".to_string()),
            tags: Vec::new(),
            confidence: None,
            metadata: None,
        });
    }
    None
}

/// Parses `yt-dlp --dump-json --no-download <url>` output into Key/Value metadata rows.
pub fn parse_ytdlp_json(raw: &str) -> Vec<ScanResult> {
    let trimmed = raw.trim();
    let json_slice = match trimmed.find('{') {
        Some(idx) => &trimmed[idx..],
        None => return Vec::new(),
    };
    let Ok(val) = serde_json::from_str::<serde_json::Value>(json_slice) else {
        return Vec::new();
    };
    let Some(obj) = val.as_object() else {
        return Vec::new();
    };

    let fields = [
        ("Media", "Title", "title"),
        ("Media", "Uploader", "uploader"),
        ("Media", "Channel", "channel"),
        ("Media", "Channel URL", "channel_url"),
        ("Media", "Upload Date", "upload_date"),
        ("Media", "Duration (s)", "duration"),
        ("Media", "View Count", "view_count"),
        ("Media", "Like Count", "like_count"),
        ("Media", "Comment Count", "comment_count"),
        ("Media", "Extractor", "extractor_key"),
        ("Media", "Webpage URL", "webpage_url"),
        ("Media", "Thumbnail", "thumbnail"),
        ("Media", "Resolution", "resolution"),
        ("Details", "Description", "description"),
    ];

    let mut results = Vec::new();
    for (group, label, key) in fields {
        if let Some(v) = obj.get(key) {
            let text = match v {
                serde_json::Value::String(s) => s.trim().to_string(),
                serde_json::Value::Number(n) => n.to_string(),
                serde_json::Value::Bool(b) => b.to_string(),
                _ => continue,
            };
            if text.is_empty() {
                continue;
            }
            results.push(ScanResult {
                id: Uuid::new_v4().to_string(),
                site: label.to_string(),
                url: text,
                status: "Metadata".to_string(),
                category: Some(group.to_string()),
                tags: Vec::new(),
                confidence: None,
                metadata: None,
            });
        }
    }

    results
}

/// Parses `ghunt email <target> --json <report>` output into flattened Key/Value rows.
pub fn parse_ghunt_json(raw: &str) -> Vec<ScanResult> {
    let Ok(val) = serde_json::from_str::<serde_json::Value>(raw.trim()) else {
        return Vec::new();
    };
    let mut results = Vec::new();

    fn flatten(
        group: &str,
        prefix: &str,
        val: &serde_json::Value,
        out: &mut Vec<ScanResult>,
    ) {
        match val {
            serde_json::Value::Object(map) => {
                for (k, v) in map {
                    let next_group = if prefix.is_empty() { k.as_str() } else { group };
                    let next_prefix = if prefix.is_empty() {
                        k.clone()
                    } else {
                        format!("{prefix}.{k}")
                    };
                    flatten(next_group, &next_prefix, v, out);
                }
            }
            serde_json::Value::Array(arr) => {
                if arr.is_empty() {
                    return;
                }
                let primitives: Vec<String> = arr
                    .iter()
                    .filter_map(|el| match el {
                        serde_json::Value::String(s) => Some(s.clone()),
                        serde_json::Value::Number(n) => Some(n.to_string()),
                        _ => None,
                    })
                    .collect();
                if primitives.len() == arr.len() {
                    out.push(ScanResult {
                        id: Uuid::new_v4().to_string(),
                        site: prefix.to_string(),
                        url: primitives.join(", "),
                        status: "Metadata".to_string(),
                        category: Some(group.to_string()),
                        tags: Vec::new(),
                        confidence: None,
                        metadata: None,
                    });
                } else {
                    for (idx, el) in arr.iter().enumerate() {
                        flatten(group, &format!("{prefix}[{idx}]"), el, out);
                    }
                }
            }
            serde_json::Value::String(s) if !s.trim().is_empty() => {
                out.push(ScanResult {
                    id: Uuid::new_v4().to_string(),
                    site: prefix.to_string(),
                    url: s.trim().to_string(),
                    status: "Metadata".to_string(),
                    category: Some(group.to_string()),
                    tags: Vec::new(),
                    confidence: None,
                    metadata: None,
                });
            }
            serde_json::Value::Number(n) => {
                out.push(ScanResult {
                    id: Uuid::new_v4().to_string(),
                    site: prefix.to_string(),
                    url: n.to_string(),
                    status: "Metadata".to_string(),
                    category: Some(group.to_string()),
                    tags: Vec::new(),
                    confidence: None,
                    metadata: None,
                });
            }
            serde_json::Value::Bool(b) => {
                out.push(ScanResult {
                    id: Uuid::new_v4().to_string(),
                    site: prefix.to_string(),
                    url: b.to_string(),
                    status: "Metadata".to_string(),
                    category: Some(group.to_string()),
                    tags: Vec::new(),
                    confidence: None,
                    metadata: None,
                });
            }
            _ => {}
        }
    }

    flatten("GHunt", "", &val, &mut results);
    results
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
        confidence: None,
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
        confidence: None,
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
        confidence: None,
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
                    confidence: None,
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

    #[test]
    fn parses_ghosttrack_ip_and_username_json() {
        let ip_json = r#"{"mode":"ip","target":"8.8.8.8","items":[{"group":"Location","key":"City","value":"San Jose"},{"group":"GPS","key":"GPSLatitude","value":"37.339"},{"group":"GPS","key":"GPSLongitude","value":"-121.895"}]}"#;
        let ip_rows = parse_ghosttrack_json(ip_json);
        assert_eq!(ip_rows.len(), 3);
        assert_eq!(ip_rows[0].category.as_deref(), Some("Location"));
        assert_eq!(ip_rows[0].site, "City");
        assert_eq!(ip_rows[0].url, "San Jose");

        let user_json = r#"{"mode":"username","target":"octocat","items":[{"site":"GitHub","url":"https://www.github.com/octocat","status":"Found"}]}"#;
        let user_rows = parse_ghosttrack_json(user_json);
        assert_eq!(user_rows.len(), 1);
        assert_eq!(user_rows[0].site, "GitHub");
        assert_eq!(user_rows[0].status, "Found");
    }

    #[test]
    fn parses_social_analyzer_json_with_confidence_and_metadata() {
        let sa_json = r#"{"detected":[
            {"link":"https://facebook.com/octocat","rate":"%100.0","status":"good","rank":6,"country":"United States","language":"English","title":"Octocat","type":"Tech > Social Networks","metadata":[{"property":"og:title","content":"Octocat Profile"}]},
            {"link":"https://example.org/octocat","rate":"%62.5","status":"maybe","rank":20,"type":"unavailable","metadata":[]}
        ]}"#;
        let rows = parse_social_analyzer_json(sa_json);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].site, "facebook.com");
        assert_eq!(rows[0].confidence, Some(100.0));
        assert_eq!(rows[0].status, "Found");
        assert_eq!(rows[0].category.as_deref(), Some("Social Networks"));
        let meta: serde_json::Value =
            serde_json::from_str(rows[0].metadata.as_deref().unwrap()).unwrap();
        assert_eq!(meta["ids"]["og:title"], "Octocat Profile");
        assert_eq!(rows[1].confidence, Some(62.5));
        assert_eq!(rows[1].status, "Maybe");
    }

    #[test]
    fn parses_subfinder_httpx_naabu_and_trufflehog_jsonl() {
        let sf = parse_output_line(
            &ParserType::SubfinderJsonl,
            None,
            r#"{"host":"api.example.com","source":"crtsh"}"#,
        )
        .unwrap();
        assert_eq!(sf.site, "api.example.com");
        assert_eq!(sf.category.as_deref(), Some("crtsh"));

        let hx = parse_output_line(
            &ParserType::HttpxJsonl,
            None,
            r#"{"url":"https://api.example.com","status_code":200,"title":"Example API","host":"93.184.216.34","tech":["Cloudflare","Nginx"]}"#,
        )
        .unwrap();
        assert_eq!(hx.status, "200");
        assert_eq!(hx.tags, vec!["Cloudflare", "Nginx"]);

        let nb = parse_output_line(
            &ParserType::NaabuJsonl,
            None,
            r#"{"host":"example.com","ip":"93.184.216.34","port":443,"protocol":"tcp"}"#,
        )
        .unwrap();
        assert_eq!(nb.site, "example.com:443");
        assert_eq!(nb.status, "Open (TCP)");

        let th = parse_output_line(
            &ParserType::TruffleHogJsonl,
            None,
            r#"{"DetectorName":"AWS","Verified":true,"Raw":"AKIAIOSFODNN7EXAMPLE","SourceMetadata":{"Data":{"Github":{"file":"config.env","commit":"abc1234567"}}}}"#,
        )
        .unwrap();
        assert_eq!(th.site, "AWS");
        assert_eq!(th.status, "Verified");
        assert!(th.url.contains("AKIA••••••••MPLE"));
    }
}
