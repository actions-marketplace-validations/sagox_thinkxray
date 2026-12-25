EN | [简体中文](README.zh-CN.md) | [日本語](README.ja.md) · [![skills.sh](https://img.shields.io/badge/skills.sh-thinkxray-blue)](https://skills.sh/sagox/thinkxray/thinkxray) [![CI](https://github.com/sagox/thinkxray/actions/workflows/ci.yml/badge.svg)](https://github.com/sagox/thinkxray/actions/workflows/ci.yml) [![Indexed on TensorBlock MCP Index](https://mcp-index.tensorblock.co/v1/servers/github-sagox-thinkxray-037013fd/badge.svg)](https://www.tensorblock.co/mcp/servers/github-sagox-thinkxray-037013fd) [![License: MIT](https://img.shields.io/badge/license-MIT-green.svg)](LICENSE)

# thinkxray

**Zero-config coding-agent session, token-burn & loop X-Ray (`~/.claude`, `~/.codex`, `~/.gemini`, `~/.opencode`, `~/.cursor`) + real-time Stop hooks — 648 KB, 0-crate, 100% offline Rust CLI, MCP 2.x server & Rust-WASM playground.**

![thinkxray v0.3.0 — 5-agent local session scan, duplicate-read audit & Stop hook guard](docs/screenshots/hero.gif)

```bash
# 1. Zero-config scan across local Claude Code, Codex, Gemini, OpenCode & Cursor logs
npx skills add sagox/thinkxray   # or: brew install sagox/tap/thinkxray
thinkxray scan
```

[Live Rust-WASM Playground](https://sagox.github.io/thinkxray/) · [Agent Skill](skills/thinkxray/SKILL.md) · [Benchmark Script](bench/run_bench.sh) · [Changelog](CHANGELOG.md)

No API keys. No SaaS log uploads. No Python/Node runtime. Run `thinkxray scan` once to auto-discover **Claude Code** (`~/.claude/projects`), **Codex CLI** (`~/.codex/sessions`), **Gemini / Antigravity** (`~/.gemini`), **OpenCode** (`~/.local/share/opencode/storage`), and **Cursor Agent** (`~/.cursor/projects`) logs already on disk — exposing API spend, thinking share, prompt-cache hit rate, **blind duplicate file reads** (files re-read without intervening edits), **reasoning/tool loops**, and **tool-output grounding mismatches** in milliseconds.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/scan-preview.svg" />
  <source media="(prefers-color-scheme: light)" srcset="docs/scan-preview.svg" />
  <img alt="thinkxray scan — Local Coding-Agent Token-Burn & Loop X-Ray" src="docs/scan-preview.svg" width="100%" />
</picture>

### Live Browser Rust-WASM Playground (Drop `.jsonl` / `.json` in Browser RAM)

![thinkxray Live Rust-WASM Session Scan & Trace Playground](docs/screenshots/studio-live.png)

---

## Install

```bash
# Agent Skill (Claude Code, Codex, Cursor, OpenCode, Antigravity)
npx skills add sagox/thinkxray

# Homebrew (macOS & Linux)
brew install sagox/tap/thinkxray

# Linux / macOS static release binary (verifies SHA-256)
curl -fsSL https://raw.githubusercontent.com/sagox/thinkxray/main/install.sh | sh

# Build from source (0 external crates — compiles offline with Cargo)
cargo install --git https://github.com/sagox/thinkxray
```

---

## Six Surfaces, One Zero-Dependency Rust Core

### 1. Local Multi-Agent Session Scanner (`thinkxray scan` / `thinkxray local`)

```bash
# Scan ~/.claude, ~/.codex, ~/.gemini, ~/.opencode, ~/.cursor automatically
thinkxray scan

# Filter by agent, cap top sessions, or export Markdown / JSON / SVG
thinkxray scan --agent opencode --limit 10 --format markdown
thinkxray scan --dir ./archived-sessions --format svg --out scan-preview.svg

# Fail CI / pre-push hooks (exit 2) if loops, duplicate reads, or high waste occur
thinkxray scan --fail-on-waste
```

### 2. Real-Time Agent Stop Hook (`thinkxray hook`)

Catch blind duplicate file reads, reasoning loops, and ungrounded test claims **automatically at the end of every agent turn**:

```bash
# Print ready-to-paste .claude/settings.json Stop hook snippet
thinkxray hook --print-config

# Or inspect any live session transcript directly (exits 2 on waste when --fail-on-waste is set)
thinkxray hook --transcript ~/.claude/projects/my-app/session.jsonl --format json --fail-on-waste
```

### 3. Trace Deep-Dive (`analyze`, `timeline`, `diff`, `check`)

![thinkxray Reasoning Phase Strip and Loop Heatmap](docs/timeline-preview.svg)

```bash
# Auto-detect piped trace or file
pbpaste | thinkxray
thinkxray analyze fixtures/claude_agent_grounding.jsonl --format json --share-url

# Render self-contained SVG Reasoning Phase Strip & Loop Heatmap
thinkxray timeline fixtures/deepseek_loop.txt --out timeline.svg

# Compare before vs after traces (exits 2 if Overthinking Tax regresses)
thinkxray diff fixtures/deepseek_loop.txt fixtures/deepseek_clean.txt --fail-on-regression 5

# Gate reasoning traces in CI (exits 2 on loop, overthinking tax, backtracks, or ungrounded claims)
thinkxray check fixtures/claude_agent_grounding.jsonl --fail-on-loop --max-overthinking 35 --require-grounded
```

### 4. Offline MCP 2.x Server (`thinkxray mcp`) & Multi-Harness Skill

Give Claude Code, Codex, Cursor, OpenCode, or Antigravity zero-token self-auditing via `.mcp.json` (supports MCP `2025-11-25` and `2024-11-05` over both newline-delimited and `Content-Length:` JSON-RPC 2.0):

```json
{
  "mcpServers": {
    "thinkxray": {
      "command": "thinkxray",
      "args": ["mcp"]
    }
  }
}
```

Exposed MCP tools:
- `scan_local_sessions` — Zero-config scan of `~/.claude`, `~/.codex`, `~/.gemini`, `~/.local/share/opencode`, and `~/.cursor` (or `dir` override) returning token burn, USD spend, thinking share %, blind duplicate file reads, loops, and grounding mismatches (`json`, `markdown`, `text`, or `svg`).
- `inspect_session` — Inspect a single session `.jsonl`/`.json` transcript file for cost, duplicate reads, loops, grounding bugs, and remediation steps.
- `analyze_reasoning_trace` — Structural phase segmentation, Overthinking Tax %, 5-gram oscillation loops, truncation detection, and tool-output grounding checks.
- `diff_reasoning_traces` — Before/after token, Overthinking Tax, backtrack, loop, and grounding comparison.
- `verify_tool_grounding` — Deterministic cross-check of exit codes, failure counts, row counts, and file paths between `tool_result` blocks and final answers.
- `render_timeline_svg` — Self-contained SVG Reasoning Phase Strip and Loop Heatmap.

### 5. Zero-Upload Rust-WASM Playground

Open [https://sagox.github.io/thinkxray/](https://sagox.github.io/thinkxray/) to drop local `.jsonl`/`.json` transcripts or inspect traces strictly inside browser memory (`CSP: connect-src 'self'`). Share traces via `#trace=` URL fragment without touching a server.

### 6. Snapshot-Based GitHub Action (`sagox/thinkxray@v0.3.0`)

```yaml
- name: Check agent trace grounding and overthinking
  uses: sagox/thinkxray@v0.3.0
  with:
    trace-path: artifacts/agent-trace.jsonl
    fail-on-loop: "true"
    max-overthinking: "35"
    require-grounded: "true"
```

---

## Measured Throughput (`./bench/run_bench.sh 1000` on Xeon @ 2.30 GHz)

| Workload | Latency / Trace | Throughput | API Cost | Dependencies |
|---|---:|---:|---:|---:|
| DeepSeek / Qwen `<think>` loop audit | **0.93 ms** | **1,077 traces/s** | **$0.00** | 0 crates (`648 KB`) |
| Claude Code `.jsonl` tool-grounding check | **0.66 ms** | **1,510 traces/s** | **$0.00** | 0 crates (`648 KB`) |
| OpenAI Responses `reasoning.summary` | **0.50 ms** | **2,018 traces/s** | **$0.00** | 0 crates (`648 KB`) |

---

## Transparent Model Pricing & Limitations

| Model Family | Input / 1M | Output / 1M | Cache Read / 1M | Cache Write / 1M |
|---|---:|---:|---:|---:|
| Claude Opus 4.5+ / 5 | $5.00 | $25.00 | $0.50 | $6.25 |
| Claude Opus 4 / 3 | $15.00 | $75.00 | $1.50 | $18.75 |
| Claude Sonnet 3.5–4.6 | $3.00 | $15.00 | $0.30 | $3.75 |
| Claude Haiku 4.5 | $1.00 | $5.00 | $0.10 | $1.25 |
| GPT-5.2 / GPT-6 | $1.75 | $14.00 | $0.175 | - |
| GPT-5 / Codex | $1.25 | $10.00 | $0.125 | - |
| Gemini Pro (2.5–4) | $1.25 | $10.00 | $0.31 | - |
| Gemini Flash (2.5–4) | $0.30 | $2.50 | $0.075 | - |
| DeepSeek R1 / V3–V4 | $0.55 | $2.19 | $0.14 | - |
| Qwen 3 / QwQ | $0.40 | $1.20 | $0.10 | - |

### Limitations & Non-Goals

1. **Estimated API costs:** Local cost figures use the static model-family table above (not live billing APIs) and reflect standard API rates rather than flat-rate subscription plans.
2. **Lexical heuristics, not semantic evaluation:** Phase segmentation, convergence detection, and `overthinking_tax_pct` rely on English discourse pivot markers (`Wait`, `Actually`, `Therefore`), sliding 5-gram repetition, and Jaccard similarity (`>= 0.72`).
3. **Estimated token counts when omitted:** Provider-reported token fields (`message.usage`, `token_count`, `usageMetadata`, OpenCode `tokens`) are used verbatim when present; otherwise `chars / 4` approximation is used to stay zero-dependency.
4. **OpenAI raw CoT redaction:** Encrypted `reasoning.encrypted_content` cannot be inspected; `thinkxray` flags `REDACTED_COT` and analyzes visible summaries and tool calls/outputs.

---

**Related Local-First Tools:** [readme-visual-skill](https://github.com/sagox/readme-visual-skill) (zero-DSL architecture & flow SVGs + 6-archetype README transforms) · [devpad](https://github.com/sagox/devpad) (offline Go-WASM developer workbench & MCP/SSE/JWT inspector) · [planpeek](https://github.com/sagox/planpeek) (zero-DB-credential SQL migration & Postgres `EXPLAIN` flamegraph MCP).

## License

[MIT](LICENSE)
