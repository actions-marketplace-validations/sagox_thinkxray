# thinkxray
[![Indexed on TensorBlock MCP Index](https://mcp-index.tensorblock.co/v1/servers/github-sagox-thinkxray-037013fd/badge.svg)](https://www.tensorblock.co/mcp/servers/github-sagox-thinkxray-037013fd)


**516 KB single-binary, zero-dependency, zero-LLM X-Ray for DeepSeek-V4.1, Qwen4, Claude Code, and OpenAI reasoning traces — running 100% offline.**

[Live Rust-WASM Playground](https://sagox.github.io/thinkxray/) · [中文文档](README.zh-CN.md) · [Agent Skill](skills/thinkxray/SKILL.md) · [Benchmark Script](bench/run_bench.sh)

![thinkxray Reasoning Phase Strip and Loop Heatmap](docs/timeline-preview.svg)

No LLM-as-a-judge API keys. No SaaS trace uploads. No Python/Node runtime. Pipe raw `<think>...</think>` blocks (DeepSeek-R1/V4.1, Qwen3.8/Qwen4, `seppia`/`llama.cpp`), OpenAI Chat/Responses JSON, Anthropic/Claude Code `.jsonl` transcripts, or agent traces straight into `thinkxray` — or inspect traces in browser RAM via **223 KB** WebAssembly (`connect-src 'self'`).

### Measured Throughput (`./bench/run_bench.sh 1000` on Intel Xeon @ 2.30 GHz)

| Workload | Latency / Trace | Throughput | API Cost | Dependencies |
|---|---:|---:|---:|---:|
| DeepSeek / Qwen `<think>` loop audit | **0.92 ms** | **1,091 traces/s** | **$0.00** | 0 crates (`516 KB`) |
| Claude Code `.jsonl` tool-grounding check | **0.58 ms** | **1,722 traces/s** | **$0.00** | 0 crates (`516 KB`) |
| OpenAI Responses `reasoning.summary` | **0.43 ms** | **2,353 traces/s** | **$0.00** | 0 crates (`516 KB`) |
| Browser WASM Playground (`connect-src 'self'`) | **< 2 ms** | Client RAM | **$0.00** | `223 KB` `.wasm` |

```console
$ pbpaste | thinkxray
thinkxray — Raw <think> Trace | est_think_tokens: 394 | overthinking_tax: 61.2% (~241 wasted) | backtracks: 3 | loop: YES (4x)
Answer est_tokens: 45 | First convergence: step 2/10 | Tool calls/results: 0/0 | Grounding mismatches: 0
Phase Mix (est tokens): Hypothesis=135 | Verification=31 | Backtrack=105 | Oscillation=105 | Synthesis=18

Detected Loops:
  - 4x repeats across [#4, #5, #7, #9] (~105 wasted tokens): "let me double check the"

Diagnostics:
  [CRITICAL] Reasoning oscillation loop detected (max 4x repeats)
         Detected 1 repeated reasoning span(s) wasting ~105 est tokens.
         Fix: Lower reasoning_effort, add repetition penalty, or constrain tool-retry budget.
  [CRITICAL] High Overthinking Tax: 61.2% (~241 wasted est tokens)
         3 backtrack pivot(s) and post-convergence churn consumed 61.2% of reasoning tokens.
         Fix: Try medium reasoning effort or instruct the model not to re-verify once a tool output confirms the result.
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

## Four Surfaces, One Rust Core

### 1. Offline CLI (`analyze`, `timeline`, `diff`, `check`)

```bash
# Auto-detect format from stdin or file
pbpaste | thinkxray
thinkxray analyze fixtures/claude_agent_grounding.jsonl --format json --share-url

# Render a self-contained dark-theme SVG Reasoning Phase Strip & Loop Heatmap
thinkxray timeline fixtures/deepseek_loop.txt --out timeline.svg

# Compare before vs after traces and exit 2 if Overthinking Tax regresses
thinkxray diff fixtures/deepseek_loop.txt fixtures/deepseek_clean.txt --fail-on-regression 5
# thinkxray diff — Improved: 394 -> 83 est think tokens (-78.9%), overthinking tax 61.2% -> 0.0% (-61.2 pp), backtracks 3 -> 0

# Gate reasoning traces in CI (exits 2 on loop, overthinking tax, backtracks, or ungrounded claims)
thinkxray check fixtures/claude_agent_grounding.jsonl --fail-on-loop --max-overthinking 35 --require-grounded
```

### 2. Zero-Upload Rust-WASM Playground

Open [https://sagox.github.io/thinkxray/](https://sagox.github.io/thinkxray/) to inspect reasoning traces strictly inside browser memory (`CSP: connect-src 'self'`).

- Share any trace safely via URL fragment (`#trace=...`) — trace contents never leave your browser or hit a server.
- Switch between **Analyze & Timeline** and **Before / After Diff** with 1-click presets (`DeepSeek Overthinking Loop`, `Before vs After Diff`, `Claude Agent Tool-Grounding Bug`, `OpenAI Reasoning Summary`) and SVG export.

### 3. Offline MCP Server (`thinkxray mcp`) & Agent Skill

Give Claude Code, Codex, or Cursor deterministic trace diagnostics and tool-output grounding verification without spending extra LLM tokens:

```bash
# Install the Agent Skill
npx skills add sagox/thinkxray
```

Add `thinkxray` to your MCP client config (`claude_desktop_config.json`, `.mcp.json`, or Cursor):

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

Exposed MCP tools (supporting both newline-delimited and `Content-Length:` JSON-RPC 2.0 framing):
- `analyze_reasoning_trace` — Structural phase segmentation, Overthinking Tax %, 5-gram oscillation loops, truncation detection, and tool-output grounding checks.
- `diff_reasoning_traces` — Before/after token, Overthinking Tax, backtrack, loop, and grounding comparison.
- `verify_tool_grounding` — Deterministic cross-check of exit codes, failure counts, row counts, and file paths between `tool_result` blocks and final answers.
- `render_timeline_svg` — Self-contained SVG Reasoning Phase Strip and Loop Heatmap.

### 4. Snapshot-Based GitHub Action

Gate exported reasoning traces or compare prompt/model regressions directly in CI:

```yaml
- name: Check agent trace grounding and overthinking
  uses: sagox/thinkxray@v0.1.0
  with:
    trace-path: artifacts/agent-trace.jsonl
    fail-on-loop: "true"
    max-overthinking: "35"
    require-grounded: "true"
```

Or diff baseline vs candidate traces on pull requests:

```yaml
- name: Diff reasoning trace against baseline
  uses: sagox/thinkxray@v0.1.0
  with:
    before-path: artifacts/trace-main.txt
    after-path: artifacts/trace-pr.txt
    fail-on-regression: "5"
    comment-pr: "true"
    github-token: ${{ github.token }}
```

---

## Supported Trace Formats & Diagnostics

| Format | Examples | Extracted Signals |
|---|---|---|
| Raw `<think>...</think>` | DeepSeek-R1/V4, Qwen3.8, Ollama, vLLM (`<think>`, `<thought>`, `<reasoning>`) | Phase segments, Overthinking Tax %, 5-gram/Jaccard loops, unclosed `<think>` truncation |
| OpenAI Chat / Responses JSON | `choices[0].message.reasoning_content` or Responses `output` (`reasoning.summary`, `function_call_output`) | Visible summary/reasoning phases, `reported_reasoning_tokens`, tool-call grounding |
| Anthropic Messages / Claude Code `.jsonl` | `thinking`, `tool_use`, `tool_result`, `text` blocks across turns | Cross-turn thinking segmentation, `Bash`/tool exit codes, failure counts, file path grounding |
| Generic Agent Trace JSON/JSONL | `reasoning`/`thinking` + `tool_outputs`/`observations` + `answer`/`final` | Turn-level phases, loop detection, observation grounding |

### What Tool-Output Grounding Verifies

`thinkxray` deterministically extracts concrete tokens from `tool_result` / `function_call_output` / `observations` blocks and flags contradictions in the final answer:
- **Exit code & HTTP status contradictions** (e.g., tool returned `exit code 1`, answer claims `exit code 0` or `all tests passed`)
- **Failure / error count contradictions** (e.g., tool reported `3 failed`, answer claims `0 failures`)
- **Labeled numeric contradictions** (e.g., tool reported `42 rows`, answer claims `420 rows`)
- **Missing file paths** (answer cites a source path such as `crates/auth/src/session.rs` absent from tool outputs and user prompt)

---

## Limitations & Non-Goals

1. **Lexical heuristics, not semantic evaluation:** Phase segmentation, convergence detection, and `overthinking_tax_pct` rely on deterministic English discourse pivot markers (`Wait`, `Actually`, `Hold on`, `Therefore`), sliding 5-gram repetition, and Jaccard similarity (`>= 0.72`). Non-English reasoning traces or subtle semantic loops without repeated lexical spans will not be flagged.
2. **Estimated token counts:** `est_think_tokens` and `est_answer_tokens` use a deterministic `chars / 4` approximation rather than model-specific BPE tokenizers (to stay 100% zero-dependency and `< 1 MB`). Exact provider-reported counts are surfaced separately as `reported_reasoning_tokens` when present in JSON.
3. **OpenAI raw chain-of-thought redaction:** Newer OpenAI reasoning models (e.g. `o3`, `o4-mini`, GPT-5 reasoning via Responses API) redact raw CoT into `encrypted_content` and expose only condensed `reasoning.summary` text. `thinkxray` detects `encrypted_content` redaction (`REDACTED_COT` diagnostic) and analyzes visible summary text and `function_call_output` grounding, but cannot inspect encrypted tokens.
4. **Targeted deterministic grounding:** `verify_tool_grounding` checks concrete syntactic evidence (exit codes, failure counts, labeled row/record counts, and file paths); it is not an LLM-based factuality verifier for free-form prose claims.

---

## License

[MIT](LICENSE)
