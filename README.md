# thinkxray
[![Indexed on TensorBlock MCP Index](https://mcp-index.tensorblock.co/v1/servers/github-sagox-thinkxray-037013fd/badge.svg)](https://www.tensorblock.co/mcp/servers/github-sagox-thinkxray-037013fd)

**Zero-config local coding-agent session, token-burn & loop X-Ray (`~/.claude`, `~/.codex`, `~/.gemini`) — a 632 KB, zero-dependency, 100% offline Rust CLI, MCP server, and Rust-WASM playground.**

[Live Rust-WASM Playground](https://sagox.github.io/thinkxray/) · [简体中文](README.zh-CN.md) · [日本語](README.ja.md) · [Agent Skill](skills/thinkxray/SKILL.md) · [Benchmark](bench/run_bench.sh)

![thinkxray scan — Local Coding-Agent Token-Burn & Loop X-Ray](docs/scan-preview.svg)

No API keys. No SaaS log uploads. No Python/Node runtime. Run `thinkxray scan` once to auto-discover your existing **Claude Code** (`~/.claude/projects/**/*.jsonl`), **Codex CLI** (`~/.codex/sessions/**/*.jsonl`), and **Gemini / Antigravity** (`~/.gemini/**/*.json*`) sessions already on disk — exposing API spend, thinking-token share, prompt-cache hit rate, **blind duplicate file reads** (files re-read without intervening edits), **reasoning/tool loops**, and **tool-output grounding mismatches** in milliseconds.

```console
$ thinkxray scan
thinkxray scan — 4 session(s) | est_cost: $1.3831 | avoidable_waste: $0.0784 (5.7%, ~11.3k tok) | dup_reads: 3 | loops: 2
Tokens: total=1.05M (in=147.7k | out=38.1k | cache_read=840.0k | cache_write=27.0k | thinking=17.8k [46.7% share, 82.8% cache hit])
Scanned roots (all): ~/.claude/projects, ~/.codex/sessions, ~/.gemini

By Agent:
  Claude Code          sessions=2   tokens=773.8k   think=1.6k    cost=$0.9657  waste=$0.0757  dups=2 loops=2
  Codex CLI            sessions=1   tokens=234.5k   think=14.8k   cost=$0.3556  waste=$0.0028  dups=1 loops=0
  Gemini / Antigravity sessions=1   tokens=45.9k    think=1.4k    cost=$0.0617  waste=$0.0000  dups=0 loops=0

Top Token-Burning & Wasteful Sessions:
  #1  [claude] api-gateway/sess-9f2a | claude-opus-4-5-20251101 | 545.8k tok (think 16.1%) | cache 89% | dup_reads=2 | tax=98.0% | $0.7850 (waste $0.0732) | LOOP(49x) RETRY-LOOP(1x) DUP-READ(2) OVERTHINK(98%)
  #2  [claude] auth-core/sess-4c11   | claude-sonnet-4-5        | 228.0k tok (think 6.6%)  | cache 89% | dup_reads=0 | tax=100.0%| $0.1807 (waste $0.0025) | LOOP(20x) OVERTHINK(100%) UNGROUNDED(2)
  #3  [codex]  sql-planner/rollout-8b3d | gpt-5-codex           | 234.5k tok (think 60.4%) | cache 64% | dup_reads=1 | tax=0.0%  | $0.3556 (waste $0.0028) | DUP-READ(1)
  #4  [gemini] ui-kit/chat-21e0      | gemini-2.5-pro           | 45.9k tok  (think 66.7%) | cache 66% | dup_reads=0 | tax=0.0%  | $0.0617 (waste $0.0000) | CLEAN

Blind / Duplicate File Read Hotspots (re-read without intervening edit):
  - src/middleware/rate_limit.rs (2x extra reads, ~7.6k wasted tokens)
  - src/cost_model.rs (1x extra reads, ~2.2k wasted tokens)
```

---

## Install

```bash
# Agent Skill (Claude Code, Codex, Cursor, OpenCode)
npx skills add sagox/thinkxray

# Homebrew (macOS & Linux)
brew install sagox/tap/thinkxray

# Linux / macOS static release binary (verifies SHA-256)
curl -fsSL https://raw.githubusercontent.com/sagox/thinkxray/main/install.sh | sh

# Build from source (0 external crates — compiles offline with Cargo)
cargo install --git https://github.com/sagox/thinkxray
```

---

## Five Surfaces, One Zero-Dependency Rust Core

### 1. Local Agent Session Scanner (`thinkxray scan` / `thinkxray local`)

```bash
# Scan ~/.claude, ~/.codex, ~/.gemini automatically
thinkxray scan

# Filter by agent, cap top sessions, or export Markdown / JSON / SVG
thinkxray scan --agent claude --limit 10 --format markdown
thinkxray scan --dir ./archived-sessions --format svg --out scan-preview.svg

# Fail CI / pre-push hooks (exit 2) if loops, blind duplicate reads, or high waste occur
thinkxray scan --fail-on-waste
```

### 2. Trace Deep-Dive (`analyze`, `timeline`, `diff`, `check`)

Keep inspecting individual `<think>...</think>` blocks (DeepSeek, Qwen), OpenAI Chat/Responses JSON, Anthropic/Claude Code `.jsonl`, or Generic Agent traces:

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

### 3. Offline MCP Server (`thinkxray mcp`) & Agent Skill

Give Claude Code, Codex, or Cursor zero-token self-auditing via `.mcp.json` (supports both newline-delimited and `Content-Length:` JSON-RPC 2.0 framing):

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
- `scan_local_sessions` — Zero-config scan of `~/.claude`, `~/.codex`, `~/.gemini` (or `dir` override) returning token burn, estimated USD spend, thinking share %, blind duplicate file reads, loops, and grounding mismatches (`json`, `markdown`, `text`, or `svg`).
- `analyze_reasoning_trace` — Structural phase segmentation, Overthinking Tax %, 5-gram oscillation loops, truncation detection, and tool-output grounding checks.
- `diff_reasoning_traces` — Before/after token, Overthinking Tax, backtrack, loop, and grounding comparison.
- `verify_tool_grounding` — Deterministic cross-check of exit codes, failure counts, row counts, and file paths between `tool_result` blocks and final answers.
- `render_timeline_svg` — Self-contained SVG Reasoning Phase Strip and Loop Heatmap.

### 4. Zero-Upload Rust-WASM Playground

Open [https://sagox.github.io/thinkxray/](https://sagox.github.io/thinkxray/) to inspect traces strictly inside browser memory (`CSP: connect-src 'self'`). Share traces via `#trace=` URL fragment without touching a server.

### 5. Snapshot-Based GitHub Action (`sagox/thinkxray@v0.2.0`)

```yaml
- name: Check agent trace grounding and overthinking
  uses: sagox/thinkxray@v0.2.0
  with:
    trace-path: artifacts/agent-trace.jsonl
    fail-on-loop: "true"
    max-overthinking: "35"
    require-grounded: "true"
```

---

## Measured Throughput (`./bench/run_bench.sh 1000` on Xeon @ 2.10 GHz)

| Workload | Latency / Trace | Throughput | API Cost | Dependencies |
|---|---:|---:|---:|---:|
| DeepSeek / Qwen `<think>` loop audit | **0.47 ms** | **2,116 traces/s** | **$0.00** | 0 crates (`632 KB`) |
| Claude Code `.jsonl` tool-grounding check | **0.31 ms** | **3,193 traces/s** | **$0.00** | 0 crates (`632 KB`) |
| OpenAI Responses `reasoning.summary` | **0.17 ms** | **5,829 traces/s** | **$0.00** | 0 crates (`632 KB`) |

---

## Transparent Model Pricing & Limitations

| Model Family | Input / 1M | Output / 1M | Cache Read / 1M | Cache Write / 1M |
|---|---:|---:|---:|---:|
| Claude Opus 4.5+ | $5.00 | $25.00 | $0.50 | $6.25 |
| Claude Opus 4 / 3 | $15.00 | $75.00 | $1.50 | $18.75 |
| Claude Sonnet 3.5–4.6 | $3.00 | $15.00 | $0.30 | $3.75 |
| Claude Haiku 4.5 | $1.00 | $5.00 | $0.10 | $1.25 |
| GPT-5 / Codex | $1.25 | $10.00 | $0.125 | - |
| Codex Mini / o4-mini | $1.10 | $4.40 | $0.275 | - |
| Gemini Pro (2.5 / 3) | $1.25 | $10.00 | $0.31 | - |
| Gemini Flash (2.5 / 3) | $0.30 | $2.50 | $0.075 | - |

### Limitations & Non-Goals

1. **Estimated API costs:** Local cost figures use the static model-family table above (not live billing APIs) and reflect standard API rates rather than flat-rate subscription plans.
2. **Lexical heuristics, not semantic evaluation:** Phase segmentation, convergence detection, and `overthinking_tax_pct` rely on English discourse pivot markers (`Wait`, `Actually`, `Therefore`), sliding 5-gram repetition, and Jaccard similarity (`>= 0.72`).
3. **Estimated token counts when omitted:** Provider-reported token fields (`message.usage`, `token_count`, `usageMetadata`) are used verbatim when present; otherwise `chars / 4` approximation is used to stay zero-dependency.
4. **OpenAI raw CoT redaction:** Encrypted `reasoning.encrypted_content` cannot be inspected; `thinkxray` flags `REDACTED_COT` and analyzes visible summaries and tool calls/outputs.

---

**Related Local-First Tools:** [readme-visual-skill](https://github.com/sagox/readme-visual-skill) (auto-generate architecture & flow SVGs for READMEs) · [devpad](https://github.com/sagox/devpad) (offline Rust-WASM developer scratchpad & JWT/JSON/MCP inspector) · [planpeek](https://github.com/sagox/planpeek) (zero-DB-credential Postgres `EXPLAIN` analyzer & plan-diff MCP).

## License

[MIT](LICENSE)
