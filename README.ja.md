# thinkxray
[![Indexed on TensorBlock MCP Index](https://mcp-index.tensorblock.co/v1/servers/github-sagox-thinkxray-037013fd/badge.svg)](https://www.tensorblock.co/mcp/servers/github-sagox-thinkxray-037013fd)

**ゼロ設定のローカル Coding-Agent セッション・トークン消費 & ループ X-Ray（`~/.claude`・`~/.codex`・`~/.gemini`）— 632 KB 単一バイナリ・依存クレート 0・100% オフラインの Rust CLI / MCP サーバー / Rust-WASM ツール。**

[ライブ Rust-WASM Playground](https://sagox.github.io/thinkxray/) · [English](README.md) · [简体中文](README.zh-CN.md) · [Agent Skill](skills/thinkxray/SKILL.md) · [ベンチマーク](bench/run_bench.sh)

![thinkxray scan — ローカル Coding-Agent トークン消費 & ループ診断カード](docs/scan-preview.svg)

API キー不要、外部 SaaS へのログ送信なし、Python/Node ランタイム不要。`thinkxray scan` を 1 回実行するだけで、ディスク上に保存されている **Claude Code**（`~/.claude/projects/**/*.jsonl`）、**Codex CLI**（`~/.codex/sessions/**/*.jsonl`）、**Gemini / Antigravity**（`~/.gemini/**/*.json*`）のセッションを自動検出し、推定 API コスト・思考トークン比率・キャッシュヒット率・**編集なしの重複ファイル読み込み**・**推論/リトライループ**・**ツール出力との矛盾（ハルシネーション）** を数ミリ秒で可視化します。

```console
$ thinkxray scan
thinkxray scan — 4 session(s) | est_cost: $1.3831 | avoidable_waste: $0.0784 (5.7%, ~11.3k tok) | dup_reads: 3 | loops: 2
Tokens: total=1.05M (in=147.7k | out=38.1k | cache_read=840.0k | cache_write=27.0k | thinking=17.8k [46.7% share, 82.8% cache hit])
Scanned roots (all): ~/.claude/projects, ~/.codex/sessions, ~/.gemini
```

---

## インストール

```bash
# Agent Skill（Claude Code / Codex / Cursor / OpenCode 対応）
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
# ~/.claude, ~/.codex, ~/.gemini を自動スキャン
thinkxray scan

# エージェント別フィルタ、上位件数指定、Markdown / JSON / SVG 出力
thinkxray scan --agent claude --limit 10 --format markdown
thinkxray scan --dir ./archived-sessions --format svg --out scan-preview.svg

# ループ・重複ファイル読込・過剰思考を検出した場合に終了コード 2 で失敗させる
thinkxray scan --fail-on-waste
```

### 2. 個別トレース詳細診断（`analyze` / `timeline` / `diff` / `check`）

![thinkxray 推論フェーズストリップ & ループヒートマップ](docs/timeline-preview.svg)

```bash
# 標準入力またはファイルを自動判別（<think>、OpenAI JSON、Claude Code .jsonl、汎用 Agent Trace）
pbpaste | thinkxray
thinkxray analyze fixtures/claude_agent_grounding.jsonl --format json --share-url

# ダークテーマ SVG タイムラインを生成
thinkxray timeline fixtures/deepseek_loop.txt --out timeline.svg

# 改善前後のトレースを比較（過剰思考税が悪化すると終了コード 2）
thinkxray diff fixtures/deepseek_loop.txt fixtures/deepseek_clean.txt --fail-on-regression 5

# CI ゲート（ループ・過剰思考・ツール出力との矛盾を検証）
thinkxray check fixtures/claude_agent_grounding.jsonl --fail-on-loop --max-overthinking 35 --require-grounded
```

### 3. オフライン MCP サーバー（`thinkxray mcp`）& ブラウザ WASM

改行区切りおよび `Content-Length:` JSON-RPC 2.0 フレーミングに対応し、`scan_local_sessions`・`analyze_reasoning_trace`・`diff_reasoning_traces`・`verify_tool_grounding`・`render_timeline_svg` の 5 つのツールを提供します。ブラウザ版（[https://sagox.github.io/thinkxray/](https://sagox.github.io/thinkxray/)）は `connect-src 'self'` のもと完全ローカルメモリで動作します。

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

## 制限事項・非目標 (Limitations & Non-Goals)

1. **API コストは静的レート表による推定値**: 内蔵のモデル別料金表に基づく概算であり、リアルタイム請求 API や定額サブスクリプション枠とは異なる場合があります。
2. **意味評価ではなく字句ヒューリスティック**: フェーズ分類と `overthinking_tax_pct` は英語の談話マーカー（`Wait`・`Actually`・`Therefore`）、5-gram 反復、Jaccard 類似度（`>= 0.72`）に基づきます。
3. **トークン数の算出**: ログ内の `message.usage` / `token_count` / `usageMetadata` を優先使用し、未記載の場合のみ `chars / 4` で近似します。
4. **OpenAI 暗号化 CoT**: `reasoning.encrypted_content` の復号は行わず、`REDACTED_COT` として表示した上で可視サマリーとツール整合性を検証します。

---

**関連ローカルファーストツール:** [readme-visual-skill](https://github.com/sagox/readme-visual-skill)（README 用アーキテクチャ & フロー SVG 自動生成） · [devpad](https://github.com/sagox/devpad)（オフライン Rust-WASM 開発スクラッチパッド & JWT/JSON/MCP インスペクタ） · [planpeek](https://github.com/sagox/planpeek)（DB 認証不要の Postgres `EXPLAIN` 解析 & プラン差分 MCP）。

## ライセンス

[MIT](LICENSE)
