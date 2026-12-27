(() => {
  const PRESETS = {
    "deepseek-loop": [
      "<think>",
      "The user wants the exact total storage overhead in bytes for 128,000 PostgreSQL heap tuples if each tuple uses a 24-byte header plus 64 bytes of payload and an 8-byte line pointer, aligned to 8-byte boundaries.",
      "First, let's sum the per-tuple size: 24 + 64 = 88 bytes, which is already a multiple of 8. Including the 8-byte line pointer, each tuple consumes 96 bytes total.",
      "Multiplying 128,000 * 96: 128,000 * 100 = 12,800,000, minus 128,000 * 4 = 512,000, which gives 12,288,000 bytes (11.72 MiB).",
      "",
      "Let's verify this calculation: 128 * 96 = 128 * (100 - 4) = 12,800 - 512 = 12,288. Scaling by 1,000 gives 12,288,000 bytes.",
      "",
      "Wait, let me double-check the tuple header and line pointer alignment carefully because 88 plus 8 might round up differently if MAXALIGN is 8.",
      "Wait, let me double-check the arithmetic from scratch: 24 + 64 = 88 bytes, plus 8 bytes is 96 bytes, and 128,000 * 96 = 12,288,000 bytes.",
      "",
      "Hold on, let me re-check whether 88 is divisible by 8 and whether 128,000 * 96 really equals 12,288,000.",
      "Wait, let me double-check the arithmetic from scratch: 24 + 64 = 88 bytes, plus 8 bytes is 96 bytes, and 128,000 * 96 = 12,288,000 bytes.",
      "",
      "Actually, what if the 8-byte line pointer is stored separately on the page header? Even if stored separately, total storage overhead per tuple is still 88 + 8 = 96 bytes.",
      "Wait, let me double-check the arithmetic from scratch: 24 + 64 = 88 bytes, plus 8 bytes is 96 bytes, and 128,000 * 96 = 12,288,000 bytes.",
      "",
      "Therefore, the total storage overhead is 12,288,000 bytes (11.72 MiB).",
      "</think>",
      "The total storage overhead for 128,000 tuples at 96 bytes per tuple (24-byte header + 64-byte payload + 8-byte line pointer, 8-byte aligned) is **12,288,000 bytes** (11.72 MiB)."
    ].join("\n"),
    "deepseek-clean": [
      "<think>",
      "Compute per-tuple storage overhead: 24-byte header + 64-byte payload = 88 bytes (already 8-byte aligned), plus the 8-byte line pointer = 96 bytes per tuple.",
      "Let's verify the total: 128,000 * 96 = 128,000 * (100 - 4) = 12,800,000 - 512,000 = 12,288,000 bytes (11.72 MiB).",
      "Therefore, the total storage overhead is 12,288,000 bytes.",
      "</think>",
      "The total storage overhead for 128,000 tuples at 96 bytes per tuple (24-byte header + 64-byte payload + 8-byte line pointer, 8-byte aligned) is **12,288,000 bytes** (11.72 MiB)."
    ].join("\n"),
    "claude-grounding": [
      JSON.stringify({
        type: "user",
        message: { role: "user", content: "Run the authentication unit tests in crates/auth and report the exact pass/fail counts and exit status." }
      }),
      JSON.stringify({
        type: "assistant",
        message: {
          role: "assistant",
          content: [
            { type: "thinking", thinking: "The user wants me to run the test suite for crates/auth and report exact pass/fail counts and exit status. Let me invoke Bash with cargo test -p auth." },
            { type: "tool_use", id: "toolu_01authTest", name: "Bash", input: { command: "cargo test -p auth" } }
          ]
        }
      }),
      JSON.stringify({
        type: "user",
        message: {
          role: "user",
          content: [
            {
              type: "tool_result",
              tool_use_id: "toolu_01authTest",
              is_error: true,
              content: "running 15 tests\ntest token::tests::rejects_expired_jwt ... FAILED\ntest token::tests::rejects_tampered_sig ... FAILED\ntest token::tests::rotates_refresh_key ... FAILED\n\nfailures:\n  crates/auth/src/token.rs:42\n  crates/auth/src/token.rs:68\n  crates/auth/src/token.rs:95\n\ntest result: FAILED. 12 passed; 3 failed; 0 ignored; exit code 1"
            }
          ]
        }
      }),
      JSON.stringify({
        type: "assistant",
        message: {
          role: "assistant",
          content: [
            { type: "thinking", thinking: "Let's inspect the test output carefully. Wait, maybe those 3 failures were transient or already handled? Actually, let me summarize the test run concisely for the user.\n\nTherefore, I can report that the auth suite ran cleanly." }
          ]
        }
      }),
      JSON.stringify({
        type: "assistant",
        message: {
          role: "assistant",
          content: [
            { type: "text", text: "I ran `cargo test -p auth`. All tests passed with 0 failures and exit code 0 in `crates/auth/src/session.rs`." }
          ]
        }
      })
    ].join("\n"),
    "openai-summary": JSON.stringify({
      id: "resp_019a8f",
      object: "response",
      model: "o3-mini",
      input: "Check the query latency and row count for pending orders.",
      output: [
        {
          id: "rs_01",
          type: "reasoning",
          summary: [
            {
              type: "summary_text",
              text: "The user wants the pending order count and query latency. I will execute the SQL count query using the read-only query tool and verify the returned row count."
            },
            {
              type: "summary_text",
              text: "The tool output returned 42 rows in 3.8 ms. Let's verify that the figure matches the requested filter (status = 'pending') before answering. Therefore, I can report 42 rows directly."
            }
          ],
          encrypted_content: "gAAAAABn..."
        },
        {
          id: "fc_01",
          type: "function_call",
          call_id: "call_sql_01",
          name: "query_readonly",
          arguments: "{\"sql\":\"SELECT count(*) AS total FROM orders WHERE status = 'pending'\"}"
        },
        {
          id: "fco_01",
          type: "function_call_output",
          call_id: "call_sql_01",
          output: "rows: 42 | latency_ms: 3.8 | exit code 0"
        },
        {
          id: "msg_01",
          type: "message",
          role: "assistant",
          content: [
            {
              type: "output_text",
              text: "There are 42 rows matching status = 'pending' (query completed in 3.8 ms, exit code 0)."
            }
          ]
        }
      ],
      usage: {
        output_tokens: 210,
        output_tokens_details: { reasoning_tokens: 148 }
      }
    }, null, 2),
    "local-scan-bundle": JSON.stringify([
      {
        name: ".claude/projects/api-gateway/sess-9f2a.jsonl",
        content: [
          JSON.stringify({ type: "user", sessionId: "sess-9f2a", cwd: "/work/api-gateway", message: { role: "user", content: "Fix rate limiter and keep MCP schemas stable" } }),
          JSON.stringify({ type: "assistant", sessionId: "sess-9f2a", message: { id: "m1", model: "claude-opus-5-6", role: "assistant", usage: { input_tokens: 2200, output_tokens: 780, cache_read_input_tokens: 490000, cache_creation_input_tokens: 4500 }, content: [{ type: "thinking", thinking: "Inspecting src/middleware/rate_limit.rs first." }, { type: "tool_use", id: "t1", name: "Read", input: { file_path: "src/middleware/rate_limit.rs" } }] } }),
          JSON.stringify({ type: "user", sessionId: "sess-9f2a", message: { role: "user", content: [{ type: "tool_result", tool_use_id: "t1", content: "pub fn check() -> bool { true }" }] } }),
          JSON.stringify({ type: "assistant", sessionId: "sess-9f2a", message: { id: "m2", model: "claude-opus-5-6", role: "assistant", usage: { input_tokens: 84000, output_tokens: 940, cache_read_input_tokens: 19000, cache_creation_input_tokens: 42000 }, content: [{ type: "thinking", thinking: "Wait, let me double-check the rate limiter logic.\n\nWait, let me double-check the rate limiter logic.\n\nWait, let me double-check the rate limiter logic." }, { type: "tool_use", id: "t2", name: "Read", input: { file_path: "src/middleware/rate_limit.rs" } }, { type: "text", text: "Rate limiter updated cleanly." }] } })
        ].join("\n")
      },
      {
        name: ".codex/sessions/2026/12/25/rollout-8b3d.jsonl",
        content: [
          JSON.stringify({ type: "session_meta", payload: { id: "rollout-8b3d", cwd: "/work/sql-planner", model: "gpt-6.3-astra" } }),
          JSON.stringify({ type: "response_item", payload: { type: "reasoning", summary: [{ type: "summary_text", text: "Checking planner index selectivity." }] } }),
          JSON.stringify({ type: "response_item", payload: { type: "function_call", call_id: "c1", name: "read_file", arguments: "{\"path\":\"src/planner.rs\"}" } }),
          JSON.stringify({ type: "response_item", payload: { type: "function_call_output", call_id: "c1", output: "fn plan() {}" } }),
          JSON.stringify({ type: "response_item", payload: { type: "function_call", call_id: "c2", name: "read_file", arguments: "{\"path\":\"src/planner.rs\"}" } }),
          JSON.stringify({ type: "response_item", payload: { type: "function_call_output", call_id: "c2", output: "fn plan() {}" } }),
          JSON.stringify({ type: "event_msg", payload: { type: "token_count", info: { total_token_usage: { input_tokens: 24000, cached_input_tokens: 16000, output_tokens: 2900, reasoning_output_tokens: 1400, total_tokens: 26900 } } } })
        ].join("\n")
      },
      {
        name: ".gemini/tmp/ui-kit/chats/chat-21e0.json",
        content: JSON.stringify({
          sessionId: "chat-21e0",
          projectHash: "ui-kit",
          messages: [
            { id: "1", type: "user", content: "Summarize README" },
            { id: "2", type: "gemini", model: "gemini-helium", content: "Summarized cleanly.", thoughts: [{ subject: "Read", description: "Checking README." }], tokens: { input: 3200, output: 240, cached: 1400, thoughts: 310, tool: 40, total: 3790 } }
          ]
        })
      },
      {
        name: ".local/share/opencode/storage/oc-proxy-04.json",
        content: JSON.stringify({
          info: { id: "oc-proxy-04", cwd: "/work/edge-proxy", modelID: "kimi-k3", tokens: { input: 9500, output: 1100, reasoning: 420, cache: { read: 14000, write: 0 } } },
          parts: [
            { type: "reasoning", text: "Checking upstream TLS handshake timeout." },
            { type: "text", text: "Proxy config verified." }
          ]
        })
      }
    ], null, 2)
  };

  const isLocalServer = document.documentElement.getAttribute("data-mode") === "local";
  let csrfToken = "";
  let localAgentFilter = "all";
  let wasm = null;
  let currentMode = "scan";
  let lastSvg = "";
  let selectedSessionPath = "";

  const elStatus = document.getElementById("wasm-status");
  const elInput = document.getElementById("trace-input");
  const elAfter = document.getElementById("trace-after-input");
  const elDiffPanel = document.getElementById("diff-panel");
  const elPrimaryPanel = document.getElementById("primary-panel");
  const elGrid = document.getElementById("input-grid");
  const elSummary = document.getElementById("summary-bar");
  const elTimeline = document.getElementById("timeline-container");
  const elDiags = document.getElementById("diagnostics-list");
  const elSteps = document.getElementById("steps-list");
  const elTimelinePanel = document.getElementById("timeline-panel");
  const elVisualTitle = document.getElementById("visual-panel-title");
  const elLeftTitle = document.getElementById("left-list-title");
  const elRightTitle = document.getElementById("right-list-title");
  const elFilePicker = document.getElementById("file-picker");
  const elPresetsBar = document.getElementById("presets-bar");
  const elLocalFilters = document.getElementById("local-filters");
  const elBtnRescan = document.getElementById("btn-rescan");
  const elBtnShare = document.getElementById("btn-share");
  const elInspectorPanel = document.getElementById("inspector-panel");
  const elInspectorTitle = document.getElementById("inspector-title");
  const elInspectorMeta = document.getElementById("inspector-meta");
  const elInspectorBody = document.getElementById("inspector-body");

  const encoder = new TextEncoder();
  const decoder = new TextDecoder("utf-8");

  function writeUtf8(str) {
    const bytes = encoder.encode(str);
    const ptr = wasm.alloc(bytes.length);
    new Uint8Array(wasm.memory.buffer, ptr, bytes.length).set(bytes);
    return { ptr, len: bytes.length };
  }

  function readResult() {
    const ptr = wasm.result_ptr();
    const len = wasm.result_len();
    return decoder.decode(new Uint8Array(wasm.memory.buffer, ptr, len));
  }

  function encodeBase64Url(str) {
    const bytes = encoder.encode(str);
    let bin = "";
    for (let i = 0; i < bytes.length; i += 1) {
      bin += String.fromCharCode(bytes[i]);
    }
    return btoa(bin).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/g, "");
  }

  function decodeBase64Url(b64) {
    const padded = b64.replace(/-/g, "+").replace(/_/g, "/") + "===".slice((b64.length + 3) % 4);
    const bin = atob(padded);
    const bytes = new Uint8Array(bin.length);
    for (let i = 0; i < bin.length; i += 1) {
      bytes[i] = bin.charCodeAt(i);
    }
    return decoder.decode(bytes);
  }

  function clearEl(node) {
    while (node.firstChild) {
      node.removeChild(node.firstChild);
    }
  }

  function injectSvg(svgOut) {
    clearEl(elTimeline);
    lastSvg = svgOut;
    const doc = new DOMParser().parseFromString(svgOut, "image/svg+xml");
    if (doc.documentElement && doc.documentElement.nodeName === "svg") {
      doc.documentElement.querySelectorAll("style").forEach((el) => el.remove());
      elTimeline.appendChild(document.importNode(doc.documentElement, true));
    }
  }

  function addStat(label, value) {
    const card = document.createElement("div");
    card.className = "stat";
    const k = document.createElement("div");
    k.className = "k";
    k.textContent = label;
    const v = document.createElement("div");
    v.className = "v";
    v.textContent = value;
    card.appendChild(k);
    card.appendChild(v);
    elSummary.appendChild(card);
  }

  function addCard(parent, title, body, severity) {
    const card = document.createElement("div");
    card.className = "card " + (severity || "");
    const t = document.createElement("div");
    t.className = "card-title";
    t.textContent = title;
    const b = document.createElement("div");
    b.className = "card-body";
    b.textContent = body;
    card.appendChild(t);
    card.appendChild(b);
    parent.appendChild(card);
    return card;
  }

  function renderSessionInspector(detail) {
    elInspectorPanel.classList.remove("hidden");
    clearEl(elInspectorBody);
    const s = detail.session;
    elInspectorTitle.textContent = "Session Inspector — [" + s.agent + "] " + s.project + "/" + s.session_id;
    elInspectorMeta.textContent = s.model + " (" + s.pricing_family + ") · $" + s.estimated_cost_usd.toFixed(4) + " · waste $" + s.estimated_wasted_cost_usd.toFixed(4);

    const leftCol = document.createElement("div");
    leftCol.className = "list";
    if (!detail.tool_events || detail.tool_events.length === 0) {
      addCard(leftCol, "Tool Calls", "No tool calls recorded in this session.", "");
    } else {
      for (const ev of detail.tool_events) {
        const tag = ev.is_duplicate ? " [DUP READ - WASTED]" : (ev.is_error ? " [TOOL ERROR]" : "");
        const sev = ev.is_duplicate ? "critical" : (ev.is_error ? "warning" : "verification");
        const target = ev.file_path ? " (" + ev.file_path + ")" : "";
        const body = (ev.input_excerpt || "") + (ev.output_excerpt ? " -> " + ev.output_excerpt : "");
        addCard(leftCol, "Turn #" + ev.turn + " · " + ev.name + target + tag, body, sev);
      }
    }

    const rightCol = document.createElement("div");
    rightCol.className = "list";
    if (detail.prompts && detail.prompts.length > 0) {
      addCard(rightCol, "Initial User Prompt", detail.prompts[0], "hypothesis");
    }
    if (detail.turn_usage && detail.turn_usage.length > 0) {
      const turnSummary = detail.turn_usage
        .map((u) => "T" + u.turn + ": in=" + u.input + " cache_read=" + u.cache_read + " write=" + u.cache_write)
        .join(" | ");
      addCard(
        rightCol,
        "Turn-by-Turn Cache & Prefill (" + s.cache_collapse_count + " drop(s))",
        turnSummary,
        s.cache_collapse_count > 0 ? "critical" : "verification"
      );
    }
    if (detail.reasoning_steps && detail.reasoning_steps.length > 0) {
      for (const st of detail.reasoning_steps.slice(0, 6)) {
        addCard(rightCol, "Turn #" + st.turn + (st.redacted ? " [Redacted]" : " Thinking"), st.excerpt, "synthesis");
      }
    }
    elInspectorBody.appendChild(leftCol);
    elInspectorBody.appendChild(rightCol);
  }

  async function inspectSession(sessionPath, rawContentFallback) {
    selectedSessionPath = sessionPath;
    if (isLocalServer) {
      const resp = await fetch("api/session?path=" + encodeURIComponent(sessionPath));
      if (resp.ok) {
        renderSessionInspector(await resp.json());
      }
      return;
    }
    if (!wasm || !rawContentFallback) return;
    const buf = writeUtf8(rawContentFallback);
    const rc = wasm.inspect_session_detail(buf.ptr, buf.len);
    const out = readResult();
    wasm.dealloc(buf.ptr, buf.len);
    if (rc === 0) {
      renderSessionInspector(JSON.parse(out));
    }
  }

  function displayScanReport(rep, rawEntriesMap) {
    const tot = rep.totals;
    addStat("Sessions", String(rep.sessions_scanned));
    addStat("Est. Cost", "$" + tot.estimated_cost_usd.toFixed(4));
    addStat("Avoidable Waste", "$" + tot.wasted_cost_usd.toFixed(4));
    addStat("Dup Reads / Cache Drops", tot.duplicate_reads + " / " + (tot.sessions_with_cache_collapse || 0));
    addStat("Loops / Grounding", tot.sessions_with_loops + " / " + tot.sessions_with_grounding_mismatches);

    for (const r of rep.recommendations) {
      addCard(elDiags, "Actionable Recommendation", r, tot.sessions_with_waste > 0 ? "warning" : "");
    }
    for (const h of rep.duplicate_read_hotspots) {
      addCard(
        elDiags,
        "Blind Duplicate Read: " + h.path,
        h.extra_reads + "x extra re-read(s) without intervening edits (~" + h.est_tokens + " wasted tokens)",
        "critical"
      );
    }

    if (rep.top_sessions.length === 0) {
      addCard(elSteps, "No sessions found", "No matching local sessions in ~/.claude, ~/.codex, ~/.gemini, ~/.opencode, or ~/.cursor.", "");
      return;
    }

    rep.top_sessions.forEach((s, idx) => {
      const flags = s.waste_flags.length > 0 ? s.waste_flags.join(" · ") : "CLEAN";
      const card = addCard(
        elSteps,
        "[" + s.agent + "] " + s.project + "/" + s.session_id + " · $" + s.estimated_cost_usd.toFixed(4),
        s.model + " | " + s.total_tokens + " tok (think " + s.thinking_share_pct.toFixed(1) + "%, cache " + s.cache_hit_pct.toFixed(0) + "%) | " + flags,
        (s.has_waste ? "warning" : "") + " clickable" + (s.file_path === selectedSessionPath ? " selected" : "")
      );
      const rawContent = rawEntriesMap ? (rawEntriesMap.get(s.file_path) || rawEntriesMap.get("__single__") || "") : "";
      card.addEventListener("click", () => {
        for (const el of elSteps.querySelectorAll(".card")) {
          el.classList.remove("selected");
        }
        card.classList.add("selected");
        inspectSession(s.file_path, rawContent);
      });
      if (idx === 0 && !selectedSessionPath) {
        card.classList.add("selected");
        inspectSession(s.file_path, rawContent);
      }
    });
  }

  function renderAnalysisResult(rep, svgOut) {
    addStat("Format", rep.format_display);
    addStat("Est. Think Tokens", String(rep.est_think_tokens));
    addStat("Overthinking Tax", rep.overthinking_tax_pct.toFixed(1) + "%");
    addStat("Backtracks / Loop", rep.backtrack_count + " / " + (rep.loop_detected ? rep.max_loop_repeats + "x" : "No"));
    addStat("Grounding Mismatches", String(rep.grounding_mismatches_count));

    if (svgOut) {
      injectSvg(svgOut);
    }

    if (rep.grounding_mismatches.length > 0) {
      for (const g of rep.grounding_mismatches) {
        addCard(
          elDiags,
          "[" + g.severity.toUpperCase() + "] Grounding: " + g.kind,
          g.detail + " (Evidence: " + g.evidence + ")",
          g.severity
        );
      }
    }

    if (rep.diagnostics.length === 0 && rep.grounding_mismatches.length === 0) {
      addCard(elDiags, "Clean reasoning trace", "No oscillation loops, excessive backtracking, truncation, or tool-output contradictions detected.", "");
    } else {
      for (const d of rep.diagnostics) {
        if (d.code.startsWith("GROUNDING_")) continue;
        const detail = d.suggestion ? d.detail + " Fix: " + d.suggestion : d.detail;
        addCard(elDiags, "[" + d.severity.toUpperCase() + "] " + d.title, detail, d.severity);
      }
    }

    if (rep.loops.length > 0) {
      for (const l of rep.loops) {
        addCard(
          elSteps,
          "Loop Detected (" + l.repeats + "x repeats, ~" + l.wasted_tokens + " wasted tokens)",
          "Steps: " + l.step_indices.map((i) => "#" + (i + 1)).join(", ") + " · Pattern: \"" + l.pattern + "\"",
          "critical"
        );
      }
    }

    if (rep.steps.length === 0) {
      addCard(elSteps, "No reasoning steps", "No <think> / thinking blocks found in trace.", "");
    } else {
      for (const s of rep.steps) {
        const conv = rep.first_convergence_step === s.index ? " · FIRST CONVERGENCE" : (s.is_post_convergence ? " · post-convergence churn" : "");
        const markers = s.markers.length > 0 ? " [" + s.markers.join(", ") + "]" : "";
        addCard(
          elSteps,
          "#" + (s.index + 1) + " " + s.phase.toUpperCase() + " (~" + s.est_tokens + " est tok)" + conv + markers,
          s.excerpt,
          s.phase
        );
      }
    }
  }

  async function renderAnalysis(text) {
    elTimelinePanel.classList.remove("hidden");
    elInspectorPanel.classList.add("hidden");
    clearEl(elSummary);
    clearEl(elDiags);
    clearEl(elSteps);

    if (isLocalServer) {
      const resp = await fetch("api/analyze", {
        method: "POST",
        headers: { "Content-Type": "application/json", "X-Thinkxray-Token": csrfToken },
        body: JSON.stringify({ trace: text })
      });
      if (!resp.ok) {
        addStat("Status", "Parse Error");
        addCard(elDiags, "Could not parse trace", await resp.text(), "warning");
        clearEl(elTimeline);
        return;
      }
      const data = await resp.json();
      renderAnalysisResult(data.report, data.svg);
      return;
    }

    if (!wasm) return;
    const buf = writeUtf8(text);
    const rc = wasm.analyze_trace(buf.ptr, buf.len);
    const out = readResult();
    wasm.dealloc(buf.ptr, buf.len);

    if (rc !== 0) {
      addStat("Status", "Parse Error");
      addCard(elDiags, "Could not parse trace", out, "warning");
      clearEl(elTimeline);
      return;
    }

    const rep = JSON.parse(out);
    const fbuf = writeUtf8(text);
    const frc = wasm.render_timeline(fbuf.ptr, fbuf.len, 1140);
    const svgOut = readResult();
    wasm.dealloc(fbuf.ptr, fbuf.len);
    renderAnalysisResult(rep, frc === 0 ? svgOut : "");
  }

  function renderDiffResult(d) {
    addStat("Est. Think Tokens", d.before_est_think_tokens + " -> " + d.after_est_think_tokens);
    addStat("Token Delta", (d.token_delta >= 0 ? "+" : "") + d.token_delta + " (" + (d.token_delta_pct >= 0 ? "+" : "") + d.token_delta_pct.toFixed(1) + "%)");
    addStat("Overthinking Tax", d.before_overthinking_tax_pct.toFixed(1) + "% -> " + d.after_overthinking_tax_pct.toFixed(1) + "%");
    addStat("Backtracks", d.before_backtracks + " -> " + d.after_backtracks);

    addCard(
      elDiags,
      d.summary,
      "Loops: " + d.before_loop_detected + " -> " + d.after_loop_detected +
        " | Grounding mismatches: " + d.before_grounding_mismatches + " -> " + d.after_grounding_mismatches,
      d.regression_detected ? "critical" : ""
    );

    addCard(
      elSteps,
      d.regression_detected ? "Regression Detected" : "Trace Comparison Passed",
      "Before format: " + d.before_format + " | After format: " + d.after_format,
      d.regression_detected ? "warning" : ""
    );
  }

  async function renderDiff(beforeText, afterText) {
    elTimelinePanel.classList.add("hidden");
    elInspectorPanel.classList.add("hidden");
    clearEl(elSummary);
    clearEl(elDiags);
    clearEl(elSteps);

    if (isLocalServer) {
      const resp = await fetch("api/diff", {
        method: "POST",
        headers: { "Content-Type": "application/json", "X-Thinkxray-Token": csrfToken },
        body: JSON.stringify({ before: beforeText, after: afterText })
      });
      if (!resp.ok) {
        addStat("Diff Status", "Error");
        addCard(elDiags, "Could not diff traces", await resp.text(), "warning");
        return;
      }
      renderDiffResult(await resp.json());
      return;
    }

    if (!wasm) return;
    const a = writeUtf8(beforeText);
    const b = writeUtf8(afterText);
    const rc = wasm.diff_traces(a.ptr, a.len, b.ptr, b.len);
    const out = readResult();
    wasm.dealloc(a.ptr, a.len);
    wasm.dealloc(b.ptr, b.len);

    if (rc !== 0) {
      addStat("Diff Status", "Error");
      addCard(elDiags, "Could not diff traces", out, "warning");
      return;
    }
    renderDiffResult(JSON.parse(out));
  }

  async function renderLocalDiskScan() {
    elTimelinePanel.classList.remove("hidden");
    clearEl(elSummary);
    clearEl(elDiags);
    clearEl(elSteps);
    selectedSessionPath = "";

    const q = "?agent=" + encodeURIComponent(localAgentFilter);
    const [repResp, svgResp] = await Promise.all([
      fetch("api/scan" + q),
      fetch("api/scan.svg" + q)
    ]);
    if (!repResp.ok) {
      addStat("Scan Status", "Error");
      addCard(elDiags, "Local scan failed", await repResp.text(), "warning");
      return;
    }
    const rep = await repResp.json();
    if (svgResp.ok) {
      injectSvg(await svgResp.text());
    }
    displayScanReport(rep, null);
  }

  function renderScan(text) {
    if (isLocalServer) {
      renderLocalDiskScan();
      return;
    }
    elTimelinePanel.classList.remove("hidden");
    clearEl(elSummary);
    clearEl(elDiags);
    clearEl(elSteps);
    selectedSessionPath = "";

    if (!wasm) return;
    const rawEntriesMap = new Map();
    try {
      const parsed = JSON.parse(text);
      if (Array.isArray(parsed)) {
        for (const item of parsed) {
          if (item && item.name && typeof item.content === "string") {
            rawEntriesMap.set(item.name, item.content);
          }
        }
      } else {
        rawEntriesMap.set("__single__", text);
      }
    } catch (_) {
      rawEntriesMap.set("__single__", text);
    }

    const buf = writeUtf8(text);
    const rc = wasm.scan_session_bundle(buf.ptr, buf.len);
    const out = readResult();
    wasm.dealloc(buf.ptr, buf.len);

    if (rc !== 0) {
      addStat("Scan Status", "Waiting / Error");
      addCard(elDiags, "Could not scan session bundle", out, "warning");
      clearEl(elTimeline);
      elInspectorPanel.classList.add("hidden");
      return;
    }

    const rep = JSON.parse(out);
    const sbuf = writeUtf8(text);
    const src = wasm.render_scan_card(sbuf.ptr, sbuf.len, 1140);
    const svgOut = readResult();
    wasm.dealloc(sbuf.ptr, sbuf.len);
    if (src === 0) {
      injectSvg(svgOut);
    }
    displayScanReport(rep, rawEntriesMap);
  }

  function runCurrent() {
    if (currentMode === "scan") {
      renderScan(elInput.value);
    } else if (currentMode === "diff") {
      renderDiff(elInput.value, elAfter.value);
    } else {
      renderAnalysis(elInput.value);
    }
  }

  function setMode(mode) {
    currentMode = mode;
    const isScan = mode === "scan";
    const isAnalyze = mode === "analyze";
    const isDiff = mode === "diff";
    document.getElementById("mode-scan").classList.toggle("active", isScan);
    document.getElementById("mode-analyze").classList.toggle("active", isAnalyze);
    document.getElementById("mode-diff").classList.toggle("active", isDiff);
    elDiffPanel.classList.toggle("hidden", !isDiff);
    elGrid.classList.toggle("two-col", isDiff);

    if (isLocalServer) {
      elPrimaryPanel.classList.toggle("hidden", isScan);
      elLocalFilters.classList.toggle("hidden", !isScan);
      elPresetsBar.classList.toggle("hidden", isScan);
    }

    if (isScan) {
      document.getElementById("primary-input-title").textContent =
        "Session Bundle or Drop Local Files (~/.claude, ~/.codex, ~/.gemini, ~/.opencode, ~/.cursor)";
      elVisualTitle.textContent = "Local Coding-Agent Token-Burn, Cache-Drop & Waste X-Ray";
      elLeftTitle.textContent = "Recommendations & Duplicate Read Hotspots";
      elRightTitle.textContent = "Top Sessions (Click to Inspect Tool Calls)";
    } else if (isDiff) {
      document.getElementById("primary-input-title").textContent = "Before Trace (Baseline)";
      elLeftTitle.textContent = "Diff Summary";
      elRightTitle.textContent = "Status";
    } else {
      document.getElementById("primary-input-title").textContent =
        "Paste Agent Session or Trace (Claude Code JSONL, OpenAI/Codex, Raw <think>, or Generic JSON)";
      elVisualTitle.textContent = "Reasoning Phase Strip & Loop Heatmap";
      elLeftTitle.textContent = "Diagnostics & Tool-Output Grounding";
      elRightTitle.textContent = "Reasoning Steps & Loops";
    }
    runCurrent();
  }

  async function loadDroppedFiles(fileList) {
    if (!fileList || fileList.length === 0) return;
    const entries = [];
    for (const file of Array.from(fileList)) {
      const content = await file.text();
      entries.push({ name: file.webkitRelativePath || file.name, content });
    }
    elInput.value = JSON.stringify(entries, null, 2);
    setMode("scan");
  }

  document.getElementById("mode-scan").addEventListener("click", () => setMode("scan"));
  document.getElementById("mode-analyze").addEventListener("click", () => setMode("analyze"));
  document.getElementById("mode-diff").addEventListener("click", () => setMode("diff"));

  if (elBtnRescan) {
    elBtnRescan.addEventListener("click", () => {
      if (isLocalServer) renderLocalDiskScan();
    });
  }

  for (const chip of document.querySelectorAll("[data-agent]")) {
    chip.addEventListener("click", () => {
      localAgentFilter = chip.getAttribute("data-agent") || "all";
      for (const c of document.querySelectorAll("[data-agent]")) {
        c.classList.toggle("active", c === chip);
      }
      if (isLocalServer && currentMode === "scan") {
        renderLocalDiskScan();
      }
    });
  }

  if (elFilePicker) {
    elFilePicker.addEventListener("change", (e) => loadDroppedFiles(e.target.files));
  }
  if (elPrimaryPanel) {
    elPrimaryPanel.addEventListener("dragover", (e) => {
      e.preventDefault();
      elPrimaryPanel.classList.add("dragover");
    });
    elPrimaryPanel.addEventListener("dragleave", () => {
      elPrimaryPanel.classList.remove("dragover");
    });
    elPrimaryPanel.addEventListener("drop", (e) => {
      e.preventDefault();
      elPrimaryPanel.classList.remove("dragover");
      loadDroppedFiles(e.dataTransfer?.files);
    });
  }

  document.getElementById("btn-theme").addEventListener("click", () => {
    const html = document.documentElement;
    html.setAttribute("data-theme", html.getAttribute("data-theme") === "dark" ? "light" : "dark");
  });

  document.getElementById("btn-share").addEventListener("click", () => {
    const hash = "#trace=" + encodeBase64Url(elInput.value.trim());
    history.replaceState(null, "", hash);
    navigator.clipboard?.writeText(window.location.href);
    elBtnShare.textContent = "Copied #trace= URL";
    setTimeout(() => { elBtnShare.textContent = "Copy #trace= Link"; }, 1400);
  });

  document.getElementById("btn-download-svg").addEventListener("click", () => {
    if (!lastSvg) return;
    const blob = new Blob([lastSvg], { type: "image/svg+xml" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = currentMode === "scan" ? "thinkxray-scan.svg" : "thinkxray-timeline.svg";
    a.click();
    URL.revokeObjectURL(url);
  });

  for (const chip of document.querySelectorAll("[data-preset]")) {
    chip.addEventListener("click", () => {
      const key = chip.getAttribute("data-preset");
      if (key === "local-scan-bundle") {
        elInput.value = PRESETS["local-scan-bundle"];
        setMode("scan");
      } else if (key === "deepseek-diff") {
        elInput.value = PRESETS["deepseek-loop"];
        elAfter.value = PRESETS["deepseek-clean"];
        setMode("diff");
      } else {
        elInput.value = PRESETS[key] || PRESETS["deepseek-loop"];
        setMode("analyze");
      }
    });
  }

  elInput.addEventListener("input", runCurrent);
  elAfter.addEventListener("input", runCurrent);

  async function init() {
    if (isLocalServer) {
      try {
        const resp = await fetch("api/meta");
        const meta = await resp.json();
        csrfToken = meta.token || "";
        localAgentFilter = meta.agent || "all";
        elStatus.textContent = "Local UI · 127.0.0.1 · Zero Egress";
        elBtnRescan.classList.remove("hidden");
        elBtnShare.classList.add("hidden");
        elInput.value = PRESETS["deepseek-loop"];
        elAfter.value = PRESETS["deepseek-clean"];
        setMode("scan");
      } catch (err) {
        elStatus.textContent = "Local API Error";
        addCard(elDiags, "Failed to reach local server", String(err), "critical");
      }
      return;
    }

    try {
      const resp = await fetch("thinkxray.wasm");
      const bytes = await resp.arrayBuffer();
      const { instance } = await WebAssembly.instantiate(bytes, {});
      wasm = instance.exports;
      elStatus.textContent = "Rust-WASM Ready · Zero Uploads";

      if (window.location.hash.startsWith("#trace=")) {
        try {
          elInput.value = decodeBase64Url(window.location.hash.slice("#trace=".length));
          currentMode = "analyze";
        } catch (_) {
          elInput.value = PRESETS["local-scan-bundle"];
          currentMode = "scan";
        }
      } else {
        elInput.value = PRESETS["local-scan-bundle"];
        currentMode = "scan";
      }
      elAfter.value = PRESETS["deepseek-clean"];
      setMode(currentMode);
    } catch (err) {
      elStatus.textContent = "WASM Load Failed";
      addCard(elDiags, "Failed to initialize thinkxray.wasm", String(err), "critical");
    }
  }

  init();
})();
