[English](README.md) | [简体中文](README.zh-CN.md) | 日本語 · [![skills.sh](https://img.shields.io/badge/skills.sh-thinkxray-blue)](https://skills.sh/sagox/thinkxray/thinkxray) [![CI](https://github.com/sagox/thinkxray/actions/workflows/ci.yml/badge.svg)](https://github.com/sagox/thinkxray/actions/workflows/ci.yml) [![Indexed on TensorBlock MCP Index](https://mcp-index.tensorblock.co/v1/servers/github-sagox-thinkxray-037013fd/badge.svg)](https://www.tensorblock.co/mcp/servers/github-sagox-thinkxray-037013fd) [![License: MIT](https://img.shields.io/badge/license-MIT-green.svg)](LICENSE)

# thinkxray

**あなたのコーディングエージェントは、未編集ファイルの再読み込みとプロンプトキャッシュ崩壊でトークンを浪費しています。** 1 コマンドで `127.0.0.1` ローカルダッシュボード（`thinkxray ui`）を起動し、**Claude Code・Codex CLI・Gemini / Antigravity・OpenCode・Cursor** 向けの `Stop` フックを即座に導入 — **794 KB・依存クレート 0・100% オフラインの Rust CLI / ローカル UI / MCP 2.x / WASM ツール**。

![thinkxray v0.4.0 — 127.0.0.1 ローカルダッシュボード・セッション詳細インスペクター・Stop Hook](docs/screenshots/hero.gif)

```bash
# 1 コマンドで導入（または: npx skills add sagox/thinkxray）
brew install sagox/tap/thinkxray

# ~/.claude, ~/.codex, ~/.gemini, ~/.opencode, ~/.cursor を自動読込してローカル UI を開く
thinkxray ui

# ~/.claude/settings.json へ Stop Hook を 1 コマンドで安全に追記
thinkxray hook install --target claude --fail-on-waste
```

[ライブ Rust-WASM Playground](https://sagox.github.io/thinkxray/) · [Agent Skill](skills/thinkxray/SKILL.md) · [ベンチマーク](bench/run_bench.sh) · [変更履歴](CHANGELOG.md)

API キー不要、外部 SaaS へのログ送信なし、Python/Node ランタイム不要。**794 KB** 単一バイナリに埋め込まれた `127.0.0.1` **ローカル UI & セッション詳細インスペクター** により、実際の推定コスト・**プロンプトキャッシュ崩壊**（`490k -> 19k` の強制再プレフィル）・**編集なしの重複ファイル読み込み**・**推論ループ**・**ツール出力との矛盾** を数ミリ秒で可視化します。

| `thinkxray` が検知する無駄 | 発生パターン | 対策と効果 |
|---|---|---|
| **`CACHE-DROP(Nx)`** | セッション途中でキャッシュヒットが急落（`490k -> 19k`） | 該当ターンを特定し、システムプロンプト/MCP スキーマ固定を案内 |
| **`DUP-READ(N)`** | 編集せずに同じファイルを 3–5 回再読み込み | `[DUP READ - WASTED]` として強調表示し、Stop Hook で抑止 |
| **`LOOP(Nx)` / `OVERTHINK`** | 収束後も同じ検証思考を何度も反復 | 過剰思考率を算出し、CI/Hook の終了コード 2 でブロック |
| **`UNGROUNDED(N)`** | `Bash` が `exit code 1` なのに「全テスト合格」と報告 | LLM 呼び出しゼロの決定論的照合でハルシネーションを検出 |

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/scan-preview.svg" />
  <source media="(prefers-color-scheme: light)" srcset="docs/scan-preview.svg" />
  <img alt="thinkxray scan — ローカル Coding-Agent トークン消費・キャッシュ崩壊・ループ診断カード" src="docs/scan-preview.svg" width="100%" />
</picture>

### `127.0.0.1` ローカルダッシュボード & セッション詳細インスペクター（`thinkxray ui`）

![thinkxray 127.0.0.1 ローカルダッシュボードとセッション詳細インスペクター](docs/screenshots/ui-live.png)

---

## インストール

```bash
# Homebrew (macOS & Linux)
brew install sagox/tap/thinkxray

# Linux / macOS 静的バイナリ（SHA-256 検証付き）
curl -fsSL https://raw.githubusercontent.com/sagox/thinkxray/main/install.sh | sh

# Agent Skill（Claude Code / Codex / Cursor / OpenCode / Antigravity 対応）
npx skills add sagox/thinkxray

# ソースからビルド（外部クレート依存 0）
cargo install --git https://github.com/sagox/thinkxray
```

---

## 主な機能と使い方

### 1. ローカル `127.0.0.1` ダッシュボード（`thinkxray ui`）

```bash
thinkxray ui
thinkxray ui --dir ./archived-sessions --port 8080 --no-open
```

`127.0.0.1` ループバック限定・厳格 CSP・プロセス単位 `X-Thinkxray-Token` 保護で安全に動作し、セッション行をクリックすると全ツール呼び出し（`Read`/`Edit`/`Bash`）とターン別キャッシュ推移を確認できます。

### 2. ターミナルスキャン & Stop Hook 自動セットアップ

```bash
thinkxray scan --fail-on-waste
thinkxray scan --agent claude --limit 15 --format markdown

thinkxray hook install --target claude --fail-on-waste
thinkxray hook install --target all --project --dry-run
thinkxray hook install --target all --uninstall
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

### 4. オフライン MCP 2.x サーバー（`thinkxray mcp`）& GitHub Action

MCP `2025-11-25` / `2024-11-05` 対応（`scan_local_sessions`, `inspect_session`, `analyze_reasoning_trace`, `diff_reasoning_traces`, `verify_tool_grounding`, `render_timeline_svg`）と `sagox/thinkxray@v0.4.0` GitHub Action、ブラウザ版 [Rust-WASM Playground](https://sagox.github.io/thinkxray/) を提供します。

---

## 実測スループット（`./bench/run_bench.sh 1000` · Xeon @ 2.10 GHz）

| ワークロード | レイテンシ / 件 | スループット | API コスト | 依存クレート |
|---|---:|---:|---:|---:|
| DeepSeek / Qwen `<think>` ループ監査 | **0.63 ms** | **1,583 traces/s** | **$0.00** | 0 (`794 KB`) |
| Claude Code `.jsonl` ツール整合性検査 | **0.40 ms** | **2,484 traces/s** | **$0.00** | 0 (`794 KB`) |
| OpenAI Responses サマリー検査 | **0.21 ms** | **4,721 traces/s** | **$0.00** | 0 (`794 KB`) |

---

## 対応モデル料金表と制限事項（Limitations & Non-Goals）

`Claude Opus 5.5/5.6`（\$4/\$20/\$0.20）・`Claude Sonnet 5.5/5.6`（\$2/\$10/\$0.10）・`Claude 4.5/4.6`・`GPT-6.3 Astra`（\$8/\$40、`>272k` 超過料金対応）・`GPT-5.2/6`・`Gemini Helium`（\$1.50/\$7.50）・`Gemini 2.5–4`・`DeepSeek R1/V3–V4`・`Kimi K3`・`Qwen 3` に対応しています。

1. **推定 API コスト**：内蔵の静的料金表に基づく概算値であり、クラウド課金 API には接続しません。
2. **字句・構造ヒューリスティック**：フェーズ分割・過剰思考率・5-gram 反復検出は決定論的ルールで動作し、LLM 判定を行いません。
3. **トークン数の補完**：ログ内の `usage`/`tokens` 値を優先し、欠損時のみ `chars / 4` で近似します。
4. **暗号化 CoT**：OpenAI の `reasoning.encrypted_content` は復号せず、`REDACTED_COT` を記録した上で可視サマリーとツール出力を検査します。

---

**関連ローカルファーストツール:** [readme-visual-skill](https://github.com/sagox/readme-visual-skill)（ゼロ DSL クラスタ構成 SVG & 6 種 README 自動整形） · [devpad](https://github.com/sagox/devpad)（オフライン Go-WASM 開発ワークベンチ & MCP/SSE/JWT 検査） · [planpeek](https://github.com/sagox/planpeek)（DB 接続不要の SQL マイグレーション & Postgres `EXPLAIN` 監査 MCP）。

## ライセンス

[MIT](LICENSE)
