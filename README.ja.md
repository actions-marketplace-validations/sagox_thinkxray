[English](README.md) | [简体中文](README.zh-CN.md) | 日本語 · [![skills.sh](https://img.shields.io/badge/skills.sh-thinkxray-blue)](https://skills.sh/sagox/thinkxray/thinkxray) [![CI](https://github.com/sagox/thinkxray/actions/workflows/ci.yml/badge.svg)](https://github.com/sagox/thinkxray/actions/workflows/ci.yml) [![Indexed on TensorBlock MCP Index](https://mcp-index.tensorblock.co/v1/servers/github-sagox-thinkxray-037013fd/badge.svg)](https://www.tensorblock.co/mcp/servers/github-sagox-thinkxray-037013fd) [![License: MIT](https://img.shields.io/badge/license-MIT-green.svg)](LICENSE)

# thinkxray

**ゼロ設定のローカル Coding-Agent セッション・トークン消費 & ループ X-Ray（`~/.claude`・`~/.codex`・`~/.gemini`・`~/.opencode`・`~/.cursor`）+ リアルタイム Stop Hook — 648 KB 単一バイナリ・依存クレート 0・100% オフラインの Rust CLI / MCP 2.x サーバー / Rust-WASM ツール。**

![thinkxray v0.3.0 — 5 大エージェント横断スキャン & Stop Hook ガード](docs/screenshots/hero.gif)

```bash
# 1 コマンドで導入し、ローカル 5 大エージェントの無駄を即時可視化
npx skills add sagox/thinkxray   # または: brew install sagox/tap/thinkxray
thinkxray scan
```

[ライブ Rust-WASM Playground](https://sagox.github.io/thinkxray/) · [Agent Skill](skills/thinkxray/SKILL.md) · [ベンチマーク](bench/run_bench.sh) · [変更履歴](CHANGELOG.md)

API キー不要、外部 SaaS へのログ送信なし、Python/Node ランタイム不要。`thinkxray scan` を 1 回実行するだけで、ディスク上に保存されている **Claude Code**（`~/.claude/projects`）、**Codex CLI**（`~/.codex/sessions`）、**Gemini / Antigravity**（`~/.gemini`）、**OpenCode**（`~/.local/share/opencode/storage`）、**Cursor Agent**（`~/.cursor/projects`）のセッションを自動検出し、推定 API コスト（DeepSeek R1/V4・Qwen 3・GPT-5.2/6・Claude 4.5/4.6・Gemini 2.5–4 対応）・思考トークン比率・キャッシュヒット率・**編集なしの重複ファイル読み込み**・**推論/リトライループ**・**ツール出力との矛盾**を数ミリ秒で可視化します。

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/scan-preview.svg" />
  <source media="(prefers-color-scheme: light)" srcset="docs/scan-preview.svg" />
  <img alt="thinkxray scan — ローカル Coding-Agent トークン消費 & ループ診断カード" src="docs/scan-preview.svg" width="100%" />
</picture>

### ブラウザ版 Rust-WASM Playground（`.jsonl` / `.json` ドロップ対応）

![thinkxray ライブ Rust-WASM セッションスキャン画面](docs/screenshots/studio-live.png)

---

## インストール

```bash
# Agent Skill（Claude Code / Codex / Cursor / OpenCode / Antigravity 対応）
npx skills add sagox/thinkxray

# Homebrew (macOS & Linux)
brew install sagox/tap/thinkxray

# Linux / macOS 静的バイナリ（SHA-256 検証付き）
curl -fsSL https://raw.githubusercontent.com/sagox/thinkxray/main/install.sh | sh

# ソースからビルド（外部クレート依存 0）
cargo install --git https://github.com/sagox/thinkxray
```

---

## 主な機能と使い方

### 1. ローカルセッションの一括スキャン（`thinkxray scan` / `thinkxray local`）

```bash
# ~/.claude, ~/.codex, ~/.gemini, ~/.opencode, ~/.cursor を自動スキャン
thinkxray scan

# エージェント別フィルタ、上位件数指定、Markdown / JSON / SVG 出力
thinkxray scan --agent opencode --limit 10 --format markdown
thinkxray scan --dir ./archived-sessions --format svg --out scan-preview.svg

# ループ・重複ファイル読込・過剰思考を検出した場合に終了コード 2 で失敗させる
thinkxray scan --fail-on-waste
```

### 2. リアルタイム Stop Hook（`thinkxray hook`）

各エージェントターン終了時に重複ファイル読み込み・推論ループ・ツール出力矛盾を自動検出します：

```bash
# .claude/settings.json 用の Stop Hook 設定を出力
thinkxray hook --print-config

# 単一トランスクリプトを検査（--fail-on-waste 指定時は終了コード 2 でブロック）
thinkxray hook --transcript ~/.claude/projects/my-app/session.jsonl --format json --fail-on-waste
```

### 3. 個別トレース詳細診断（`analyze` / `timeline` / `diff` / `check`）

![thinkxray 推論フェーズストリップ & ループヒートマップ](docs/timeline-preview.svg)

```bash
pbpaste | thinkxray
thinkxray analyze fixtures/claude_agent_grounding.jsonl --format json --share-url
thinkxray timeline fixtures/deepseek_loop.txt --out timeline.svg
thinkxray diff fixtures/deepseek_loop.txt fixtures/deepseek_clean.txt --fail-on-regression 5
thinkxray check fixtures/claude_agent_grounding.jsonl --fail-on-loop --max-overthinking 35 --require-grounded
```

### 4. オフライン MCP 2.x サーバー（`thinkxray mcp`）& ブラウザ WASM

MCP `2025-11-25` / `2024-11-05` および改行区切り / `Content-Length:` JSON-RPC 2.0 に対応し、`scan_local_sessions`・`inspect_session`・`analyze_reasoning_trace`・`diff_reasoning_traces`・`verify_tool_grounding`・`render_timeline_svg` の 6 ツールを提供します。ブラウザ版（[https://sagox.github.io/thinkxray/](https://sagox.github.io/thinkxray/)）は `connect-src 'self'` のもと完全ローカルメモリで動作します。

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

## 制限事項・非目標 (Limitations & Non-Goals)

1. **API コストは静的レート表による推定値**: 内蔵のモデル別料金表に基づく概算であり、リアルタイム請求 API や定額サブスクリプション枠とは異なる場合があります。
2. **意味評価ではなく字句ヒューリスティック**: フェーズ分類と `overthinking_tax_pct` は英語の談話マーカー（`Wait`・`Actually`・`Therefore`）、5-gram 反復、Jaccard 類似度（`>= 0.72`）に基づきます。
3. **トークン数の算出**: ログ内の `message.usage` / `token_count` / `usageMetadata` / OpenCode `tokens` を優先使用し、未記載の場合のみ `chars / 4` で近似します。
4. **OpenAI 暗号化 CoT**: `reasoning.encrypted_content` の復号は行わず、`REDACTED_COT` として表示した上で可視サマリーとツール整合性を検証します。

---

**関連ローカルファーストツール:** [readme-visual-skill](https://github.com/sagox/readme-visual-skill)（README 用アーキテクチャ & フロー SVG 自動生成） · [devpad](https://github.com/sagox/devpad)（オフライン Go-WASM 開発スクラッチパッド & MCP/SSE/JWT インスペクタ） · [planpeek](https://github.com/sagox/planpeek)（DB 認証不要の SQL 移行監査 & Postgres `EXPLAIN` MCP）。

## ライセンス

[MIT](LICENSE)
