---
name: thinkxray
description: Zero-config local coding-agent dashboard (thinkxray ui), token/cache-collapse auditor, Stop hook installer, and reasoning trace X-Ray (~/.claude, ~/.codex, ~/.gemini, ~/.opencode, ~/.cursor). Audits API spend, prefix-cache collapses, blind duplicate file reads, Overthinking Tax %, oscillation loops, and tool-output grounding mismatches with zero LLM calls.
---
# thinkxray — Local Coding-Agent Dashboard, Cache-Drop & Loop X-Ray

Use `thinkxray` to audit local coding-agent sessions and reasoning traces strictly offline (zero LLM calls, zero network uploads, zero telemetry).

## CLI Quick Commands

```bash
# 1. Launch local 127.0.0.1 dashboard pre-loaded with ~/.claude, ~/.codex, ~/.gemini, ~/.opencode, ~/.cursor
thinkxray ui
thinkxray scan --fail-on-waste   # exits 2 if loops, duplicate reads, or prefix-cache drops found

# 2. Wire Stop hook in 1 command (preserves existing hooks/settings)
thinkxray hook install --target claude --fail-on-waste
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
- `scan_local_sessions` — Auto-discovers `~/.claude`, `~/.codex`, `~/.gemini`, `~/.local/share/opencode`, and `~/.cursor` logs (or custom `dir`) to report token burn, estimated USD cost, prefix-cache collapses (`CACHE-DROP`), blind duplicate file reads (`DUP-READ`), loops, and grounding mismatches.
- `inspect_session` — Audits a single `.jsonl` or `.json` session transcript file for cost, duplicate reads, cache drops, loops, and remediation recommendations.
- `analyze_reasoning_trace` — Phase segmentation, Overthinking Tax %, 5-gram oscillation loops, truncation & grounding diagnostics.
- `diff_reasoning_traces` — Before/after token, Overthinking Tax, backtrack, loop, and grounding regression comparison.
- `verify_tool_grounding` — Cross-checks concrete tokens (exit codes, failure counts, row counts, file paths) in `tool_result` blocks against reasoning and final answer claims.
- `render_timeline_svg` — Self-contained SVG Reasoning Phase Strip and Loop Heatmap.

## Diagnostic Workflow

1. Run `thinkxray ui` or `scan_local_sessions` to surface the highest-cost sessions, prefix-cache collapses (`CACHE-DROP`), and blind duplicate file reads (`DUP-READ`).
2. Fix **Blind / Duplicate File Reads** (`DUP-READ`): pin key module summaries in `CLAUDE.md` / `AGENTS.md` or read targeted line ranges once so the agent stops re-reading unchanged files every turn.
3. Fix **Prefix-Cache Collapse** (`CACHE-DROP`): keep system prompts, `CLAUDE.md`, and MCP tool schemas immutable mid-session so cached prefixes don't reset (`490k -> 19k`) and trigger 10x input spend.
4. Run `thinkxray hook install` to catch waste at the end of every agent turn automatically.
