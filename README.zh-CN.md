[English](README.md) | 简体中文 | [日本語](README.ja.md) · [![skills.sh](https://img.shields.io/badge/skills.sh-thinkxray-blue)](https://skills.sh/sagox/thinkxray/thinkxray) [![CI](https://github.com/sagox/thinkxray/actions/workflows/ci.yml/badge.svg)](https://github.com/sagox/thinkxray/actions/workflows/ci.yml) [![Indexed on TensorBlock MCP Index](https://mcp-index.tensorblock.co/v1/servers/github-sagox-thinkxray-037013fd/badge.svg)](https://www.tensorblock.co/mcp/servers/github-sagox-thinkxray-037013fd) [![License: MIT](https://img.shields.io/badge/license-MIT-green.svg)](LICENSE)

# thinkxray

**你的编码 Agent 正在因为重复读文件与前缀缓存雪崩白烧 Token。** 用一条命令启动零外联的 `127.0.0.1` 本地面板（`thinkxray ui`）并自动写入 `Stop` Hook，全面诊断 **Claude Code、Codex CLI、Gemini / Antigravity、OpenCode 与 Cursor** —— **794 KB、零外部依赖、100% 离线的 Rust CLI / 本地面板 / MCP 2.x Server / WASM 工作台**。

![thinkxray v0.4.0 — 127.0.0.1 本地面板、重建会话检查器与 Stop Hook 演示](docs/screenshots/hero.gif)

```bash
# 一键安装（或: npx skills add sagox/thinkxray）
brew install sagox/tap/thinkxray

# 启动 127.0.0.1 本地面板，自动加载 ~/.claude, ~/.codex, ~/.gemini, ~/.opencode 与 ~/.cursor
thinkxray ui

# 一条命令自动写入 Stop Hook 到 ~/.claude/settings.json（保留原有配置）
thinkxray hook install --target claude --fail-on-waste
```

[在线 Rust-WASM 体验](https://sagox.github.io/thinkxray/) · [Agent Skill](skills/thinkxray/SKILL.md) · [基准测试](bench/run_bench.sh) · [更新日志](CHANGELOG.md)

无需 API Key，无需上传日志到第三方 SaaS，无需安装 Python/Node。与仅统计终端总数的工具不同，`thinkxray` 将 **127.0.0.1 本地面板与重建会话检查器** 直接内嵌在 **794 KB** 单二进制中，毫秒级暴露真实花费、**前缀缓存雪崩**（`490k -> 19k` 强制重填）、**无编辑重复读文件**、**推理死循环**以及**工具输出幻觉矛盾**。

| `thinkxray` 捕获的真实浪费 | 典型问题模式 | 保护机制与结果 |
|---|---|---|
| **`CACHE-DROP(Nx)`** | 会话中途前缀缓存骤降（`490k -> 19k`，强制重填 `126k`） | 精准定位回合，提示保持系统提示词与 MCP Schema 稳定 |
| **`DUP-READ(N)`** | Agent 未做编辑就连续 3–5 次重读同一文件 | 面板高亮 `[DUP READ - WASTED]`，Stop Hook 阻断重复浪费 |
| **`LOOP(Nx)` / `OVERTHINK`** | 得出结论后继续反复自我怀疑与重复检查 | 量化过度思考税率，并在 CI/Hook 中拦截空转循环 |
| **`UNGROUNDED(N)`** | 工具返回 `exit code 1`，Agent 却宣称“测试全部通过” | 零 LLM 调用的确定性交叉核验直接抓出幻觉矛盾 |

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/scan-preview.svg" />
  <source media="(prefers-color-scheme: light)" srcset="docs/scan-preview.svg" />
  <img alt="thinkxray scan — 本地编码 Agent Token 消耗、缓存雪崩与循环诊断图" src="docs/scan-preview.svg" width="100%" />
</picture>

### `127.0.0.1` 本地面板与重建会话检查器（`thinkxray ui`）

![thinkxray 127.0.0.1 本地面板与重建会话检查器](docs/screenshots/ui-live.png)

---

## 快速安装

```bash
# Homebrew (macOS & Linux)
brew install sagox/tap/thinkxray

# Linux / macOS 一键安装（校验 SHA-256）
curl -fsSL https://raw.githubusercontent.com/sagox/thinkxray/main/install.sh | sh

# Agent Skill（支持 Claude Code、Codex、Cursor、OpenCode、Antigravity）
npx skills add sagox/thinkxray

# 从源码编译（零外部 Crate 依赖）
cargo install --git https://github.com/sagox/thinkxray
```

---

## 核心功能与用法

### 1. 本地 `127.0.0.1` 可视化面板（`thinkxray ui`）

```bash
# 自动加载 ~/.claude, ~/.codex, ~/.gemini, ~/.local/share/opencode, ~/.cursor
thinkxray ui

# 指定归档日志目录或端口
thinkxray ui --dir ./archived-sessions --port 8080 --no-open
```

严格零外联安全模型：仅监听 `127.0.0.1`，启用严格 CSP 与每次进程随机 `X-Thinkxray-Token` 防护；点击任意会话即可在 **Reconstructed Session Inspector** 查看逐回合 `Read`/`Edit`/`Bash` 调用、重复读高亮和缓存变化曲线。

### 2. 零配置终端扫描与一键写入 Stop Hook

```bash
# 扫描本机 5 大编码 Agent 会话并在发现浪费时返回退出码 2
thinkxray scan --fail-on-waste
thinkxray scan --agent claude --limit 15 --format markdown

# 一键写入或卸载 Claude Code / Cursor Stop Hook（自动保留已有配置与 Hook）
thinkxray hook install --target claude --fail-on-waste
thinkxray hook install --target all --project --dry-run
thinkxray hook install --target all --uninstall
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

### 4. 离线 MCP 2.x Server（`thinkxray mcp`）与 GitHub Action

支持 MCP `2025-11-25` / `2024-11-05` 协议与双向帧封装，暴露 `scan_local_sessions`、`inspect_session`、`analyze_reasoning_trace`、`diff_reasoning_traces`、`verify_tool_grounding`、`render_timeline_svg` 六大工具；同时提供 `sagox/thinkxray@v0.4.0` GitHub Action 与浏览器端 [Rust-WASM Playground](https://sagox.github.io/thinkxray/)。

---

## 实测吞吐量（`./bench/run_bench.sh 1000` · Xeon @ 2.10 GHz）

| 工作负载 | 单条耗时 | 吞吐量 | API 成本 | 外部依赖 |
|---|---:|---:|---:|---:|
| DeepSeek / Qwen `<think>` 循环审计 | **0.63 ms** | **1,583 traces/s** | **$0.00** | 0 Crates (`794 KB`) |
| Claude Code `.jsonl` 工具幻觉核验 | **0.40 ms** | **2,484 traces/s** | **$0.00** | 0 Crates (`794 KB`) |
| OpenAI Responses 摘要核验 | **0.21 ms** | **4,721 traces/s** | **$0.00** | 0 Crates (`794 KB`) |

---

## 透明模型价格表与边界说明（Limitations & Non-Goals）

支持 `Claude Opus 5.5/5.6`（\$4/\$20/\$0.20）、`Claude Sonnet 5.5/5.6`（\$2/\$10/\$0.10）、`Claude 4.5/4.6`、`GPT-6.3 Astra`（\$8/\$40，含 `>272k` 长上下文阶梯计费）、`GPT-5.2/6`、`Gemini Helium`（\$1.50/\$7.50）、`Gemini 2.5–4`、`DeepSeek R1/V3–V4`、`Kimi K3` 与 `Qwen 3`。

1. **费用为本地静态估算**：基于内置模型费率表，不连接云端账单 API，按标准 API 单价而非订阅包月折算。
2. **基于词法与结构启发式规则**：推理阶段拆分、过度思考税率与 5-gram 循环检测不依赖 LLM 语义裁判。
3. **缺省 Token 使用近似估算**：优先使用日志中的真实 `usage`/`tokens` 字段，缺失时按 `chars / 4` 估算。
4. **OpenAI 加密思维链**：`reasoning.encrypted_content` 无法解密，工具会标记 `REDACTED_COT` 并继续分析可见摘要与工具调用。

---

**相关本地优先工具：** [readme-visual-skill](https://github.com/sagox/readme-visual-skill)（零 DSL 分组架构 SVG 与 6 类 README 重构） · [devpad](https://github.com/sagox/devpad)（离线 Go-WASM 开发者工具箱与 MCP/SSE/JWT 解析） · [planpeek](https://github.com/sagox/planpeek)（零数据库凭证 SQL 迁移与 Postgres `EXPLAIN` 火焰图 MCP）。

## 开源协议

[MIT](LICENSE)
