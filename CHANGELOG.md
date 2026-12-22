# Changelog

All notable changes to `thinkxray` are documented in this file.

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
