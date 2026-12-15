use crate::json::escape_json_str;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TraceFormat {
    RawThink,
    OpenAiChat,
    OpenAiResponses,
    AnthropicMessages,
    ClaudeCodeJsonl,
    GenericTrace,
}

impl TraceFormat {
    pub fn as_str(&self) -> &'static str {
        match self {
            TraceFormat::RawThink => "raw_think",
            TraceFormat::OpenAiChat => "openai_chat",
            TraceFormat::OpenAiResponses => "openai_responses",
            TraceFormat::AnthropicMessages => "anthropic_messages",
            TraceFormat::ClaudeCodeJsonl => "claude_code_jsonl",
            TraceFormat::GenericTrace => "generic_trace",
        }
    }

    pub fn display_name(&self) -> &'static str {
        match self {
            TraceFormat::RawThink => "Raw <think> Trace",
            TraceFormat::OpenAiChat => "OpenAI / DeepSeek Chat JSON",
            TraceFormat::OpenAiResponses => "OpenAI Responses API JSON",
            TraceFormat::AnthropicMessages => "Anthropic Messages JSON",
            TraceFormat::ClaudeCodeJsonl => "Claude Code JSONL Session",
            TraceFormat::GenericTrace => "Generic Agent Trace JSON/JSONL",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Hypothesis,
    Verification,
    Backtrack,
    Oscillation,
    Synthesis,
}

impl Phase {
    pub fn as_str(&self) -> &'static str {
        match self {
            Phase::Hypothesis => "hypothesis",
            Phase::Verification => "verification",
            Phase::Backtrack => "backtrack",
            Phase::Oscillation => "oscillation",
            Phase::Synthesis => "synthesis",
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Phase::Hypothesis => "Hypothesis",
            Phase::Verification => "Verification",
            Phase::Backtrack => "Backtrack",
            Phase::Oscillation => "Oscillation",
            Phase::Synthesis => "Synthesis",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Critical,
    Warning,
    Info,
}

impl Severity {
    pub fn as_str(&self) -> &'static str {
        match self {
            Severity::Critical => "critical",
            Severity::Warning => "warning",
            Severity::Info => "info",
        }
    }
}

#[derive(Debug, Clone)]
pub struct ReasoningSegment {
    pub turn: usize,
    pub text: String,
    pub redacted: bool,
}

#[derive(Debug, Clone)]
pub struct ToolCallRecord {
    pub turn: usize,
    pub id: String,
    pub name: String,
    pub input_excerpt: String,
}

#[derive(Debug, Clone)]
pub struct ToolResultRecord {
    pub turn: usize,
    pub tool_use_id: String,
    pub tool_name: String,
    pub content: String,
    pub is_error: bool,
}

#[derive(Debug, Clone)]
pub struct ParsedTrace {
    pub format: TraceFormat,
    pub user_prompt: String,
    pub reasoning_segments: Vec<ReasoningSegment>,
    pub answer_text: String,
    pub tool_calls: Vec<ToolCallRecord>,
    pub tool_results: Vec<ToolResultRecord>,
    pub unclosed_think: bool,
    pub redacted_reasoning: bool,
    pub reported_reasoning_tokens: Option<u64>,
}

#[derive(Debug, Clone)]
pub struct ReasoningStep {
    pub index: usize,
    pub turn: usize,
    pub phase: Phase,
    pub est_tokens: usize,
    pub char_len: usize,
    pub excerpt: String,
    pub markers: Vec<String>,
    pub is_post_convergence: bool,
}

#[derive(Debug, Clone)]
pub struct LoopSpan {
    pub pattern: String,
    pub repeats: usize,
    pub step_indices: Vec<usize>,
    pub wasted_tokens: usize,
}

#[derive(Debug, Clone)]
pub struct GroundingMismatch {
    pub severity: Severity,
    pub kind: String,
    pub claim: String,
    pub evidence: String,
    pub detail: String,
    pub turn: usize,
}

#[derive(Debug, Clone)]
pub struct Diagnostic {
    pub severity: Severity,
    pub code: String,
    pub title: String,
    pub detail: String,
    pub suggestion: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct PhaseBreakdown {
    pub hypothesis_tokens: usize,
    pub verification_tokens: usize,
    pub backtrack_tokens: usize,
    pub oscillation_tokens: usize,
    pub synthesis_tokens: usize,
}

#[derive(Debug, Clone)]
pub struct AnalysisReport {
    pub format: TraceFormat,
    pub est_think_tokens: usize,
    pub est_answer_tokens: usize,
    pub total_tokens: usize,
    pub overthinking_tax_pct: f64,
    pub wasted_tokens: usize,
    pub first_convergence_step: Option<usize>,
    pub step_count: usize,
    pub backtrack_count: usize,
    pub loop_detected: bool,
    pub max_loop_repeats: usize,
    pub unclosed_think: bool,
    pub empty_answer: bool,
    pub redacted_reasoning: bool,
    pub reported_reasoning_tokens: Option<u64>,
    pub tool_calls_count: usize,
    pub tool_results_count: usize,
    pub grounding_mismatches_count: usize,
    pub phases: PhaseBreakdown,
    pub steps: Vec<ReasoningStep>,
    pub loops: Vec<LoopSpan>,
    pub grounding_mismatches: Vec<GroundingMismatch>,
    pub diagnostics: Vec<Diagnostic>,
    pub answer_excerpt: String,
}

impl AnalysisReport {
    pub fn to_json(&self) -> String {
        let mut out = String::from("{");
        out.push_str(&format!(
            "\"format\":{},\"format_display\":{},",
            escape_json_str(self.format.as_str()),
            escape_json_str(self.format.display_name()),
        ));
        out.push_str(&format!(
            "\"est_think_tokens\":{},\"est_answer_tokens\":{},\"total_tokens\":{},",
            self.est_think_tokens, self.est_answer_tokens, self.total_tokens
        ));
        out.push_str(&format!(
            "\"overthinking_tax_pct\":{:.1},\"wasted_tokens\":{},",
            self.overthinking_tax_pct, self.wasted_tokens
        ));
        match self.first_convergence_step {
            Some(idx) => out.push_str(&format!("\"first_convergence_step\":{idx},")),
            None => out.push_str("\"first_convergence_step\":null,"),
        }
        out.push_str(&format!(
            "\"step_count\":{},\"backtrack_count\":{},\"loop_detected\":{},\"max_loop_repeats\":{},",
            self.step_count, self.backtrack_count, self.loop_detected, self.max_loop_repeats
        ));
        out.push_str(&format!(
            "\"unclosed_think\":{},\"empty_answer\":{},\"redacted_reasoning\":{},",
            self.unclosed_think, self.empty_answer, self.redacted_reasoning
        ));
        match self.reported_reasoning_tokens {
            Some(t) => out.push_str(&format!("\"reported_reasoning_tokens\":{t},")),
            None => out.push_str("\"reported_reasoning_tokens\":null,"),
        }
        out.push_str(&format!(
            "\"tool_calls_count\":{},\"tool_results_count\":{},\"grounding_mismatches_count\":{},",
            self.tool_calls_count, self.tool_results_count, self.grounding_mismatches_count
        ));
        out.push_str(&format!(
            "\"phases\":{{\"hypothesis_tokens\":{},\"verification_tokens\":{},\"backtrack_tokens\":{},\"oscillation_tokens\":{},\"synthesis_tokens\":{}}},",
            self.phases.hypothesis_tokens,
            self.phases.verification_tokens,
            self.phases.backtrack_tokens,
            self.phases.oscillation_tokens,
            self.phases.synthesis_tokens
        ));

        let step_items: Vec<String> = self
            .steps
            .iter()
            .map(|s| {
                let markers: Vec<String> = s.markers.iter().map(|m| escape_json_str(m)).collect();
                format!(
                    "{{\"index\":{},\"turn\":{},\"phase\":{},\"est_tokens\":{},\"char_len\":{},\"is_post_convergence\":{},\"markers\":[{}],\"excerpt\":{}}}",
                    s.index,
                    s.turn,
                    escape_json_str(s.phase.as_str()),
                    s.est_tokens,
                    s.char_len,
                    s.is_post_convergence,
                    markers.join(","),
                    escape_json_str(&s.excerpt)
                )
            })
            .collect();
        out.push_str(&format!("\"steps\":[{}],", step_items.join(",")));

        let loop_items: Vec<String> = self
            .loops
            .iter()
            .map(|l| {
                let idxs: Vec<String> = l.step_indices.iter().map(|i| i.to_string()).collect();
                format!(
                    "{{\"pattern\":{},\"repeats\":{},\"wasted_tokens\":{},\"step_indices\":[{}]}}",
                    escape_json_str(&l.pattern),
                    l.repeats,
                    l.wasted_tokens,
                    idxs.join(",")
                )
            })
            .collect();
        out.push_str(&format!("\"loops\":[{}],", loop_items.join(",")));

        let gm_items: Vec<String> = self
            .grounding_mismatches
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
        out.push_str(&format!(
            "\"grounding_mismatches\":[{}],",
            gm_items.join(",")
        ));

        let diag_items: Vec<String> = self
            .diagnostics
            .iter()
            .map(|d| {
                let sug = match &d.suggestion {
                    Some(s) => escape_json_str(s),
                    None => "null".to_string(),
                };
                format!(
                    "{{\"severity\":{},\"code\":{},\"title\":{},\"detail\":{},\"suggestion\":{}}}",
                    escape_json_str(d.severity.as_str()),
                    escape_json_str(&d.code),
                    escape_json_str(&d.title),
                    escape_json_str(&d.detail),
                    sug
                )
            })
            .collect();
        out.push_str(&format!(
            "\"diagnostics\":[{}],\"answer_excerpt\":{}}}",
            diag_items.join(","),
            escape_json_str(&self.answer_excerpt)
        ));
        out
    }
}

#[derive(Debug, Clone)]
pub struct DiffReport {
    pub before_format: String,
    pub after_format: String,
    pub before_est_think_tokens: usize,
    pub after_est_think_tokens: usize,
    pub token_delta: isize,
    pub token_delta_pct: f64,
    pub before_tax_pct: f64,
    pub after_tax_pct: f64,
    pub tax_delta_pct: f64,
    pub before_backtracks: usize,
    pub after_backtracks: usize,
    pub backtrack_delta: isize,
    pub before_loop_detected: bool,
    pub after_loop_detected: bool,
    pub before_grounding_mismatches: usize,
    pub after_grounding_mismatches: usize,
    pub grounding_delta: isize,
    pub regression_detected: bool,
    pub summary: String,
}

impl DiffReport {
    pub fn to_json(&self) -> String {
        format!(
            concat!(
                "{{\"before_format\":{},\"after_format\":{},",
                "\"before_est_think_tokens\":{},\"after_est_think_tokens\":{},\"token_delta\":{},\"token_delta_pct\":{:.1},",
                "\"before_overthinking_tax_pct\":{:.1},\"after_overthinking_tax_pct\":{:.1},\"tax_delta_pct\":{:.1},",
                "\"before_backtracks\":{},\"after_backtracks\":{},\"backtrack_delta\":{},",
                "\"before_loop_detected\":{},\"after_loop_detected\":{},",
                "\"before_grounding_mismatches\":{},\"after_grounding_mismatches\":{},\"grounding_delta\":{},",
                "\"regression_detected\":{},\"summary\":{}}}"
            ),
            escape_json_str(&self.before_format),
            escape_json_str(&self.after_format),
            self.before_est_think_tokens,
            self.after_est_think_tokens,
            self.token_delta,
            self.token_delta_pct,
            self.before_tax_pct,
            self.after_tax_pct,
            self.tax_delta_pct,
            self.before_backtracks,
            self.after_backtracks,
            self.backtrack_delta,
            self.before_loop_detected,
            self.after_loop_detected,
            self.before_grounding_mismatches,
            self.after_grounding_mismatches,
            self.grounding_delta,
            self.regression_detected,
            escape_json_str(&self.summary)
        )
    }
}
