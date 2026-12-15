#!/usr/bin/env bash
set -euo pipefail

# Reproducible benchmark for thinkxray across DeepSeek-V4.1/R1, Qwen4, and Claude Code traces.
# Usage: ./bench/run_bench.sh [iterations]

ITERS="${1:-1000}"
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
BIN="${ROOT}/target/release/thinkxray"

if [ ! -x "$BIN" ]; then
  echo "Building release binary..."
  (cd "$ROOT" && cargo build --release --bin thinkxray)
fi

BIN_BYTES="$(stat -c%s "$BIN" 2>/dev/null || stat -f%z "$BIN")"
echo "Hardware: $(uname -s) $(uname -m) | CPU: $(grep -m1 'model name' /proc/cpuinfo 2>/dev/null | cut -d: -f2 | xargs || sysctl -n machdep.cpu.brand_string 2>/dev/null || echo unknown)"
echo "Binary  : ${BIN_BYTES} bytes ($((BIN_BYTES / 1024)) KB)"
echo "Iters   : ${ITERS} per fixture (single-process stdio MCP throughput)"
echo ""

python3 - "$BIN" "$ROOT" "$ITERS" <<'PY'
import subprocess, sys, time

bin_path, root, iters = sys.argv[1], sys.argv[2], int(sys.argv[3])
fixtures = [
    ("DeepSeek/Qwen <think> loop", f"{root}/fixtures/deepseek_loop.txt"),
    ("Claude Code .jsonl grounding", f"{root}/fixtures/claude_agent_grounding.jsonl"),
    ("OpenAI Responses summary", f"{root}/fixtures/openai_summary.json"),
]

# Single-process MCP throughput (eliminates fork/exec overhead for agent/batch workloads)
proc = subprocess.Popen(
    [bin_path, "mcp"],
    stdin=subprocess.PIPE,
    stdout=subprocess.PIPE,
    text=True,
    bufsize=1,
)
import json

for name, path in fixtures:
    raw = open(path).read()
    t0 = time.perf_counter()
    for i in range(iters):
        req = json.dumps({
            "jsonrpc": "2.0",
            "id": i + 1,
            "method": "tools/call",
            "params": {"name": "analyze_reasoning_trace", "arguments": {"trace": raw}},
        })
        proc.stdin.write(req + "\n")
        proc.stdin.flush()
        line = proc.stdout.readline()
        assert line, "empty MCP response"
    dt = time.perf_counter() - t0
    us_per_trace = (dt / iters) * 1_000_000
    tput = iters / dt
    print(f"{name:32s} | {iters} traces in {dt*1000:6.1f} ms | {us_per_trace:6.1f} us/trace | {tput:9.0f} traces/sec | $0.00 API cost")

proc.stdin.close()
proc.wait()
PY
