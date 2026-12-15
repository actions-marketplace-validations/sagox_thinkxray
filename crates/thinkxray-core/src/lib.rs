pub mod analyzer;
pub mod diff;
pub mod json;
pub mod model;
pub mod parser;
pub mod share;
pub mod timeline;

pub use analyzer::{analyze_parsed, analyze_str, estimate_tokens, verify_tool_grounding};
pub use diff::{diff_reports, diff_traces};
pub use model::{
    AnalysisReport, Diagnostic, DiffReport, GroundingMismatch, LoopSpan, ParsedTrace, Phase,
    PhaseBreakdown, ReasoningStep, Severity, TraceFormat,
};
pub use parser::parse_trace;
pub use timeline::render_timeline_svg;
