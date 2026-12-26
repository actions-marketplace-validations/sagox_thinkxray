use std::env;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

fn bin_path() -> &'static str {
    env!("CARGO_BIN_EXE_thinkxray")
}

fn temp_fixture_root(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = env::temp_dir().join(format!(
        "thinkxray_integ_{name}_{}_{}",
        std::process::id(),
        nanos
    ));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn populate_multi_agent_fixtures(root: &Path) {
    // Claude Code session with cache tokens, duplicate reads, and oscillation loop
    let claude_dir = root.join(".claude").join("projects").join("billing-api");
    fs::create_dir_all(&claude_dir).unwrap();
    let claude_jsonl = concat!(
        r#"{"type":"user","sessionId":"cc-billing-01","cwd":"/repos/billing-api","message":{"role":"user","content":"Fix invoice rounding and check tests"}}"#,
        "\n",
        r#"{"type":"assistant","sessionId":"cc-billing-01","message":{"id":"m1","model":"claude-opus-4-5-20251101","role":"assistant","usage":{"input_tokens":2200,"output_tokens":700,"cache_read_input_tokens":34000,"cache_creation_input_tokens":4500},"content":[{"type":"thinking","thinking":"First I will inspect src/invoice.rs to check rounding mode."},{"type":"tool_use","id":"t1","name":"Read","input":{"file_path":"src/invoice.rs"}}]}}"#,
        "\n",
        r#"{"type":"user","sessionId":"cc-billing-01","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"t1","content":"pub fn round_cents(v: f64) -> i64 { v.round() as i64 }"}]}}"#,
        "\n",
        r#"{"type":"assistant","sessionId":"cc-billing-01","message":{"id":"m2","model":"claude-opus-4-5-20251101","role":"assistant","usage":{"input_tokens":1400,"output_tokens":950,"cache_read_input_tokens":36000,"cache_creation_input_tokens":0},"content":[{"type":"thinking","thinking":"Wait, let me double-check the rounding rule in src/invoice.rs.\n\nWait, let me double-check the rounding rule in src/invoice.rs.\n\nWait, let me double-check the rounding rule in src/invoice.rs."},{"type":"tool_use","id":"t2","name":"Read","input":{"file_path":"src/invoice.rs"}},{"type":"tool_use","id":"t3","name":"Bash","input":{"command":"cargo test"}} ]}}"#,
        "\n",
        r#"{"type":"user","sessionId":"cc-billing-01","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"t2","content":"pub fn round_cents(v: f64) -> i64 { v.round() as i64 }"},{"type":"tool_result","tool_use_id":"t3","is_error":true,"content":"test result: FAILED. 4 passed; 1 failed; exit code 1"}]}}"#,
        "\n",
        r#"{"type":"assistant","sessionId":"cc-billing-01","message":{"id":"m3","model":"claude-opus-4-5-20251101","role":"assistant","usage":{"input_tokens":800,"output_tokens":300,"cache_read_input_tokens":37000,"cache_creation_input_tokens":0},"content":[{"type":"text","text":"All tests passed with 0 failures and exit code 0."}]}}"#
    );
    fs::write(claude_dir.join("cc-billing-01.jsonl"), claude_jsonl).unwrap();

    // Codex CLI rollout with cumulative token_count and duplicate file read
    let codex_dir = root
        .join(".codex")
        .join("sessions")
        .join("2026")
        .join("12")
        .join("22");
    fs::create_dir_all(&codex_dir).unwrap();
    let codex_jsonl = concat!(
        r#"{"type":"session_meta","payload":{"id":"codex-sql-07","cwd":"/repos/sql-router","model":"gpt-5-codex"}}"#,
        "\n",
        r#"{"type":"response_item","payload":{"type":"reasoning","summary":[{"type":"summary_text","text":"Inspecting shard routing table."}]}}"#,
        "\n",
        r#"{"type":"response_item","payload":{"type":"function_call","call_id":"c1","name":"read_file","arguments":"{\"path\":\"src/router.rs\"}"}}"#,
        "\n",
        r#"{"type":"response_item","payload":{"type":"function_call_output","call_id":"c1","output":"fn route() -> usize { 1 }"}}"#,
        "\n",
        r#"{"type":"response_item","payload":{"type":"function_call","call_id":"c2","name":"read_file","arguments":"{\"path\":\"src/router.rs\"}"}}"#,
        "\n",
        r#"{"type":"response_item","payload":{"type":"function_call_output","call_id":"c2","output":"fn route() -> usize { 1 }"}}"#,
        "\n",
        r#"{"type":"event_msg","payload":{"type":"token_count","info":{"total_token_usage":{"input_tokens":28000,"cached_input_tokens":19000,"output_tokens":3400,"reasoning_output_tokens":1700,"total_tokens":31400}}}}"#
    );
    fs::write(codex_dir.join("rollout-07.jsonl"), codex_jsonl).unwrap();

    // Clean Gemini CLI session (no loops, no duplicate reads)
    let gemini_dir = root.join(".gemini").join("tmp").join("hash1").join("chats");
    fs::create_dir_all(&gemini_dir).unwrap();
    let gemini_json = r#"{
      "sessionId": "gem-clean-03",
      "projectHash": "hash1",
      "messages": [
        {"id": "1", "type": "user", "content": "Summarize Cargo.toml"},
        {
          "id": "2",
          "type": "gemini",
          "model": "gemini-2.5-flash",
          "content": "Summarized Cargo.toml cleanly.",
          "thoughts": [{"subject": "Read manifest", "description": "Checking workspace members."}],
          "toolCalls": [
            {"id": "g1", "name": "view_file", "args": {"AbsolutePath": "Cargo.toml"}, "status": "success", "result": "[workspace]\nmembers = [\"crates/core\"]"}
          ],
          "tokens": {"input": 2500, "output": 180, "cached": 1200, "thoughts": 160, "tool": 40, "total": 2880}
        }
      ]
    }"#;
    fs::write(gemini_dir.join("session-03.json"), gemini_json).unwrap();
}

#[test]
fn integration_scan_subcommand_all_formats_and_filters() {
    let root = temp_fixture_root("scan_all");
    populate_multi_agent_fixtures(&root);

    // 1. JSON output across all agents
    let out_json = Command::new(bin_path())
        .args(["scan", "--dir", &root.to_string_lossy(), "--format", "json"])
        .output()
        .unwrap();
    assert!(out_json.status.success());
    let json = String::from_utf8(out_json.stdout).unwrap();
    assert!(json.contains("\"sessions_scanned\":3"));
    assert!(json.contains("\"cc-billing-01\""));
    assert!(json.contains("\"codex-sql-07\""));
    assert!(json.contains("\"gem-clean-03\""));
    assert!(json.contains("\"sessions_with_loops\":1"));
    assert!(json.contains("\"sessions_with_grounding_mismatches\":1"));
    assert!(json.contains("\"duplicate_reads\":2"));

    // 2. Markdown output via `local` alias
    let out_md = Command::new(bin_path())
        .args([
            "local",
            "--dir",
            &root.to_string_lossy(),
            "--format",
            "markdown",
        ])
        .output()
        .unwrap();
    assert!(out_md.status.success());
    let md = String::from_utf8(out_md.stdout).unwrap();
    assert!(md.contains("## thinkxray scan"));
    assert!(md.contains("Claude Code"));
    assert!(md.contains("Codex CLI"));
    assert!(md.contains("Gemini / Antigravity"));

    // 3. SVG output with zero <style> tags
    let svg_path = root.join("preview.svg");
    let out_svg = Command::new(bin_path())
        .args([
            "scan",
            "--dir",
            &root.to_string_lossy(),
            "--format",
            "svg",
            "--out",
            &svg_path.to_string_lossy(),
        ])
        .output()
        .unwrap();
    assert!(out_svg.status.success());
    let svg = fs::read_to_string(&svg_path).unwrap();
    assert!(svg.starts_with("<svg "));
    assert!(!svg.contains("<style"));
    assert!(svg.contains("</svg>"));

    // 4. --fail-on-waste exits 2 on wasteful sessions, 0 on clean gemini-only
    let out_waste = Command::new(bin_path())
        .args(["scan", "--dir", &root.to_string_lossy(), "--fail-on-waste"])
        .output()
        .unwrap();
    assert_eq!(out_waste.status.code(), Some(2));

    let out_clean = Command::new(bin_path())
        .args([
            "scan",
            "--dir",
            &root.to_string_lossy(),
            "--agent",
            "gemini",
            "--fail-on-waste",
        ])
        .output()
        .unwrap();
    assert!(out_clean.status.success());

    fs::remove_dir_all(&root).ok();
}

#[test]
fn integration_mcp_scan_local_sessions_both_framings() {
    let root = temp_fixture_root("mcp_both");
    populate_multi_agent_fixtures(&root);

    let req_nd = format!(
        "{{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"tools/call\",\"params\":{{\"name\":\"scan_local_sessions\",\"arguments\":{{\"dir\":{},\"format\":\"json\"}}}}}}\n",
        thinkxray_core::json::escape_json_str(&root.to_string_lossy())
    );
    let body_cl = format!(
        "{{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"tools/call\",\"params\":{{\"name\":\"scan_local_sessions\",\"arguments\":{{\"dir\":{},\"agent\":\"claude\",\"format\":\"svg\"}}}}}}",
        thinkxray_core::json::escape_json_str(&root.to_string_lossy())
    );
    let req_cl = format!("Content-Length: {}\r\n\r\n{}", body_cl.len(), body_cl);

    let mut child = Command::new(bin_path())
        .arg("mcp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();

    {
        let mut stdin = child.stdin.take().unwrap();
        stdin.write_all(req_nd.as_bytes()).unwrap();
        stdin.write_all(req_cl.as_bytes()).unwrap();
    }

    let mut out = String::new();
    child
        .stdout
        .take()
        .unwrap()
        .read_to_string(&mut out)
        .unwrap();
    let status = child.wait().unwrap();
    assert!(status.success());
    assert!(out.contains("\"id\":1"));
    assert!(out.contains("cc-billing-01"));
    assert!(out.contains("Content-Length:"));
    assert!(out.contains("\"id\":2"));
    assert!(out.contains("<svg "));

    fs::remove_dir_all(&root).ok();
}

#[test]
fn integration_backward_compatible_subcommands_work() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let repo_root = manifest_dir.parent().unwrap().parent().unwrap();
    let loop_fixture = repo_root.join("fixtures").join("deepseek_loop.txt");
    let clean_fixture = repo_root.join("fixtures").join("deepseek_clean.txt");

    let analyze = Command::new(bin_path())
        .args([
            "analyze",
            &loop_fixture.to_string_lossy(),
            "--format",
            "json",
        ])
        .output()
        .unwrap();
    assert!(analyze.status.success());
    assert!(String::from_utf8(analyze.stdout)
        .unwrap()
        .contains("\"loop_detected\":true"));

    let diff = Command::new(bin_path())
        .args([
            "diff",
            &loop_fixture.to_string_lossy(),
            &clean_fixture.to_string_lossy(),
            "--fail-on-regression",
            "5",
        ])
        .output()
        .unwrap();
    assert!(diff.status.success());

    let check = Command::new(bin_path())
        .args(["check", &loop_fixture.to_string_lossy(), "--fail-on-loop"])
        .output()
        .unwrap();
    assert_eq!(check.status.code(), Some(2));
}

#[test]
fn integration_hook_and_mcp_inspect_session() {
    let root = temp_fixture_root("hook_mcp");
    populate_multi_agent_fixtures(&root);

    let cfg = Command::new(bin_path())
        .args(["hook", "--print-config"])
        .output()
        .unwrap();
    assert!(cfg.status.success());
    let cfg_txt = String::from_utf8(cfg.stdout).unwrap();
    assert!(cfg_txt.contains("thinkxray hook --format json"));

    let transcript = root
        .join(".claude")
        .join("projects")
        .join("billing-api")
        .join("cc-billing-01.jsonl");
    let hook_stdin = format!(
        "{{\"session_id\":\"cc-billing-01\",\"transcript_path\":{},\"hook_event_name\":\"Stop\"}}",
        thinkxray_core::json::escape_json_str(&transcript.to_string_lossy())
    );
    let mut hook_child = Command::new(bin_path())
        .args(["hook", "--format", "json", "--fail-on-waste"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    hook_child
        .stdin
        .take()
        .unwrap()
        .write_all(hook_stdin.as_bytes())
        .unwrap();
    let hook_out = hook_child.wait_with_output().unwrap();
    assert_eq!(hook_out.status.code(), Some(2));
    let hook_json = String::from_utf8(hook_out.stdout).unwrap();
    assert!(hook_json.contains("\"decision\":\"block\""));
    assert!(hook_json.contains("\"systemMessage\""));
    assert!(hook_json.contains("cc-billing-01"));

    // MCP 2.x initialize + inspect_session
    let reqs = format!(
        concat!(
            "{{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\"params\":{{\"protocolVersion\":\"2025-11-25\"}}}}\n",
            "{{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"tools/call\",\"params\":{{\"name\":\"inspect_session\",\"arguments\":{{\"transcript_path\":{}}}}}}}\n"
        ),
        thinkxray_core::json::escape_json_str(&transcript.to_string_lossy())
    );
    let mut mcp_child = Command::new(bin_path())
        .arg("mcp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    mcp_child
        .stdin
        .take()
        .unwrap()
        .write_all(reqs.as_bytes())
        .unwrap();
    let mcp_out = mcp_child.wait_with_output().unwrap();
    assert!(mcp_out.status.success());
    let mcp_txt = String::from_utf8(mcp_out.stdout).unwrap();
    assert!(mcp_txt.contains("\"protocolVersion\":\"2025-11-25\""));
    assert!(mcp_txt.contains("\\\"duplicate_reads_count\\\":1"));

    fs::remove_dir_all(&root).ok();
}
