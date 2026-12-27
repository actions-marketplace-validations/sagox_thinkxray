mod mcp;
mod render;
mod ui;

use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::io::{self, IsTerminal, Read};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use thinkxray_core::json::{escape_json_str, parse_json, JsonValue};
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
  thinkxray ui [OPTIONS]                     Launch local 127.0.0.1 dashboard pre-loaded with local sessions
  thinkxray scan [OPTIONS]                   Auto-scan ~/.claude, ~/.codex, ~/.gemini, ~/.opencode, ~/.cursor (alias: local)
  thinkxray hook install [OPTIONS]           Wire Stop hook into ~/.claude/settings.json or ~/.cursor/hooks.json
  thinkxray hook [OPTIONS]                   Audit live Claude/Cursor Stop hook payload (reads stdin transcript_path)
  pbpaste | thinkxray                        Auto-detect piped trace & diagnose
  thinkxray [analyze] <file|-> [OPTIONS]     Inspect phases, overthinking tax, loops & grounding
  thinkxray timeline <file|-> [OPTIONS]      Render self-contained SVG timeline & loop heatmap
  thinkxray diff <before> <after> [OPTIONS]  Compare traces & fail CI on regressions
  thinkxray check <file|-> [OPTIONS]         Enforce overthinking/loop/grounding gates in CI
  thinkxray mcp                              Run offline MCP stdio server
  thinkxray completion <bash|zsh|fish>       Print shell completions

UI, SCAN & HOOK OPTIONS:
  --port <N>                                 ui: loopback HTTP port (default: 7891)
  --no-open                                  ui: print URL without launching browser
  --dir <path>                               Override local session root directory
  --agent <all|claude|codex|gemini|opencode|cursor>
                                             Filter agent sessions (default: all)
  --limit <N>                                Max top sessions to display (default: 10, 0 = all)
  --fail-on-waste                            Exit 2 if loops, duplicate reads, cache drops, or high waste found
  --target <claude|cursor|all>               hook install: target harness (default: claude)
  --project                                  hook install: write .claude/settings.json in CWD instead of $HOME
  --dry-run                                  hook install: print updated config without writing disk
  --uninstall                                hook install: remove thinkxray Stop hook cleanly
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
        "ui" => ui::cmd_ui(&args[1..]),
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
    if args.first().map(|s| s.as_str()) == Some("install") {
        return cmd_hook_install(&args[1..]);
    }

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
        let cmd = if fail_on_waste {
            "thinkxray hook --format json --fail-on-waste"
        } else {
            "thinkxray hook --format json"
        };
        println!(
            r#"{{
  "hooks": {{
    "Stop": [
      {{
        "hooks": [
          {{
            "type": "command",
            "command": "{cmd}"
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
        "thinkxray hook [{}] {} | ${:.4} (waste ${:.4}) | dup_reads={} | cache_drops={} | tax={:.1}% | {}",
        diag.agent.as_str(),
        diag.session_id,
        diag.estimated_cost_usd,
        diag.estimated_wasted_cost_usd,
        diag.duplicate_reads_count,
        diag.cache_collapse_count,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HookTarget {
    Claude,
    Cursor,
    All,
}

fn cmd_hook_install(args: &[String]) -> Result<ExitCode, String> {
    let mut target = HookTarget::Claude;
    let mut project_scope = false;
    let mut fail_on_waste = false;
    let mut dry_run = false;
    let mut uninstall = false;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--target" => {
                i += 1;
                let t = args
                    .get(i)
                    .ok_or("--target requires claude, cursor, or all")?
                    .to_ascii_lowercase();
                target = match t.as_str() {
                    "claude" | "claude-code" => HookTarget::Claude,
                    "cursor" => HookTarget::Cursor,
                    "all" => HookTarget::All,
                    other => {
                        return Err(format!(
                            "unsupported --target '{other}' (expected claude, cursor, or all)"
                        ))
                    }
                };
            }
            "--project" => project_scope = true,
            "--global" => project_scope = false,
            "--fail-on-waste" => fail_on_waste = true,
            "--dry-run" => dry_run = true,
            "--uninstall" => uninstall = true,
            flag => return Err(format!("unknown flag '{flag}'")),
        }
        i += 1;
    }

    let base_dir = if project_scope {
        env::current_dir().map_err(|e| format!("failed to resolve CWD: {e}"))?
    } else {
        env::var_os("HOME")
            .or_else(|| env::var_os("USERPROFILE"))
            .map(PathBuf::from)
            .filter(|p| !p.as_os_str().is_empty())
            .ok_or_else(|| "could not determine $HOME; pass --project".to_string())?
    };

    let hook_cmd = if fail_on_waste {
        "thinkxray hook --format json --fail-on-waste"
    } else {
        "thinkxray hook --format json"
    };

    if matches!(target, HookTarget::Claude | HookTarget::All) {
        let path = base_dir.join(".claude").join("settings.json");
        let (status, rendered) = apply_claude_hook_config(&path, hook_cmd, uninstall, dry_run)?;
        println!("[claude] {}: {status}", path.display());
        if dry_run {
            println!("{rendered}");
        }
    }

    if matches!(target, HookTarget::Cursor | HookTarget::All) {
        let path = base_dir.join(".cursor").join("hooks.json");
        let (status, rendered) = apply_cursor_hook_config(&path, hook_cmd, uninstall, dry_run)?;
        println!("[cursor] {}: {status}", path.display());
        if dry_run {
            println!("{rendered}");
        }
    }

    Ok(ExitCode::SUCCESS)
}

fn read_json_object_or_empty(path: &Path) -> Result<BTreeMap<String, JsonValue>, String> {
    if !path.exists() {
        return Ok(BTreeMap::new());
    }
    let raw =
        fs::read_to_string(path).map_err(|e| format!("failed to read {}: {e}", path.display()))?;
    if raw.trim().is_empty() {
        return Ok(BTreeMap::new());
    }
    let val = parse_json(&raw).map_err(|e| format!("invalid JSON in {}: {e}", path.display()))?;
    match val {
        JsonValue::Object(map) => Ok(map),
        _ => Err(format!(
            "expected JSON object at root of {}",
            path.display()
        )),
    }
}

fn is_thinkxray_hook_obj(v: &JsonValue) -> bool {
    if let Some(cmd) = v.get_str("command") {
        if cmd.contains("thinkxray hook") {
            return true;
        }
    }
    if let Some(inner) = v.get("hooks").and_then(|h| h.as_array()) {
        return inner.iter().any(is_thinkxray_hook_obj);
    }
    false
}

fn apply_claude_hook_config(
    path: &Path,
    hook_cmd: &str,
    uninstall: bool,
    dry_run: bool,
) -> Result<(&'static str, String), String> {
    let mut root = read_json_object_or_empty(path)?;
    let mut hooks_map = match root.remove("hooks") {
        Some(JsonValue::Object(m)) => m,
        Some(_) => return Err(format!("expected 'hooks' object in {}", path.display())),
        None => BTreeMap::new(),
    };
    let mut stop_arr = match hooks_map.remove("Stop") {
        Some(JsonValue::Array(a)) => a,
        Some(_) => return Err(format!("expected 'hooks.Stop' array in {}", path.display())),
        None => Vec::new(),
    };

    let had_entry = stop_arr.iter().any(is_thinkxray_hook_obj);
    stop_arr.retain(|item| !is_thinkxray_hook_obj(item));

    let status = if uninstall {
        if !stop_arr.is_empty() {
            hooks_map.insert("Stop".to_string(), JsonValue::Array(stop_arr));
        }
        if !hooks_map.is_empty() {
            root.insert("hooks".to_string(), JsonValue::Object(hooks_map));
        }
        if had_entry {
            "removed"
        } else {
            "not present"
        }
    } else {
        let mut leaf = BTreeMap::new();
        leaf.insert("type".to_string(), JsonValue::String("command".to_string()));
        leaf.insert(
            "command".to_string(),
            JsonValue::String(hook_cmd.to_string()),
        );
        let mut wrapper = BTreeMap::new();
        wrapper.insert(
            "hooks".to_string(),
            JsonValue::Array(vec![JsonValue::Object(leaf)]),
        );
        stop_arr.push(JsonValue::Object(wrapper));
        hooks_map.insert("Stop".to_string(), JsonValue::Array(stop_arr));
        root.insert("hooks".to_string(), JsonValue::Object(hooks_map));
        if had_entry {
            "updated"
        } else {
            "installed"
        }
    };

    let rendered = format!("{}\n", format_pretty_json(&JsonValue::Object(root), 0));
    if !dry_run {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("failed to create {}: {e}", parent.display()))?;
        }
        fs::write(path, rendered.as_bytes())
            .map_err(|e| format!("failed to write {}: {e}", path.display()))?;
    }
    Ok((status, rendered))
}

fn apply_cursor_hook_config(
    path: &Path,
    hook_cmd: &str,
    uninstall: bool,
    dry_run: bool,
) -> Result<(&'static str, String), String> {
    let mut root = read_json_object_or_empty(path)?;
    if !root.contains_key("version") {
        root.insert("version".to_string(), JsonValue::Number(1.0));
    }
    let mut hooks_map = match root.remove("hooks") {
        Some(JsonValue::Object(m)) => m,
        Some(_) => return Err(format!("expected 'hooks' object in {}", path.display())),
        None => BTreeMap::new(),
    };
    let mut stop_arr = match hooks_map.remove("stop") {
        Some(JsonValue::Array(a)) => a,
        Some(_) => return Err(format!("expected 'hooks.stop' array in {}", path.display())),
        None => Vec::new(),
    };

    let had_entry = stop_arr.iter().any(is_thinkxray_hook_obj);
    stop_arr.retain(|item| !is_thinkxray_hook_obj(item));

    let status = if uninstall {
        if !stop_arr.is_empty() {
            hooks_map.insert("stop".to_string(), JsonValue::Array(stop_arr));
        }
        if !hooks_map.is_empty() {
            root.insert("hooks".to_string(), JsonValue::Object(hooks_map));
        }
        if had_entry {
            "removed"
        } else {
            "not present"
        }
    } else {
        let mut leaf = BTreeMap::new();
        leaf.insert(
            "command".to_string(),
            JsonValue::String(hook_cmd.to_string()),
        );
        stop_arr.push(JsonValue::Object(leaf));
        hooks_map.insert("stop".to_string(), JsonValue::Array(stop_arr));
        root.insert("hooks".to_string(), JsonValue::Object(hooks_map));
        if had_entry {
            "updated"
        } else {
            "installed"
        }
    };

    let rendered = format!("{}\n", format_pretty_json(&JsonValue::Object(root), 0));
    if !dry_run {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("failed to create {}: {e}", parent.display()))?;
        }
        fs::write(path, rendered.as_bytes())
            .map_err(|e| format!("failed to write {}: {e}", path.display()))?;
    }
    Ok((status, rendered))
}

fn format_pretty_json(val: &JsonValue, indent: usize) -> String {
    let pad = "  ".repeat(indent);
    let inner_pad = "  ".repeat(indent + 1);
    match val {
        JsonValue::Null => "null".to_string(),
        JsonValue::Bool(b) => b.to_string(),
        JsonValue::Number(n) => {
            if n.fract() == 0.0 && *n >= (i64::MIN as f64) && *n <= (i64::MAX as f64) {
                format!("{}", *n as i64)
            } else {
                n.to_string()
            }
        }
        JsonValue::String(s) => escape_json_str(s),
        JsonValue::Array(arr) => {
            if arr.is_empty() {
                "[]".to_string()
            } else {
                let items: Vec<String> = arr
                    .iter()
                    .map(|v| format!("{inner_pad}{}", format_pretty_json(v, indent + 1)))
                    .collect();
                format!("[\n{}\n{pad}]", items.join(",\n"))
            }
        }
        JsonValue::Object(map) => {
            if map.is_empty() {
                "{}".to_string()
            } else {
                let items: Vec<String> = map
                    .iter()
                    .map(|(k, v)| {
                        format!(
                            "{inner_pad}{}: {}",
                            escape_json_str(k),
                            format_pretty_json(v, indent + 1)
                        )
                    })
                    .collect();
                format!("{{\n{}\n{pad}}}", items.join(",\n"))
            }
        }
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
    COMPREPLY=( $(compgen -W "ui scan local hook analyze timeline diff check mcp completion help version" -- "$cur") )
  else
    COMPREPLY=( $(compgen -W "--port --no-open --dir --agent --limit --fail-on-waste --target --project --dry-run --uninstall --transcript --print-config --format --out --width --share-url --fail-on-regression --fail-on-loop --max-overthinking --max-backtracks --require-grounded --help --version" -- "$cur") )
  fi
}}
complete -F _thinkxray thinkxray
"#
        ),
        "zsh" => print!(
            r#"#compdef thinkxray
_arguments '1:command:(ui scan local hook analyze timeline diff check mcp completion help version)' '*:option:(--port --no-open --dir --agent --limit --fail-on-waste --target --project --dry-run --uninstall --transcript --print-config --format --out --width --share-url --fail-on-regression --fail-on-loop --max-overthinking --max-backtracks --require-grounded --help --version)'
"#
        ),
        "fish" => print!(
            r#"complete -c thinkxray -n '__fish_use_subcommand' -a 'ui scan local hook analyze timeline diff check mcp completion help version'
complete -c thinkxray -l port -s p -r
complete -c thinkxray -l no-open
complete -c thinkxray -l dir -s d -r
complete -c thinkxray -l agent -s a -r
complete -c thinkxray -l limit -s n -r
complete -c thinkxray -l fail-on-waste
complete -c thinkxray -l target -r
complete -c thinkxray -l project
complete -c thinkxray -l dry-run
complete -c thinkxray -l uninstall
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

    #[test]
    fn hook_install_preserves_existing_settings_and_uninstalls_cleanly() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = env::temp_dir().join(format!("thinkxray_hook_inst_{nanos}"));
        let claude_dir = dir.join(".claude");
        fs::create_dir_all(&claude_dir).unwrap();
        let claude_cfg = claude_dir.join("settings.json");
        fs::write(
            &claude_cfg,
            r#"{"model":"opus","hooks":{"Stop":[{"hooks":[{"type":"command","command":"echo existing"}]}]}}"#,
        )
        .unwrap();

        let (st1, _) = apply_claude_hook_config(
            &claude_cfg,
            "thinkxray hook --format json --fail-on-waste",
            false,
            false,
        )
        .unwrap();
        assert_eq!(st1, "installed");
        let after1 = fs::read_to_string(&claude_cfg).unwrap();
        assert!(after1.contains(r#""model": "opus""#));
        assert!(after1.contains("echo existing"));
        assert!(after1.contains("thinkxray hook --format json --fail-on-waste"));

        // Re-installing updates idempotently without duplicating entries
        let (st2, _) =
            apply_claude_hook_config(&claude_cfg, "thinkxray hook --format json", false, false)
                .unwrap();
        assert_eq!(st2, "updated");
        let after2 = fs::read_to_string(&claude_cfg).unwrap();
        assert_eq!(after2.matches("thinkxray hook").count(), 1);
        assert!(after2.contains("echo existing"));

        // Uninstall removes only thinkxray entry
        let (st3, _) =
            apply_claude_hook_config(&claude_cfg, "thinkxray hook --format json", true, false)
                .unwrap();
        assert_eq!(st3, "removed");
        let after3 = fs::read_to_string(&claude_cfg).unwrap();
        assert!(!after3.contains("thinkxray hook"));
        assert!(after3.contains("echo existing"));

        // Cursor install + uninstall
        let cursor_cfg = dir.join(".cursor").join("hooks.json");
        let (cst1, _) =
            apply_cursor_hook_config(&cursor_cfg, "thinkxray hook --format json", false, false)
                .unwrap();
        assert_eq!(cst1, "installed");
        let cursor_txt = fs::read_to_string(&cursor_cfg).unwrap();
        assert!(cursor_txt.contains(r#""version": 1"#));
        assert!(cursor_txt.contains("thinkxray hook --format json"));

        let (cst2, _) =
            apply_cursor_hook_config(&cursor_cfg, "thinkxray hook --format json", true, false)
                .unwrap();
        assert_eq!(cst2, "removed");
        assert!(!fs::read_to_string(&cursor_cfg)
            .unwrap()
            .contains("thinkxray hook"));

        fs::remove_dir_all(&dir).ok();
    }
}
