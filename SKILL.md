---
name: thinkxray
description: Zero-config offline X-Ray for local coding-agent sessions (~/.claude, ~/.codex, ~/.gemini, ~/.opencode, ~/.cursor), Stop hooks, and reasoning traces (<think>, OpenAI, Anthropic, Gemini, DeepSeek, Qwen). Audits token burn, estimated API cost, blind duplicate file reads, Overthinking Tax %, oscillation loops, and tool-output grounding mismatches with zero LLM calls.
---
# thinkxray — Zero-Config Coding-Agent Session & Reasoning Trace X-Ray

Use `thinkxray` to audit local coding-agent sessions and reasoning traces strictly offline (zero LLM calls, zero network uploads, zero telemetry).

## CLI Quick Commands

```bash
# 1. Zero-config scan across local ~/.claude, ~/.codex, ~/.gemini, ~/.opencode, ~/.cursor sessions
thinkxray scan
thinkxray scan --agent opencode --limit 10 --format markdown
thinkxray scan --dir ./artifacts/sessions --format svg --out scan-preview.svg
thinkxray scan --fail-on-waste   # exits 2 if loops, duplicate reads, or high waste found

# 2. Real-time Stop hook integration
thinkxray hook --print-config
thinkxray hook --transcript ~/.claude/projects/app/session.jsonl --format json --fail-on-waste

# 3. Single-trace analysis, diff & CI gates
pbpaste | thinkxray
thinkxray analyze fixtures/deepseek_loop.txt --format json --share-url
thinkxray timeline fixtures/deepseek_loop.txt --out timeline.svg
thinkxray diff fixtures/deepseek_loop.txt fixtures/deepseek_clean.txt --fail-on-regression 5
thinkxray check fixtures/claude_agent_grounding.jsonl --fail-on-loop --max-overthinking 35 --require-grounded
```

## MCP 2.x Server Mode

Run `thinkxray mcp` as an offline stdio MCP server supporting MCP `2025-11-25` and `2024-11-05` over both newline-delimited and `Content-Length:` JSON-RPC 2.0 framing, exposing 6 deterministic tools:
- `scan_local_sessions` — Auto-discovers `~/.claude`, `~/.codex`, `~/.gemini`, `~/.local/share/opencode`, and `~/.cursor` logs (or custom `dir`) to report token burn, estimated USD cost, thinking share %, blind duplicate file reads, loops, and grounding mismatches.
- `inspect_session` — Audits a single `.jsonl` or `.json` session transcript file for cost, duplicate reads, loops, and remediation recommendations.
- `analyze_reasoning_trace` — Phase segmentation, Overthinking Tax %, 5-gram oscillation loops, truncation & grounding diagnostics.
- `diff_reasoning_traces` — Before/after token, Overthinking Tax, backtrack, loop, and grounding regression comparison.
- `verify_tool_grounding` — Cross-checks concrete tokens (exit codes, failure counts, row counts, file paths) in `tool_result` blocks against reasoning and final answer claims.
- `render_timeline_svg` — Self-contained SVG Reasoning Phase Strip & Loop Heatmap.

## Diagnostic Workflow

1. Run `scan_local_sessions` (or `thinkxray scan`) to identify the highest-cost and highest-waste local coding-agent sessions first.
2. Fix **Blind / Duplicate File Reads** (`DUP-READ`): pin key module summaries in `CLAUDE.md` / `AGENTS.md` or read targeted line ranges once so the agent stops re-reading unchanged files every turn.
3. Wire `thinkxray hook` as a Claude Code / Cursor `Stop` hook or run `verify_tool_grounding` / `diff_reasoning_traces` to prevent reasoning loops and ungrounded claims from shipping.
