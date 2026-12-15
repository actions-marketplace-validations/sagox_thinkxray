mod mcp;
mod render;

use std::env;
use std::fs;
use std::io::{self, IsTerminal, Read};
use std::process::ExitCode;

use thinkxray_core::share::{build_share_url, DEFAULT_PLAYGROUND_BASE};
use thinkxray_core::{analyze_str, diff_traces, render_timeline_svg};

use crate::render::{
    render_analysis_markdown, render_analysis_text, render_diff_markdown, render_diff_text,
};

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn print_help() {
    print!(
        r#"thinkxray {VERSION} — Zero-dependency X-Ray for reasoning-model & AI-agent traces

USAGE:
  pbpaste | thinkxray                        Auto-detect piped trace & diagnose
  thinkxray [analyze] <file|-> [OPTIONS]     Inspect phases, overthinking tax, loops & grounding
  thinkxray timeline <file|-> [OPTIONS]      Render self-contained SVG timeline & loop heatmap
  thinkxray diff <before> <after> [OPTIONS]  Compare traces & fail CI on regressions
  thinkxray check <file|-> [OPTIONS]         Enforce overthinking/loop/grounding gates in CI
  thinkxray mcp                              Run offline MCP stdio server
  thinkxray completion <bash|zsh|fish>       Print shell completions

OPTIONS:
  --format <text|json|markdown|svg>          Output format (default: text)
  --out <path>                               Write timeline SVG to file
  --width <px>                               Timeline SVG width (default: 1200)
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
    COMPREPLY=( $(compgen -W "analyze timeline diff check mcp completion help version" -- "$cur") )
  else
    COMPREPLY=( $(compgen -W "--format --out --width --share-url --fail-on-regression --fail-on-loop --max-overthinking --max-backtracks --require-grounded --help --version" -- "$cur") )
  fi
}}
complete -F _thinkxray thinkxray
"#
        ),
        "zsh" => print!(
            r#"#compdef thinkxray
_arguments '1:command:(analyze timeline diff check mcp completion help version)' '*:option:(--format --out --width --share-url --fail-on-regression --fail-on-loop --max-overthinking --max-backtracks --require-grounded --help --version)'
"#
        ),
        "fish" => print!(
            r#"complete -c thinkxray -n '__fish_use_subcommand' -a 'analyze timeline diff check mcp completion help version'
complete -c thinkxray -l format -s f -r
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
