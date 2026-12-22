---
name: thinkxray
description: Zero-config offline X-Ray for local coding-agent sessions (~/.claude, ~/.codex, ~/.gemini) and reasoning traces (<think>, OpenAI, Anthropic, Gemini). Audits token burn, estimated API cost, blind duplicate file reads, Overthinking Tax %, oscillation loops, and tool-output grounding mismatches with zero LLM calls.
---
# thinkxray — Zero-Config Coding-Agent Session & Reasoning Trace X-Ray

Use `thinkxray` to audit local coding-agent sessions and reasoning traces strictly offline (zero LLM calls, zero network uploads, zero telemetry).

## CLI Quick Commands

```bash
# 1. Zero-config scan across local ~/.claude, ~/.codex, ~/.gemini sessions
thinkxray scan
thinkxray scan --agent claude --limit 10 --format markdown
thinkxray scan --dir ./artifacts/sessions --format svg --out scan-preview.svg
thinkxray scan --fail-on-waste   # exits 2 if loops, duplicate reads, or high waste found

# 2. Single-trace analysis, diff & CI gates
pbpaste | thinkxray
thinkxray analyze fixtures/deepseek_loop.txt --format json --share-url
thinkxray timeline fixtures/deepseek_loop.txt --out timeline.svg
thinkxray diff fixtures/deepseek_loop.txt fixtures/deepseek_clean.txt --fail-on-regression 5
thinkxray check fixtures/claude_agent_grounding.jsonl --fail-on-loop --max-overthinking 35 --require-grounded
```

## MCP Server Mode

Run `thinkxray mcp` as an offline stdio MCP server supporting both newline-delimited and `Content-Length:` JSON-RPC 2.0 framing, exposing 5 deterministic tools:
- `scan_local_sessions` — Auto-discovers `~/.claude`, `~/.codex`, and `~/.gemini` logs (or custom `dir`) to report token burn, estimated USD cost, thinking share %, blind duplicate file reads, loops, and grounding mismatches.
- `analyze_reasoning_trace` — Phase segmentation, Overthinking Tax %, 5-gram oscillation loops, truncation & grounding diagnostics.
- `diff_reasoning_traces` — Before/after token, Overthinking Tax, backtrack, loop, and grounding regression comparison.
- `verify_tool_grounding` — Cross-checks concrete tokens (exit codes, failure counts, row counts, file paths) in `tool_result` blocks against reasoning and final answer claims.
- `render_timeline_svg` — Self-contained SVG Reasoning Phase Strip & Loop Heatmap.

## Diagnostic Workflow

1. Run `scan_local_sessions` (or `thinkxray scan`) to identify the highest-cost and highest-waste local coding-agent sessions first.
2. Fix **Blind / Duplicate File Reads** (`DUP-READ`): pin key module summaries in `CLAUDE.md` / `AGENTS.md` or read targeted line ranges once so the agent stops re-reading unchanged files every turn.
3. Inspect **Reasoning Loops** (`OSCILLATION_LOOP`), **Overthinking Tax %**, and **Tool-Output Grounding Mismatches**: verify exit codes/failure counts via `verify_tool_grounding` and validate prompt/model improvements via `diff_reasoning_traces`.
