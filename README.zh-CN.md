# thinkxray
[![Indexed on TensorBlock MCP Index](https://mcp-index.tensorblock.co/v1/servers/github-sagox-thinkxray-037013fd/badge.svg)](https://www.tensorblock.co/mcp/servers/github-sagox-thinkxray-037013fd)


**仅 516 KB、零外部依赖、零 LLM 调用的推理模型与 AI Agent Trace 离线诊断工具（CLI + Rust-WASM + MCP + GitHub Action）。**

[在线 Rust-WASM 体验](https://sagox.github.io/thinkxray/) · [English README](README.md) · [Agent Skill](SKILL.md)

![thinkxray 推理阶段条与循环热图](docs/timeline-preview.svg)

无需裁判模型 API Key，无需上传日志到第三方 SaaS，无需安装 Python/Node。直接将 `<think>...</think>` 原始输出、OpenAI Chat/Responses JSON、Anthropic/Claude Code `.jsonl` 会话记录或通用 Agent Trace 管道输入 `thinkxray`，或在浏览器端通过 WebAssembly 本地分析（严格 `connect-src 'none'`）。

---

## 快速安装

```bash
# Homebrew (macOS & Linux)
brew install sagox/tap/thinkxray

# Linux / macOS 一键安装（校验 SHA-256）
curl -fsSL https://raw.githubusercontent.com/sagox/thinkxray/main/install.sh | sh

# 从源码编译（零外部 Crate 依赖）
cargo install --git https://github.com/sagox/thinkxray
```

---

## 四位一体的离线工作流

1. **命令行诊断 (`pbpaste | thinkxray` / `analyze` / `timeline` / `diff` / `check`)**
   - 自动识别 `<think>` 原文、OpenAI Chat/Responses JSON、Anthropic Messages / Claude Code `.jsonl` 与通用 Agent Trace。
   - 按结构将推理切分为 **Hypothesis / Verification / Backtrack / Oscillation / Synthesis** 五个阶段，量化 **Overthinking Tax %**（过度思考税）。
   - 使用 5-gram 重复与句子 Jaccard 相似度（`>= 0.72`）精准捕获死循环振荡与未闭合 `<think>` 截断。
   - **Tool-Output Grounding 确定性校验**：交叉比对 `tool_result` 中的退出码（`exit code 1`）、失败计数（`3 failed`）、行数与文件路径，自动拦截模型在最终回答中捏造 `exit code 0` 或幻觉路径。
   - `thinkxray diff` 与 `thinkxray check` 可直接用于 CI 回归门禁（失败返回退出码 `2`）。

2. **浏览器 Rust-WASM 沙盒 ([https://sagox.github.io/thinkxray/](https://sagox.github.io/thinkxray/))**
   - 与 CLI 共享同一套 Rust 核心代码编译为 WebAssembly，支持通过 `#trace=` URL Fragment 安全分享（数据零上传）。

3. **离线 MCP Server (`thinkxray mcp`) & Agent Skill**
   - 同时支持换行分隔与 `Content-Length:` JSON-RPC 2.0 帧协议：
     ```bash
     npx skills add sagox/thinkxray
     ```

4. **基于快照的 GitHub Action (`sagox/thinkxray@v0.1.0`)**
   - 在 CI 中检查 Agent Trace 的循环、过度思考率与工具输出一致性，或在 PR 中输出前/后对比报告。

---

## 已知局限与非目标 (Limitations & Non-Goals)

1. **基于词法启发式而非语义裁判**：阶段切分、收敛点定位与 `overthinking_tax_pct` 依赖英文话语转折标记（如 `Wait`、`Actually`、`Therefore`）、5-gram 重复与 Jaccard 相似度（`>= 0.72`），对非英文推理或无重复词面的语义兜圈不敏感。
2. **估算 Token 数**：`est_think_tokens` 采用 `chars / 4` 近似估算（确保零外部依赖与 `< 1 MB` 体积）；若 JSON 中包含服务商返回的 `reasoning_tokens`，将额外记录在 `reported_reasoning_tokens`。
3. **OpenAI 原始思维链密文限制**：OpenAI Responses API 会将原始 CoT 加密在 `encrypted_content` 中并仅返回摘要 `reasoning.summary`。`thinkxray` 会标记 `REDACTED_COT` 并分析可见摘要及 `function_call_output` 的工具一致性，无法解密密文。

## 开源协议

[MIT](LICENSE)
