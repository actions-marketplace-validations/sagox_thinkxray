---
name: thinkxray
description: Offline deterministic X-Ray for reasoning-model and AI-agent traces (<think> blocks, OpenAI Chat/Responses JSON, Anthropic/Claude Code JSONL, Generic traces). Detects Overthinking Tax %, 5-gram oscillation loops, unclosed <think> truncation, and tool-output grounding mismatches with zero LLM calls.
---
# thinkxray — Offline Reasoning Trace X-Ray & Grounding Verifier

Use `thinkxray` to diagnose reasoning-model and AI-agent traces strictly offline (zero LLM calls, zero network uploads, zero telemetry).

## CLI Quick Commands

```bash
# Auto-detect format from stdin or file (<think>, OpenAI, Anthropic/Claude JSONL, Generic)
pbpaste | thinkxray
thinkxray analyze fixtures/deepseek_loop.txt --format json --share-url

# Render a self-contained dark-theme SVG Reasoning Phase Strip & Loop Heatmap
thinkxray timeline fixtures/deepseek_loop.txt --out timeline.svg

# Compare before vs after traces (exits 2 on regression)
thinkxray diff fixtures/deepseek_loop.txt fixtures/deepseek_clean.txt --fail-on-regression 5

# Enforce CI gates on reasoning loops, overthinking tax, backtracks & tool grounding
thinkxray check fixtures/claude_agent_grounding.jsonl --fail-on-loop --max-overthinking 35 --require-grounded
```

## MCP Server Mode

Run `thinkxray mcp` as an offline stdio MCP server supporting both newline-delimited and `Content-Length:` JSON-RPC 2.0 framing, exposing 4 deterministic tools:
- `analyze_reasoning_trace` — Phase segmentation, Overthinking Tax %, 5-gram oscillation loops, truncation & grounding diagnostics.
- `diff_reasoning_traces` — Before/after token, Overthinking Tax, backtrack, loop, and grounding regression comparison.
- `verify_tool_grounding` — Cross-checks concrete tokens (exit codes, failure counts, row counts, file paths) in `tool_result` blocks against reasoning and final answer claims.
- `render_timeline_svg` — Self-contained SVG Reasoning Phase Strip & Loop Heatmap.

## Diagnostic Workflow

1. Export or pipe raw `<think>` output, OpenAI Chat/Responses JSON, Anthropic/Claude Code `.jsonl`, or Generic Agent Trace JSON into `analyze_reasoning_trace`.
2. Inspect **Tool-Output Grounding Mismatches** first: any `exit_code_contradiction`, `failure_count_contradiction`, `numeric_contradiction`, or `missing_file_path` means the final answer contradicted observed tool output.
3. Inspect **Overthinking Tax %** and **Oscillation Loops**: check `first_convergence_step` vs trailing backtrack/oscillation churn; lower `reasoning_effort` or tighten prompt stop criteria and verify improvement via `diff_reasoning_traces`.
