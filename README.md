EN | [简体中文](README.zh-CN.md) | [日本語](README.ja.md) · [![skills.sh](https://img.shields.io/badge/skills.sh-thinkxray-blue)](https://skills.sh/sagox/thinkxray/thinkxray) [![CI](https://github.com/sagox/thinkxray/actions/workflows/ci.yml/badge.svg)](https://github.com/sagox/thinkxray/actions/workflows/ci.yml) [![Indexed on TensorBlock MCP Index](https://mcp-index.tensorblock.co/v1/servers/github-sagox-thinkxray-037013fd/badge.svg)](https://www.tensorblock.co/mcp/servers/github-sagox-thinkxray-037013fd) [![License: MIT](https://img.shields.io/badge/license-MIT-green.svg)](LICENSE)

# thinkxray

**Your coding agent is burning tokens re-reading unchanged files & breaking prompt caches.** Launch a zero-egress `127.0.0.1` dashboard (`thinkxray ui`) and wire a 1-command `Stop` hook across **Claude Code, Codex CLI, Gemini / Antigravity, OpenCode & Cursor** — **794 KB, 0-crate, 100% offline Rust CLI, local UI, MCP 2.x server & WASM playground**.

![thinkxray v0.4.0 — Local 127.0.0.1 dashboard, Reconstructed Session Inspector & Stop hook](docs/screenshots/hero.gif)

```bash
# Install in 1 command (or: npx skills add sagox/thinkxray)
brew install sagox/tap/thinkxray

# Open the local 127.0.0.1 dashboard pre-loaded with ~/.claude, ~/.codex, ~/.gemini, ~/.opencode & ~/.cursor
thinkxray ui

# Wire the real-time Stop hook into ~/.claude/settings.json in 1 command
thinkxray hook install --target claude --fail-on-waste
```

[Live Rust-WASM Playground](https://sagox.github.io/thinkxray/) · [Agent Skill](skills/thinkxray/SKILL.md) · [Benchmark Script](bench/run_bench.sh) · [Changelog](CHANGELOG.md)

No API keys. No SaaS log uploads. No Python/Node runtime required. Unlike `ccusage` (CLI totals only) or Electron/Docker trace viewers, `thinkxray` ships an embedded `127.0.0.1` **Local UI + Reconstructed Session Inspector** inside a single **794 KB** binary — revealing exact Claude Code usage & cost, **prefix-cache collapses** (`490k -> 19k` forced re-prefill spikes), **blind duplicate file reads** (re-reading unchanged files without an edit), **reasoning loops**, and **tool-output grounding lies** in milliseconds.

| What `thinkxray` Catches | Real Failure Pattern | Guardrail & Outcome |
|---|---|---|
| **`CACHE-DROP(Nx)`** | Prompt cache collapses mid-session (`490k -> 19k` cached, `126k` forced re-prefill) | Flags exact turn & tells you which prefix/MCP schema shift broke caching |
| **`DUP-READ(N)`** | Agent reads `src/rate_limit.rs` 3–5x without editing it | `thinkxray ui` highlights `[DUP READ - WASTED]` + Stop hook blocks repeats |
| **`LOOP(Nx)` / `OVERTHINK`** | `<think>` repeats identical checks after converging | Measures Overthinking Tax % + halts churn on `thinkxray check --fail-on-loop` |
| **`UNGROUNDED(N)`** | Agent claims *"All tests passed (exit code 0)"* when `Bash` returned `exit code 1` | Deterministic token cross-check flags hallucinated pass claims at `$0.00` |

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/scan-preview.svg" />
  <source media="(prefers-color-scheme: light)" srcset="docs/scan-preview.svg" />
  <img alt="thinkxray scan — Local Coding-Agent Token-Burn, Cache-Drop and Loop X-Ray" src="docs/scan-preview.svg" width="100%" />
</picture>

### Local `127.0.0.1` Dashboard & Reconstructed Session Inspector (`thinkxray ui`)

![thinkxray Local 127.0.0.1 Dashboard and Reconstructed Session Inspector](docs/screenshots/ui-live.png)

---

## Install

```bash
# Homebrew (macOS & Linux)
brew install sagox/tap/thinkxray

# Linux / macOS static release binary (verifies SHA-256)
curl -fsSL https://raw.githubusercontent.com/sagox/thinkxray/main/install.sh | sh

# Agent Skill (Claude Code, Codex, Cursor, OpenCode, Antigravity)
npx skills add sagox/thinkxray

# Build from source (0 external crates — compiles offline with Cargo)
cargo install --git https://github.com/sagox/thinkxray
```

---

## Seven Surfaces, One Zero-Dependency Rust Core

### 1. Local `127.0.0.1` Dashboard & Reconstructed Session Inspector (`thinkxray ui`)

```bash
# Auto-load ~/.claude, ~/.codex, ~/.gemini, ~/.local/share/opencode & ~/.cursor on 127.0.0.1:7891
thinkxray ui

# Filter to a custom archive directory or port
thinkxray ui --dir ./archived-sessions --port 8080 --no-open
```

- Strict zero-egress security: `127.0.0.1` loopback bind only, `Content-Security-Policy: default-src 'self'`, per-process `X-Thinkxray-Token` + `Sec-Fetch-Site` + `Origin` checks, and session-allowlisted `/api/session` inspection.
- Click any session row to inspect every reconstructed `Read`/`Edit`/`Bash` call (`[DUP READ - WASTED]`, `[TOOL ERROR]`), turn-by-turn cache-read series, and reasoning blocks.

### 2. Zero-Config Terminal & CI Scanner (`thinkxray scan` / `thinkxray local`)

```bash
# Scan all 5 local coding-agent directories
thinkxray scan

# Filter by agent or export Markdown / JSON / SVG
thinkxray scan --agent claude --limit 15 --format markdown
thinkxray scan --dir ./archived-sessions --format svg --out scan-preview.svg

# Fail hooks or CI (exit 2) on loops, duplicate reads, cache collapses, or high waste
thinkxray scan --fail-on-waste
```

### 3. One-Command Stop Hook Installer (`thinkxray hook install`)

Wire real-time waste detection at the end of every Claude Code or Cursor turn without editing JSON by hand (non-destructively preserves existing keys and hooks):

```bash
# Install Stop hook globally (~/.claude/settings.json or ~/.cursor/hooks.json)
thinkxray hook install --target claude --fail-on-waste
thinkxray hook install --target all --project --dry-run

# Remove cleanly later
thinkxray hook install --target all --uninstall

# Or inspect a single transcript / print raw snippet
thinkxray hook --print-config
thinkxray hook --transcript ~/.claude/projects/my-app/session.jsonl --format json --fail-on-waste
```

### 4. Trace Deep-Dive (`analyze`, `timeline`, `diff`, `check`)

![thinkxray Reasoning Phase Strip and Loop Heatmap](docs/timeline-preview.svg)

```bash
pbpaste | thinkxray
thinkxray analyze fixtures/claude_agent_grounding.jsonl --format json --share-url
thinkxray timeline fixtures/deepseek_loop.txt --out timeline.svg
thinkxray diff fixtures/deepseek_loop.txt fixtures/deepseek_clean.txt --fail-on-regression 5
thinkxray check fixtures/claude_agent_grounding.jsonl --fail-on-loop --max-overthinking 35 --require-grounded
```

### 5. Offline MCP 2.x Server (`thinkxray mcp`) & Multi-Harness Skill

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

Exposed MCP tools: `scan_local_sessions`, `inspect_session`, `analyze_reasoning_trace`, `diff_reasoning_traces`, `verify_tool_grounding`, `render_timeline_svg`.

### 6. Zero-Upload Rust-WASM Playground

Open [https://sagox.github.io/thinkxray/](https://sagox.github.io/thinkxray/) to drop local `.jsonl`/`.json` transcripts, click any session for the **Reconstructed Session Inspector**, or share `#trace=` fragments strictly inside browser RAM (`CSP: connect-src 'self'`).

### 7. Snapshot-Based GitHub Action (`sagox/thinkxray@v0.4.0`)

```yaml
- name: Check agent trace grounding and overthinking
  uses: sagox/thinkxray@v0.4.0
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
| DeepSeek / Qwen `<think>` loop audit | **0.63 ms** | **1,583 traces/s** | **$0.00** | 0 crates (`794 KB`) |
| Claude Code `.jsonl` tool-grounding check | **0.40 ms** | **2,484 traces/s** | **$0.00** | 0 crates (`794 KB`) |
| OpenAI Responses `reasoning.summary` | **0.21 ms** | **4,721 traces/s** | **$0.00** | 0 crates (`794 KB`) |

---

## Transparent Model Pricing & Limitations

| Model Family | Input / 1M | Output / 1M | Cache Read / 1M | Cache Write / 1M | Notes |
|---|---:|---:|---:|---:|---|
| Claude Opus 5.5 / 5.6 | $4.00 | $20.00 | $0.20 | $5.00 | Dec 2026 frontier tier |
| Claude Opus 4.5 / 4.6 | $5.00 | $25.00 | $0.50 | $6.25 | Legacy Opus 4.5/4.6 |
| Claude Sonnet 5.5 / 5.6 | $2.00 | $10.00 | $0.10 | $2.50 | Dec 2026 frontier tier |
| Claude Sonnet 3.5–4.6 | $3.00 | $15.00 | $0.30 | $3.75 | Legacy Sonnet |
| Claude Haiku 4.5 | $1.00 | $5.00 | $0.10 | $1.25 | Fast tier |
| GPT-6.3 Astra | $8.00 | $40.00 | $0.80 | - | `>272k` turn surcharge (`2x`/`1.5x`) |
| GPT-5.2 / GPT-6 | $1.75 | $14.00 | $0.175 | - | Standard long-context |
| GPT-5 / Codex | $1.25 | $10.00 | $0.125 | - | Codex CLI default |
| Gemini Helium | $1.50 | $7.50 | $0.15 | - | Dec 2026 Helium tier |
| Gemini Pro / Flash (2.5–4) | $1.25 / $0.30 | $10.00 / $2.50 | $0.31 / $0.075 | - | Gemini CLI / Antigravity |
| DeepSeek R1 / V3–V4 | $0.55 | $2.19 | $0.14 | - | Reasoning & coding |
| Kimi K3 / Qwen 3 | $0.60 / $0.40 | $2.50 / $1.20 | $0.10 | - | OpenCode / local traces |

### Limitations & Non-Goals

1. **Estimated API costs:** Local cost figures use the static model-family table above (not live billing APIs) and reflect standard API rates rather than flat-rate subscription plans.
2. **Lexical heuristics, not semantic evaluation:** Phase segmentation, convergence detection, and `overthinking_tax_pct` rely on English discourse pivot markers (`Wait`, `Actually`, `Therefore`), sliding 5-gram repetition, and Jaccard similarity (`>= 0.72`).
3. **Estimated token counts when omitted:** Provider-reported token fields (`message.usage`, `token_count`, `usageMetadata`, OpenCode `tokens`) are used verbatim when present; otherwise `chars / 4` approximation is used to stay zero-dependency.
4. **OpenAI raw CoT redaction:** Encrypted `reasoning.encrypted_content` cannot be inspected; `thinkxray` flags `REDACTED_COT` and analyzes visible summaries and tool calls/outputs.

---

**Related Local-First Tools:** [readme-visual-skill](https://github.com/sagox/readme-visual-skill) (zero-DSL clustered architecture SVGs & 6-archetype README transforms) · [devpad](https://github.com/sagox/devpad) (offline Go-WASM developer workbench & MCP/SSE/JWT inspector) · [planpeek](https://github.com/sagox/planpeek) (zero-DB-credential SQL migration & Postgres `EXPLAIN` flamegraph MCP).

## License

[MIT](LICENSE)
