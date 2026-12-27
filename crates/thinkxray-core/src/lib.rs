pub mod analyzer;
pub mod diff;
pub mod json;
pub mod local_scan;
pub mod model;
pub mod parser;
pub mod share;
pub mod timeline;

pub use analyzer::{analyze_parsed, analyze_str, estimate_tokens, verify_tool_grounding};
pub use diff::{diff_reports, diff_traces};
pub use local_scan::{
    fmt_compact_num, inspect_session_detail_from_str, inspect_session_detail_json,
    inspect_session_path, pricing_for_model, render_scan_svg, scan_bundle_json,
    scan_in_memory_sessions, scan_local_sessions, AgentBreakdown, AgentFilter, AgentKind,
    DuplicateReadHotspot, ModelPricing, ScanOptions, ScanReport, SessionDiagnostic,
};
pub use model::{
    AnalysisReport, Diagnostic, DiffReport, GroundingMismatch, LoopSpan, ParsedTrace, Phase,
    PhaseBreakdown, ReasoningStep, Severity, TraceFormat,
};
pub use parser::parse_trace;
pub use timeline::render_timeline_svg;
