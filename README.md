# Nimue

A lightweight, personal-use desktop GUI wrapper for CLI-based OSINT tools — starting with **Sherlock** — built with **Tauri v2**, **React**, **TypeScript**, and **Tailwind CSS**.

## Features

- **Async Subprocess Runner & Live Streaming:** Spawns local CLI tools with `tokio::process::Command` and streams `stdout`/`stderr` line-by-line to the UI via Tauri events (`scan:output`, `scan:result`, `scan:status`, `scan:complete`).
- **Clean Cancellation:** Track active scans in Rust and terminate running subprocesses immediately via `cancel_scan`.
- **Sherlock Ready Out of the Box:** Parses `[+] Site: URL` lines (with ANSI stripping), supports `--timeout`, `--nsfw`, `--proxy`, `--site`, `--tor`, and arbitrary extra flags.
- **High-Density Dark UI (Linear Design System):** Fixed 240px sidebar, 36px high-density rows, keyboard-first navigation (`⌘K` Command Palette, `⌘1`/`⌘2`/`⌘3` views, `⌘\`` Raw Terminal Drawer).
- **Local Scan History & Exports:** Automatically persists completed scans as JSON in your local app data directory, with search, full raw log replay, and one-click JSON/CSV export.
- **Extensible Tool Registry:** Configure custom venv binaries or `python3 -m <tool>` commands in Settings, verify with **Test Connection** (`--version`), and register additional tools like Maigret or Holehe.

## Prerequisites

- **Node.js** 20+ and **pnpm**
- **Rust** toolchain (`rustup`, `cargo`)
- **Sherlock** (installed via `pipx`, `uv`, or a Python virtualenv)

## Development

```bash
pnpm install
pnpm tauri dev
```

## Building

```bash
pnpm build
pnpm tauri build
```

## Keyboard Shortcuts

| Shortcut | Action |
| --- | --- |
| `⌘K` / `Ctrl+K` | Open Command Palette |
| `⌘1` / `Ctrl+1` | New Scan |
| `⌘2` / `Ctrl+2` | Scan History |
| `⌘3` / `Ctrl+3` | Tools & Settings |
| `⌘\`` / `Ctrl+\`` | Toggle Raw Terminal Drawer |

## Adding More Tools

See [docs/ADDING_TOOLS.md](docs/ADDING_TOOLS.md) for examples of registering **Maigret**, **Holehe**, or custom OSINT CLIs.
