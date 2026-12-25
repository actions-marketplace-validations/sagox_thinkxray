[English](README.md) | 简体中文 | [日本語](README.ja.md) · [![skills.sh](https://img.shields.io/badge/skills.sh-thinkxray-blue)](https://skills.sh/sagox/thinkxray/thinkxray) [![CI](https://github.com/sagox/thinkxray/actions/workflows/ci.yml/badge.svg)](https://github.com/sagox/thinkxray/actions/workflows/ci.yml) [![Indexed on TensorBlock MCP Index](https://mcp-index.tensorblock.co/v1/servers/github-sagox-thinkxray-037013fd/badge.svg)](https://www.tensorblock.co/mcp/servers/github-sagox-thinkxray-037013fd) [![License: MIT](https://img.shields.io/badge/license-MIT-green.svg)](LICENSE)

# thinkxray

**零配置本地编码 Agent 会话、Token 消耗与死循环 X 光诊断工具（`~/.claude`、`~/.codex`、`~/.gemini`、`~/.opencode`、`~/.cursor`）+ 实时 Stop Hook 拦截 —— 648 KB、零外部依赖、100% 离线的 Rust CLI / MCP 2.x Server / WebAssembly 工具。**

![thinkxray v0.3.0 — 5 大编码 Agent 会话扫描与 Stop Hook 浪费拦截演示](docs/screenshots/hero.gif)

```bash
# 一键安装 Skill 或 Homebrew，零配置扫描本机 5 大编码 Agent 会话
npx skills add sagox/thinkxray   # 或: brew install sagox/tap/thinkxray
thinkxray scan
```

[在线 Rust-WASM 体验](https://sagox.github.io/thinkxray/) · [Agent Skill](skills/thinkxray/SKILL.md) · [基准测试](bench/run_bench.sh) · [更新日志](CHANGELOG.md)

无需 API Key，无需上传日志到第三方 SaaS，无需安装 Python/Node。运行一条 `thinkxray scan`，即可自动扫描本机磁盘上的 **Claude Code**（`~/.claude/projects`）、**Codex CLI**（`~/.codex/sessions`）、**Gemini / Antigravity**（`~/.gemini`）、**OpenCode**（`~/.local/share/opencode/storage`）与 **Cursor Agent**（`~/.cursor/projects`）历史会话，毫秒级量化 API 预估花费（支持 DeepSeek R1/V4、Qwen 3、GPT-5.2/6、Claude 4.5/4.6、Gemini 2.5–4）、推理思考 Token 占比、缓存命中率、**盲目重复读文件**、**推理/重试死循环**以及**工具输出幻觉矛盾**。

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/scan-preview.svg" />
  <source media="(prefers-color-scheme: light)" srcset="docs/scan-preview.svg" />
  <img alt="thinkxray scan — 本地编码 Agent Token 消耗与循环诊断图" src="docs/scan-preview.svg" width="100%" />
</picture>

### 浏览器端零上传 Rust-WASM 工作台（支持直接拖入 `.jsonl` / `.json` 会话）

![thinkxray 在线 Rust-WASM 会话扫描与轨迹分析界面](docs/screenshots/studio-live.png)

---

## 快速安装

```bash
# Agent Skill（支持 Claude Code、Codex、Cursor、OpenCode、Antigravity）
npx skills add sagox/thinkxray

# Homebrew (macOS & Linux)
brew install sagox/tap/thinkxray

# Linux / macOS 一键安装（校验 SHA-256）
curl -fsSL https://raw.githubusercontent.com/sagox/thinkxray/main/install.sh | sh

# 从源码编译（零外部 Crate 依赖）
cargo install --git https://github.com/sagox/thinkxray
```

---

## 六大离线工作面

### 1. 零配置扫描本地 Agent 会话（`thinkxray scan` / `thinkxray local`）

```bash
# 自动扫描 ~/.claude, ~/.codex, ~/.gemini, ~/.opencode, ~/.cursor
thinkxray scan

# 按 Agent 过滤、限制条数，或导出 Markdown / JSON / SVG
thinkxray scan --agent opencode --limit 10 --format markdown
thinkxray scan --dir ./archived-sessions --format svg --out scan-preview.svg

# 在 CI / 钩子中检测浪费（发现循环、重复读文件或高过度思考率时返回退出码 2）
thinkxray scan --fail-on-waste
```

### 2. 实时 Agent Stop Hook（`thinkxray hook`）

在每次 Agent 回合结束时自动拦截重复读文件、推理死循环和工具幻觉矛盾：

```bash
# 输出可直接粘贴到 .claude/settings.json 的 Stop Hook 配置
thinkxray hook --print-config

# 直接检测单份会话文件（若开启 --fail-on-waste 且存在浪费则退出码 2 并阻断）
thinkxray hook --transcript ~/.claude/projects/my-app/session.jsonl --format json --fail-on-waste
```

### 3. 单条 Trace 深度诊断（`analyze` / `timeline` / `diff` / `check`）

![thinkxray 推理阶段条与循环热图](docs/timeline-preview.svg)

```bash
pbpaste | thinkxray
thinkxray analyze fixtures/claude_agent_grounding.jsonl --format json --share-url
thinkxray timeline fixtures/deepseek_loop.txt --out timeline.svg
thinkxray diff fixtures/deepseek_loop.txt fixtures/deepseek_clean.txt --fail-on-regression 5
thinkxray check fixtures/claude_agent_grounding.jsonl --fail-on-loop --max-overthinking 35 --require-grounded
```

### 4. 离线 MCP 2.x Server（`thinkxray mcp`）与 Browser Rust-WASM

支持 MCP `2025-11-25` / `2024-11-05` 协商及换行 / `Content-Length:` JSON-RPC 2.0 帧协议，提供 6 个零 Token 消耗工具：`scan_local_sessions`、`inspect_session`、`analyze_reasoning_trace`、`diff_reasoning_traces`、`verify_tool_grounding`、`render_timeline_svg`。浏览器端 Rust-WASM 沙盒（[https://sagox.github.io/thinkxray/](https://sagox.github.io/thinkxray/)）严格执行 `connect-src 'self'`，支持拖入本地 `.jsonl`/`.json` 文件并在纯内存分析。

### 5. GitHub Action（`sagox/thinkxray@v0.3.0`）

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

## 已知局限与非目标 (Limitations & Non-Goals)

1. **静态估算模型费率**：本地预估花费基于内置公开模型费率表（而非实时账单 API），按标准 API 单价估算，不反映包月订阅折扣。
2. **基于词法启发式而非语义裁判**：阶段切分与 `overthinking_tax_pct` 依赖英文话语标记（`Wait`、`Actually`、`Therefore`）、5-gram 重复与 Jaccard 相似度（`>= 0.72`）。
3. **Token 统计来源**：日志中包含服务商原始计费字段（`message.usage`、`token_count`、`usageMetadata`、OpenCode `tokens`）时优先直接采用；缺失时采用 `chars / 4` 近似估算。
4. **OpenAI 密文思维链限制**：`reasoning.encrypted_content` 无法解密，`thinkxray` 会标记 `REDACTED_COT` 并分析可见摘要及工具调用一致性。

---

**相关本地优先工具：** [readme-visual-skill](https://github.com/sagox/readme-visual-skill)（为 README 自动生成架构与流程 SVG） · [devpad](https://github.com/sagox/devpad)（离线 Go-WASM 开发者工具箱与 MCP/SSE/JWT 解析器） · [planpeek](https://github.com/sagox/planpeek)（零数据库凭证的 SQL 迁移审计与 Postgres `EXPLAIN` MCP）。

## 开源协议

[MIT](LICENSE)
