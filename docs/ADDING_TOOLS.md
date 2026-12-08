# Adding New OSINT CLI Tools to Nimue

Nimue uses a data-driven tool registry stored in `<app_data_dir>/tools.json` (and seeded from `src-tauri/src/registry.rs`). You can add a new CLI tool without touching any frontend code.

## Tool Definition Schema

Each entry in `tools.json` has the following shape:

```json
{
  "id": "unique-tool-id",
  "name": "Display Name",
  "description": "Short one-line description shown in the scan header.",
  "executable": "binary-or-command (e.g. maigret, /path/to/venv/bin/maigret, or python3 -m maigret)",
  "default_args": ["--flag-always-passed"],
  "version_args": ["--version"],
  "target_placeholder": "Enter username or email",
  "supported_flags": [
    {
      "id": "timeout",
      "label": "Timeout (s)",
      "flag": "--timeout",
      "kind": "number",
      "description": "Request timeout in seconds.",
      "default_value": 10,
      "placeholder": "10",
      "min": 1,
      "max": 120
    }
  ],
  "parser_type": "sherlock_line | regex_line | json_lines | csv_line",
  "parser_pattern": null,
  "docs_url": "https://github.com/..."
}
```

### Supported `parser_type` Values

| Parser Type | Behavior |
| --- | --- |
| `sherlock_line` | Parses `[+] SiteName: https://...` lines (strips ANSI color codes automatically). |
| `regex_line` | Uses `parser_pattern` with named capture groups `(?P<site>...)`, `(?P<url>...)`, and optional `(?P<status>...)`. |
| `json_lines` | Parses newline-delimited JSON objects containing `site`/`name` and `url`/`url_user`. |
| `csv_line` | Parses Sherlock-style CSV rows where column 4 is `Claimed` or `Found`. |

---

## Example 1: Registering Maigret

Append this object to the array in `<app_data_dir>/tools.json`:

```json
{
  "id": "maigret",
  "name": "Maigret",
  "description": "Collect a dossier on a person by username across 3000+ sites.",
  "executable": "maigret",
  "default_args": ["--no-progressbar"],
  "version_args": ["--version"],
  "target_placeholder": "Enter username (e.g. johndoe)",
  "supported_flags": [
    {
      "id": "timeout",
      "label": "Timeout (s)",
      "flag": "--timeout",
      "kind": "number",
      "description": "Time in seconds to wait for response.",
      "default_value": 10,
      "placeholder": "10",
      "min": 1,
      "max": 120
    },
    {
      "id": "top_sites",
      "label": "Top Sites Limit",
      "flag": "--top-sites",
      "kind": "number",
      "description": "Count of top sites to check.",
      "default_value": 500,
      "placeholder": "500",
      "min": 10,
      "max": 3000
    },
    {
      "id": "all_sites",
      "label": "Check All Sites",
      "flag": "-a",
      "kind": "boolean",
      "description": "Use all sites for scan.",
      "default_value": false
    }
  ],
  "parser_type": "sherlock_line",
  "parser_pattern": null,
  "docs_url": "https://github.com/soxoj/maigret"
}
```

## Example 2: Registering Holehe (Email OSINT)

Holehe prints `[+] domain.com` lines for registered email accounts. You can capture them with `regex_line`:

```json
{
  "id": "holehe",
  "name": "Holehe",
  "description": "Check if an email address is attached to accounts on 120+ sites.",
  "executable": "holehe",
  "default_args": ["--only-used", "--no-color"],
  "version_args": ["--help"],
  "target_placeholder": "Enter email address (e.g. user@example.com)",
  "supported_flags": [
    {
      "id": "timeout",
      "label": "Timeout (s)",
      "flag": "-T",
      "kind": "number",
      "description": "Max request timeout in seconds.",
      "default_value": 10,
      "placeholder": "10",
      "min": 1,
      "max": 60
    }
  ],
  "parser_type": "regex_line",
  "parser_pattern": "^\\[\\+\\]\\s+(?P<site>\\S+)",
  "docs_url": "https://github.com/megadose/holehe"
}
```

> **Note:** For `regex_line`, if a tool outputs a domain instead of a full URL, you can also add a custom `ParserType` variant in `src-tauri/src/parser.rs` (e.g., `HoleheLine`) to normalize `domain.com` into `https://domain.com`.
