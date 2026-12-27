use std::collections::{BTreeMap, HashMap};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use crate::analyzer::{analyze_parsed, estimate_tokens};
use crate::json::{escape_json_str, parse_json, to_json_string, JsonValue};
use crate::model::{ParsedTrace, ReasoningSegment, ToolCallRecord, ToolResultRecord, TraceFormat};
use crate::parser::clip_excerpt;

const MAX_SCAN_FILE_BYTES: u64 = 50 * 1024 * 1024;
const MAX_SCAN_DEPTH: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AgentKind {
    Claude,
    Codex,
    Gemini,
    OpenCode,
    Cursor,
}

impl AgentKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            AgentKind::Claude => "claude",
            AgentKind::Codex => "codex",
            AgentKind::Gemini => "gemini",
            AgentKind::OpenCode => "opencode",
            AgentKind::Cursor => "cursor",
        }
    }

    pub fn display_name(&self) -> &'static str {
        match self {
            AgentKind::Claude => "Claude Code",
            AgentKind::Codex => "Codex CLI",
            AgentKind::Gemini => "Gemini / Antigravity",
            AgentKind::OpenCode => "OpenCode",
            AgentKind::Cursor => "Cursor Agent",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentFilter {
    All,
    Claude,
    Codex,
    Gemini,
    OpenCode,
    Cursor,
}

impl AgentFilter {
    pub fn parse(s: &str) -> Result<Self, String> {
        match s.trim().to_ascii_lowercase().as_str() {
            "all" | "" => Ok(AgentFilter::All),
            "claude" | "claude-code" => Ok(AgentFilter::Claude),
            "codex" | "codex-cli" => Ok(AgentFilter::Codex),
            "gemini" | "antigravity" => Ok(AgentFilter::Gemini),
            "opencode" | "open-code" => Ok(AgentFilter::OpenCode),
            "cursor" | "cursor-agent" => Ok(AgentFilter::Cursor),
            other => Err(format!(
                "unsupported --agent '{other}' (expected all, claude, codex, gemini, opencode, or cursor)"
            )),
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            AgentFilter::All => "all",
            AgentFilter::Claude => "claude",
            AgentFilter::Codex => "codex",
            AgentFilter::Gemini => "gemini",
            AgentFilter::OpenCode => "opencode",
            AgentFilter::Cursor => "cursor",
        }
    }

    fn matches(&self, agent: AgentKind) -> bool {
        match self {
            AgentFilter::All => true,
            AgentFilter::Claude => agent == AgentKind::Claude,
            AgentFilter::Codex => agent == AgentKind::Codex,
            AgentFilter::Gemini => agent == AgentKind::Gemini,
            AgentFilter::OpenCode => agent == AgentKind::OpenCode,
            AgentFilter::Cursor => agent == AgentKind::Cursor,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ScanOptions {
    pub root_dir: Option<PathBuf>,
    pub agent: AgentFilter,
    pub limit: usize,
}

impl Default for ScanOptions {
    fn default() -> Self {
        Self {
            root_dir: None,
            agent: AgentFilter::All,
            limit: 10,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ModelPricing {
    pub family: &'static str,
    pub input_per_m: f64,
    pub output_per_m: f64,
    pub cache_read_per_m: f64,
    pub cache_write_per_m: f64,
    pub long_ctx_threshold: u64,
}

pub fn pricing_for_model(model: &str, fallback_agent: AgentKind) -> ModelPricing {
    let m = model.to_ascii_lowercase();
    if m.contains("opus-5")
        || m.contains("opus 5")
        || m.contains("5-5-opus")
        || m.contains("5-6-opus")
    {
        return ModelPricing {
            family: "Claude Opus 5.5/5.6",
            input_per_m: 4.0,
            output_per_m: 20.0,
            cache_read_per_m: 0.20,
            cache_write_per_m: 5.00,
            long_ctx_threshold: 0,
        };
    }
    if m.contains("opus-4-5")
        || m.contains("opus-4.5")
        || m.contains("opus-4-6")
        || m.contains("opus-4.6")
        || m.contains("4-5-opus")
        || m.contains("4-6-opus")
    {
        return ModelPricing {
            family: "Claude Opus 4.5/4.6",
            input_per_m: 5.0,
            output_per_m: 25.0,
            cache_read_per_m: 0.50,
            cache_write_per_m: 6.25,
            long_ctx_threshold: 0,
        };
    }
    if m.contains("opus") {
        return ModelPricing {
            family: "Claude Opus",
            input_per_m: 15.0,
            output_per_m: 75.0,
            cache_read_per_m: 1.50,
            cache_write_per_m: 18.75,
            long_ctx_threshold: 0,
        };
    }
    if m.contains("sonnet-5")
        || m.contains("sonnet 5")
        || m.contains("5-5-sonnet")
        || m.contains("5-6-sonnet")
    {
        return ModelPricing {
            family: "Claude Sonnet 5.5/5.6",
            input_per_m: 2.0,
            output_per_m: 10.0,
            cache_read_per_m: 0.10,
            cache_write_per_m: 2.50,
            long_ctx_threshold: 0,
        };
    }
    if m.contains("sonnet") {
        return ModelPricing {
            family: "Claude Sonnet",
            input_per_m: 3.0,
            output_per_m: 15.0,
            cache_read_per_m: 0.30,
            cache_write_per_m: 3.75,
            long_ctx_threshold: 0,
        };
    }
    if m.contains("haiku-4") || m.contains("4-5-haiku") || m.contains("4.5-haiku") {
        return ModelPricing {
            family: "Claude Haiku 4.5",
            input_per_m: 1.0,
            output_per_m: 5.0,
            cache_read_per_m: 0.10,
            cache_write_per_m: 1.25,
            long_ctx_threshold: 0,
        };
    }
    if m.contains("haiku") {
        return ModelPricing {
            family: "Claude Haiku",
            input_per_m: 0.80,
            output_per_m: 4.0,
            cache_read_per_m: 0.08,
            cache_write_per_m: 1.00,
            long_ctx_threshold: 0,
        };
    }
    if m.contains("deepseek") {
        return ModelPricing {
            family: "DeepSeek R1 / V3-V4",
            input_per_m: 0.55,
            output_per_m: 2.19,
            cache_read_per_m: 0.14,
            cache_write_per_m: 0.0,
            long_ctx_threshold: 0,
        };
    }
    if m.contains("kimi") {
        return ModelPricing {
            family: "Kimi K3",
            input_per_m: 0.60,
            output_per_m: 2.50,
            cache_read_per_m: 0.10,
            cache_write_per_m: 0.0,
            long_ctx_threshold: 0,
        };
    }
    if m.contains("qwen") || m.contains("qwq") {
        return ModelPricing {
            family: "Qwen 3 / QwQ",
            input_per_m: 0.40,
            output_per_m: 1.20,
            cache_read_per_m: 0.10,
            cache_write_per_m: 0.0,
            long_ctx_threshold: 0,
        };
    }
    if m.contains("codex-mini")
        || m.contains("gpt-5-mini")
        || m.contains("gpt-5-nano")
        || m.contains("o4-mini")
        || m.contains("o3-mini")
        || m.contains("4.1-mini")
    {
        return ModelPricing {
            family: "OpenAI / Codex Mini",
            input_per_m: 1.10,
            output_per_m: 4.40,
            cache_read_per_m: 0.275,
            cache_write_per_m: 0.0,
            long_ctx_threshold: 0,
        };
    }
    if m.contains("gpt-6.3") || m.contains("gpt-6-3") || m.contains("astra") {
        return ModelPricing {
            family: "GPT-6.3 Astra",
            input_per_m: 8.0,
            output_per_m: 40.0,
            cache_read_per_m: 0.80,
            cache_write_per_m: 0.0,
            long_ctx_threshold: 272_000,
        };
    }
    if m.contains("gpt-5.2") || m.contains("gpt-6") {
        return ModelPricing {
            family: "GPT-5.2 / GPT-6",
            input_per_m: 1.75,
            output_per_m: 14.0,
            cache_read_per_m: 0.175,
            cache_write_per_m: 0.0,
            long_ctx_threshold: 0,
        };
    }
    if m.contains("gpt-5") || m.contains("codex") {
        return ModelPricing {
            family: "GPT-5 / Codex",
            input_per_m: 1.25,
            output_per_m: 10.0,
            cache_read_per_m: 0.125,
            cache_write_per_m: 0.0,
            long_ctx_threshold: 0,
        };
    }
    if m.contains("o3") || m.contains("gpt-4.1") {
        return ModelPricing {
            family: "OpenAI o3 / GPT-4.1",
            input_per_m: 2.0,
            output_per_m: 8.0,
            cache_read_per_m: 0.50,
            cache_write_per_m: 0.0,
            long_ctx_threshold: 0,
        };
    }
    if m.contains("gpt-4o") {
        return ModelPricing {
            family: "GPT-4o",
            input_per_m: 2.50,
            output_per_m: 10.0,
            cache_read_per_m: 1.25,
            cache_write_per_m: 0.0,
            long_ctx_threshold: 0,
        };
    }
    if m.contains("flash") {
        return ModelPricing {
            family: "Gemini Flash",
            input_per_m: 0.30,
            output_per_m: 2.50,
            cache_read_per_m: 0.075,
            cache_write_per_m: 0.0,
            long_ctx_threshold: 0,
        };
    }
    if m.contains("helium") {
        return ModelPricing {
            family: "Gemini Helium",
            input_per_m: 1.50,
            output_per_m: 7.50,
            cache_read_per_m: 0.15,
            cache_write_per_m: 0.0,
            long_ctx_threshold: 0,
        };
    }
    if m.contains("gemini") || m.contains("neon") || m.contains("hydrogen") {
        return ModelPricing {
            family: "Gemini Pro (2.5–4)",
            input_per_m: 1.25,
            output_per_m: 10.0,
            cache_read_per_m: 0.31,
            cache_write_per_m: 0.0,
            long_ctx_threshold: 0,
        };
    }

    match fallback_agent {
        AgentKind::Claude | AgentKind::OpenCode | AgentKind::Cursor => ModelPricing {
            family: "Claude Sonnet (default)",
            input_per_m: 3.0,
            output_per_m: 15.0,
            cache_read_per_m: 0.30,
            cache_write_per_m: 3.75,
            long_ctx_threshold: 0,
        },
        AgentKind::Codex => ModelPricing {
            family: "GPT-5 / Codex (default)",
            input_per_m: 1.25,
            output_per_m: 10.0,
            cache_read_per_m: 0.125,
            cache_write_per_m: 0.0,
            long_ctx_threshold: 0,
        },
        AgentKind::Gemini => ModelPricing {
            family: "Gemini Pro (default)",
            input_per_m: 1.25,
            output_per_m: 10.0,
            cache_read_per_m: 0.31,
            cache_write_per_m: 0.0,
            long_ctx_threshold: 0,
        },
    }
}

#[derive(Debug, Clone)]
pub struct DuplicateReadHotspot {
    pub path: String,
    pub extra_reads: usize,
    pub est_tokens: u64,
}

#[derive(Debug, Clone)]
pub struct SessionDiagnostic {
    pub session_id: String,
    pub project: String,
    pub file_path: String,
    pub agent: AgentKind,
    pub model: String,
    pub pricing_family: String,
    pub turns: usize,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cache_read_tokens: u64,
    pub cache_write_tokens: u64,
    pub thinking_tokens: u64,
    pub total_tokens: u64,
    pub thinking_share_pct: f64,
    pub cache_hit_pct: f64,
    pub estimated_cost_usd: f64,
    pub overthinking_tax_pct: f64,
    pub backtrack_count: usize,
    pub loop_detected: bool,
    pub max_loop_repeats: usize,
    pub tool_retry_loops: usize,
    pub tool_calls_count: usize,
    pub duplicate_reads_count: usize,
    pub duplicate_read_tokens: u64,
    pub duplicate_read_paths: Vec<DuplicateReadHotspot>,
    pub cache_collapse_count: usize,
    pub cache_collapse_tokens: u64,
    pub grounding_mismatches_count: usize,
    pub estimated_wasted_tokens: u64,
    pub estimated_wasted_cost_usd: f64,
    pub waste_score: f64,
    pub waste_flags: Vec<String>,
    pub recommendations: Vec<String>,
}

impl SessionDiagnostic {
    pub fn has_waste(&self) -> bool {
        self.loop_detected
            || self.tool_retry_loops > 0
            || self.duplicate_reads_count > 0
            || self.cache_collapse_count > 0
            || self.overthinking_tax_pct >= 35.0
            || self.grounding_mismatches_count > 0
    }

    pub fn to_json(&self) -> String {
        let dup_paths: Vec<String> = self
            .duplicate_read_paths
            .iter()
            .map(|d| {
                format!(
                    "{{\"path\":{},\"extra_reads\":{},\"est_tokens\":{}}}",
                    escape_json_str(&d.path),
                    d.extra_reads,
                    d.est_tokens
                )
            })
            .collect();
        let flags: Vec<String> = self
            .waste_flags
            .iter()
            .map(|f| escape_json_str(f))
            .collect();
        let recs: Vec<String> = self
            .recommendations
            .iter()
            .map(|r| escape_json_str(r))
            .collect();

        format!(
            concat!(
                "{{\"session_id\":{},\"project\":{},\"file_path\":{},\"agent\":{},\"agent_display\":{},",
                "\"model\":{},\"pricing_family\":{},\"turns\":{},",
                "\"input_tokens\":{},\"output_tokens\":{},\"cache_read_tokens\":{},\"cache_write_tokens\":{},",
                "\"thinking_tokens\":{},\"total_tokens\":{},\"thinking_share_pct\":{:.1},\"cache_hit_pct\":{:.1},",
                "\"estimated_cost_usd\":{:.4},\"overthinking_tax_pct\":{:.1},\"backtrack_count\":{},",
                "\"loop_detected\":{},\"max_loop_repeats\":{},\"tool_retry_loops\":{},\"tool_calls_count\":{},",
                "\"duplicate_reads_count\":{},\"duplicate_read_tokens\":{},\"duplicate_read_paths\":[{}],",
                "\"cache_collapse_count\":{},\"cache_collapse_tokens\":{},",
                "\"grounding_mismatches_count\":{},\"estimated_wasted_tokens\":{},\"estimated_wasted_cost_usd\":{:.4},",
                "\"has_waste\":{},\"waste_flags\":[{}],\"recommendations\":[{}]}}"
            ),
            escape_json_str(&self.session_id),
            escape_json_str(&self.project),
            escape_json_str(&self.file_path),
            escape_json_str(self.agent.as_str()),
            escape_json_str(self.agent.display_name()),
            escape_json_str(&self.model),
            escape_json_str(&self.pricing_family),
            self.turns,
            self.input_tokens,
            self.output_tokens,
            self.cache_read_tokens,
            self.cache_write_tokens,
            self.thinking_tokens,
            self.total_tokens,
            self.thinking_share_pct,
            self.cache_hit_pct,
            self.estimated_cost_usd,
            self.overthinking_tax_pct,
            self.backtrack_count,
            self.loop_detected,
            self.max_loop_repeats,
            self.tool_retry_loops,
            self.tool_calls_count,
            self.duplicate_reads_count,
            self.duplicate_read_tokens,
            dup_paths.join(","),
            self.cache_collapse_count,
            self.cache_collapse_tokens,
            self.grounding_mismatches_count,
            self.estimated_wasted_tokens,
            self.estimated_wasted_cost_usd,
            self.has_waste(),
            flags.join(","),
            recs.join(",")
        )
    }
}

#[derive(Debug, Clone)]
pub struct AgentBreakdown {
    pub agent: AgentKind,
    pub sessions: usize,
    pub total_tokens: u64,
    pub thinking_tokens: u64,
    pub cache_read_tokens: u64,
    pub estimated_cost_usd: f64,
    pub estimated_wasted_cost_usd: f64,
    pub duplicate_reads: usize,
    pub loop_sessions: usize,
    pub cache_collapse_sessions: usize,
}

#[derive(Debug, Clone)]
pub struct ScanReport {
    pub scanned_roots: Vec<String>,
    pub agent_filter: AgentFilter,
    pub sessions_scanned: usize,
    pub skipped_files: usize,
    pub total_input_tokens: u64,
    pub total_output_tokens: u64,
    pub total_cache_read_tokens: u64,
    pub total_cache_write_tokens: u64,
    pub total_thinking_tokens: u64,
    pub total_tokens: u64,
    pub avg_thinking_share_pct: f64,
    pub avg_cache_hit_pct: f64,
    pub total_estimated_cost_usd: f64,
    pub total_wasted_tokens: u64,
    pub total_wasted_cost_usd: f64,
    pub total_duplicate_reads: usize,
    pub sessions_with_cache_collapse: usize,
    pub total_cache_collapse_tokens: u64,
    pub sessions_with_loops: usize,
    pub sessions_with_grounding_mismatches: usize,
    pub sessions_with_waste: usize,
    pub by_agent: Vec<AgentBreakdown>,
    pub top_sessions: Vec<SessionDiagnostic>,
    pub duplicate_read_hotspots: Vec<DuplicateReadHotspot>,
    pub recommendations: Vec<String>,
}

impl ScanReport {
    pub fn to_json(&self) -> String {
        let roots: Vec<String> = self
            .scanned_roots
            .iter()
            .map(|r| escape_json_str(r))
            .collect();
        let agents: Vec<String> = self
            .by_agent
            .iter()
            .map(|a| {
                format!(
                    concat!(
                        "{{\"agent\":{},\"agent_display\":{},\"sessions\":{},\"total_tokens\":{},",
                        "\"thinking_tokens\":{},\"cache_read_tokens\":{},\"estimated_cost_usd\":{:.4},",
                        "\"estimated_wasted_cost_usd\":{:.4},\"duplicate_reads\":{},\"loop_sessions\":{},\"cache_collapse_sessions\":{}}}"
                    ),
                    escape_json_str(a.agent.as_str()),
                    escape_json_str(a.agent.display_name()),
                    a.sessions,
                    a.total_tokens,
                    a.thinking_tokens,
                    a.cache_read_tokens,
                    a.estimated_cost_usd,
                    a.estimated_wasted_cost_usd,
                    a.duplicate_reads,
                    a.loop_sessions,
                    a.cache_collapse_sessions
                )
            })
            .collect();
        let sessions: Vec<String> = self.top_sessions.iter().map(|s| s.to_json()).collect();
        let dup_hotspots: Vec<String> = self
            .duplicate_read_hotspots
            .iter()
            .map(|d| {
                format!(
                    "{{\"path\":{},\"extra_reads\":{},\"est_tokens\":{}}}",
                    escape_json_str(&d.path),
                    d.extra_reads,
                    d.est_tokens
                )
            })
            .collect();
        let recs: Vec<String> = self
            .recommendations
            .iter()
            .map(|r| escape_json_str(r))
            .collect();

        format!(
            concat!(
                "{{\"schema_version\":\"0.4.0\",\"scanned_roots\":[{}],\"agent_filter\":{},",
                "\"sessions_scanned\":{},\"skipped_files\":{},",
                "\"totals\":{{\"input_tokens\":{},\"output_tokens\":{},\"cache_read_tokens\":{},",
                "\"cache_write_tokens\":{},\"thinking_tokens\":{},\"total_tokens\":{},",
                "\"avg_thinking_share_pct\":{:.1},\"avg_cache_hit_pct\":{:.1},",
                "\"estimated_cost_usd\":{:.4},\"wasted_tokens\":{},\"wasted_cost_usd\":{:.4},",
                "\"duplicate_reads\":{},\"sessions_with_cache_collapse\":{},\"cache_collapse_tokens\":{},",
                "\"sessions_with_loops\":{},\"sessions_with_grounding_mismatches\":{},\"sessions_with_waste\":{}}},",
                "\"by_agent\":[{}],\"top_sessions\":[{}],\"duplicate_read_hotspots\":[{}],\"recommendations\":[{}]}}"
            ),
            roots.join(","),
            escape_json_str(self.agent_filter.as_str()),
            self.sessions_scanned,
            self.skipped_files,
            self.total_input_tokens,
            self.total_output_tokens,
            self.total_cache_read_tokens,
            self.total_cache_write_tokens,
            self.total_thinking_tokens,
            self.total_tokens,
            self.avg_thinking_share_pct,
            self.avg_cache_hit_pct,
            self.total_estimated_cost_usd,
            self.total_wasted_tokens,
            self.total_wasted_cost_usd,
            self.total_duplicate_reads,
            self.sessions_with_cache_collapse,
            self.total_cache_collapse_tokens,
            self.sessions_with_loops,
            self.sessions_with_grounding_mismatches,
            self.sessions_with_waste,
            agents.join(","),
            sessions.join(","),
            dup_hotspots.join(","),
            recs.join(",")
        )
    }
}

pub fn scan_local_sessions(options: &ScanOptions) -> Result<ScanReport, String> {
    let mut roots: Vec<PathBuf> = Vec::new();
    let explicit_dir = options.root_dir.is_some();

    if let Some(dir) = &options.root_dir {
        if !dir.exists() {
            return Err(format!("scan directory does not exist: {}", dir.display()));
        }
        if !dir.is_dir() {
            return Err(format!("scan path is not a directory: {}", dir.display()));
        }
        roots.push(dir.clone());
    } else {
        let home = resolve_home_dir().ok_or_else(|| {
            "could not determine home directory ($HOME / %USERPROFILE%); pass --dir <PATH>"
                .to_string()
        })?;
        if options.agent.matches(AgentKind::Claude) {
            let p = home.join(".claude").join("projects");
            if p.is_dir() {
                roots.push(p);
            }
        }
        if options.agent.matches(AgentKind::Codex) {
            let p = home.join(".codex").join("sessions");
            if p.is_dir() {
                roots.push(p);
            }
        }
        if options.agent.matches(AgentKind::Gemini) {
            let p = home.join(".gemini");
            if p.is_dir() {
                roots.push(p);
            }
        }
        if options.agent.matches(AgentKind::OpenCode) {
            let p1 = home
                .join(".local")
                .join("share")
                .join("opencode")
                .join("storage");
            if p1.is_dir() {
                roots.push(p1);
            }
            let p2 = home.join(".opencode");
            if p2.is_dir() {
                roots.push(p2);
            }
        }
        if options.agent.matches(AgentKind::Cursor) {
            let p = home.join(".cursor").join("projects");
            if p.is_dir() {
                roots.push(p);
            }
        }
    }

    let mut files: Vec<PathBuf> = Vec::new();
    for root in &roots {
        collect_candidate_files(root, 0, explicit_dir, &mut files);
    }
    files.sort();
    files.dedup();

    let mut sessions: Vec<SessionDiagnostic> = Vec::new();
    let mut skipped_files = 0usize;

    for file in &files {
        match inspect_session_file(file, options.agent) {
            Some(diag) => sessions.push(diag),
            None => skipped_files += 1,
        }
    }

    let root_strings: Vec<String> = roots
        .into_iter()
        .map(|p| p.to_string_lossy().into_owned())
        .collect();
    Ok(aggregate_scan_report(
        root_strings,
        options.agent,
        options.limit,
        skipped_files,
        sessions,
    ))
}

/// Inspect a single session file on disk (used by `thinkxray hook` and MCP).
pub fn inspect_session_path(path: &Path) -> Result<SessionDiagnostic, String> {
    if !path.exists() {
        return Err(format!(
            "session transcript does not exist: {}",
            path.display()
        ));
    }
    let content = fs::read_to_string(path)
        .map_err(|e| format!("failed to read '{}': {e}", path.display()))?;
    inspect_session_content(&path.to_string_lossy(), &content, AgentFilter::All).ok_or_else(|| {
        format!(
            "could not parse coding-agent session transcript: {}",
            path.display()
        )
    })
}

/// Pure in-memory multi-session scanner (zero filesystem calls — WASM-safe).
pub fn scan_in_memory_sessions(
    entries: &[(&str, &str)],
    agent: AgentFilter,
    limit: usize,
) -> ScanReport {
    let mut sessions: Vec<SessionDiagnostic> = Vec::new();
    let mut skipped_files = 0usize;
    for (name, content) in entries {
        match inspect_session_content(name, content, agent) {
            Some(diag) => sessions.push(diag),
            None => skipped_files += 1,
        }
    }
    aggregate_scan_report(
        vec!["browser://memory".to_string()],
        agent,
        limit,
        skipped_files,
        sessions,
    )
}

/// Scans either a JSON array of `[{"name":"...","content":"..."}]` or a single raw session transcript.
pub fn scan_bundle_json(
    bundle_str: &str,
    agent: AgentFilter,
    limit: usize,
) -> Result<ScanReport, String> {
    let trimmed = bundle_str.trim();
    if trimmed.is_empty() {
        return Err("empty session bundle input".to_string());
    }
    if trimmed.starts_with('[') {
        let val = parse_json(trimmed).map_err(|e| format!("invalid session bundle JSON: {e}"))?;
        let arr = val
            .as_array()
            .ok_or_else(|| "expected JSON array of {name, content} objects".to_string())?;
        let mut owned: Vec<(String, String)> = Vec::with_capacity(arr.len());
        for (idx, item) in arr.iter().enumerate() {
            let name = item
                .get_str("name")
                .map(|s| s.to_string())
                .unwrap_or_else(|| format!("session-{idx}.jsonl"));
            let content = item
                .get_str("content")
                .map(|s| s.to_string())
                .unwrap_or_else(|| to_json_string(item));
            owned.push((name, content));
        }
        let refs: Vec<(&str, &str)> = owned
            .iter()
            .map(|(n, c)| (n.as_str(), c.as_str()))
            .collect();
        return Ok(scan_in_memory_sessions(&refs, agent, limit));
    }

    let report = scan_in_memory_sessions(&[("session.jsonl", trimmed)], agent, limit);
    if report.sessions_scanned == 0 {
        return Err(
            "could not detect a Claude Code, Codex, Gemini, OpenCode, or Cursor session in input"
                .to_string(),
        );
    }
    Ok(report)
}

fn aggregate_scan_report(
    scanned_roots: Vec<String>,
    agent_filter: AgentFilter,
    limit: usize,
    skipped_files: usize,
    mut sessions: Vec<SessionDiagnostic>,
) -> ScanReport {
    let mut total_input_tokens = 0u64;
    let mut total_output_tokens = 0u64;
    let mut total_cache_read_tokens = 0u64;
    let mut total_cache_write_tokens = 0u64;
    let mut total_thinking_tokens = 0u64;
    let mut total_tokens = 0u64;
    let mut total_estimated_cost_usd = 0.0f64;
    let mut total_wasted_tokens = 0u64;
    let mut total_wasted_cost_usd = 0.0f64;
    let mut total_duplicate_reads = 0usize;
    let mut sessions_with_cache_collapse = 0usize;
    let mut total_cache_collapse_tokens = 0u64;
    let mut sessions_with_loops = 0usize;
    let mut sessions_with_grounding_mismatches = 0usize;
    let mut sessions_with_waste = 0usize;

    let mut agent_map: BTreeMap<AgentKind, AgentBreakdown> = BTreeMap::new();
    let mut global_dup_map: HashMap<String, (usize, u64)> = HashMap::new();

    for s in &sessions {
        total_input_tokens += s.input_tokens;
        total_output_tokens += s.output_tokens;
        total_cache_read_tokens += s.cache_read_tokens;
        total_cache_write_tokens += s.cache_write_tokens;
        total_thinking_tokens += s.thinking_tokens;
        total_tokens += s.total_tokens;
        total_estimated_cost_usd += s.estimated_cost_usd;
        total_wasted_tokens += s.estimated_wasted_tokens;
        total_wasted_cost_usd += s.estimated_wasted_cost_usd;
        total_duplicate_reads += s.duplicate_reads_count;
        if s.cache_collapse_count > 0 {
            sessions_with_cache_collapse += 1;
            total_cache_collapse_tokens += s.cache_collapse_tokens;
        }
        if s.loop_detected || s.tool_retry_loops > 0 {
            sessions_with_loops += 1;
        }
        if s.grounding_mismatches_count > 0 {
            sessions_with_grounding_mismatches += 1;
        }
        if s.has_waste() {
            sessions_with_waste += 1;
        }

        let entry = agent_map.entry(s.agent).or_insert(AgentBreakdown {
            agent: s.agent,
            sessions: 0,
            total_tokens: 0,
            thinking_tokens: 0,
            cache_read_tokens: 0,
            estimated_cost_usd: 0.0,
            estimated_wasted_cost_usd: 0.0,
            duplicate_reads: 0,
            loop_sessions: 0,
            cache_collapse_sessions: 0,
        });
        entry.sessions += 1;
        entry.total_tokens += s.total_tokens;
        entry.thinking_tokens += s.thinking_tokens;
        entry.cache_read_tokens += s.cache_read_tokens;
        entry.estimated_cost_usd += s.estimated_cost_usd;
        entry.estimated_wasted_cost_usd += s.estimated_wasted_cost_usd;
        entry.duplicate_reads += s.duplicate_reads_count;
        if s.loop_detected || s.tool_retry_loops > 0 {
            entry.loop_sessions += 1;
        }
        if s.cache_collapse_count > 0 {
            entry.cache_collapse_sessions += 1;
        }

        for dup in &s.duplicate_read_paths {
            let e = global_dup_map.entry(dup.path.clone()).or_insert((0, 0));
            e.0 += dup.extra_reads;
            e.1 += dup.est_tokens;
        }
    }

    let denom_think = total_output_tokens.max(total_thinking_tokens);
    let avg_thinking_share_pct = if denom_think > 0 {
        ((total_thinking_tokens as f64 / denom_think as f64) * 100.0).min(100.0)
    } else {
        0.0
    };
    let all_in = total_input_tokens + total_cache_read_tokens + total_cache_write_tokens;
    let avg_cache_hit_pct = if all_in > 0 {
        ((total_cache_read_tokens as f64 / all_in as f64) * 100.0).min(100.0)
    } else {
        0.0
    };

    sessions.sort_by(|a, b| {
        b.waste_score
            .partial_cmp(&a.waste_score)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| {
                b.estimated_cost_usd
                    .partial_cmp(&a.estimated_cost_usd)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .then_with(|| a.file_path.cmp(&b.file_path))
    });

    let sessions_scanned = sessions.len();
    let effective_limit = if limit == 0 { sessions.len() } else { limit };
    sessions.truncate(effective_limit);

    let mut duplicate_read_hotspots: Vec<DuplicateReadHotspot> = global_dup_map
        .into_iter()
        .map(|(path, (extra_reads, est_tokens))| DuplicateReadHotspot {
            path,
            extra_reads,
            est_tokens,
        })
        .collect();
    duplicate_read_hotspots.sort_by(|a, b| {
        b.extra_reads
            .cmp(&a.extra_reads)
            .then_with(|| b.est_tokens.cmp(&a.est_tokens))
            .then_with(|| a.path.cmp(&b.path))
    });
    duplicate_read_hotspots.truncate(10);

    let by_agent: Vec<AgentBreakdown> = agent_map.into_values().collect();
    let recommendations = build_aggregate_recommendations(
        sessions_scanned,
        total_wasted_tokens,
        total_wasted_cost_usd,
        total_duplicate_reads,
        sessions_with_cache_collapse,
        total_cache_collapse_tokens,
        sessions_with_loops,
        sessions_with_grounding_mismatches,
        avg_thinking_share_pct,
        avg_cache_hit_pct,
        total_input_tokens,
        &duplicate_read_hotspots,
    );

    ScanReport {
        scanned_roots,
        agent_filter,
        sessions_scanned,
        skipped_files,
        total_input_tokens,
        total_output_tokens,
        total_cache_read_tokens,
        total_cache_write_tokens,
        total_thinking_tokens,
        total_tokens,
        avg_thinking_share_pct,
        avg_cache_hit_pct,
        total_estimated_cost_usd,
        total_wasted_tokens,
        total_wasted_cost_usd,
        total_duplicate_reads,
        sessions_with_cache_collapse,
        total_cache_collapse_tokens,
        sessions_with_loops,
        sessions_with_grounding_mismatches,
        sessions_with_waste,
        by_agent,
        top_sessions: sessions,
        duplicate_read_hotspots,
        recommendations,
    }
}

#[allow(clippy::too_many_arguments)]
fn build_aggregate_recommendations(
    sessions_scanned: usize,
    total_wasted_tokens: u64,
    total_wasted_cost_usd: f64,
    total_duplicate_reads: usize,
    sessions_with_cache_collapse: usize,
    total_cache_collapse_tokens: u64,
    sessions_with_loops: usize,
    sessions_with_grounding_mismatches: usize,
    avg_thinking_share_pct: f64,
    avg_cache_hit_pct: f64,
    total_input_tokens: u64,
    hotspots: &[DuplicateReadHotspot],
) -> Vec<String> {
    let mut recs = Vec::new();
    if sessions_scanned == 0 {
        recs.push(
            "No local Claude Code (~/.claude), Codex (~/.codex), Gemini (~/.gemini), OpenCode (~/.local/share/opencode), or Cursor (~/.cursor) sessions found. Run with `--dir <PATH>` to inspect archived logs.".to_string(),
        );
        return recs;
    }

    if total_duplicate_reads > 0 {
        let top_path = hotspots
            .first()
            .map(|h| {
                format!(
                    " (worst hotspot: {} — {}x extra reads)",
                    h.path, h.extra_reads
                )
            })
            .unwrap_or_default();
        recs.push(format!(
            "Eliminate {total_duplicate_reads} blind/duplicate file read(s){top_path}: pin key file summaries in CLAUDE.md / AGENTS.md or instruct the agent to read specific line ranges once."
        ));
    }
    if sessions_with_cache_collapse > 0 {
        recs.push(format!(
            "{sessions_with_cache_collapse} session(s) suffered prompt prefix-cache collapse (~{} forced re-prefill tokens): keep system prompts, CLAUDE.md, and MCP tool schemas immutable mid-session.",
            fmt_compact_num(total_cache_collapse_tokens)
        ));
    }
    if sessions_with_loops > 0 {
        recs.push(format!(
            "{sessions_with_loops} session(s) hit reasoning or tool-retry loops: lower reasoning_effort (medium/low) for routine refactors and cap consecutive tool retries."
        ));
    }
    if sessions_with_grounding_mismatches > 0 {
        recs.push(format!(
            "{sessions_with_grounding_mismatches} session(s) reported claims contradicting observed tool outputs: add `thinkxray check --require-grounded` to verify exit codes & failure counts."
        ));
    }
    if avg_thinking_share_pct >= 65.0 {
        recs.push(format!(
            "Thinking tokens consume {avg_thinking_share_pct:.1}% of generated output: use a faster/non-thinking model or lower reasoning budget on straightforward edits."
        ));
    }
    if total_input_tokens > 50_000 && avg_cache_hit_pct < 30.0 {
        recs.push(format!(
            "Prompt cache hit rate is only {avg_cache_hit_pct:.1}%: keep system prompts and repo context prefixes stable across turns to cut input spend up to 90%."
        ));
    }
    if recs.is_empty() {
        recs.push(format!(
            "Sessions look lean: ~{total_wasted_tokens} est. wasted tokens (${total_wasted_cost_usd:.4}), no loops, cache collapses, or blind duplicate file reads detected."
        ));
    }
    recs
}

fn resolve_home_dir() -> Option<PathBuf> {
    env::var_os("HOME")
        .or_else(|| env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .filter(|p| !p.as_os_str().is_empty())
}

fn should_skip_dir(name: &str, explicit_dir: bool) -> bool {
    if matches!(name, ".git" | "node_modules" | "target" | "__pycache__") {
        return true;
    }
    if !explicit_dir && matches!(name, "skills" | ".skills" | "extensions" | "plugins") {
        return true;
    }
    false
}

fn is_ignored_non_session_file(file_name: &str) -> bool {
    matches!(
        file_name,
        "settings.json"
            | "oauth_creds.json"
            | "google_accounts.json"
            | "installation_id.json"
            | ".skills-sync-manifest.json"
            | "mcp-oauth-tokens.json"
            | "projects.json"
            | "trustedFolders.json"
            | "state.json"
            | "package.json"
            | "package-lock.json"
            | "tsconfig.json"
            | "plugin.json"
            | ".mcp.json"
            | "history.jsonl"
    )
}

fn collect_candidate_files(dir: &Path, depth: usize, explicit_dir: bool, out: &mut Vec<PathBuf>) {
    if depth > MAX_SCAN_DEPTH {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.is_dir() {
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or_default();
            if should_skip_dir(name, explicit_dir) {
                continue;
            }
            collect_candidate_files(&path, depth + 1, explicit_dir, out);
        } else if meta.is_file() {
            if meta.len() == 0 || meta.len() > MAX_SCAN_FILE_BYTES {
                continue;
            }
            let file_name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or_default();
            if is_ignored_non_session_file(file_name) {
                continue;
            }
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if matches!(ext.as_str(), "jsonl" | "json") {
                out.push(path);
            }
        }
    }
}

#[derive(Debug, Clone)]
struct ToolCallMeta {
    id: String,
    name: String,
    raw_input: Option<JsonValue>,
    args_str: String,
}

#[derive(Debug, Clone, Default)]
struct TurnUsageSample {
    input: u64,
    output: u64,
    cache_read: u64,
    cache_write: u64,
}

#[derive(Default)]
struct SessionAccumulator {
    session_id: String,
    project: String,
    model: String,
    turns: usize,
    input_tokens: u64,
    output_tokens: u64,
    cache_read_tokens: u64,
    cache_write_tokens: u64,
    reported_thinking_tokens: Option<u64>,
    billable_extra_thinking_tokens: u64,
    turn_usage: Vec<TurnUsageSample>,
    user_prompts: Vec<String>,
    reasoning_segments: Vec<ReasoningSegment>,
    answer_parts: Vec<String>,
    tool_calls: Vec<ToolCallRecord>,
    tool_results: Vec<ToolResultRecord>,
    tool_metas: Vec<ToolCallMeta>,
    tool_names: HashMap<String, String>,
    redacted_reasoning: bool,
}

fn inspect_session_file(path: &Path, filter: AgentFilter) -> Option<SessionDiagnostic> {
    let content = fs::read_to_string(path).ok()?;
    inspect_session_content(&path.to_string_lossy(), &content, filter)
}

fn parse_session_accumulator(
    name_or_path: &str,
    content: &str,
    filter: AgentFilter,
) -> Option<(AgentKind, PathBuf, SessionAccumulator)> {
    let trimmed = content.trim();
    if trimmed.is_empty() {
        return None;
    }

    let path = Path::new(name_or_path);
    let path_lower = name_or_path.to_ascii_lowercase();
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    let (agent, acc) = if ext == "json" || (trimmed.starts_with('{') && parse_json(trimmed).is_ok())
    {
        let val = parse_json(trimmed).ok()?;
        let agent = detect_json_agent(&val, &path_lower)?;
        if !filter.matches(agent) {
            return None;
        }
        let acc = match agent {
            AgentKind::Gemini => parse_gemini_json_session(&val, path)?,
            AgentKind::Codex => parse_codex_values(&[val], path)?,
            AgentKind::Claude => parse_claude_values(&[val], path)?,
            AgentKind::OpenCode => parse_opencode_json_session(&val, path)?,
            AgentKind::Cursor => parse_claude_values(&[val], path)?,
        };
        (agent, acc)
    } else {
        let mut values = Vec::new();
        for line in trimmed.lines() {
            let lt = line.trim();
            if lt.is_empty() {
                continue;
            }
            if let Ok(v) = parse_json(lt) {
                values.push(v);
            }
        }
        if values.is_empty() {
            return None;
        }
        let agent = detect_jsonl_agent(&values, &path_lower)?;
        if !filter.matches(agent) {
            return None;
        }
        let acc = match agent {
            AgentKind::Claude | AgentKind::Cursor => parse_claude_values(&values, path)?,
            AgentKind::Codex => parse_codex_values(&values, path)?,
            AgentKind::Gemini => parse_gemini_jsonl_values(&values, path)?,
            AgentKind::OpenCode => parse_opencode_jsonl_values(&values, path)?,
        };
        (agent, acc)
    };
    Some((agent, path.to_path_buf(), acc))
}

fn inspect_session_content(
    name_or_path: &str,
    content: &str,
    filter: AgentFilter,
) -> Option<SessionDiagnostic> {
    let (agent, path, acc) = parse_session_accumulator(name_or_path, content, filter)?;
    finalize_session(agent, &path, acc)
}

/// Inspect a single session file on disk and return reconstructed turn/tool/grounding JSON for `thinkxray ui`.
pub fn inspect_session_detail_json(path: &Path) -> Result<String, String> {
    if !path.exists() {
        return Err(format!(
            "session transcript does not exist: {}",
            path.display()
        ));
    }
    let content = fs::read_to_string(path)
        .map_err(|e| format!("failed to read '{}': {e}", path.display()))?;
    inspect_session_detail_from_str(&path.to_string_lossy(), &content).ok_or_else(|| {
        format!(
            "could not parse coding-agent session transcript: {}",
            path.display()
        )
    })
}

/// Inspect an in-memory session transcript and return reconstructed turn/tool/grounding JSON (WASM-safe).
pub fn inspect_session_detail_from_str(name_or_path: &str, content: &str) -> Option<String> {
    let (agent, path, acc) = parse_session_accumulator(name_or_path, content, AgentFilter::All)?;
    let tool_metas = acc.tool_metas.clone();
    let tool_calls = acc.tool_calls.clone();
    let tool_results = acc.tool_results.clone();
    let reasoning_segments = acc.reasoning_segments.clone();
    let user_prompts = acc.user_prompts.clone();
    let turn_usage = acc.turn_usage.clone();
    let diag = finalize_session(agent, &path, acc)?;

    let mut result_by_id: HashMap<&str, &ToolResultRecord> = HashMap::new();
    for tr in &tool_results {
        if !tr.tool_use_id.is_empty() {
            result_by_id.insert(tr.tool_use_id.as_str(), tr);
        }
    }

    let dup_indices = find_duplicate_tool_indices(&tool_metas);

    let tool_events_json: Vec<String> = tool_calls
        .iter()
        .enumerate()
        .map(|(idx, tc)| {
            let is_dup = dup_indices.get(idx).copied().unwrap_or(false);
            let tr = result_by_id.get(tc.id.as_str()).copied();
            let is_err = tr.map(|r| r.is_error).unwrap_or(false);
            let out_excerpt = tr.map(|r| clip_excerpt(&r.content, 180)).unwrap_or_default();
            let file_path = tool_metas
                .get(idx)
                .and_then(|m| extract_path_field(m.raw_input.as_ref()))
                .unwrap_or_default();
            format!(
                "{{\"turn\":{},\"name\":{},\"file_path\":{},\"input_excerpt\":{},\"output_excerpt\":{},\"is_duplicate\":{},\"is_error\":{}}}",
                tc.turn,
                escape_json_str(&tc.name),
                escape_json_str(&file_path),
                escape_json_str(&tc.input_excerpt),
                escape_json_str(&out_excerpt),
                is_dup,
                is_err
            )
        })
        .collect();

    let steps_json: Vec<String> = reasoning_segments
        .iter()
        .map(|seg| {
            format!(
                "{{\"turn\":{},\"redacted\":{},\"excerpt\":{}}}",
                seg.turn,
                seg.redacted,
                escape_json_str(&clip_excerpt(&seg.text, 220))
            )
        })
        .collect();

    let prompts_json: Vec<String> = user_prompts
        .iter()
        .take(6)
        .map(|p| escape_json_str(&clip_excerpt(p, 200)))
        .collect();

    let cache_series_json: Vec<String> = turn_usage
        .iter()
        .enumerate()
        .map(|(idx, u)| {
            format!(
                "{{\"turn\":{},\"input\":{},\"output\":{},\"cache_read\":{},\"cache_write\":{}}}",
                idx + 1,
                u.input,
                u.output,
                u.cache_read,
                u.cache_write
            )
        })
        .collect();

    Some(format!(
        "{{\"session\":{},\"prompts\":[{}],\"tool_events\":[{}],\"reasoning_steps\":[{}],\"turn_usage\":[{}]}}",
        diag.to_json(),
        prompts_json.join(","),
        tool_events_json.join(","),
        steps_json.join(","),
        cache_series_json.join(",")
    ))
}

fn detect_jsonl_agent(values: &[JsonValue], path_lower: &str) -> Option<AgentKind> {
    let mut claude_score = 0usize;
    let mut codex_score = 0usize;
    let mut gemini_score = 0usize;
    let mut opencode_score = 0usize;
    let mut cursor_score = 0usize;

    if path_lower.contains(".claude") {
        claude_score += 2;
    }
    if path_lower.contains(".codex") {
        codex_score += 2;
    }
    if path_lower.contains(".gemini") || path_lower.contains("jetski") {
        gemini_score += 2;
    }
    if path_lower.contains("opencode") {
        opencode_score += 4;
    }
    if path_lower.contains(".cursor") || path_lower.contains("agent-transcripts") {
        cursor_score += 5;
    }

    for v in values.iter().take(40) {
        let typ = v.get_str("type").unwrap_or("");
        if matches!(
            typ,
            "session_meta"
                | "turn_context"
                | "event_msg"
                | "response_item"
                | "token_count"
                | "function_call"
                | "function_call_output"
                | "reasoning"
        ) {
            codex_score += 3;
        }
        if matches!(typ, "step_finish" | "step-finish" | "tool_use")
            && (v.get("part").is_some() || v.get("sessionID").is_some())
        {
            opencode_score += 4;
        }
        if v.get_str("providerID").is_some() || v.get_str("modelID").is_some() {
            opencode_score += 3;
        }
        if matches!(typ, "assistant" | "user" | "tool_result") && v.get("message").is_some() {
            if cursor_score > 0 {
                cursor_score += 2;
            } else {
                claude_score += 3;
            }
        }
        if let Some(msg) = v.get("message") {
            if msg.get("usage").is_some() {
                claude_score += 2;
            }
        }
        if v.get("usageMetadata").is_some()
            || v.get("candidates").is_some()
            || v.get("thoughts").is_some()
            || v.get("thoughtsTokenCount").is_some()
            || v.get("promptTokenCount").is_some()
            || v.get_str("agent") == Some("gemini")
            || v.get_str("type") == Some("gemini")
        {
            gemini_score += 3;
        }
        if let Some(model) = v
            .get_str("model")
            .or_else(|| v.get("message").and_then(|m| m.get_str("model")))
            .or_else(|| v.get("payload").and_then(|p| p.get_str("model")))
            .or_else(|| v.get_str("modelID"))
        {
            let ml = model.to_ascii_lowercase();
            if ml.contains("claude") && cursor_score == 0 && opencode_score == 0 {
                claude_score += 3;
            } else if ml.contains("codex")
                || ml.contains("gpt-")
                || ml.starts_with("o3")
                || ml.starts_with("o4")
            {
                codex_score += 3;
            } else if ml.contains("gemini") {
                gemini_score += 3;
            }
        }
    }

    let best = [
        (AgentKind::Claude, claude_score),
        (AgentKind::Codex, codex_score),
        (AgentKind::Gemini, gemini_score),
        (AgentKind::OpenCode, opencode_score),
        (AgentKind::Cursor, cursor_score),
    ]
    .into_iter()
    .max_by_key(|(_, s)| *s)?;

    if best.1 > 0 {
        Some(best.0)
    } else {
        None
    }
}

fn detect_json_agent(val: &JsonValue, path_lower: &str) -> Option<AgentKind> {
    if path_lower.contains(".cursor") || path_lower.contains("agent-transcripts") {
        return Some(AgentKind::Cursor);
    }
    if path_lower.contains("opencode")
        || val.get("providerID").is_some()
        || val.get("modelID").is_some()
        || val.get("info").and_then(|i| i.get("modelID")).is_some()
    {
        return Some(AgentKind::OpenCode);
    }
    if val.get("candidates").is_some()
        || val.get("usageMetadata").is_some()
        || val.get("projectHash").is_some()
    {
        return Some(AgentKind::Gemini);
    }
    if let Some(msgs) = val.get("messages").and_then(|m| m.as_array()) {
        let has_opencode = msgs.iter().any(|m| {
            m.get("info").and_then(|i| i.get("modelID")).is_some() || m.get_str("modelID").is_some()
        });
        if has_opencode {
            return Some(AgentKind::OpenCode);
        }
        let has_gemini = msgs.iter().any(|m| {
            m.get_str("type") == Some("gemini")
                || m.get("thoughts").is_some()
                || m.get("tokens").is_some()
                || m.get_str("model")
                    .map(|s| s.to_ascii_lowercase().contains("gemini"))
                    .unwrap_or(false)
        });
        if has_gemini || path_lower.contains(".gemini") || path_lower.contains("gemini") {
            return Some(AgentKind::Gemini);
        }
    }
    if let Some(contents) = val
        .get("contents")
        .or_else(|| val.get("events"))
        .or_else(|| val.get("history"))
        .and_then(|v| v.as_array())
    {
        if !contents.is_empty() && (path_lower.contains("gemini") || val.get("usage").is_some()) {
            return Some(AgentKind::Gemini);
        }
    }
    if val.get("output").and_then(|v| v.as_array()).is_some()
        && (path_lower.contains("codex")
            || val.get_str("object") == Some("response")
            || val.get("usage").is_some())
    {
        return Some(AgentKind::Codex);
    }
    if path_lower.contains("gemini")
        && (val.get("messages").is_some() || val.get("turns").is_some())
    {
        return Some(AgentKind::Gemini);
    }
    if val.get("message").is_some()
        && (path_lower.contains(".claude")
            || matches!(
                val.get_str("type"),
                Some("assistant" | "user" | "tool_result")
            ))
    {
        return Some(AgentKind::Claude);
    }
    None
}

fn default_session_id(path: &Path) -> String {
    path.file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("session")
        .to_string()
}

fn project_from_path_or_cwd(cwd: Option<&str>, path: &Path) -> String {
    if let Some(c) = cwd {
        let trimmed = c.trim().trim_end_matches('/');
        if !trimmed.is_empty() {
            if let Some(base) = Path::new(trimmed).file_name().and_then(|n| n.to_str()) {
                return base.to_string();
            }
        }
    }
    path.parent()
        .and_then(|p| p.file_name())
        .and_then(|n| n.to_str())
        .unwrap_or("local")
        .to_string()
}

fn parse_claude_values(values: &[JsonValue], path: &Path) -> Option<SessionAccumulator> {
    let mut acc = SessionAccumulator {
        session_id: default_session_id(path),
        project: project_from_path_or_cwd(None, path),
        ..Default::default()
    };

    // Deduplicate streaming chunks sharing the same non-empty message.id by keeping the highest usage per message.id
    #[derive(Clone, Default)]
    struct MsgUsage {
        input: u64,
        output: u64,
        cache_read: u64,
        cache_write: u64,
    }
    let mut usage_by_msg_id: BTreeMap<String, MsgUsage> = BTreeMap::new();
    let mut msg_order: Vec<String> = Vec::new();
    let mut unkeyed_usage = MsgUsage::default();
    let mut unkeyed_turns: Vec<TurnUsageSample> = Vec::new();

    for v in values {
        if let Some(sid) = v.get_str("sessionId") {
            if !sid.is_empty() {
                acc.session_id = sid.to_string();
            }
        }
        if let Some(cwd) = v.get_str("cwd") {
            acc.project = project_from_path_or_cwd(Some(cwd), path);
        }

        let entry_type = v.get_str("type").unwrap_or("");
        if matches!(
            entry_type,
            "system" | "progress" | "summary" | "file-history-snapshot"
        ) {
            continue;
        }

        let msg = v.get("message").unwrap_or(v);
        if let Some(model) = msg.get_str("model").or_else(|| v.get_str("model")) {
            if !model.is_empty() && model != "<synthetic>" {
                acc.model = model.to_string();
            }
        }

        if let Some(usage) = msg.get("usage").or_else(|| v.get("usage")) {
            let inp = usage.get_u64("input_tokens").unwrap_or(0);
            let out = usage.get_u64("output_tokens").unwrap_or(0);
            let cr = usage.get_u64("cache_read_input_tokens").unwrap_or(0);
            let cw = usage
                .get_u64("cache_creation_input_tokens")
                .unwrap_or_else(|| {
                    usage
                        .get("cache_creation")
                        .map(|cc| {
                            let e5 = cc.get_u64("ephemeral_5m_input_tokens").unwrap_or(0);
                            let e1 = cc.get_u64("ephemeral_1h_input_tokens").unwrap_or(0);
                            e5 + e1
                        })
                        .unwrap_or(0)
                });
            if let Some(mid) = msg.get_str("id").filter(|s| !s.is_empty()) {
                if !usage_by_msg_id.contains_key(mid) {
                    msg_order.push(mid.to_string());
                }
                let entry = usage_by_msg_id.entry(mid.to_string()).or_default();
                entry.input = entry.input.max(inp);
                entry.output = entry.output.max(out);
                entry.cache_read = entry.cache_read.max(cr);
                entry.cache_write = entry.cache_write.max(cw);
            } else {
                unkeyed_usage.input += inp;
                unkeyed_usage.output += out;
                unkeyed_usage.cache_read += cr;
                unkeyed_usage.cache_write += cw;
                unkeyed_turns.push(TurnUsageSample {
                    input: inp,
                    output: out,
                    cache_read: cr,
                    cache_write: cw,
                });
            }
        }

        let role = msg.get_str("role").unwrap_or(if entry_type == "user" {
            "user"
        } else {
            "assistant"
        });

        if entry_type == "tool_result" {
            ingest_claude_blocks(&mut acc, "user", std::slice::from_ref(v));
            continue;
        }

        match msg.get("content") {
            Some(JsonValue::String(txt)) => {
                let t = txt.trim();
                if !t.is_empty() {
                    if role == "user" {
                        acc.user_prompts.push(t.to_string());
                    } else {
                        acc.answer_parts.push(t.to_string());
                    }
                }
            }
            Some(JsonValue::Array(blocks)) => {
                ingest_claude_blocks(&mut acc, role, blocks);
            }
            _ => {}
        }
    }

    acc.input_tokens = unkeyed_usage.input;
    acc.output_tokens = unkeyed_usage.output;
    acc.cache_read_tokens = unkeyed_usage.cache_read;
    acc.cache_write_tokens = unkeyed_usage.cache_write;
    for mid in &msg_order {
        if let Some(u) = usage_by_msg_id.get(mid) {
            acc.input_tokens += u.input;
            acc.output_tokens += u.output;
            acc.cache_read_tokens += u.cache_read;
            acc.cache_write_tokens += u.cache_write;
            acc.turn_usage.push(TurnUsageSample {
                input: u.input,
                output: u.output,
                cache_read: u.cache_read,
                cache_write: u.cache_write,
            });
        }
    }
    acc.turn_usage.extend(unkeyed_turns);

    if acc.turns == 0
        && acc.input_tokens == 0
        && acc.output_tokens == 0
        && acc.cache_read_tokens == 0
        && acc.tool_calls.is_empty()
        && acc.reasoning_segments.is_empty()
        && acc.answer_parts.is_empty()
    {
        return None;
    }

    if acc.model.is_empty() {
        acc.model = "claude-sonnet-4-5".to_string();
    }
    Some(acc)
}

fn ingest_claude_blocks(acc: &mut SessionAccumulator, role: &str, blocks: &[JsonValue]) {
    if role == "assistant" {
        acc.turns += 1;
    }
    let current_turn = acc.turns.max(1);

    for block in blocks {
        let typ = block.get_str("type").unwrap_or("");
        match typ {
            "thinking" => {
                if let Some(th) = block.get_str("thinking").or_else(|| block.get_str("text")) {
                    let t = th.trim();
                    if !t.is_empty() {
                        acc.reasoning_segments.push(ReasoningSegment {
                            turn: current_turn,
                            text: t.to_string(),
                            redacted: false,
                        });
                    }
                }
            }
            "redacted_thinking" => {
                acc.redacted_reasoning = true;
                acc.reasoning_segments.push(ReasoningSegment {
                    turn: current_turn,
                    text: "[Redacted thinking block]".to_string(),
                    redacted: true,
                });
            }
            "tool_use" => {
                let id = block.get_str("id").unwrap_or("").to_string();
                let name = block.get_str("name").unwrap_or("tool").to_string();
                let raw_input = block.get("input").cloned();
                let args_str = raw_input.as_ref().map(to_json_string).unwrap_or_default();
                if !id.is_empty() {
                    acc.tool_names.insert(id.clone(), name.clone());
                }
                acc.tool_calls.push(ToolCallRecord {
                    turn: current_turn,
                    id: id.clone(),
                    name: name.clone(),
                    input_excerpt: clip_excerpt(&args_str, 160),
                });
                acc.tool_metas.push(ToolCallMeta {
                    id,
                    name,
                    raw_input,
                    args_str,
                });
            }
            "tool_result" => {
                let id = block.get_str("tool_use_id").unwrap_or("").to_string();
                let tool_name = acc
                    .tool_names
                    .get(&id)
                    .cloned()
                    .unwrap_or_else(|| "tool".to_string());
                let text = extract_json_text(block.get("content"));
                let is_error = block.get_bool("is_error").unwrap_or(false);
                acc.tool_results.push(ToolResultRecord {
                    turn: current_turn,
                    tool_use_id: id,
                    tool_name,
                    content: text,
                    is_error,
                });
            }
            "text" => {
                if let Some(txt) = block.get_str("text") {
                    let t = txt.trim();
                    if !t.is_empty() {
                        if role == "user" {
                            acc.user_prompts.push(t.to_string());
                        } else {
                            acc.answer_parts.push(t.to_string());
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

fn parse_codex_values(values: &[JsonValue], path: &Path) -> Option<SessionAccumulator> {
    let mut acc = SessionAccumulator {
        session_id: default_session_id(path),
        project: project_from_path_or_cwd(None, path),
        ..Default::default()
    };

    // Codex total_token_usage is cumulative; last_token_usage / direct token_count are deltas.
    let mut max_cum_input = 0u64;
    let mut max_cum_cached = 0u64;
    let mut max_cum_output = 0u64;
    let mut max_cum_reasoning = 0u64;
    let mut has_cum_usage = false;

    let mut delta_input = 0u64;
    let mut delta_cached = 0u64;
    let mut delta_output = 0u64;
    let mut delta_reasoning = 0u64;

    for v in values {
        let typ = v.get_str("type").unwrap_or("");
        match typ {
            "session_meta" => {
                let p = v.get("payload").unwrap_or(v);
                if let Some(id) = p.get_str("id") {
                    if !id.is_empty() {
                        acc.session_id = id.to_string();
                    }
                }
                if let Some(cwd) = p.get_str("cwd") {
                    acc.project = project_from_path_or_cwd(Some(cwd), path);
                }
                if let Some(m) = p.get_str("model") {
                    if !m.is_empty() {
                        acc.model = m.to_string();
                    }
                }
            }
            "turn_context" => {
                let p = v.get("payload").unwrap_or(v);
                if let Some(m) = p.get_str("model") {
                    if !m.is_empty() {
                        acc.model = m.to_string();
                    }
                }
                if let Some(cwd) = p.get_str("cwd") {
                    acc.project = project_from_path_or_cwd(Some(cwd), path);
                }
            }
            "event_msg" => {
                let p = v.get("payload").unwrap_or(v);
                let ptype = p.get_str("type").unwrap_or("");
                match ptype {
                    "token_count" => {
                        if let Some(last_u) = p.get("info").and_then(|i| i.get("last_token_usage"))
                        {
                            let l_inp = last_u.get_u64("input_tokens").unwrap_or(0);
                            let l_cached = last_u
                                .get_u64("cached_input_tokens")
                                .or_else(|| last_u.get_u64("cache_read_input_tokens"))
                                .unwrap_or(0);
                            let l_out = last_u.get_u64("output_tokens").unwrap_or(0);
                            acc.turn_usage.push(TurnUsageSample {
                                input: l_inp.saturating_sub(l_cached),
                                output: l_out,
                                cache_read: l_cached,
                                cache_write: 0,
                            });
                        }
                        if let Some(total_u) =
                            p.get("info").and_then(|i| i.get("total_token_usage"))
                        {
                            has_cum_usage = true;
                            let inp = total_u.get_u64("input_tokens").unwrap_or(0);
                            let cached = total_u.get_u64("cached_input_tokens").unwrap_or(0);
                            let out = total_u.get_u64("output_tokens").unwrap_or(0);
                            let reas = total_u.get_u64("reasoning_output_tokens").unwrap_or(0);
                            if p.get("info")
                                .and_then(|i| i.get("last_token_usage"))
                                .is_none()
                                && (inp > max_cum_input || out > max_cum_output)
                            {
                                let d_in = inp.saturating_sub(max_cum_input);
                                let d_ca = cached.saturating_sub(max_cum_cached);
                                let d_out = out.saturating_sub(max_cum_output);
                                acc.turn_usage.push(TurnUsageSample {
                                    input: d_in.saturating_sub(d_ca),
                                    output: d_out,
                                    cache_read: d_ca,
                                    cache_write: 0,
                                });
                            }
                            max_cum_input = max_cum_input.max(inp);
                            max_cum_cached = max_cum_cached.max(cached);
                            max_cum_output = max_cum_output.max(out);
                            max_cum_reasoning = max_cum_reasoning.max(reas);
                        } else if let Some(last_u) = p
                            .get("info")
                            .and_then(|i| i.get("last_token_usage"))
                            .or_else(|| p.get("token_usage"))
                            .or_else(|| p.get("usage"))
                        {
                            let inp = last_u.get_u64("input_tokens").unwrap_or(0);
                            let cached = last_u
                                .get_u64("cached_input_tokens")
                                .or_else(|| last_u.get_u64("cache_read_input_tokens"))
                                .unwrap_or(0);
                            let out = last_u.get_u64("output_tokens").unwrap_or(0);
                            let reas = last_u
                                .get_u64("reasoning_output_tokens")
                                .or_else(|| last_u.get_u64("reasoning_tokens"))
                                .unwrap_or(0);
                            delta_input += inp;
                            delta_cached += cached;
                            delta_output += out;
                            delta_reasoning += reas;
                            if p.get("info")
                                .and_then(|i| i.get("last_token_usage"))
                                .is_none()
                            {
                                acc.turn_usage.push(TurnUsageSample {
                                    input: inp.saturating_sub(cached),
                                    output: out,
                                    cache_read: cached,
                                    cache_write: 0,
                                });
                            }
                        }
                    }
                    "agent_reasoning" => {
                        if let Some(txt) = p.get_str("text") {
                            let t = txt.trim();
                            if !t.is_empty() {
                                acc.turns += 1;
                                acc.reasoning_segments.push(ReasoningSegment {
                                    turn: acc.turns.max(1),
                                    text: t.to_string(),
                                    redacted: false,
                                });
                            }
                        }
                    }
                    "user_message" => {
                        if let Some(txt) = p.get_str("message").or_else(|| p.get_str("text")) {
                            if !txt.trim().is_empty() {
                                acc.user_prompts.push(txt.trim().to_string());
                            }
                        }
                    }
                    "agent_message" => {
                        if let Some(txt) = p.get_str("message").or_else(|| p.get_str("text")) {
                            if !txt.trim().is_empty() {
                                acc.turns += 1;
                                acc.answer_parts.push(txt.trim().to_string());
                            }
                        }
                    }
                    _ => {}
                }
            }
            "response_item" => {
                let item = v.get("payload").unwrap_or(v);
                ingest_codex_response_item(&mut acc, item);
            }
            "token_count" => {
                if let Some(total_u) = v.get("info").and_then(|i| i.get("total_token_usage")) {
                    has_cum_usage = true;
                    let inp = total_u.get_u64("input_tokens").unwrap_or(0);
                    let cached = total_u.get_u64("cached_input_tokens").unwrap_or(0);
                    let out = total_u.get_u64("output_tokens").unwrap_or(0);
                    let reas = total_u.get_u64("reasoning_output_tokens").unwrap_or(0);
                    if inp > max_cum_input || out > max_cum_output {
                        let d_in = inp.saturating_sub(max_cum_input);
                        let d_ca = cached.saturating_sub(max_cum_cached);
                        let d_out = out.saturating_sub(max_cum_output);
                        acc.turn_usage.push(TurnUsageSample {
                            input: d_in.saturating_sub(d_ca),
                            output: d_out,
                            cache_read: d_ca,
                            cache_write: 0,
                        });
                    }
                    max_cum_input = max_cum_input.max(inp);
                    max_cum_cached = max_cum_cached.max(cached);
                    max_cum_output = max_cum_output.max(out);
                    max_cum_reasoning = max_cum_reasoning.max(reas);
                } else {
                    let src = v
                        .get("info")
                        .and_then(|i| i.get("last_token_usage"))
                        .or_else(|| v.get("usage"))
                        .unwrap_or(v);
                    let inp = src.get_u64("input_tokens").unwrap_or(0);
                    let cached = src
                        .get_u64("cached_input_tokens")
                        .or_else(|| src.get_u64("cache_read_input_tokens"))
                        .unwrap_or(0);
                    let out = src.get_u64("output_tokens").unwrap_or(0);
                    let reas = src
                        .get_u64("reasoning_output_tokens")
                        .or_else(|| src.get_u64("reasoning_tokens"))
                        .unwrap_or(0);
                    delta_input += inp;
                    delta_cached += cached;
                    delta_output += out;
                    delta_reasoning += reas;
                    acc.turn_usage.push(TurnUsageSample {
                        input: inp.saturating_sub(cached),
                        output: out,
                        cache_read: cached,
                        cache_write: 0,
                    });
                }
                if let Some(m) = v.get_str("model") {
                    if !m.is_empty() {
                        acc.model = m.to_string();
                    }
                }
            }
            "reasoning"
            | "function_call"
            | "function_call_output"
            | "custom_tool_call"
            | "custom_tool_call_output"
            | "message" => {
                ingest_codex_response_item(&mut acc, v);
            }
            _ => {
                // Support single-object Responses API shape if passed
                if let Some(output) = v.get("output").and_then(|o| o.as_array()) {
                    if let Some(m) = v.get_str("model") {
                        acc.model = m.to_string();
                    }
                    for item in output {
                        ingest_codex_response_item(&mut acc, item);
                    }
                    if let Some(u) = v.get("usage") {
                        let inp = u.get_u64("input_tokens").unwrap_or(0);
                        let cached = u
                            .get("input_tokens_details")
                            .and_then(|d| d.get_u64("cached_tokens"))
                            .unwrap_or(0);
                        let out = u.get_u64("output_tokens").unwrap_or(0);
                        let reas = u
                            .get("output_tokens_details")
                            .and_then(|d| d.get_u64("reasoning_tokens"))
                            .unwrap_or(0);
                        delta_input += inp;
                        delta_cached += cached;
                        delta_output += out;
                        delta_reasoning += reas;
                        acc.turn_usage.push(TurnUsageSample {
                            input: inp.saturating_sub(cached),
                            output: out,
                            cache_read: cached,
                            cache_write: 0,
                        });
                    }
                }
            }
        }
    }

    let (raw_in, cached, out, reas) = if has_cum_usage {
        (
            max_cum_input,
            max_cum_cached,
            max_cum_output,
            max_cum_reasoning,
        )
    } else {
        (delta_input, delta_cached, delta_output, delta_reasoning)
    };

    // In OpenAI/Codex token accounting, input_tokens includes cached_input_tokens
    acc.input_tokens = raw_in.saturating_sub(cached);
    acc.cache_read_tokens = cached;
    acc.output_tokens = out;
    if reas > 0 {
        acc.reported_thinking_tokens = Some(reas);
    }

    if acc.turns == 0
        && acc.input_tokens == 0
        && acc.output_tokens == 0
        && acc.cache_read_tokens == 0
        && acc.tool_calls.is_empty()
        && acc.reasoning_segments.is_empty()
        && acc.answer_parts.is_empty()
    {
        return None;
    }

    if acc.model.is_empty() {
        acc.model = "gpt-5-codex".to_string();
    }
    Some(acc)
}

fn ingest_codex_response_item(acc: &mut SessionAccumulator, item: &JsonValue) {
    let typ = item.get_str("type").unwrap_or("");
    match typ {
        "reasoning" => {
            acc.turns += 1;
            let turn = acc.turns.max(1);
            let mut found = false;
            if let Some(summary) = item.get("summary").and_then(|v| v.as_array()) {
                for s in summary {
                    if let Some(txt) = s.get_str("text").or_else(|| s.as_str()) {
                        let t = txt.trim();
                        if !t.is_empty() {
                            found = true;
                            acc.reasoning_segments.push(ReasoningSegment {
                                turn,
                                text: t.to_string(),
                                redacted: false,
                            });
                        }
                    }
                }
            }
            if let Some(content) = item.get("content").and_then(|v| v.as_array()) {
                for c in content {
                    if let Some(txt) = c.get_str("text").or_else(|| c.as_str()) {
                        let t = txt.trim();
                        if !t.is_empty() {
                            found = true;
                            acc.reasoning_segments.push(ReasoningSegment {
                                turn,
                                text: t.to_string(),
                                redacted: false,
                            });
                        }
                    }
                }
            } else if let Some(txt) = item.get_str("text").or_else(|| item.get_str("reasoning")) {
                let t = txt.trim();
                if !t.is_empty() {
                    found = true;
                    acc.reasoning_segments.push(ReasoningSegment {
                        turn,
                        text: t.to_string(),
                        redacted: false,
                    });
                }
            }
            if !found && item.get("encrypted_content").is_some() {
                acc.redacted_reasoning = true;
                acc.reasoning_segments.push(ReasoningSegment {
                    turn,
                    text: "[Encrypted / redacted reasoning tokens]".to_string(),
                    redacted: true,
                });
            }
        }
        "function_call" | "custom_tool_call" | "tool_call" => {
            acc.turns += 1;
            let turn = acc.turns.max(1);
            let id = item
                .get_str("call_id")
                .or_else(|| item.get_str("id"))
                .unwrap_or("")
                .to_string();
            let name = item.get_str("name").unwrap_or("function").to_string();
            let raw_input_val = item.get("arguments").or_else(|| item.get("input")).cloned();
            let args_str = match &raw_input_val {
                Some(JsonValue::String(s)) => s.clone(),
                Some(other) => to_json_string(other),
                None => String::new(),
            };
            let parsed_input = match &raw_input_val {
                Some(JsonValue::String(s)) => parse_json(s).ok(),
                Some(obj @ JsonValue::Object(_)) => Some(obj.clone()),
                _ => None,
            };
            if !id.is_empty() {
                acc.tool_names.insert(id.clone(), name.clone());
            }
            acc.tool_calls.push(ToolCallRecord {
                turn,
                id: id.clone(),
                name: name.clone(),
                input_excerpt: clip_excerpt(&args_str, 160),
            });
            acc.tool_metas.push(ToolCallMeta {
                id,
                name,
                raw_input: parsed_input,
                args_str,
            });
        }
        "function_call_output" | "custom_tool_call_output" | "tool_result" => {
            let turn = acc.turns.max(1);
            let id = item
                .get_str("call_id")
                .or_else(|| item.get_str("tool_use_id"))
                .unwrap_or("")
                .to_string();
            let tool_name = acc
                .tool_names
                .get(&id)
                .cloned()
                .unwrap_or_else(|| "function".to_string());
            let out_str = extract_json_text(item.get("output").or_else(|| item.get("content")));
            let is_err = item.get_bool("is_error").unwrap_or(false)
                || out_str.contains("exit code 1")
                || out_str.contains("Process exited with code 1");
            acc.tool_results.push(ToolResultRecord {
                turn,
                tool_use_id: id,
                tool_name,
                content: out_str,
                is_error: is_err,
            });
        }
        "message" => {
            let role = item.get_str("role").unwrap_or("assistant");
            let text = extract_json_text(item.get("content"));
            let t = text.trim();
            if !t.is_empty() {
                if role == "user" {
                    acc.user_prompts.push(t.to_string());
                } else {
                    acc.turns += 1;
                    acc.answer_parts.push(t.to_string());
                }
            }
        }
        _ => {}
    }
}

fn parse_gemini_json_session(val: &JsonValue, path: &Path) -> Option<SessionAccumulator> {
    let mut acc = SessionAccumulator {
        session_id: val
            .get_str("sessionId")
            .or_else(|| val.get_str("id"))
            .map(|s| s.to_string())
            .unwrap_or_else(|| default_session_id(path)),
        project: project_from_path_or_cwd(val.get_str("cwd"), path),
        ..Default::default()
    };
    if let Some(m) = val.get_str("model").or_else(|| val.get_str("modelVersion")) {
        acc.model = m.to_string();
    }

    let mut total_thoughts = 0u64;
    let mut separate_thoughts_for_cost = 0u64;

    if let Some(messages) = val.get("messages").and_then(|v| v.as_array()) {
        for msg in messages {
            ingest_gemini_message(
                &mut acc,
                msg,
                &mut total_thoughts,
                &mut separate_thoughts_for_cost,
            );
        }
    } else if let Some(contents) = val
        .get("contents")
        .or_else(|| val.get("history"))
        .or_else(|| val.get("events"))
        .and_then(|v| v.as_array())
    {
        for item in contents {
            ingest_gemini_message(
                &mut acc,
                item,
                &mut total_thoughts,
                &mut separate_thoughts_for_cost,
            );
        }
    }

    if let Some(candidates) = val.get("candidates").and_then(|v| v.as_array()) {
        for cand in candidates {
            if let Some(content) = cand.get("content") {
                ingest_gemini_message(
                    &mut acc,
                    content,
                    &mut total_thoughts,
                    &mut separate_thoughts_for_cost,
                );
            }
        }
    }

    if let Some(um) = val.get("usageMetadata").or_else(|| val.get("usage")) {
        let prompt = um
            .get_u64("promptTokenCount")
            .or_else(|| um.get_u64("input_tokens"))
            .unwrap_or(0);
        let cached = um
            .get_u64("cachedContentTokenCount")
            .or_else(|| um.get_u64("cache_read_input_tokens"))
            .unwrap_or(0);
        let out = um
            .get_u64("candidatesTokenCount")
            .or_else(|| um.get_u64("output_tokens"))
            .unwrap_or(0);
        let thoughts = um
            .get_u64("thoughtsTokenCount")
            .or_else(|| um.get_u64("reasoning_tokens"))
            .unwrap_or(0);
        acc.input_tokens += prompt.saturating_sub(cached);
        acc.cache_read_tokens += cached;
        acc.output_tokens += out;
        total_thoughts += thoughts;
        separate_thoughts_for_cost += thoughts;
    }

    if total_thoughts > 0 {
        acc.reported_thinking_tokens = Some(total_thoughts);
    }
    acc.billable_extra_thinking_tokens = separate_thoughts_for_cost;

    if acc.turns == 0
        && acc.input_tokens == 0
        && acc.output_tokens == 0
        && acc.cache_read_tokens == 0
        && acc.tool_calls.is_empty()
        && acc.reasoning_segments.is_empty()
        && acc.answer_parts.is_empty()
    {
        return None;
    }
    if acc.model.is_empty() {
        acc.model = "gemini-2.5-pro".to_string();
    }
    Some(acc)
}

fn parse_gemini_jsonl_values(values: &[JsonValue], path: &Path) -> Option<SessionAccumulator> {
    let mut acc = SessionAccumulator {
        session_id: default_session_id(path),
        project: project_from_path_or_cwd(None, path),
        ..Default::default()
    };
    let mut total_thoughts = 0u64;
    let mut separate_thoughts_for_cost = 0u64;

    for v in values {
        if let Some(sid) = v.get_str("sessionId") {
            if !sid.is_empty() {
                acc.session_id = sid.to_string();
            }
        }
        if let Some(m) = v.get_str("model").or_else(|| v.get_str("modelVersion")) {
            if !m.is_empty() {
                acc.model = m.to_string();
            }
        }
        if let Some(messages) = v.get("messages").and_then(|m| m.as_array()) {
            for msg in messages {
                ingest_gemini_message(
                    &mut acc,
                    msg,
                    &mut total_thoughts,
                    &mut separate_thoughts_for_cost,
                );
            }
        } else {
            ingest_gemini_message(
                &mut acc,
                v,
                &mut total_thoughts,
                &mut separate_thoughts_for_cost,
            );
        }
        if let Some(um) = v.get("usageMetadata") {
            let prompt = um.get_u64("promptTokenCount").unwrap_or(0);
            let cached = um.get_u64("cachedContentTokenCount").unwrap_or(0);
            let out = um.get_u64("candidatesTokenCount").unwrap_or(0);
            let thoughts = um.get_u64("thoughtsTokenCount").unwrap_or(0);
            acc.input_tokens += prompt.saturating_sub(cached);
            acc.cache_read_tokens += cached;
            acc.output_tokens += out;
            total_thoughts += thoughts;
            separate_thoughts_for_cost += thoughts;
        }
    }

    if total_thoughts > 0 {
        acc.reported_thinking_tokens = Some(total_thoughts);
    }
    acc.billable_extra_thinking_tokens = separate_thoughts_for_cost;

    if acc.turns == 0
        && acc.input_tokens == 0
        && acc.output_tokens == 0
        && acc.cache_read_tokens == 0
        && acc.tool_calls.is_empty()
        && acc.reasoning_segments.is_empty()
        && acc.answer_parts.is_empty()
    {
        return None;
    }
    if acc.model.is_empty() {
        acc.model = "gemini-2.5-pro".to_string();
    }
    Some(acc)
}

fn ingest_gemini_message(
    acc: &mut SessionAccumulator,
    msg: &JsonValue,
    total_thoughts: &mut u64,
    separate_thoughts_for_cost: &mut u64,
) {
    if let Some(m) = msg.get_str("model").or_else(|| msg.get_str("modelVersion")) {
        if !m.is_empty() {
            acc.model = m.to_string();
        }
    }

    let kind = msg
        .get_str("type")
        .or_else(|| msg.get_str("role"))
        .unwrap_or("gemini");
    let is_user = matches!(kind, "user" | "human");

    if !is_user {
        acc.turns += 1;
    }
    let turn = acc.turns.max(1);

    if let Some(thoughts) = msg.get("thoughts").and_then(|v| v.as_array()) {
        for th in thoughts {
            let txt = th.as_str().map(|s| s.to_string()).unwrap_or_else(|| {
                let subj = th.get_str("subject").unwrap_or("");
                let desc = th
                    .get_str("description")
                    .or_else(|| th.get_str("text"))
                    .unwrap_or("");
                if subj.is_empty() {
                    desc.to_string()
                } else if desc.is_empty() {
                    subj.to_string()
                } else {
                    format!("{subj}: {desc}")
                }
            });
            let t = txt.trim();
            if !t.is_empty() {
                acc.reasoning_segments.push(ReasoningSegment {
                    turn,
                    text: t.to_string(),
                    redacted: false,
                });
            }
        }
    } else if let Some(th) = msg.get_str("thinking").or_else(|| msg.get_str("reasoning")) {
        let t = th.trim();
        if !t.is_empty() {
            acc.reasoning_segments.push(ReasoningSegment {
                turn,
                text: t.to_string(),
                redacted: false,
            });
        }
    }

    if let Some(parts) = msg.get("parts").and_then(|v| v.as_array()) {
        for part in parts {
            let is_thought = part.get_bool("thought").unwrap_or(false);
            if let Some(txt) = part.get_str("text") {
                let t = txt.trim();
                if !t.is_empty() {
                    if is_thought {
                        acc.reasoning_segments.push(ReasoningSegment {
                            turn,
                            text: t.to_string(),
                            redacted: false,
                        });
                    } else if is_user {
                        acc.user_prompts.push(t.to_string());
                    } else {
                        acc.answer_parts.push(t.to_string());
                    }
                }
            }
            if let Some(fc) = part.get("functionCall") {
                let name = fc.get_str("name").unwrap_or("function").to_string();
                let id = fc
                    .get_str("id")
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| format!("gem_call_{}", acc.tool_calls.len() + 1));
                let raw_input = fc.get("args").or_else(|| fc.get("arguments")).cloned();
                let args_str = raw_input.as_ref().map(to_json_string).unwrap_or_default();
                acc.tool_names.insert(id.clone(), name.clone());
                acc.tool_calls.push(ToolCallRecord {
                    turn,
                    id: id.clone(),
                    name: name.clone(),
                    input_excerpt: clip_excerpt(&args_str, 160),
                });
                acc.tool_metas.push(ToolCallMeta {
                    id,
                    name,
                    raw_input,
                    args_str,
                });
            }
            if let Some(fr) = part.get("functionResponse") {
                let name = fr.get_str("name").unwrap_or("function").to_string();
                let id = fr.get_str("id").unwrap_or("").to_string();
                let content = extract_json_text(fr.get("response").or_else(|| fr.get("content")));
                acc.tool_results.push(ToolResultRecord {
                    turn,
                    tool_use_id: id,
                    tool_name: name,
                    content,
                    is_error: false,
                });
            }
        }
    }

    if let Some(content) = msg.get("content") {
        let txt = extract_json_text(Some(content));
        let t = txt.trim();
        if !t.is_empty() {
            if is_user {
                acc.user_prompts.push(t.to_string());
            } else {
                acc.answer_parts.push(t.to_string());
            }
        }
    }

    if let Some(tcs) = msg.get("toolCalls").and_then(|v| v.as_array()) {
        for tc in tcs {
            let name = tc.get_str("name").unwrap_or("tool").to_string();
            let id = tc
                .get_str("id")
                .map(|s| s.to_string())
                .unwrap_or_else(|| format!("gem_tc_{}", acc.tool_calls.len() + 1));
            let raw_input = tc.get("args").or_else(|| tc.get("input")).cloned();
            let args_str = raw_input.as_ref().map(to_json_string).unwrap_or_default();
            acc.tool_names.insert(id.clone(), name.clone());
            acc.tool_calls.push(ToolCallRecord {
                turn,
                id: id.clone(),
                name: name.clone(),
                input_excerpt: clip_excerpt(&args_str, 160),
            });
            acc.tool_metas.push(ToolCallMeta {
                id,
                name: name.clone(),
                raw_input,
                args_str,
            });

            if let Some(res) = tc.get("result") {
                let res_txt = extract_json_text(Some(res));
                let is_err = tc
                    .get_str("status")
                    .map(|s| s.eq_ignore_ascii_case("error") || s.eq_ignore_ascii_case("failed"))
                    .unwrap_or(false);
                if !res_txt.is_empty() {
                    acc.tool_results.push(ToolResultRecord {
                        turn,
                        tool_use_id: format!("gem_res_{}", acc.tool_results.len() + 1),
                        tool_name: name,
                        content: res_txt,
                        is_error: is_err,
                    });
                }
            }
        }
    }

    if let Some(tokens) = msg.get("tokens") {
        let inp = tokens
            .get_u64("input")
            .or_else(|| tokens.get_u64("input_tokens"))
            .unwrap_or(0);
        let cached = tokens
            .get_u64("cached")
            .or_else(|| tokens.get_u64("cache_read_input_tokens"))
            .unwrap_or(0);
        let out = tokens
            .get_u64("output")
            .or_else(|| tokens.get_u64("output_tokens"))
            .unwrap_or(0);
        let thoughts = tokens
            .get_u64("thoughts")
            .or_else(|| tokens.get_u64("reasoning_tokens"))
            .unwrap_or(0);
        let tool_toks = tokens.get_u64("tool").unwrap_or(0);
        acc.input_tokens += inp.saturating_sub(cached) + tool_toks;
        acc.cache_read_tokens += cached;
        acc.output_tokens += out;
        acc.turn_usage.push(TurnUsageSample {
            input: inp.saturating_sub(cached) + tool_toks,
            output: out + thoughts,
            cache_read: cached,
            cache_write: 0,
        });
        *total_thoughts += thoughts;
        *separate_thoughts_for_cost += thoughts;
    }
}

fn extract_json_text(val: Option<&JsonValue>) -> String {
    let Some(v) = val else {
        return String::new();
    };
    if let Some(s) = v.as_str() {
        return s.to_string();
    }
    if let Some(arr) = v.as_array() {
        let mut parts = Vec::new();
        for item in arr {
            if let Some(s) = item.as_str() {
                parts.push(s.to_string());
            } else if let Some(t) = item.get_str("text").or_else(|| item.get_str("content")) {
                parts.push(t.to_string());
            }
        }
        return parts.join("\n");
    }
    to_json_string(v)
}

fn parse_opencode_json_session(val: &JsonValue, path: &Path) -> Option<SessionAccumulator> {
    let info = val.get("info").unwrap_or(val);
    let mut acc = SessionAccumulator {
        session_id: info
            .get_str("id")
            .or_else(|| val.get_str("sessionID"))
            .or_else(|| val.get_str("sessionId"))
            .map(|s| s.to_string())
            .unwrap_or_else(|| default_session_id(path)),
        project: project_from_path_or_cwd(
            info.get_str("cwd")
                .or_else(|| info.get("path").and_then(|p| p.get_str("cwd")))
                .or_else(|| val.get_str("cwd")),
            path,
        ),
        ..Default::default()
    };
    if let Some(m) = info
        .get_str("modelID")
        .or_else(|| info.get_str("model"))
        .or_else(|| val.get_str("modelID"))
        .or_else(|| val.get_str("model"))
    {
        acc.model = m.to_string();
    }

    if let Some(msgs) = val.get("messages").and_then(|v| v.as_array()) {
        for msg in msgs {
            ingest_opencode_entry(&mut acc, msg);
        }
    } else if let Some(parts) = val.get("parts").and_then(|v| v.as_array()) {
        acc.turns += 1;
        for part in parts {
            ingest_opencode_part(&mut acc, part, "assistant");
        }
    } else {
        ingest_opencode_entry(&mut acc, val);
    }

    if let Some(tok) = info.get("tokens").or_else(|| val.get("tokens")) {
        ingest_opencode_tokens(&mut acc, tok);
    }

    if acc.turns == 0
        && acc.input_tokens == 0
        && acc.output_tokens == 0
        && acc.cache_read_tokens == 0
        && acc.tool_calls.is_empty()
        && acc.reasoning_segments.is_empty()
        && acc.answer_parts.is_empty()
    {
        return None;
    }
    if acc.model.is_empty() {
        acc.model = "claude-sonnet-4-5".to_string();
    }
    Some(acc)
}

fn parse_opencode_jsonl_values(values: &[JsonValue], path: &Path) -> Option<SessionAccumulator> {
    let mut acc = SessionAccumulator {
        session_id: default_session_id(path),
        project: project_from_path_or_cwd(None, path),
        ..Default::default()
    };
    for v in values {
        if let Some(sid) = v.get_str("sessionID").or_else(|| v.get_str("sessionId")) {
            if !sid.is_empty() {
                acc.session_id = sid.to_string();
            }
        }
        if let Some(m) = v
            .get_str("modelID")
            .or_else(|| v.get_str("model"))
            .or_else(|| v.get("info").and_then(|i| i.get_str("modelID")))
        {
            if !m.is_empty() {
                acc.model = m.to_string();
            }
        }
        if let Some(part) = v.get("part") {
            if v.get_str("type") == Some("step_finish") || v.get_str("type") == Some("step-finish")
            {
                if let Some(tok) = part.get("tokens") {
                    ingest_opencode_tokens(&mut acc, tok);
                }
            } else {
                if acc.turns == 0 {
                    acc.turns = 1;
                }
                ingest_opencode_part(&mut acc, part, "assistant");
            }
        } else {
            ingest_opencode_entry(&mut acc, v);
        }
    }

    if acc.turns == 0
        && acc.input_tokens == 0
        && acc.output_tokens == 0
        && acc.cache_read_tokens == 0
        && acc.tool_calls.is_empty()
        && acc.reasoning_segments.is_empty()
        && acc.answer_parts.is_empty()
    {
        return None;
    }
    if acc.model.is_empty() {
        acc.model = "claude-sonnet-4-5".to_string();
    }
    Some(acc)
}

fn ingest_opencode_entry(acc: &mut SessionAccumulator, item: &JsonValue) {
    let info = item.get("info").unwrap_or(item);
    if let Some(m) = info.get_str("modelID").or_else(|| info.get_str("model")) {
        if !m.is_empty() {
            acc.model = m.to_string();
        }
    }
    if let Some(cwd) = info
        .get_str("cwd")
        .or_else(|| info.get("path").and_then(|p| p.get_str("cwd")))
    {
        acc.project = project_from_path_or_cwd(Some(cwd), Path::new(&acc.session_id));
    }
    let role = info.get_str("role").unwrap_or("assistant");
    if role != "user" {
        acc.turns += 1;
    }
    if let Some(tok) = info.get("tokens") {
        ingest_opencode_tokens(acc, tok);
    }
    if let Some(parts) = item.get("parts").and_then(|v| v.as_array()) {
        for part in parts {
            ingest_opencode_part(acc, part, role);
        }
    } else if let Some(txt) = item.get_str("text").or_else(|| item.get_str("content")) {
        let t = txt.trim();
        if !t.is_empty() {
            if role == "user" {
                acc.user_prompts.push(t.to_string());
            } else {
                acc.answer_parts.push(t.to_string());
            }
        }
    }
}

fn ingest_opencode_part(acc: &mut SessionAccumulator, part: &JsonValue, role: &str) {
    let turn = acc.turns.max(1);
    let typ = part.get_str("type").unwrap_or("");
    match typ {
        "reasoning" | "thinking" => {
            if let Some(txt) = part.get_str("text").or_else(|| part.get_str("thinking")) {
                let t = txt.trim();
                if !t.is_empty() {
                    acc.reasoning_segments.push(ReasoningSegment {
                        turn,
                        text: t.to_string(),
                        redacted: false,
                    });
                }
            }
        }
        "tool" | "tool_use" => {
            let name = part
                .get_str("tool")
                .or_else(|| part.get_str("name"))
                .unwrap_or("tool")
                .to_string();
            let id = part
                .get_str("callID")
                .or_else(|| part.get_str("id"))
                .map(|s| s.to_string())
                .unwrap_or_else(|| format!("oc_tool_{}", acc.tool_calls.len() + 1));
            let state = part.get("state");
            let raw_input = state
                .and_then(|s| s.get("input"))
                .or_else(|| part.get("input"))
                .cloned();
            let args_str = raw_input.as_ref().map(to_json_string).unwrap_or_default();
            acc.tool_names.insert(id.clone(), name.clone());
            acc.tool_calls.push(ToolCallRecord {
                turn,
                id: id.clone(),
                name: name.clone(),
                input_excerpt: clip_excerpt(&args_str, 160),
            });
            acc.tool_metas.push(ToolCallMeta {
                id: id.clone(),
                name: name.clone(),
                raw_input,
                args_str,
            });
            if let Some(out) = state
                .and_then(|s| s.get("output"))
                .or_else(|| part.get("output"))
            {
                let out_txt = extract_json_text(Some(out));
                let is_err = state
                    .and_then(|s| s.get_str("status"))
                    .map(|s| s.eq_ignore_ascii_case("error"))
                    .unwrap_or(false);
                if !out_txt.is_empty() {
                    acc.tool_results.push(ToolResultRecord {
                        turn,
                        tool_use_id: id,
                        tool_name: name,
                        content: out_txt,
                        is_error: is_err,
                    });
                }
            }
        }
        "text" => {
            if let Some(txt) = part.get_str("text") {
                let t = txt.trim();
                if !t.is_empty() {
                    if role == "user" {
                        acc.user_prompts.push(t.to_string());
                    } else {
                        acc.answer_parts.push(t.to_string());
                    }
                }
            }
        }
        "step-finish" | "step_finish" => {
            if let Some(tok) = part.get("tokens") {
                ingest_opencode_tokens(acc, tok);
            }
        }
        _ => {}
    }
}

fn ingest_opencode_tokens(acc: &mut SessionAccumulator, tok: &JsonValue) {
    let inp = tok
        .get_u64("input")
        .or_else(|| tok.get_u64("input_tokens"))
        .unwrap_or(0);
    let out = tok
        .get_u64("output")
        .or_else(|| tok.get_u64("output_tokens"))
        .unwrap_or(0);
    let reas = tok
        .get_u64("reasoning")
        .or_else(|| tok.get_u64("reasoning_tokens"))
        .unwrap_or(0);
    let cache_read = tok
        .get("cache")
        .and_then(|c| c.get_u64("read"))
        .or_else(|| tok.get_u64("cache_read"))
        .unwrap_or(0);
    let cache_write = tok
        .get("cache")
        .and_then(|c| c.get_u64("write"))
        .or_else(|| tok.get_u64("cache_write"))
        .unwrap_or(0);
    acc.input_tokens += inp;
    acc.output_tokens += out;
    acc.cache_read_tokens += cache_read;
    acc.cache_write_tokens += cache_write;
    acc.turn_usage.push(TurnUsageSample {
        input: inp,
        output: out,
        cache_read,
        cache_write,
    });
    if reas > 0 {
        let prev = acc.reported_thinking_tokens.unwrap_or(0);
        acc.reported_thinking_tokens = Some(prev + reas);
    }
}

fn detect_cache_collapse(turn_usage: &[TurnUsageSample]) -> (usize, u64, Option<String>) {
    let mut collapses = 0usize;
    let mut re_prefill_tokens = 0u64;
    let mut first_drop: Option<String> = None;
    let mut peak_cache = 0u64;

    for u in turn_usage {
        let uncached = u.input + u.cache_write;
        if peak_cache >= 10_000 && u.cache_read * 2 <= peak_cache && uncached >= 2_000 {
            collapses += 1;
            re_prefill_tokens += uncached;
            if first_drop.is_none() {
                first_drop = Some(format!(
                    "{} -> {}",
                    fmt_compact_num(peak_cache),
                    fmt_compact_num(u.cache_read)
                ));
            }
            peak_cache = u.cache_read;
        } else {
            peak_cache = peak_cache.max(u.cache_read);
        }
    }
    (collapses, re_prefill_tokens, first_drop)
}

fn finalize_session(
    agent: AgentKind,
    path: &Path,
    acc: SessionAccumulator,
) -> Option<SessionDiagnostic> {
    let answer_text = if acc.answer_parts.len() > 1 {
        acc.answer_parts.last().cloned().unwrap_or_default()
    } else {
        acc.answer_parts.join("\n\n")
    };

    let format = match agent {
        AgentKind::Claude | AgentKind::Cursor => TraceFormat::ClaudeCodeJsonl,
        AgentKind::Codex => TraceFormat::OpenAiResponses,
        AgentKind::Gemini | AgentKind::OpenCode => TraceFormat::GenericTrace,
    };

    let parsed = ParsedTrace {
        format,
        user_prompt: acc.user_prompts.join("\n"),
        reasoning_segments: acc.reasoning_segments,
        answer_text,
        tool_calls: acc.tool_calls,
        tool_results: acc.tool_results,
        unclosed_think: false,
        redacted_reasoning: acc.redacted_reasoning,
        reported_reasoning_tokens: acc.reported_thinking_tokens,
    };

    let report = analyze_parsed(&parsed);

    // Build tool_result token lookup by tool_use_id
    let mut result_tokens_by_id: HashMap<&str, u64> = HashMap::new();
    for tr in &parsed.tool_results {
        if !tr.tool_use_id.is_empty() {
            result_tokens_by_id
                .insert(tr.tool_use_id.as_str(), estimate_tokens(&tr.content) as u64);
        }
    }

    // Detect blind/duplicate file reads & repeated identical tool-call retries
    let (duplicate_reads_count, duplicate_read_tokens, duplicate_read_paths, tool_retry_loops) =
        analyze_tool_waste(&acc.tool_metas, &result_tokens_by_id);

    let (cache_collapse_count, cache_collapse_tokens, cache_drop_label) =
        detect_cache_collapse(&acc.turn_usage);

    let thinking_tokens = acc
        .reported_thinking_tokens
        .unwrap_or(report.est_think_tokens as u64)
        .max(report.est_think_tokens as u64);

    let total_tokens = acc.input_tokens
        + acc.output_tokens
        + acc.cache_read_tokens
        + acc.cache_write_tokens
        + acc.billable_extra_thinking_tokens;

    let denom_think = acc.output_tokens.max(thinking_tokens);
    let thinking_share_pct = if denom_think > 0 {
        ((thinking_tokens as f64 / denom_think as f64) * 100.0).min(100.0)
    } else {
        0.0
    };

    let all_in = acc.input_tokens + acc.cache_read_tokens + acc.cache_write_tokens;
    let cache_hit_pct = if all_in > 0 {
        ((acc.cache_read_tokens as f64 / all_in as f64) * 100.0).min(100.0)
    } else {
        0.0
    };

    let pricing = pricing_for_model(&acc.model, agent);
    let billable_output = acc.output_tokens + acc.billable_extra_thinking_tokens;
    let mut long_context_surcharge_usd = 0.0;
    if pricing.long_ctx_threshold > 0 {
        for u in &acc.turn_usage {
            let prompt_toks = u.input + u.cache_read + u.cache_write;
            if prompt_toks > pricing.long_ctx_threshold {
                // >272k long-context tier adds +1.0x input/cache_read and +0.5x output
                long_context_surcharge_usd += (u.input as f64 / 1_000_000.0) * pricing.input_per_m
                    + (u.cache_read as f64 / 1_000_000.0) * pricing.cache_read_per_m
                    + (u.output as f64 / 1_000_000.0) * (pricing.output_per_m * 0.5);
            }
        }
    }
    let estimated_cost_usd = (acc.input_tokens as f64 / 1_000_000.0) * pricing.input_per_m
        + (billable_output as f64 / 1_000_000.0) * pricing.output_per_m
        + (acc.cache_read_tokens as f64 / 1_000_000.0) * pricing.cache_read_per_m
        + (acc.cache_write_tokens as f64 / 1_000_000.0) * pricing.cache_write_per_m
        + long_context_surcharge_usd;

    let overthink_wasted_tokens = report.wasted_tokens as u64;
    let estimated_wasted_tokens =
        overthink_wasted_tokens + duplicate_read_tokens + cache_collapse_tokens;
    let cache_collapse_waste_usd = (cache_collapse_tokens as f64 / 1_000_000.0)
        * (pricing.input_per_m - pricing.cache_read_per_m).max(0.0);
    let mut estimated_wasted_cost_usd = (overthink_wasted_tokens as f64 / 1_000_000.0)
        * pricing.output_per_m
        + (duplicate_read_tokens as f64 / 1_000_000.0) * pricing.input_per_m
        + cache_collapse_waste_usd;
    if estimated_cost_usd > 0.0 && estimated_wasted_cost_usd > estimated_cost_usd {
        estimated_wasted_cost_usd = estimated_cost_usd;
    }

    let mut waste_flags = Vec::new();
    let mut recommendations = Vec::new();
    if report.loop_detected {
        waste_flags.push(format!("LOOP({}x)", report.max_loop_repeats));
        recommendations.push(format!(
            "Oscillation loop ({}x repeats) wasted ~{} thinking tokens — lower reasoning_effort or add a stop check.",
            report.max_loop_repeats, report.wasted_tokens
        ));
    }
    if tool_retry_loops > 0 {
        waste_flags.push(format!("RETRY-LOOP({tool_retry_loops}x)"));
        recommendations.push(
            "Agent repeated identical tool calls >=3x consecutively — cap retry budget or inspect failing command.".to_string(),
        );
    }
    if duplicate_reads_count > 0 {
        waste_flags.push(format!("DUP-READ({duplicate_reads_count})"));
        let top_file = duplicate_read_paths
            .first()
            .map(|h| h.path.as_str())
            .unwrap_or("files");
        recommendations.push(format!(
            "{duplicate_reads_count} blind duplicate read(s) (~{duplicate_read_tokens} tokens, e.g. {top_file}) without intervening edits."
        ));
    }
    if cache_collapse_count > 0 {
        waste_flags.push(format!("CACHE-DROP({cache_collapse_count}x)"));
        let drop_txt = cache_drop_label.unwrap_or_else(|| ">50% drop".to_string());
        recommendations.push(format!(
            "Prefix-cache collapsed {cache_collapse_count}x ({drop_txt} cached tokens, ~{} forced re-prefill): keep system prompt, CLAUDE.md, and MCP tool schemas stable mid-session.",
            fmt_compact_num(cache_collapse_tokens)
        ));
    }
    if report.overthinking_tax_pct >= 35.0 {
        waste_flags.push(format!("OVERTHINK({:.0}%)", report.overthinking_tax_pct));
        recommendations.push(format!(
            "Overthinking tax {:.1}% ({} backtracks) — constrain verification loops after tool confirmation.",
            report.overthinking_tax_pct, report.backtrack_count
        ));
    }
    if report.grounding_mismatches_count > 0 {
        waste_flags.push(format!("UNGROUNDED({})", report.grounding_mismatches_count));
        recommendations.push(format!(
            "{} tool-output grounding mismatch(es) detected — verify exit codes & counts against tool results.",
            report.grounding_mismatches_count
        ));
    }

    let waste_score = estimated_wasted_cost_usd * 1000.0
        + estimated_cost_usd * 100.0
        + (duplicate_reads_count as f64 * 40.0)
        + (cache_collapse_count as f64 * 90.0)
        + if report.loop_detected { 200.0 } else { 0.0 }
        + (tool_retry_loops as f64 * 120.0)
        + (report.grounding_mismatches_count as f64 * 100.0)
        + report.overthinking_tax_pct;

    Some(SessionDiagnostic {
        session_id: acc.session_id,
        project: acc.project,
        file_path: path.to_string_lossy().into_owned(),
        agent,
        model: acc.model,
        pricing_family: pricing.family.to_string(),
        turns: acc.turns.max(1),
        input_tokens: acc.input_tokens,
        output_tokens: acc.output_tokens,
        cache_read_tokens: acc.cache_read_tokens,
        cache_write_tokens: acc.cache_write_tokens,
        thinking_tokens,
        total_tokens,
        thinking_share_pct,
        cache_hit_pct,
        estimated_cost_usd,
        overthinking_tax_pct: report.overthinking_tax_pct,
        backtrack_count: report.backtrack_count,
        loop_detected: report.loop_detected,
        max_loop_repeats: report.max_loop_repeats,
        tool_retry_loops,
        tool_calls_count: parsed.tool_calls.len(),
        duplicate_reads_count,
        duplicate_read_tokens,
        duplicate_read_paths,
        cache_collapse_count,
        cache_collapse_tokens,
        grounding_mismatches_count: report.grounding_mismatches_count,
        estimated_wasted_tokens,
        estimated_wasted_cost_usd,
        waste_score,
        waste_flags,
        recommendations,
    })
}

type ReadRange = (Option<u64>, Option<u64>);

fn find_duplicate_tool_indices(metas: &[ToolCallMeta]) -> Vec<bool> {
    let mut read_history: HashMap<String, Vec<ReadRange>> = HashMap::new();
    let mut flags = vec![false; metas.len()];
    for (idx, meta) in metas.iter().enumerate() {
        let name_lower = meta.name.to_ascii_lowercase();
        if is_file_write_tool(&name_lower, meta.raw_input.as_ref()) {
            for p in extract_written_paths(&name_lower, meta.raw_input.as_ref(), &meta.args_str) {
                read_history.remove(&p);
            }
            continue;
        }
        if is_file_read_tool(&name_lower) {
            if let Some(raw_path) = extract_path_field(meta.raw_input.as_ref()) {
                let norm_path = normalize_file_path(&raw_path);
                let range = extract_line_range(meta.raw_input.as_ref());
                let seen = read_history.entry(norm_path).or_default();
                if seen.iter().any(|prev| ranges_duplicate(*prev, range)) {
                    flags[idx] = true;
                } else {
                    seen.push(range);
                }
            }
        }
    }
    flags
}

fn analyze_tool_waste(
    metas: &[ToolCallMeta],
    result_tokens_by_id: &HashMap<&str, u64>,
) -> (usize, u64, Vec<DuplicateReadHotspot>, usize) {
    // Track previously read (path -> list of (start_line, end_line)) since last write/edit to that path
    let mut read_history: HashMap<String, Vec<ReadRange>> = HashMap::new();
    let mut dup_counts: HashMap<String, (usize, u64)> = HashMap::new();
    let mut total_dup_reads = 0usize;
    let mut total_dup_tokens = 0u64;

    // Detect consecutive identical tool calls (>= 3x in a row)
    let mut tool_retry_loops = 0usize;
    let mut last_sig = String::new();
    let mut streak = 0usize;
    let mut counted_current_streak = false;

    for meta in metas {
        let sig = format!("{}:{}", meta.name.to_ascii_lowercase(), meta.args_str);
        if sig == last_sig {
            streak += 1;
            if streak >= 3 && !counted_current_streak {
                tool_retry_loops += 1;
                counted_current_streak = true;
            }
        } else {
            last_sig = sig;
            streak = 1;
            counted_current_streak = false;
        }

        let name_lower = meta.name.to_ascii_lowercase();
        if is_file_write_tool(&name_lower, meta.raw_input.as_ref()) {
            for p in extract_written_paths(&name_lower, meta.raw_input.as_ref(), &meta.args_str) {
                read_history.remove(&p);
            }
            continue;
        }

        if is_file_read_tool(&name_lower) {
            if let Some(raw_path) = extract_path_field(meta.raw_input.as_ref()) {
                let norm_path = normalize_file_path(&raw_path);
                let range = extract_line_range(meta.raw_input.as_ref());
                let seen = read_history.entry(norm_path.clone()).or_default();
                let is_dup = seen.iter().any(|prev| ranges_duplicate(*prev, range));
                if is_dup {
                    total_dup_reads += 1;
                    let est = result_tokens_by_id
                        .get(meta.id.as_str())
                        .copied()
                        .unwrap_or(450)
                        .max(120);
                    total_dup_tokens += est;
                    let e = dup_counts.entry(norm_path).or_insert((0, 0));
                    e.0 += 1;
                    e.1 += est;
                } else {
                    seen.push(range);
                }
            }
        }
    }

    let mut hotspots: Vec<DuplicateReadHotspot> = dup_counts
        .into_iter()
        .map(|(path, (extra_reads, est_tokens))| DuplicateReadHotspot {
            path,
            extra_reads,
            est_tokens,
        })
        .collect();
    hotspots.sort_by(|a, b| {
        b.extra_reads
            .cmp(&a.extra_reads)
            .then_with(|| b.est_tokens.cmp(&a.est_tokens))
            .then_with(|| a.path.cmp(&b.path))
    });

    (
        total_dup_reads,
        total_dup_tokens,
        hotspots,
        tool_retry_loops,
    )
}

fn is_file_read_tool(name_lower: &str) -> bool {
    matches!(
        name_lower,
        "read"
            | "read_file"
            | "view_file"
            | "file_read"
            | "open_file"
            | "get_file_contents"
            | "read_text_file"
    )
}

fn is_file_write_tool(name_lower: &str, raw_input: Option<&JsonValue>) -> bool {
    if name_lower == "str_replace_editor" {
        let cmd = raw_input.and_then(|v| v.get_str("command")).unwrap_or("");
        return cmd != "view";
    }
    matches!(
        name_lower,
        "edit"
            | "write"
            | "multiedit"
            | "edit_file"
            | "write_file"
            | "write_to_file"
            | "replace_file_content"
            | "multi_replace_file_content"
            | "create_file"
            | "notebookedit"
            | "apply_patch"
            | "patch_file"
    )
}

fn extract_path_field(raw_input: Option<&JsonValue>) -> Option<String> {
    let v = raw_input?;
    for key in [
        "file_path",
        "path",
        "AbsolutePath",
        "TargetFile",
        "target_file",
        "filename",
        "file",
    ] {
        if let Some(s) = v.get_str(key) {
            if !s.trim().is_empty() {
                return Some(s.trim().to_string());
            }
        }
    }
    None
}

fn extract_written_paths(
    name_lower: &str,
    raw_input: Option<&JsonValue>,
    args_str: &str,
) -> Vec<String> {
    let mut paths = Vec::new();
    if let Some(p) = extract_path_field(raw_input) {
        paths.push(normalize_file_path(&p));
    }
    if name_lower == "apply_patch" {
        for line in args_str.lines() {
            let t = line.trim();
            for prefix in ["*** Update File:", "*** Add File:", "*** Delete File:"] {
                if let Some(rest) = t.strip_prefix(prefix) {
                    let p = rest.trim();
                    if !p.is_empty() {
                        paths.push(normalize_file_path(p));
                    }
                }
            }
        }
    }
    paths
}

fn normalize_file_path(p: &str) -> String {
    let trimmed = p.trim().trim_start_matches("./");
    trimmed.replace('\\', "/")
}

fn extract_line_range(raw_input: Option<&JsonValue>) -> (Option<u64>, Option<u64>) {
    let Some(v) = raw_input else {
        return (None, None);
    };
    let start = v
        .get_u64("StartLine")
        .or_else(|| v.get_u64("start_line"))
        .or_else(|| v.get_u64("offset"));
    let end = v
        .get_u64("EndLine")
        .or_else(|| v.get_u64("end_line"))
        .or_else(|| v.get_u64("limit"));
    (start, end)
}

fn ranges_duplicate(a: (Option<u64>, Option<u64>), b: (Option<u64>, Option<u64>)) -> bool {
    match (a, b) {
        ((None, None), _) | (_, (None, None)) => true,
        (x, y) => x == y,
    }
}

/// Render a strict-CSP-clean SVG summary card (`0` `<style>` tags — uses direct SVG attributes).
pub fn render_scan_svg(report: &ScanReport, width: u32) -> String {
    let svg_w = width.max(820) as f64;
    let pad = 20.0;
    let inner_w = svg_w - pad * 2.0;

    let rows_count = report.top_sessions.len().min(6);
    let header_h = 66.0;
    let cards_y = header_h + 8.0;
    let cards_h = 66.0;
    let agent_bar_y = cards_y + cards_h + 28.0;
    let agent_bar_h = 22.0;
    let table_y = agent_bar_y + agent_bar_h + 36.0;
    let row_h = 34.0;
    let table_header_h = 28.0;
    let table_rows_h = if rows_count == 0 {
        row_h
    } else {
        rows_count as f64 * row_h
    };
    let footer_y = table_y + table_header_h + table_rows_h + 22.0;
    let svg_h = footer_y + 38.0;

    let mono = "ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace";

    let mut out = String::new();
    out.push_str(&format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {svg_w:.0} {svg_h:.0}" width="100%" role="img" aria-label="thinkxray scan — Local Coding-Agent Token-Burn and Loop X-Ray">"##
    ));
    out.push('\n');

    // Background
    out.push_str(&format!(
        r##"<rect x="0" y="0" width="{svg_w:.0}" height="{svg_h:.0}" rx="10" fill="#0d1117" stroke="#30363d" stroke-width="1" />"##
    ));
    out.push('\n');

    // Header
    out.push_str(&format!(
        r##"<text x="{pad}" y="30" fill="#e6edf3" font-family="{mono}" font-size="16" font-weight="700">thinkxray scan — Local Coding-Agent Token-Burn &amp; Loop X-Ray</text>"##
    ));
    out.push('\n');
    let root_label = if report.scanned_roots.is_empty() {
        "~/.claude · ~/.codex · ~/.gemini · ~/.opencode · ~/.cursor".to_string()
    } else {
        let home_str = resolve_home_dir().map(|h| h.to_string_lossy().into_owned());
        let formatted: Vec<String> = report
            .scanned_roots
            .iter()
            .map(|r| match &home_str {
                Some(h) if !h.is_empty() && r.starts_with(h.as_str()) => {
                    format!("~{}", &r[h.len()..])
                }
                _ => r.clone(),
            })
            .collect();
        clip_excerpt(&formatted.join(", "), 72)
    };
    out.push_str(&format!(
        r##"<text x="{pad}" y="50" fill="#8b949e" font-family="{mono}" font-size="11.5">{} session(s) scanned · filter: {} · roots: {}</text>"##,
        report.sessions_scanned,
        escape_xml(report.agent_filter.as_str()),
        escape_xml(&root_label)
    ));
    out.push('\n');

    // 4 KPI Cards
    let gap = 12.0;
    let card_w = (inner_w - gap * 3.0) / 4.0;
    let waste_pct = if report.total_estimated_cost_usd > 0.0 {
        ((report.total_wasted_cost_usd / report.total_estimated_cost_usd) * 100.0).min(100.0)
    } else {
        0.0
    };

    let kpis = [
        (
            "EST. API SPEND",
            format!("${:.2}", report.total_estimated_cost_usd),
            format!("{} total tokens", fmt_compact_num(report.total_tokens)),
            "#7dd3fc",
        ),
        (
            "AVOIDABLE WASTE",
            format!("${:.2} ({waste_pct:.0}%)", report.total_wasted_cost_usd),
            format!(
                "~{} wasted tokens",
                fmt_compact_num(report.total_wasted_tokens)
            ),
            if report.total_wasted_tokens > 0 {
                "#f7b267"
            } else {
                "#4ecdc4"
            },
        ),
        (
            "BLIND DUP READS",
            format!("{} extra reads", report.total_duplicate_reads),
            format!("{} hotspot path(s)", report.duplicate_read_hotspots.len()),
            if report.total_duplicate_reads > 0 {
                "#ff6b6b"
            } else {
                "#4ecdc4"
            },
        ),
        (
            "LOOPS & GROUNDING",
            format!("{} loop(s)", report.sessions_with_loops),
            format!(
                "{} grounding issue(s)",
                report.sessions_with_grounding_mismatches
            ),
            if report.sessions_with_loops > 0 || report.sessions_with_grounding_mismatches > 0 {
                "#ff6b6b"
            } else {
                "#4ecdc4"
            },
        ),
    ];

    for (idx, (label, val, sub, accent)) in kpis.iter().enumerate() {
        let cx = pad + idx as f64 * (card_w + gap);
        out.push_str(&format!(
            r##"<rect x="{cx:.1}" y="{cards_y:.1}" width="{card_w:.1}" height="{cards_h:.1}" rx="6" fill="#161b22" stroke="#30363d" stroke-width="1" />"##
        ));
        out.push_str(&format!(
            r##"<rect x="{cx:.1}" y="{cards_y:.1}" width="3.5" height="{cards_h:.1}" rx="2" fill="{accent}" />"##
        ));
        out.push_str(&format!(
            r##"<text x="{:.1}" y="{:.1}" fill="#8b949e" font-family="{mono}" font-size="10.5" font-weight="600">{}</text>"##,
            cx + 12.0,
            cards_y + 18.0,
            escape_xml(label)
        ));
        out.push_str(&format!(
            r##"<text x="{:.1}" y="{:.1}" fill="#e6edf3" font-family="{mono}" font-size="15.5" font-weight="700">{}</text>"##,
            cx + 12.0,
            cards_y + 39.0,
            escape_xml(val)
        ));
        out.push_str(&format!(
            r##"<text x="{:.1}" y="{:.1}" fill="#8b949e" font-family="{mono}" font-size="10.5">{}</text>"##,
            cx + 12.0,
            cards_y + 56.0,
            escape_xml(sub)
        ));
        out.push('\n');
    }

    // Agent Share Bar
    out.push_str(&format!(
        r##"<text x="{pad}" y="{:.1}" fill="#c9d1d9" font-family="{mono}" font-size="11" font-weight="600">AGENT BREAKDOWN (TOKENS &amp; EST. COST)</text>"##,
        agent_bar_y - 7.0
    ));
    out.push('\n');

    let total_tok_denom = report.total_tokens.max(1) as f64;
    if report.by_agent.is_empty() {
        out.push_str(&format!(
            r##"<rect x="{pad:.1}" y="{agent_bar_y:.1}" width="{inner_w:.1}" height="{agent_bar_h:.1}" rx="4" fill="#21262d" />"##
        ));
    } else {
        let mut bx = pad;
        for ab in &report.by_agent {
            let share = ab.total_tokens as f64 / total_tok_denom;
            let w = (share * inner_w)
                .max(4.0)
                .min((pad + inner_w) - bx)
                .max(0.0);
            if w <= 0.0 {
                continue;
            }
            let color = agent_color(ab.agent);
            out.push_str(&format!(
                r##"<rect x="{bx:.2}" y="{agent_bar_y:.1}" width="{w:.2}" height="{agent_bar_h:.1}" rx="3" fill="{color}" stroke="#0d1117" stroke-width="1.2" />"##
            ));
            if w >= 115.0 {
                let txt = format!(
                    "{} {:.0}% (${:.2})",
                    ab.agent.as_str(),
                    share * 100.0,
                    ab.estimated_cost_usd
                );
                let max_c = ((w - 10.0) / 6.7).floor() as usize;
                out.push_str(&format!(
                    r##"<text x="{:.2}" y="{:.1}" fill="#0d1117" font-family="{mono}" font-size="10.5" font-weight="700">{}</text>"##,
                    bx + 6.0,
                    agent_bar_y + 15.0,
                    escape_xml(&clip_excerpt(&txt, max_c))
                ));
            }
            bx += w;
        }
    }
    out.push('\n');

    // Top Sessions Table
    out.push_str(&format!(
        r##"<text x="{pad}" y="{:.1}" fill="#c9d1d9" font-family="{mono}" font-size="11" font-weight="600">TOP TOKEN-BURNING &amp; WASTEFUL SESSIONS</text>"##,
        table_y - 7.0
    ));
    out.push('\n');

    out.push_str(&format!(
        r##"<rect x="{pad:.1}" y="{table_y:.1}" width="{inner_w:.1}" height="{:.1}" rx="6" fill="#161b22" stroke="#30363d" stroke-width="1" />"##,
        table_header_h + table_rows_h
    ));
    out.push_str(&format!(
        r##"<rect x="{pad:.1}" y="{table_y:.1}" width="{inner_w:.1}" height="{table_header_h:.1}" rx="6" fill="#1f2630" />"##
    ));

    let col_session = pad + 12.0;
    let col_agent = pad + inner_w * 0.24;
    let col_tokens = pad + inner_w * 0.46;
    let col_dups = pad + inner_w * 0.61;
    let col_cost = pad + inner_w * 0.70;
    let col_flags = pad + inner_w * 0.79;

    let th_y = table_y + 18.0;
    for (x, label) in [
        (col_session, "SESSION / PROJECT"),
        (col_agent, "AGENT · MODEL"),
        (col_tokens, "TOKENS (THINK%)"),
        (col_dups, "DUP READS"),
        (col_cost, "COST"),
        (col_flags, "STATUS"),
    ] {
        out.push_str(&format!(
            r##"<text x="{x:.1}" y="{th_y:.1}" fill="#8b949e" font-family="{mono}" font-size="10.5" font-weight="700">{}</text>"##,
            escape_xml(label)
        ));
    }
    out.push('\n');

    if report.top_sessions.is_empty() {
        out.push_str(&format!(
            r##"<text x="{col_session:.1}" y="{:.1}" fill="#8b949e" font-family="{mono}" font-size="11.5">No sessions found. Run `thinkxray scan --dir &lt;path&gt;` or check ~/.claude / ~/.codex / ~/.gemini.</text>"##,
            table_y + table_header_h + 21.0
        ));
        out.push('\n');
    } else {
        for (idx, s) in report.top_sessions.iter().take(6).enumerate() {
            let ry = table_y + table_header_h + idx as f64 * row_h;
            if idx > 0 {
                out.push_str(&format!(
                    r##"<line x1="{pad:.1}" y1="{ry:.1}" x2="{:.1}" y2="{ry:.1}" stroke="#21262d" stroke-width="1" />"##,
                    pad + inner_w
                ));
            }
            let ty = ry + 21.0;
            let sess_label = clip_excerpt(&format!("{}/{}", s.project, s.session_id), 28);
            let model_label = clip_excerpt(&format!("{} · {}", s.agent.as_str(), s.model), 30);
            let tok_label = format!(
                "{} ({:.0}%)",
                fmt_compact_num(s.total_tokens),
                s.thinking_share_pct
            );
            let dup_label = if s.duplicate_reads_count > 0 {
                format!("{}x", s.duplicate_reads_count)
            } else {
                "0".to_string()
            };
            let cost_label = format!("${:.2}", s.estimated_cost_usd);
            let (status_label, status_color) = if s.waste_flags.is_empty() {
                ("CLEAN".to_string(), "#4ecdc4")
            } else {
                (clip_excerpt(&s.waste_flags.join(" "), 28), "#ff6b6b")
            };

            out.push_str(&format!(
                r##"<text x="{col_session:.1}" y="{ty:.1}" fill="#e6edf3" font-family="{mono}" font-size="11">{}</text>"##,
                escape_xml(&sess_label)
            ));
            out.push_str(&format!(
                r##"<text x="{col_agent:.1}" y="{ty:.1}" fill="#7dd3fc" font-family="{mono}" font-size="11">{}</text>"##,
                escape_xml(&model_label)
            ));
            out.push_str(&format!(
                r##"<text x="{col_tokens:.1}" y="{ty:.1}" fill="#c9d1d9" font-family="{mono}" font-size="11">{}</text>"##,
                escape_xml(&tok_label)
            ));
            out.push_str(&format!(
                r##"<text x="{col_dups:.1}" y="{ty:.1}" fill="{}" font-family="{mono}" font-size="11" font-weight="700">{}</text>"##,
                if s.duplicate_reads_count > 0 { "#f7b267" } else { "#8b949e" },
                escape_xml(&dup_label)
            ));
            out.push_str(&format!(
                r##"<text x="{col_cost:.1}" y="{ty:.1}" fill="#e6edf3" font-family="{mono}" font-size="11" font-weight="700">{}</text>"##,
                escape_xml(&cost_label)
            ));
            out.push_str(&format!(
                r##"<text x="{col_flags:.1}" y="{ty:.1}" fill="{status_color}" font-family="{mono}" font-size="10.5" font-weight="700">{}</text>"##,
                escape_xml(&status_label)
            ));
            out.push('\n');
        }
    }

    // Footer recommendation
    let top_rec = report
        .recommendations
        .first()
        .map(|s| clip_excerpt(s, 145))
        .unwrap_or_else(|| "100% offline local-first analysis · zero telemetry".to_string());
    out.push_str(&format!(
        r##"<text x="{pad}" y="{:.1}" fill="#4ecdc4" font-family="{mono}" font-size="11" font-weight="600">NEXT ACTION:</text>"##,
        footer_y + 6.0
    ));
    out.push_str(&format!(
        r##"<text x="{:.1}" y="{:.1}" fill="#c9d1d9" font-family="{mono}" font-size="11">{}</text>"##,
        pad + 90.0,
        footer_y + 6.0,
        escape_xml(&top_rec)
    ));
    out.push('\n');

    out.push_str("</svg>\n");
    out
}

pub fn fmt_compact_num(n: u64) -> String {
    if n >= 1_000_000 {
        format!("{:.2}M", n as f64 / 1_000_000.0)
    } else if n >= 1_000 {
        format!("{:.1}k", n as f64 / 1_000.0)
    } else {
        n.to_string()
    }
}

fn agent_color(agent: AgentKind) -> &'static str {
    match agent {
        AgentKind::Claude => "#c084fc",
        AgentKind::Codex => "#4ecdc4",
        AgentKind::Gemini => "#7dd3fc",
        AgentKind::OpenCode => "#f7b267",
        AgentKind::Cursor => "#86efac",
    }
}

fn escape_xml(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn make_temp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = env::temp_dir().join(format!(
            "thinkxray_test_{label}_{}_{}",
            std::process::id(),
            nanos
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn scans_claude_codex_and_gemini_fixtures_with_waste_detection() {
        let root = make_temp_dir("multi_agent");

        // 1. Claude Code JSONL with duplicate reads, cache tokens, and oscillation loop
        let claude_dir = root.join(".claude").join("projects").join("auth-service");
        fs::create_dir_all(&claude_dir).unwrap();
        let claude_session = concat!(
            r#"{"type":"user","sessionId":"claude-sess-1","cwd":"/work/auth-service","message":{"role":"user","content":"Fix JWT verify and run tests"}}"#,
            "\n",
            r#"{"type":"assistant","sessionId":"claude-sess-1","message":{"id":"msg_1","model":"claude-sonnet-4-5-20250929","role":"assistant","usage":{"input_tokens":1200,"output_tokens":450,"cache_read_input_tokens":18000,"cache_creation_input_tokens":2400},"content":[{"type":"thinking","thinking":"Let me read src/jwt.rs first to inspect signature checks."},{"type":"tool_use","id":"t1","name":"Read","input":{"file_path":"src/jwt.rs"}}]}}"#,
            "\n",
            r#"{"type":"user","sessionId":"claude-sess-1","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"t1","content":"pub fn verify() { /* 800 chars of code */ }"}]}}"#,
            "\n",
            r#"{"type":"assistant","sessionId":"claude-sess-1","message":{"id":"msg_2","model":"claude-sonnet-4-5-20250929","role":"assistant","usage":{"input_tokens":900,"output_tokens":600,"cache_read_input_tokens":19000,"cache_creation_input_tokens":0},"content":[{"type":"thinking","thinking":"Wait, let me double-check the jwt verification logic again carefully.\n\nWait, let me double-check the jwt verification logic again carefully.\n\nWait, let me double-check the jwt verification logic again carefully."},{"type":"tool_use","id":"t2","name":"Read","input":{"file_path":"src/jwt.rs"}}]}}"#,
            "\n",
            r#"{"type":"user","sessionId":"claude-sess-1","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"t2","content":"pub fn verify() { /* 800 chars of code */ }"}]}}"#,
            "\n",
            r#"{"type":"assistant","sessionId":"claude-sess-1","message":{"id":"msg_3","model":"claude-sonnet-4-5-20250929","role":"assistant","usage":{"input_tokens":400,"output_tokens":220,"cache_read_input_tokens":19500,"cache_creation_input_tokens":0},"content":[{"type":"tool_use","id":"t3","name":"Edit","input":{"file_path":"src/jwt.rs"}},{"type":"tool_use","id":"t4","name":"Read","input":{"file_path":"src/jwt.rs"}},{"type":"text","text":"Updated src/jwt.rs."}]}}"#
        );
        fs::write(claude_dir.join("sess1.jsonl"), claude_session).unwrap();

        // 2. Codex CLI JSONL with cumulative token_count, reasoning, and function_call
        let codex_dir = root
            .join(".codex")
            .join("sessions")
            .join("2026")
            .join("12")
            .join("22");
        fs::create_dir_all(&codex_dir).unwrap();
        let codex_session = concat!(
            r#"{"type":"session_meta","payload":{"id":"codex-rollout-9","cwd":"/work/query-engine","model":"gpt-5-codex"}}"#,
            "\n",
            r#"{"type":"response_item","payload":{"type":"reasoning","summary":[{"type":"summary_text","text":"Checking SQL planner index selectivity."}]}}"#,
            "\n",
            r#"{"type":"response_item","payload":{"type":"function_call","call_id":"call_1","name":"read_file","arguments":"{\"path\":\"src/planner.rs\"}"}}"#,
            "\n",
            r#"{"type":"response_item","payload":{"type":"function_call_output","call_id":"call_1","output":"fn plan() { /* planner */ }"}}"#,
            "\n",
            r#"{"type":"response_item","payload":{"type":"function_call","call_id":"call_2","name":"read_file","arguments":"{\"path\":\"src/planner.rs\"}"}}"#,
            "\n",
            r#"{"type":"response_item","payload":{"type":"function_call_output","call_id":"call_2","output":"fn plan() { /* planner */ }"}}"#,
            "\n",
            r#"{"type":"response_item","payload":{"type":"message","role":"assistant","content":[{"type":"output_text","text":"Planner inspection complete."}]}}"#,
            "\n",
            r#"{"type":"event_msg","payload":{"type":"token_count","info":{"total_token_usage":{"input_tokens":10000,"cached_input_tokens":6000,"output_tokens":1800,"reasoning_output_tokens":900,"total_tokens":11800}}}}"#
        );
        fs::write(codex_dir.join("rollout-9.jsonl"), codex_session).unwrap();

        // 3. Gemini CLI JSON session with thoughts and tokens
        let gemini_dir = root
            .join(".gemini")
            .join("tmp")
            .join("projhash")
            .join("chats");
        fs::create_dir_all(&gemini_dir).unwrap();
        let gemini_session = r#"{
          "sessionId": "gem-chat-42",
          "projectHash": "abc123",
          "messages": [
            {"id": "1", "type": "user", "content": "Inspect build.rs"},
            {
              "id": "2",
              "type": "gemini",
              "model": "gemini-2.5-pro",
              "content": "Checked build.rs cleanly.",
              "thoughts": [
                {"subject": "Check build script", "description": "Inspecting Cargo build configuration."}
              ],
              "toolCalls": [
                {"id": "g1", "name": "view_file", "args": {"AbsolutePath": "build.rs", "StartLine": 1, "EndLine": 100}, "status": "success", "result": "fn main() {}"},
                {"id": "g2", "name": "view_file", "args": {"AbsolutePath": "build.rs", "StartLine": 101, "EndLine": 200}, "status": "success", "result": "// part 2"}
              ],
              "tokens": {"input": 4000, "output": 300, "cached": 1000, "thoughts": 450, "tool": 100, "total": 4850}
            }
          ]
        }"#;
        fs::write(gemini_dir.join("session-42.json"), gemini_session).unwrap();

        // Non-session Gemini settings file that must be ignored
        fs::write(
            root.join(".gemini").join("settings.json"),
            r#"{"theme":"dark"}"#,
        )
        .unwrap();

        let report = scan_local_sessions(&ScanOptions {
            root_dir: Some(root.clone()),
            agent: AgentFilter::All,
            limit: 10,
        })
        .unwrap();

        assert_eq!(report.sessions_scanned, 3);
        assert_eq!(report.by_agent.len(), 3);
        assert_eq!(report.sessions_with_loops, 1);
        // Claude had 1 dup read (t2 after t1; t4 was after t3 Edit so NOT a dup!), Codex had 1 dup read (call_2), Gemini had paginated reads (1..100, 101..200) so 0 dup reads!
        assert_eq!(report.total_duplicate_reads, 2);
        assert!(report.total_estimated_cost_usd > 0.0);
        assert!(report.total_wasted_cost_usd > 0.0);

        let json = report.to_json();
        assert!(json.contains("\"sessions_scanned\":3"));
        assert!(json.contains("\"claude-sess-1\""));
        assert!(json.contains("\"codex-rollout-9\""));
        assert!(json.contains("\"gem-chat-42\""));

        let svg = render_scan_svg(&report, 1200);
        assert!(svg.starts_with("<svg "));
        assert!(!svg.contains("<style"));
        assert!(svg.contains("thinkxray scan"));
        assert!(svg.contains("</svg>"));

        // Agent filter test
        let codex_only = scan_local_sessions(&ScanOptions {
            root_dir: Some(root.clone()),
            agent: AgentFilter::Codex,
            limit: 10,
        })
        .unwrap();
        assert_eq!(codex_only.sessions_scanned, 1);
        assert_eq!(codex_only.top_sessions[0].agent, AgentKind::Codex);
        assert_eq!(codex_only.top_sessions[0].input_tokens, 4000);
        assert_eq!(codex_only.top_sessions[0].cache_read_tokens, 6000);

        fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn scans_opencode_cursor_and_in_memory_bundles() {
        let root = make_temp_dir("opencode_cursor");

        let oc_dir = root
            .join(".local")
            .join("share")
            .join("opencode")
            .join("storage");
        fs::create_dir_all(&oc_dir).unwrap();
        let oc_json = r#"{
          "info": {
            "id": "oc-sess-1",
            "cwd": "/work/edge-proxy",
            "modelID": "deepseek-v4",
            "tokens": {"input": 8000, "output": 1200, "reasoning": 400, "cache": {"read": 12000, "write": 0}}
          },
          "parts": [
            {"type": "reasoning", "text": "Inspecting proxy config."},
            {"type": "tool", "callID": "oc1", "tool": "read", "state": {"status": "completed", "input": {"file_path": "src/proxy.rs"}, "output": "pub fn serve() {}"}},
            {"type": "tool", "callID": "oc2", "tool": "read", "state": {"status": "completed", "input": {"file_path": "src/proxy.rs"}, "output": "pub fn serve() {}"}},
            {"type": "text", "text": "Proxy checked."}
          ]
        }"#;
        fs::write(oc_dir.join("oc-sess-1.json"), oc_json).unwrap();

        let cursor_dir = root
            .join(".cursor")
            .join("projects")
            .join("demo")
            .join("agent-transcripts");
        fs::create_dir_all(&cursor_dir).unwrap();
        let cursor_jsonl = concat!(
            r#"{"type":"user","sessionId":"cur-01","cwd":"/work/demo","message":{"role":"user","content":"Check Cargo.toml"}}"#,
            "\n",
            r#"{"type":"assistant","sessionId":"cur-01","message":{"id":"cm1","model":"claude-sonnet-4-6","role":"assistant","usage":{"input_tokens":1500,"output_tokens":320,"cache_read_input_tokens":6000},"content":[{"type":"text","text":"Cargo.toml looks valid."}]}}"#
        );
        fs::write(cursor_dir.join("cur-01.jsonl"), cursor_jsonl).unwrap();

        let rep = scan_local_sessions(&ScanOptions {
            root_dir: Some(root.clone()),
            agent: AgentFilter::All,
            limit: 10,
        })
        .unwrap();
        assert_eq!(rep.sessions_scanned, 2);
        assert_eq!(rep.total_duplicate_reads, 1);
        assert!(rep.by_agent.iter().any(|a| a.agent == AgentKind::OpenCode));
        assert!(rep.by_agent.iter().any(|a| a.agent == AgentKind::Cursor));

        // Verify inspect_session_path for hook integration
        let single = inspect_session_path(&oc_dir.join("oc-sess-1.json")).unwrap();
        assert_eq!(single.agent, AgentKind::OpenCode);
        assert_eq!(single.pricing_family, "DeepSeek R1 / V3-V4");
        assert_eq!(single.duplicate_reads_count, 1);

        // Verify pure in-memory scan_bundle_json for WASM
        let bundle = format!(
            "[{{\"name\":{},\"content\":{}}},{{\"name\":{},\"content\":{}}}]",
            escape_json_str("opencode/oc-sess-1.json"),
            escape_json_str(oc_json),
            escape_json_str(".cursor/agent-transcripts/cur-01.jsonl"),
            escape_json_str(cursor_jsonl),
        );
        let mem_rep = scan_bundle_json(&bundle, AgentFilter::All, 10).unwrap();
        assert_eq!(mem_rep.sessions_scanned, 2);
        assert_eq!(mem_rep.total_duplicate_reads, 1);

        fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn errors_when_explicit_dir_missing() {
        let err = scan_local_sessions(&ScanOptions {
            root_dir: Some(PathBuf::from("/nonexistent/thinkxray/path/12345")),
            agent: AgentFilter::All,
            limit: 10,
        })
        .unwrap_err();
        assert!(err.contains("does not exist"));
    }

    #[test]
    fn detects_prefix_cache_collapse_and_dec2026_frontier_pricing() {
        let opus56 = pricing_for_model("claude-opus-5-6", AgentKind::Claude);
        assert_eq!(opus56.family, "Claude Opus 5.5/5.6");
        assert!((opus56.input_per_m - 4.0).abs() < 1e-9);
        assert!((opus56.cache_read_per_m - 0.20).abs() < 1e-9);

        let sonnet56 = pricing_for_model("claude-sonnet-5-6", AgentKind::Claude);
        assert_eq!(sonnet56.family, "Claude Sonnet 5.5/5.6");
        assert!((sonnet56.input_per_m - 2.0).abs() < 1e-9);

        let astra = pricing_for_model("gpt-6.3-astra", AgentKind::Codex);
        assert_eq!(astra.family, "GPT-6.3 Astra");
        assert_eq!(astra.long_ctx_threshold, 272_000);

        let helium = pricing_for_model("gemini-helium", AgentKind::Gemini);
        assert_eq!(helium.family, "Gemini Helium");
        assert!((helium.input_per_m - 1.50).abs() < 1e-9);

        let kimi = pricing_for_model("kimi-k3", AgentKind::OpenCode);
        assert_eq!(kimi.family, "Kimi K3");

        let jsonl = concat!(
            r#"{"type":"user","sessionId":"cache-drop-1","cwd":"/work/alma-app","message":{"role":"user","content":"Audit MCP tool schemas"}}"#,
            "\n",
            r#"{"type":"assistant","sessionId":"cache-drop-1","message":{"id":"m1","model":"claude-opus-5-6","role":"assistant","usage":{"input_tokens":1200,"output_tokens":400,"cache_read_input_tokens":490000,"cache_creation_input_tokens":0},"content":[{"type":"tool_use","id":"t1","name":"Read","input":{"file_path":"src/mcp.rs"}}]}}"#,
            "\n",
            r#"{"type":"user","sessionId":"cache-drop-1","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"t1","content":"pub fn serve() {}"}]}}"#,
            "\n",
            r#"{"type":"assistant","sessionId":"cache-drop-1","message":{"id":"m2","model":"claude-opus-5-6","role":"assistant","usage":{"input_tokens":85000,"output_tokens":350,"cache_read_input_tokens":19000,"cache_creation_input_tokens":42000},"content":[{"type":"tool_use","id":"t2","name":"Read","input":{"file_path":"src/mcp.rs"}},{"type":"text","text":"Checked MCP schema."}]}}"#
        );

        let rep = scan_in_memory_sessions(
            &[(".claude/projects/alma-app/cache-drop-1.jsonl", jsonl)],
            AgentFilter::All,
            10,
        );
        assert_eq!(rep.sessions_scanned, 1);
        assert_eq!(rep.sessions_with_cache_collapse, 1);
        assert_eq!(rep.total_cache_collapse_tokens, 127_000);
        let sess = &rep.top_sessions[0];
        assert_eq!(sess.cache_collapse_count, 1);
        assert!(sess.waste_flags.iter().any(|f| f == "CACHE-DROP(1x)"));
        assert!(sess.waste_flags.iter().any(|f| f == "DUP-READ(1)"));

        let detail = inspect_session_detail_from_str("cache-drop-1.jsonl", jsonl).unwrap();
        assert!(detail.contains("\"tool_events\":["));
        assert!(detail.contains("\"is_duplicate\":true"));
        assert!(detail.contains("\"turn_usage\":["));
        assert!(detail.contains("\"cache_collapse_count\":1"));
    }
}
