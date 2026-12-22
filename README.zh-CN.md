# thinkxray
[![Indexed on TensorBlock MCP Index](https://mcp-index.tensorblock.co/v1/servers/github-sagox-thinkxray-037013fd/badge.svg)](https://www.tensorblock.co/mcp/servers/github-sagox-thinkxray-037013fd)

**零配置本地编码 Agent 会话、Token 消耗与死循环 X 光诊断工具（`~/.claude`、`~/.codex`、`~/.gemini`）—— 632 KB 单文件、零外部依赖、100% 离线的 Rust CLI / MCP Server / WebAssembly 工具。**

[在线 Rust-WASM 体验](https://sagox.github.io/thinkxray/) · [English](README.md) · [日本語](README.ja.md) · [Agent Skill](skills/thinkxray/SKILL.md) · [基准测试](bench/run_bench.sh)

![thinkxray scan — 本地编码 Agent Token 消耗与循环诊断图](docs/scan-preview.svg)

无需 API Key，无需上传日志到第三方 SaaS，无需安装 Python/Node。运行一条 `thinkxray scan`，即可自动扫描本机磁盘上的 **Claude Code**（`~/.claude/projects/**/*.jsonl`）、**Codex CLI**（`~/.codex/sessions/**/*.jsonl`）与 **Gemini / Antigravity**（`~/.gemini/**/*.json*`）历史会话，毫秒级量化 API 预估花费、推理思考 Token 占比、缓存命中率、**盲目重复读文件**（未修改文件却反复 `Read`）、**推理/重试死循环**以及**工具输出幻觉矛盾**。

```console
$ thinkxray scan
thinkxray scan — 4 session(s) | est_cost: $1.3831 | avoidable_waste: $0.0784 (5.7%, ~11.3k tok) | dup_reads: 3 | loops: 2
Tokens: total=1.05M (in=147.7k | out=38.1k | cache_read=840.0k | cache_write=27.0k | thinking=17.8k [46.7% share, 82.8% cache hit])
Scanned roots (all): ~/.claude/projects, ~/.codex/sessions, ~/.gemini
```

---

## 快速安装

```bash
# Agent Skill（支持 Claude Code、Codex、Cursor、OpenCode）
npx skills add sagox/thinkxray

# Homebrew (macOS & Linux)
brew install sagox/tap/thinkxray

# Linux / macOS 一键安装（校验 SHA-256）
curl -fsSL https://raw.githubusercontent.com/sagox/thinkxray/main/install.sh | sh

# 从源码编译（零外部 Crate 依赖）
cargo install --git https://github.com/sagox/thinkxray
```

---

## 核心能力与使用方式

### 1. 零配置扫描本地 Agent 会话（`thinkxray scan` / `thinkxray local`）

```bash
# 自动扫描 ~/.claude, ~/.codex, ~/.gemini
thinkxray scan

# 按 Agent 过滤、限制条数，或导出 Markdown / JSON / SVG
thinkxray scan --agent claude --limit 10 --format markdown
thinkxray scan --dir ./archived-sessions --format svg --out scan-preview.svg

# 在 CI / 钩子中检测浪费（发现循环、重复读文件或高过度思考率时返回退出码 2）
thinkxray scan --fail-on-waste
```

### 2. 单条 Trace 深度诊断（`analyze` / `timeline` / `diff` / `check`）

![thinkxray 推理阶段条与循环热图](docs/timeline-preview.svg)

```bash
# 自动识别管道输入的 <think>、OpenAI JSON、Claude Code .jsonl 或通用 Trace
pbpaste | thinkxray
thinkxray analyze fixtures/claude_agent_grounding.jsonl --format json --share-url

# 生成暗色主题 SVG 推理阶段条与循环热图
thinkxray timeline fixtures/deepseek_loop.txt --out timeline.svg

# 对比优化前后 Trace（过度思考税回归时退出码为 2）
thinkxray diff fixtures/deepseek_loop.txt fixtures/deepseek_clean.txt --fail-on-regression 5

# CI 门禁：拦截推理死循环、过度思考与工具输出幻觉矛盾
thinkxray check fixtures/claude_agent_grounding.jsonl --fail-on-loop --max-overthinking 35 --require-grounded
```

### 3. 离线 MCP Server（`thinkxray mcp`）与 Browser Rust-WASM

支持换行分隔与 `Content-Length:` JSON-RPC 2.0 帧协议，提供 5 个零 Token 消耗工具：`scan_local_sessions`、`analyze_reasoning_trace`、`diff_reasoning_traces`、`verify_tool_grounding`、`render_timeline_svg`。浏览器端 Rust-WASM 沙盒（[https://sagox.github.io/thinkxray/](https://sagox.github.io/thinkxray/)）严格执行 `connect-src 'self'`，数据仅在本地内存处理。

### 4. GitHub Action（`sagox/thinkxray@v0.2.0`）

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

## 已知局限与非目标 (Limitations & Non-Goals)

1. **静态估算模型费率**：本地预估花费基于内置公开模型费率表（而非实时账单 API），按标准 API 单价估算，不反映包月订阅折扣。
2. **基于词法启发式而非语义裁判**：阶段切分与 `overthinking_tax_pct` 依赖英文话语标记（`Wait`、`Actually`、`Therefore`）、5-gram 重复与 Jaccard 相似度（`>= 0.72`）。
3. **Token 统计来源**：日志中包含服务商原始计费字段（`message.usage`、`token_count`、`usageMetadata`）时优先直接采用；缺失时采用 `chars / 4` 近似估算。
4. **OpenAI 密文思维链限制**：`reasoning.encrypted_content` 无法解密，`thinkxray` 会标记 `REDACTED_COT` 并分析可见摘要及工具调用一致性。

---

**相关本地优先工具：** [readme-visual-skill](https://github.com/sagox/readme-visual-skill)（为 README 自动生成架构与流程 SVG） · [devpad](https://github.com/sagox/devpad)（离线 Rust-WASM 开发者工具箱与 JWT/JSON/MCP 解析器） · [planpeek](https://github.com/sagox/planpeek)（零数据库凭证的 Postgres `EXPLAIN` 诊断与 MCP 工具）。

## 开源协议

[MIT](LICENSE)
