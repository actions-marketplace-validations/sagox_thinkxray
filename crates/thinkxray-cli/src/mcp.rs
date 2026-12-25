use std::io::{self, BufRead, Write};
use std::path::PathBuf;

use thinkxray_core::json::{escape_json_str, parse_json, JsonValue};
use thinkxray_core::{
    analyze_str, diff_traces, parse_trace, render_scan_svg, render_timeline_svg,
    scan_local_sessions, verify_tool_grounding, AgentFilter, ScanOptions,
};

use crate::render::{render_scan_markdown, render_scan_text};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Framing {
    Newline,
    ContentLength,
}

pub fn run_mcp_stdio() -> Result<(), String> {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut reader = io::BufReader::new(stdin.lock());
    let mut writer = io::BufWriter::new(stdout.lock());

    while let Some((msg, framing)) = read_message(&mut reader)? {
        if msg.trim().is_empty() {
            continue;
        }
        if let Some(resp) = handle_rpc_message(&msg) {
            write_message(&mut writer, &resp, framing)?;
        }
    }
    Ok(())
}

fn read_message<R: BufRead>(reader: &mut R) -> Result<Option<(String, Framing)>, String> {
    let mut line = String::new();
    loop {
        line.clear();
        let n = reader.read_line(&mut line).map_err(|e| e.to_string())?;
        if n == 0 {
            return Ok(None);
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(rest) = strip_header_prefix(trimmed, "Content-Length:") {
            let len: usize = rest
                .trim()
                .parse()
                .map_err(|_| "invalid Content-Length header".to_string())?;
            loop {
                let mut h = String::new();
                let hn = reader.read_line(&mut h).map_err(|e| e.to_string())?;
                if hn == 0 || h.trim().is_empty() {
                    break;
                }
            }
            let mut buf = vec![0u8; len];
            reader.read_exact(&mut buf).map_err(|e| e.to_string())?;
            let body = String::from_utf8(buf).map_err(|e| e.to_string())?;
            return Ok(Some((body, Framing::ContentLength)));
        }
        return Ok(Some((trimmed.to_string(), Framing::Newline)));
    }
}

fn strip_header_prefix<'a>(line: &'a str, prefix: &str) -> Option<&'a str> {
    if line.len() >= prefix.len() && line[..prefix.len()].eq_ignore_ascii_case(prefix) {
        Some(&line[prefix.len()..])
    } else {
        None
    }
}

fn write_message<W: Write>(writer: &mut W, body: &str, framing: Framing) -> Result<(), String> {
    match framing {
        Framing::ContentLength => {
            write!(writer, "Content-Length: {}\r\n\r\n{}", body.len(), body)
                .map_err(|e| e.to_string())?;
        }
        Framing::Newline => {
            writeln!(writer, "{body}").map_err(|e| e.to_string())?;
        }
    }
    writer.flush().map_err(|e| e.to_string())
}

pub fn handle_rpc_message(raw: &str) -> Option<String> {
    let val = match parse_json(raw) {
        Ok(v) => v,
        Err(e) => {
            return Some(rpc_error("null", -32700, &format!("Parse error: {e}")));
        }
    };

    let id_str = match val.get("id") {
        Some(JsonValue::Number(n)) => format!("{}", *n as i64),
        Some(JsonValue::String(s)) => escape_json_str(s),
        _ => "null".to_string(),
    };
    let is_notification = val.get("id").is_none() || matches!(val.get("id"), Some(JsonValue::Null));

    let method = val.get_str("method").unwrap_or("");
    if is_notification && method.starts_with("notifications/") {
        return None;
    }

    match method {
        "initialize" => {
            let client_ver = val
                .get("params")
                .and_then(|p| p.get_str("protocolVersion"))
                .unwrap_or("2025-11-25");
            let proto = match client_ver {
                "2024-11-05" | "2025-03-26" | "2025-06-18" | "2025-11-25" => client_ver,
                _ => "2025-11-25",
            };
            Some(format!(
                concat!(
                    "{{\"jsonrpc\":\"2.0\",\"id\":{},\"result\":{{",
                    "\"protocolVersion\":{},",
                    "\"capabilities\":{{\"tools\":{{}}}},",
                    "\"serverInfo\":{{\"name\":\"thinkxray\",\"version\":\"{}\"}}",
                    "}}}}"
                ),
                id_str,
                escape_json_str(proto),
                env!("CARGO_PKG_VERSION")
            ))
        }
        "ping" => Some(format!(
            "{{\"jsonrpc\":\"2.0\",\"id\":{},\"result\":{{}}}}",
            id_str
        )),
        "tools/list" => Some(format!(
            "{{\"jsonrpc\":\"2.0\",\"id\":{},\"result\":{{\"tools\":[{}]}}}}",
            id_str,
            tools_schema()
        )),
        "tools/call" => {
            let params = val.get("params");
            let tool_name = params.and_then(|p| p.get_str("name")).unwrap_or("");
            let args = params.and_then(|p| p.get("arguments"));
            Some(call_tool(&id_str, tool_name, args))
        }
        _ => {
            if is_notification {
                None
            } else {
                Some(rpc_error(&id_str, -32601, "Method not found"))
            }
        }
    }
}

fn tools_schema() -> &'static str {
    concat!(
        r#"{"name":"scan_local_sessions","description":"Zero-config offline scanner for local coding-agent session logs (~/.claude, ~/.codex, ~/.gemini, ~/.local/share/opencode, ~/.cursor or custom dir). Quantifies input/output/cache tokens, estimated USD spend, thinking share %, blind duplicate file reads, reasoning/tool loops, and grounding mismatches.","inputSchema":{"type":"object","properties":{"dir":{"type":"string","description":"Optional custom directory path to scan instead of default agent roots"},"agent":{"type":"string","description":"Agent filter: all, claude, codex, gemini, opencode, or cursor (default: all)"},"limit":{"type":"integer","description":"Max top sessions to return (default: 10)"},"format":{"type":"string","description":"Output format: json, markdown, text, or svg (default: json)"},"width":{"type":"integer","description":"SVG width in pixels when format=svg (default: 1200)"}}}},"#,
        r#"{"name":"inspect_session","description":"Inspect a single local coding-agent session transcript file (Claude Code, Codex, Gemini, OpenCode, or Cursor) and return token spend, waste, duplicate file reads, loops, grounding mismatches, and concrete remediation steps.","inputSchema":{"type":"object","properties":{"transcript_path":{"type":"string","description":"Path to a local session .jsonl or .json transcript file"}},"required":["transcript_path"]}},"#,
        r#"{"name":"analyze_reasoning_trace","description":"Offline deterministic reasoning-trace diagnostics (<think> raw text, OpenAI Chat/Responses JSON, Anthropic/Claude Code JSONL, Generic agent traces). Computes structural phases, Overthinking Tax %, 5-gram oscillation loops, unclosed <think> truncation, and tool-output grounding mismatches.","inputSchema":{"type":"object","properties":{"trace":{"type":"string","description":"Raw reasoning trace or JSON/JSONL transcript"}},"required":["trace"]}},"#,
        r#"{"name":"diff_reasoning_traces","description":"Compare before and after reasoning traces to quantify token reduction, Overthinking Tax delta, backtrack changes, loops, and grounding regressions.","inputSchema":{"type":"object","properties":{"before":{"type":"string","description":"Baseline trace"},"after":{"type":"string","description":"Candidate trace"},"max_tax_delta_pct":{"type":"number","description":"Regression threshold in percentage points (default 5)"}},"required":["before","after"]}},"#,
        r#"{"name":"verify_tool_grounding","description":"Deterministically cross-check concrete tokens (exit codes, failure counts, row counts, file paths) in tool_result/observation blocks against claims in reasoning and final answers.","inputSchema":{"type":"object","properties":{"trace":{"type":"string","description":"Agent trace JSON/JSONL containing tool outputs"}},"required":["trace"]}},"#,
        r#"{"name":"render_timeline_svg","description":"Render a self-contained dark-theme SVG Reasoning Phase Strip and Loop Heatmap for a reasoning trace.","inputSchema":{"type":"object","properties":{"trace":{"type":"string","description":"Raw reasoning trace or JSON/JSONL transcript"},"width":{"type":"integer","description":"SVG width in pixels (default 1100)"}},"required":["trace"]}}"#
    )
}

fn call_tool(id_str: &str, name: &str, args: Option<&JsonValue>) -> String {
    match name {
        "scan_local_sessions" => {
            let root_dir = args
                .and_then(|a| a.get_str("dir"))
                .filter(|s| !s.trim().is_empty())
                .map(PathBuf::from);
            let agent_str = args.and_then(|a| a.get_str("agent")).unwrap_or("all");
            let agent = match AgentFilter::parse(agent_str) {
                Ok(a) => a,
                Err(e) => return tool_err(id_str, &e),
            };
            let limit = args.and_then(|a| a.get_u64("limit")).unwrap_or(10) as usize;
            let format = args
                .and_then(|a| a.get_str("format"))
                .unwrap_or("json")
                .to_ascii_lowercase();
            let width = args.and_then(|a| a.get_u64("width")).unwrap_or(1200) as u32;

            match scan_local_sessions(&ScanOptions {
                root_dir,
                agent,
                limit,
            }) {
                Ok(rep) => match format.as_str() {
                    "json" => tool_ok(id_str, &rep.to_json()),
                    "markdown" | "md" => tool_ok(id_str, &render_scan_markdown(&rep)),
                    "text" => tool_ok(id_str, &render_scan_text(&rep)),
                    "svg" => tool_ok(id_str, &render_scan_svg(&rep, width)),
                    other => tool_err(id_str, &format!("unsupported format '{other}'")),
                },
                Err(e) => tool_err(id_str, &e),
            }
        }
        "inspect_session" => {
            let path_str = args
                .and_then(|a| a.get_str("transcript_path"))
                .unwrap_or("");
            if path_str.trim().is_empty() {
                return tool_err(id_str, "transcript_path is required");
            }
            match thinkxray_core::inspect_session_path(&PathBuf::from(path_str)) {
                Ok(diag) => tool_ok(id_str, &diag.to_json()),
                Err(e) => tool_err(id_str, &e),
            }
        }
        "analyze_reasoning_trace" => {
            let trace = args.and_then(|a| a.get_str("trace")).unwrap_or("");
            match analyze_str(trace) {
                Ok(rep) => tool_ok(id_str, &rep.to_json()),
                Err(e) => tool_err(id_str, &e),
            }
        }
        "diff_reasoning_traces" => {
            let before = args.and_then(|a| a.get_str("before")).unwrap_or("");
            let after = args.and_then(|a| a.get_str("after")).unwrap_or("");
            let max_delta = args
                .and_then(|a| a.get_f64("max_tax_delta_pct"))
                .unwrap_or(5.0);
            match diff_traces(before, after, max_delta) {
                Ok(diff) => tool_ok(id_str, &diff.to_json()),
                Err(e) => tool_err(id_str, &e),
            }
        }
        "verify_tool_grounding" => {
            let trace = args.and_then(|a| a.get_str("trace")).unwrap_or("");
            match parse_trace(trace) {
                Ok(parsed) => {
                    let mismatches = verify_tool_grounding(&parsed);
                    let items: Vec<String> = mismatches
                        .iter()
                        .map(|g| {
                            format!(
                                "{{\"severity\":{},\"kind\":{},\"turn\":{},\"claim\":{},\"evidence\":{},\"detail\":{}}}",
                                escape_json_str(g.severity.as_str()),
                                escape_json_str(&g.kind),
                                g.turn,
                                escape_json_str(&g.claim),
                                escape_json_str(&g.evidence),
                                escape_json_str(&g.detail)
                            )
                        })
                        .collect();
                    let json = format!(
                        "{{\"tool_results_count\":{},\"grounding_mismatches_count\":{},\"grounding_mismatches\":[{}]}}",
                        parsed.tool_results.len(),
                        mismatches.len(),
                        items.join(",")
                    );
                    tool_ok(id_str, &json)
                }
                Err(e) => tool_err(id_str, &e),
            }
        }
        "render_timeline_svg" => {
            let trace = args.and_then(|a| a.get_str("trace")).unwrap_or("");
            let width = args.and_then(|a| a.get_u64("width")).unwrap_or(1100) as u32;
            match analyze_str(trace) {
                Ok(rep) => tool_ok(id_str, &render_timeline_svg(&rep, width)),
                Err(e) => tool_err(id_str, &e),
            }
        }
        _ => rpc_error(id_str, -32602, &format!("Unknown tool: {name}")),
    }
}

fn tool_ok(id_str: &str, text: &str) -> String {
    format!(
        "{{\"jsonrpc\":\"2.0\",\"id\":{},\"result\":{{\"content\":[{{\"type\":\"text\",\"text\":{}}}],\"isError\":false}}}}",
        id_str,
        escape_json_str(text)
    )
}

fn tool_err(id_str: &str, err: &str) -> String {
    format!(
        "{{\"jsonrpc\":\"2.0\",\"id\":{},\"result\":{{\"content\":[{{\"type\":\"text\",\"text\":{}}}],\"isError\":true}}}}",
        id_str,
        escape_json_str(err)
    )
}

fn rpc_error(id_str: &str, code: i32, msg: &str) -> String {
    format!(
        "{{\"jsonrpc\":\"2.0\",\"id\":{},\"error\":{{\"code\":{},\"message\":{}}}}}",
        id_str,
        code,
        escape_json_str(msg)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn mcp_initialize_list_and_call_work() {
        let init = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#;
        let resp = handle_rpc_message(init).unwrap();
        assert!(resp.contains("\"protocolVersion\""));
        assert!(resp.contains("\"thinkxray\""));

        let list = r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#;
        let list_resp = handle_rpc_message(list).unwrap();
        assert!(list_resp.contains("scan_local_sessions"));
        assert!(list_resp.contains("analyze_reasoning_trace"));
        assert!(list_resp.contains("diff_reasoning_traces"));
        assert!(list_resp.contains("verify_tool_grounding"));
        assert!(list_resp.contains("render_timeline_svg"));

        let call = r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"analyze_reasoning_trace","arguments":{"trace":"<think>Wait, let me double-check.\n\nTherefore 42.</think>\n42"}}}"#;
        let call_resp = handle_rpc_message(call).unwrap();
        assert!(call_resp.contains("\"isError\":false"));
        assert!(call_resp.contains("overthinking_tax_pct"));
    }

    #[test]
    fn mcp_scan_local_sessions_works() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("thinkxray_mcp_scan_{nanos}"));
        let codex_dir = dir.join(".codex").join("sessions");
        fs::create_dir_all(&codex_dir).unwrap();
        let rollout = concat!(
            r#"{"type":"session_meta","payload":{"id":"cx-1","cwd":"/work/app","model":"gpt-5-codex"}}"#,
            "\n",
            r#"{"type":"event_msg","payload":{"type":"token_count","info":{"total_token_usage":{"input_tokens":5000,"cached_input_tokens":2000,"output_tokens":700,"reasoning_output_tokens":300}}}}"#
        );
        fs::write(codex_dir.join("rollout.jsonl"), rollout).unwrap();

        let req = format!(
            r#"{{"jsonrpc":"2.0","id":9,"method":"tools/call","params":{{"name":"scan_local_sessions","arguments":{{"dir":{},"agent":"codex","format":"json"}}}}}}"#,
            escape_json_str(&dir.to_string_lossy())
        );
        let resp = handle_rpc_message(&req).unwrap();
        assert!(resp.contains("\"isError\":false"));
        assert!(resp.contains("cx-1"));
        assert!(resp.contains("sessions_scanned"));

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn mcp_framing_supports_both_newline_and_content_length() {
        let body = r#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#;
        let framed = format!("Content-Length: {}\r\n\r\n{}\n{}", body.len(), body, body);
        let mut cursor = io::Cursor::new(framed.as_bytes());
        let (msg1, f1) = read_message(&mut cursor).unwrap().unwrap();
        assert_eq!(f1, Framing::ContentLength);
        assert_eq!(msg1, body);

        let (msg2, f2) = read_message(&mut cursor).unwrap().unwrap();
        assert_eq!(f2, Framing::Newline);
        assert_eq!(msg2, body);

        let mut out = Vec::new();
        write_message(&mut out, body, Framing::ContentLength).unwrap();
        let written = String::from_utf8(out).unwrap();
        assert!(written.starts_with("Content-Length:"));
    }
}
