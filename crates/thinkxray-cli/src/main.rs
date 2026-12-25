mod mcp;
mod render;

use std::env;
use std::fs;
use std::io::{self, IsTerminal, Read};
use std::path::PathBuf;
use std::process::ExitCode;

use thinkxray_core::json::{escape_json_str, parse_json};
use thinkxray_core::share::{build_share_url, DEFAULT_PLAYGROUND_BASE};
use thinkxray_core::{
    analyze_str, diff_traces, inspect_session_path, render_scan_svg, render_timeline_svg,
    scan_local_sessions, AgentFilter, ScanOptions,
};

use crate::render::{
    render_analysis_markdown, render_analysis_text, render_diff_markdown, render_diff_text,
    render_scan_markdown, render_scan_text,
};

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn print_help() {
    print!(
        r#"thinkxray {VERSION} — Zero-config X-Ray for local coding-agent sessions & reasoning traces

USAGE:
  thinkxray scan [OPTIONS]                   Auto-scan ~/.claude, ~/.codex, ~/.gemini, ~/.opencode, ~/.cursor (alias: local)
  thinkxray hook [OPTIONS]                   Audit live Claude/Cursor Stop hook payload (reads stdin transcript_path)
  pbpaste | thinkxray                        Auto-detect piped trace & diagnose
  thinkxray [analyze] <file|-> [OPTIONS]     Inspect phases, overthinking tax, loops & grounding
  thinkxray timeline <file|-> [OPTIONS]      Render self-contained SVG timeline & loop heatmap
  thinkxray diff <before> <after> [OPTIONS]  Compare traces & fail CI on regressions
  thinkxray check <file|-> [OPTIONS]         Enforce overthinking/loop/grounding gates in CI
  thinkxray mcp                              Run offline MCP stdio server
  thinkxray completion <bash|zsh|fish>       Print shell completions

SCAN & HOOK OPTIONS:
  --dir <path>                               Override local session root directory
  --agent <all|claude|codex|gemini|opencode|cursor>
                                             Filter agent sessions (default: all)
  --limit <N>                                Max top sessions to display (default: 10, 0 = all)
  --fail-on-waste                            Exit 2 if loops, duplicate reads, or high waste found
  --transcript <path>                        hook: inspect transcript path directly instead of stdin JSON
  --print-config                             hook: print ready-to-paste .claude/settings.json Stop hook

SHARED / TRACE OPTIONS:
  --format <text|json|markdown|svg>          Output format (default: text)
  --out <path>                               Write output (e.g. SVG summary/timeline) to file
  --width <px>                               SVG width in pixels (default: 1200)
  --share-url                                Include zero-upload #trace= playground URL
  --fail-on-regression <pct>                 Exit 2 if overthinking tax increases > pct pp
  --fail-on-loop                             check: fail if oscillation loop is detected
  --max-overthinking <pct>                   check: fail if overthinking_tax_pct > pct
  --max-backtracks <N>                       check: fail if backtrack_count > N
  --require-grounded                         check: fail if any tool-output grounding mismatch found
  -h, --help                                 Show help
  -V, --version                              Show version
"#
    );
}

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(msg) => {
            eprintln!("error: {msg}");
            ExitCode::from(1)
        }
    }
}

fn run() -> Result<ExitCode, String> {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() {
        if io::stdin().is_terminal() {
            print_help();
            return Ok(ExitCode::SUCCESS);
        }
        return cmd_analyze(&args);
    }

    match args[0].as_str() {
        "-h" | "--help" | "help" => {
            print_help();
            Ok(ExitCode::SUCCESS)
        }
        "-V" | "--version" | "version" => {
            println!("thinkxray {VERSION}");
            Ok(ExitCode::SUCCESS)
        }
        "scan" | "local" => cmd_scan(&args[1..]),
        "hook" => cmd_hook(&args[1..]),
        "analyze" => cmd_analyze(&args[1..]),
        "timeline" => cmd_timeline(&args[1..]),
        "diff" => cmd_diff(&args[1..]),
        "check" => cmd_check(&args[1..]),
        "mcp" => {
            mcp::run_mcp_stdio()?;
            Ok(ExitCode::SUCCESS)
        }
        "completion" => cmd_completion(&args[1..]),
        _ => cmd_analyze(&args),
    }
}

fn read_input(target: Option<&str>) -> Result<String, String> {
    match target {
        None | Some("-") => {
            let mut buf = String::new();
            io::stdin()
                .read_to_string(&mut buf)
                .map_err(|e| format!("failed to read stdin: {e}"))?;
            Ok(buf)
        }
        Some(path) => fs::read_to_string(path).map_err(|e| format!("failed to read '{path}': {e}")),
    }
}

fn cmd_analyze(args: &[String]) -> Result<ExitCode, String> {
    let mut input_path: Option<String> = None;
    let mut format = "text".to_string();
    let mut share_url = false;
    let mut width = 1200u32;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--format" | "-f" => {
                i += 1;
                format = args
                    .get(i)
                    .ok_or("--format requires a value")?
                    .to_ascii_lowercase();
            }
            "--width" => {
                i += 1;
                width = args
                    .get(i)
                    .ok_or("--width requires a number")?
                    .parse()
                    .map_err(|_| "invalid --width")?;
            }
            "--share-url" => share_url = true,
            flag if flag.starts_with('-') && flag != "-" => {
                return Err(format!("unknown flag '{flag}'"));
            }
            pos => {
                if input_path.is_none() {
                    input_path = Some(pos.to_string());
                } else {
                    return Err(format!("unexpected argument '{pos}'"));
                }
            }
        }
        i += 1;
    }

    let raw = read_input(input_path.as_deref())?;
    let report = analyze_str(&raw)?;
    let url = if share_url {
        Some(build_share_url(DEFAULT_PLAYGROUND_BASE, &raw))
    } else {
        None
    };

    match format.as_str() {
        "text" => print!("{}", render_analysis_text(&report, url.as_deref())),
        "json" => println!(
            "{}",
            attach_share_url_json(report.to_json(), url.as_deref())
        ),
        "markdown" | "md" => print!("{}", render_analysis_markdown(&report, url.as_deref())),
        "svg" => print!("{}", render_timeline_svg(&report, width)),
        other => return Err(format!("unsupported format '{other}'")),
    }
    Ok(ExitCode::SUCCESS)
}

fn attach_share_url_json(json: String, url: Option<&str>) -> String {
    match url {
        Some(u) if json.ends_with('}') => format!(
            "{},\"share_url\":{}}}",
            &json[..json.len() - 1],
            thinkxray_core::json::escape_json_str(u)
        ),
        _ => json,
    }
}

fn cmd_timeline(args: &[String]) -> Result<ExitCode, String> {
    let mut input_path: Option<String> = None;
    let mut out_path: Option<String> = None;
    let mut width = 1200u32;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--out" | "-o" => {
                i += 1;
                out_path = Some(args.get(i).ok_or("--out requires a path")?.clone());
            }
            "--width" => {
                i += 1;
                width = args
                    .get(i)
                    .ok_or("--width requires a number")?
                    .parse()
                    .map_err(|_| "invalid --width")?;
            }
            flag if flag.starts_with('-') && flag != "-" => {
                return Err(format!("unknown flag '{flag}'"));
            }
            pos => {
                if input_path.is_none() {
                    input_path = Some(pos.to_string());
                } else {
                    return Err(format!("unexpected argument '{pos}'"));
                }
            }
        }
        i += 1;
    }

    let raw = read_input(input_path.as_deref())?;
    let report = analyze_str(&raw)?;
    let svg = render_timeline_svg(&report, width);

    if let Some(path) = out_path {
        fs::write(&path, svg.as_bytes()).map_err(|e| format!("failed to write '{path}': {e}"))?;
        eprintln!("Wrote timeline SVG to {path}");
    } else {
        print!("{svg}");
    }
    Ok(ExitCode::SUCCESS)
}

fn cmd_diff(args: &[String]) -> Result<ExitCode, String> {
    let mut files: Vec<String> = Vec::new();
    let mut format = "text".to_string();
    let mut fail_pct: Option<f64> = None;
    let mut share_url = false;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--format" | "-f" => {
                i += 1;
                format = args
                    .get(i)
                    .ok_or("--format requires a value")?
                    .to_ascii_lowercase();
            }
            "--fail-on-regression" => {
                i += 1;
                let pct: f64 = args
                    .get(i)
                    .ok_or("--fail-on-regression requires a percentage")?
                    .parse()
                    .map_err(|_| "invalid --fail-on-regression")?;
                fail_pct = Some(pct);
            }
            "--share-url" => share_url = true,
            flag if flag.starts_with('-') => {
                return Err(format!("unknown flag '{flag}'"));
            }
            pos => files.push(pos.to_string()),
        }
        i += 1;
    }

    if files.len() != 2 {
        return Err(
            "diff requires exactly two trace files: `thinkxray diff <before> <after>`".to_string(),
        );
    }

    let before_raw =
        fs::read_to_string(&files[0]).map_err(|e| format!("failed to read '{}': {e}", files[0]))?;
    let after_raw =
        fs::read_to_string(&files[1]).map_err(|e| format!("failed to read '{}': {e}", files[1]))?;

    let threshold_pct = fail_pct.unwrap_or(5.0);
    let diff = diff_traces(&before_raw, &after_raw, threshold_pct)?;
    let url = if share_url {
        Some(build_share_url(DEFAULT_PLAYGROUND_BASE, &after_raw))
    } else {
        None
    };

    match format.as_str() {
        "text" => print!("{}", render_diff_text(&diff, url.as_deref())),
        "json" => println!("{}", attach_share_url_json(diff.to_json(), url.as_deref())),
        "markdown" | "md" => print!("{}", render_diff_markdown(&diff, url.as_deref())),
        other => return Err(format!("unsupported format '{other}'")),
    }

    if fail_pct.is_some() && diff.regression_detected {
        Ok(ExitCode::from(2))
    } else {
        Ok(ExitCode::SUCCESS)
    }
}

fn cmd_check(args: &[String]) -> Result<ExitCode, String> {
    let mut input_path: Option<String> = None;
    let mut fail_on_loop = false;
    let mut max_overthinking: Option<f64> = None;
    let mut max_backtracks: Option<usize> = None;
    let mut require_grounded = false;
    let mut format = "text".to_string();

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--fail-on-loop" => fail_on_loop = true,
            "--require-grounded" => require_grounded = true,
            "--max-overthinking" => {
                i += 1;
                max_overthinking = Some(
                    args.get(i)
                        .ok_or("--max-overthinking requires a percentage")?
                        .parse()
                        .map_err(|_| "invalid --max-overthinking")?,
                );
            }
            "--max-backtracks" => {
                i += 1;
                max_backtracks = Some(
                    args.get(i)
                        .ok_or("--max-backtracks requires a number")?
                        .parse()
                        .map_err(|_| "invalid --max-backtracks")?,
                );
            }
            "--format" | "-f" => {
                i += 1;
                format = args
                    .get(i)
                    .ok_or("--format requires a value")?
                    .to_ascii_lowercase();
            }
            flag if flag.starts_with('-') && flag != "-" => {
                return Err(format!("unknown flag '{flag}'"));
            }
            pos => input_path = Some(pos.to_string()),
        }
        i += 1;
    }

    let raw = read_input(input_path.as_deref())?;
    let report = analyze_str(&raw)?;
    let mut failures: Vec<String> = Vec::new();

    if fail_on_loop && report.loop_detected {
        failures.push(format!(
            "oscillation loop detected (max {}x repeats)",
            report.max_loop_repeats
        ));
    }
    if let Some(limit) = max_overthinking {
        if report.overthinking_tax_pct > limit {
            failures.push(format!(
                "overthinking_tax_pct {:.1}% exceeds --max-overthinking {:.1}%",
                report.overthinking_tax_pct, limit
            ));
        }
    }
    if let Some(limit) = max_backtracks {
        if report.backtrack_count > limit {
            failures.push(format!(
                "backtrack_count {} exceeds --max-backtracks {}",
                report.backtrack_count, limit
            ));
        }
    }
    if require_grounded && report.grounding_mismatches_count > 0 {
        failures.push(format!(
            "found {} tool-output grounding mismatch(es)",
            report.grounding_mismatches_count
        ));
    }

    match format.as_str() {
        "json" => println!("{}", report.to_json()),
        "markdown" | "md" => print!("{}", render_analysis_markdown(&report, None)),
        _ => print!("{}", render_analysis_text(&report, None)),
    }

    if failures.is_empty() {
        Ok(ExitCode::SUCCESS)
    } else {
        for f in &failures {
            eprintln!("CHECK FAILED: {f}");
        }
        Ok(ExitCode::from(2))
    }
}

fn cmd_scan(args: &[String]) -> Result<ExitCode, String> {
    let mut root_dir: Option<PathBuf> = None;
    let mut agent = AgentFilter::All;
    let mut limit = 10usize;
    let mut format = "text".to_string();
    let mut out_path: Option<String> = None;
    let mut width = 1200u32;
    let mut fail_on_waste = false;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--dir" | "-d" => {
                i += 1;
                let p = args.get(i).ok_or("--dir requires a directory path")?;
                root_dir = Some(PathBuf::from(p));
            }
            "--agent" | "-a" => {
                i += 1;
                let val = args.get(i).ok_or("--agent requires a value")?;
                agent = AgentFilter::parse(val)?;
            }
            "--limit" | "-n" => {
                i += 1;
                limit = args
                    .get(i)
                    .ok_or("--limit requires a number")?
                    .parse()
                    .map_err(|_| "invalid --limit")?;
            }
            "--format" | "-f" => {
                i += 1;
                format = args
                    .get(i)
                    .ok_or("--format requires a value")?
                    .to_ascii_lowercase();
            }
            "--out" | "-o" => {
                i += 1;
                out_path = Some(args.get(i).ok_or("--out requires a path")?.clone());
            }
            "--width" => {
                i += 1;
                width = args
                    .get(i)
                    .ok_or("--width requires a number")?
                    .parse()
                    .map_err(|_| "invalid --width")?;
            }
            "--fail-on-waste" => fail_on_waste = true,
            flag if flag.starts_with('-') => {
                return Err(format!("unknown flag '{flag}'"));
            }
            pos => {
                if root_dir.is_none() {
                    root_dir = Some(PathBuf::from(pos));
                } else {
                    return Err(format!("unexpected argument '{pos}'"));
                }
            }
        }
        i += 1;
    }

    let report = scan_local_sessions(&ScanOptions {
        root_dir,
        agent,
        limit,
    })?;

    let rendered = match format.as_str() {
        "text" => render_scan_text(&report),
        "json" => format!("{}\n", report.to_json()),
        "markdown" | "md" => render_scan_markdown(&report),
        "svg" => render_scan_svg(&report, width),
        other => return Err(format!("unsupported format '{other}'")),
    };

    if let Some(path) = out_path {
        fs::write(&path, rendered.as_bytes())
            .map_err(|e| format!("failed to write '{path}': {e}"))?;
        eprintln!("Wrote scan output ({format}) to {path}");
    } else {
        print!("{rendered}");
    }

    if fail_on_waste && report.sessions_with_waste > 0 {
        eprintln!(
            "WASTE DETECTED: {} session(s) with loops, blind duplicate file reads, grounding bugs, or high overthinking tax (~${:.4} avoidable spend)",
            report.sessions_with_waste, report.total_wasted_cost_usd
        );
        Ok(ExitCode::from(2))
    } else {
        Ok(ExitCode::SUCCESS)
    }
}

fn evaluate_hook_input(
    transcript_override: Option<&PathBuf>,
    raw_stdin: &str,
) -> Result<thinkxray_core::SessionDiagnostic, String> {
    if let Some(p) = transcript_override {
        return inspect_session_path(p);
    }
    let trimmed = raw_stdin.trim();
    if trimmed.is_empty() {
        return Err(
            "hook requires --transcript <path> or Claude/Cursor hook JSON on stdin".to_string(),
        );
    }
    if let Ok(val) = parse_json(trimmed) {
        if let Some(tp) = val
            .get_str("transcript_path")
            .or_else(|| val.get_str("session_path"))
            .or_else(|| val.get_str("trace_path"))
        {
            return inspect_session_path(&PathBuf::from(tp));
        }
    }
    Err(
        "hook stdin JSON missing 'transcript_path' (pass --transcript <path> or pipe hook JSON)"
            .to_string(),
    )
}

fn cmd_hook(args: &[String]) -> Result<ExitCode, String> {
    let mut transcript: Option<PathBuf> = None;
    let mut format = "text".to_string();
    let mut print_config = false;
    let mut fail_on_waste = false;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--transcript" | "-t" => {
                i += 1;
                let p = args.get(i).ok_or("--transcript requires a file path")?;
                transcript = Some(PathBuf::from(p));
            }
            "--format" | "-f" => {
                i += 1;
                format = args
                    .get(i)
                    .ok_or("--format requires a value")?
                    .to_ascii_lowercase();
            }
            "--print-config" => print_config = true,
            "--fail-on-waste" => fail_on_waste = true,
            flag if flag.starts_with('-') => return Err(format!("unknown flag '{flag}'")),
            pos => {
                if transcript.is_none() {
                    transcript = Some(PathBuf::from(pos));
                } else {
                    return Err(format!("unexpected argument '{pos}'"));
                }
            }
        }
        i += 1;
    }

    if print_config {
        println!(
            r#"{{
  "hooks": {{
    "Stop": [
      {{
        "hooks": [
          {{
            "type": "command",
            "command": "thinkxray hook --format json"
          }}
        ]
      }}
    ]
  }}
}}"#
        );
        return Ok(ExitCode::SUCCESS);
    }

    let raw_stdin = if transcript.is_some() {
        String::new()
    } else {
        let mut buf = String::new();
        io::stdin()
            .read_to_string(&mut buf)
            .map_err(|e| format!("failed to read hook stdin: {e}"))?;
        buf
    };

    let diag = evaluate_hook_input(transcript.as_ref(), &raw_stdin)?;
    let flags = if diag.waste_flags.is_empty() {
        "CLEAN".to_string()
    } else {
        diag.waste_flags.join(" ")
    };
    let summary = format!(
        "thinkxray hook [{}] {} | ${:.4} (waste ${:.4}) | dup_reads={} | tax={:.1}% | {}",
        diag.agent.as_str(),
        diag.session_id,
        diag.estimated_cost_usd,
        diag.estimated_wasted_cost_usd,
        diag.duplicate_reads_count,
        diag.overthinking_tax_pct,
        flags
    );

    match format.as_str() {
        "json" => {
            let block_fields = if fail_on_waste && diag.has_waste() {
                format!(
                    "\"continue\":false,\"decision\":\"block\",\"reason\":{},",
                    escape_json_str(&summary)
                )
            } else {
                "\"continue\":true,".to_string()
            };
            println!(
                "{{{}\"systemMessage\":{},\"session\":{}}}",
                block_fields,
                escape_json_str(&summary),
                diag.to_json()
            );
        }
        "text" => println!("{summary}"),
        other => {
            return Err(format!(
                "unsupported format '{other}' (expected text or json)"
            ))
        }
    }

    if fail_on_waste && diag.has_waste() {
        Ok(ExitCode::from(2))
    } else {
        Ok(ExitCode::SUCCESS)
    }
}

fn cmd_completion(args: &[String]) -> Result<ExitCode, String> {
    let shell = args
        .first()
        .map(|s| s.as_str())
        .ok_or("usage: thinkxray completion <bash|zsh|fish>")?;
    match shell {
        "bash" => print!(
            r#"_thinkxray() {{
  local cur="${{COMP_WORDS[COMP_CWORD]}}"
  if [[ $COMP_CWORD -eq 1 ]]; then
    COMPREPLY=( $(compgen -W "scan local hook analyze timeline diff check mcp completion help version" -- "$cur") )
  else
    COMPREPLY=( $(compgen -W "--dir --agent --limit --fail-on-waste --transcript --print-config --format --out --width --share-url --fail-on-regression --fail-on-loop --max-overthinking --max-backtracks --require-grounded --help --version" -- "$cur") )
  fi
}}
complete -F _thinkxray thinkxray
"#
        ),
        "zsh" => print!(
            r#"#compdef thinkxray
_arguments '1:command:(scan local hook analyze timeline diff check mcp completion help version)' '*:option:(--dir --agent --limit --fail-on-waste --transcript --print-config --format --out --width --share-url --fail-on-regression --fail-on-loop --max-overthinking --max-backtracks --require-grounded --help --version)'
"#
        ),
        "fish" => print!(
            r#"complete -c thinkxray -n '__fish_use_subcommand' -a 'scan local hook analyze timeline diff check mcp completion help version'
complete -c thinkxray -l dir -s d -r
complete -c thinkxray -l agent -s a -r
complete -c thinkxray -l limit -s n -r
complete -c thinkxray -l fail-on-waste
complete -c thinkxray -l transcript -s t -r
complete -c thinkxray -l print-config
complete -c thinkxray -l format -s f -r
complete -c thinkxray -l out -s o -r
complete -c thinkxray -l width -r
complete -c thinkxray -l share-url
complete -c thinkxray -l fail-on-regression -r
complete -c thinkxray -l fail-on-loop
complete -c thinkxray -l max-overthinking -r
complete -c thinkxray -l max-backtracks -r
complete -c thinkxray -l require-grounded
"#
        ),
        other => {
            return Err(format!(
                "unsupported shell '{other}' (expected bash, zsh, or fish)"
            ))
        }
    }
    Ok(ExitCode::SUCCESS)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn cli_scan_supports_all_formats_and_fail_on_waste() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = env::temp_dir().join(format!("thinkxray_cli_scan_{nanos}"));
        let claude_dir = dir.join(".claude").join("projects").join("demo");
        fs::create_dir_all(&claude_dir).unwrap();
        let jsonl = concat!(
            r#"{"type":"assistant","sessionId":"s1","message":{"id":"m1","model":"claude-sonnet-4-5","role":"assistant","usage":{"input_tokens":500,"output_tokens":200,"cache_read_input_tokens":4000},"content":[{"type":"tool_use","id":"u1","name":"Read","input":{"file_path":"src/lib.rs"}}]}}"#,
            "\n",
            r#"{"type":"user","sessionId":"s1","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"u1","content":"pub fn a() {}"}]}}"#,
            "\n",
            r#"{"type":"assistant","sessionId":"s1","message":{"id":"m2","model":"claude-sonnet-4-5","role":"assistant","usage":{"input_tokens":600,"output_tokens":250,"cache_read_input_tokens":4200},"content":[{"type":"tool_use","id":"u2","name":"Read","input":{"file_path":"src/lib.rs"}},{"type":"text","text":"Done."}]}}"#
        );
        fs::write(claude_dir.join("s1.jsonl"), jsonl).unwrap();

        let out_svg = dir.join("scan.svg");
        let code = cmd_scan(&[
            "--dir".into(),
            dir.to_string_lossy().into_owned(),
            "--format".into(),
            "svg".into(),
            "--out".into(),
            out_svg.to_string_lossy().into_owned(),
            "--fail-on-waste".into(),
        ])
        .unwrap();
        assert_eq!(code, ExitCode::from(2));
        let svg_txt = fs::read_to_string(&out_svg).unwrap();
        assert!(svg_txt.starts_with("<svg "));
        assert!(!svg_txt.contains("<style"));

        let hook_payload = format!(
            "{{\"session_id\":\"s1\",\"transcript_path\":{},\"hook_event_name\":\"Stop\"}}",
            escape_json_str(&claude_dir.join("s1.jsonl").to_string_lossy())
        );
        let hook_diag = evaluate_hook_input(None, &hook_payload).unwrap();
        assert_eq!(hook_diag.duplicate_reads_count, 1);

        fs::remove_dir_all(&dir).ok();
    }
}
