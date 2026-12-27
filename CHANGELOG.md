# Changelog

All notable changes to `thinkxray` are documented in this file.

## [0.4.0] - 2026-12-27

### Added
- **Local Loopback Dashboard (`thinkxray ui`):** Zero-egress `127.0.0.1:7891` web dashboard embedded directly inside the 794 KB Rust binary. Auto-loads `~/.claude`, `~/.codex`, `~/.gemini`, `~/.local/share/opencode`, and `~/.cursor` sessions on disk with agent filter chips, live `Rescan Disk`, and a **Reconstructed Session Inspector** showing every tool call, `[DUP READ - WASTED]` flag, turn-by-turn cache-read series, and reasoning step (strict CSP + CSRF `X-Thinkxray-Token` + `Sec-Fetch-Site` / `Origin` protection).
- **Prefix-Cache Collapse Detector (`CACHE-DROP`):** Tracks turn-over-turn `cache_read` tokens across Claude Code, Codex, Gemini, and OpenCode sessions to catch `>= 50%` prefix-cache drops forcing expensive re-prefill spikes (e.g., `490k -> 19k`).
- **One-Command Stop Hook Installer (`thinkxray hook install`):** Non-destructively merges `thinkxray hook` into `~/.claude/settings.json` / `.claude/settings.json` and `~/.cursor/hooks.json` (`--target claude|cursor|all`, `--project`, `--fail-on-waste`, `--dry-run`, `--uninstall`) while preserving existing keys and hooks.
- **Zero-Install `npx thinkxray` Launcher (`npm/`):** Cross-platform Node launcher verifying SHA-256 against GitHub Release `sha256sums.txt`.
- **Dec 2026 Frontier Model Pricing & Browser Session Inspector:** Added `claude-opus-5-5`/`5-6` (`$4/$20/$0.20`), `claude-sonnet-5-5`/`5-6` (`$2/$10/$0.10`), `gpt-6.3-astra` (`$8/$40` + `>272k` long-context surcharge), `gemini-helium` (`$1.50/$7.50`), and `kimi-k3` (`$0.60/$2.50`), plus `inspect_session_detail` WASM export for browser RAM session inspection.

## [0.3.0] - 2026-12-25

### Added
- **5-Harness Auto-Discovery (`OpenCode` + `Cursor`):** Expanded `thinkxray scan` (`--agent claude|codex|gemini|opencode|cursor|all`) to auto-discover OpenCode (`~/.local/share/opencode/storage`, `~/.opencode`) and Cursor Agent (`~/.cursor/projects`) transcripts alongside Claude Code, Codex CLI, and Gemini / Antigravity.
- **Real-Time Stop Hook (`thinkxray hook`):** Reads Claude Code / Cursor hook stdin JSON (`transcript_path`) or `--transcript <PATH>` in `< 2 ms`, emits `--format json` (`systemMessage` + optional `decision: "block"` with `--fail-on-waste`), and prints copy-paste `.claude/settings.json` config via `--print-config`.
- **Browser Rust-WASM Session Scan & Dropzone:** Added pure in-memory `scan_in_memory_sessions` / `scan_bundle_json` in `thinkxray-core` plus `scan_session_bundle` and `render_scan_card` WASM exports, powering the new **Session Scan** tab and local `.jsonl`/`.json` drag-and-drop analyzer in `web/`.
- **MCP 2.x & `inspect_session` Tool:** Added MCP `2025-11-25` protocol negotiation and a dedicated `inspect_session` tool in `thinkxray mcp`.
- **Frontier Model Pricing:** Added DeepSeek R1/V3/V4, Qwen 3/QwQ, GPT-5.2/GPT-6, and Gemini 2.5–4 pricing bands.
- **Multi-Harness Packaging & Visual Proof:** Added `.codex-plugin/plugin.json`, `.cursor-plugin/plugin.json`, `mcp_config.json`, animated `docs/screenshots/hero.gif`, `docs/screenshots/studio-live.png`, `docs/screenshots/social-preview.png`, and `cargo-zigbuild` Darwin release builds.

## [0.2.0] - 2026-12-22

### Added
- **Zero-config local coding-agent session scanner (`thinkxray scan` / `thinkxray local`):**
  - Auto-discovers session logs already on disk across Claude Code (`~/.claude/projects/**/*.jsonl`), Codex CLI (`~/.codex/sessions/**/*.jsonl`), and Gemini / Antigravity (`~/.gemini/**/*.json*`), or any custom path via `--dir <PATH>`.
  - Extracts input, output, cache-read, cache-write, and thinking/reasoning tokens plus transparent estimated API cost (USD) per model family (Claude Opus/Sonnet/Haiku, GPT-5/Codex/o3/o4-mini, Gemini Pro/Flash).
  - Detects **blind / duplicate file reads** (repeated `Read` / `read_file` / `view_file` calls on the same path without an intervening `Edit` / `Write`), consecutive tool-retry loops, reasoning oscillation loops, Overthinking Tax %, and tool-output grounding mismatches.
  - Supports `--agent <all|claude|codex|gemini>`, `--limit <N>`, `--format <text|json|markdown|svg>`, `--out <PATH>`, and `--fail-on-waste` (exit code `2`).
  - Renders a strict-CSP-clean SVG summary card (`render_scan_svg`) with zero inline `<style>` tags.
- **MCP Tool (`scan_local_sessions`):** Exposed via `thinkxray mcp` over both newline-delimited and `Content-Length:` JSON-RPC 2.0 framing.
- **Docs & Localization:** Added Japanese documentation (`README.ja.md`), updated English (`README.md`) and Simplified Chinese (`README.zh-CN.md`) READMEs, generated `docs/scan-preview.svg`, and updated `SKILL.md`, `skills/thinkxray/SKILL.md`, and `.agents/skills/thinkxray/SKILL.md`.

## [0.1.0] - 2026-12-18

### Added
- Initial release with offline `analyze`, `timeline`, `diff`, `check`, `mcp`, and `completion` commands, zero-dependency Rust core, 223 KB browser Rust-WASM playground, and GitHub Action (`sagox/thinkxray@v0.1.0`).
