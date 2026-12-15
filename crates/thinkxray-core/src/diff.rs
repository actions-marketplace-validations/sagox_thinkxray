use crate::analyzer::analyze_str;
use crate::model::{AnalysisReport, DiffReport};

pub fn diff_traces(
    before: &str,
    after: &str,
    max_tax_delta_pct: f64,
) -> Result<DiffReport, String> {
    let b = analyze_str(before)?;
    let a = analyze_str(after)?;
    Ok(diff_reports(&b, &a, max_tax_delta_pct))
}

pub fn diff_reports(
    before: &AnalysisReport,
    after: &AnalysisReport,
    max_tax_delta_pct: f64,
) -> DiffReport {
    let token_delta = after.est_think_tokens as isize - before.est_think_tokens as isize;
    let token_delta_pct = if before.est_think_tokens > 0 {
        (token_delta as f64 / before.est_think_tokens as f64) * 100.0
    } else if after.est_think_tokens > 0 {
        100.0
    } else {
        0.0
    };

    let tax_delta_pct = after.overthinking_tax_pct - before.overthinking_tax_pct;
    let backtrack_delta = after.backtrack_count as isize - before.backtrack_count as isize;
    let grounding_delta =
        after.grounding_mismatches_count as isize - before.grounding_mismatches_count as isize;

    let regression_detected = tax_delta_pct > max_tax_delta_pct
        || (!before.loop_detected && after.loop_detected)
        || after.grounding_mismatches_count > before.grounding_mismatches_count;

    let status = if regression_detected {
        "Regressed"
    } else if token_delta < 0
        || tax_delta_pct < -1.0
        || (before.loop_detected && !after.loop_detected)
    {
        "Improved"
    } else {
        "Stable"
    };

    let summary = format!(
        "{status}: {} -> {} est think tokens ({:+.1}%), overthinking tax {:.1}% -> {:.1}% ({:+.1} pp), backtracks {} -> {}",
        before.est_think_tokens,
        after.est_think_tokens,
        token_delta_pct,
        before.overthinking_tax_pct,
        after.overthinking_tax_pct,
        tax_delta_pct,
        before.backtrack_count,
        after.backtrack_count
    );

    DiffReport {
        before_format: before.format.display_name().to_string(),
        after_format: after.format.display_name().to_string(),
        before_est_think_tokens: before.est_think_tokens,
        after_est_think_tokens: after.est_think_tokens,
        token_delta,
        token_delta_pct,
        before_tax_pct: before.overthinking_tax_pct,
        after_tax_pct: after.overthinking_tax_pct,
        tax_delta_pct,
        before_backtracks: before.backtrack_count,
        after_backtracks: after.backtrack_count,
        backtrack_delta,
        before_loop_detected: before.loop_detected,
        after_loop_detected: after.loop_detected,
        before_grounding_mismatches: before.grounding_mismatches_count,
        after_grounding_mismatches: after.grounding_mismatches_count,
        grounding_delta,
        regression_detected,
        summary,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diff_detects_improvement_and_regression() {
        let loop_trace = "<think>First compute 2+2=4.\n\nWait, let me double-check 2+2 again.\n\nWait, let me double-check 2+2 again.\n\nWait, let me double-check 2+2 again.\n\nTherefore 4.</think>\n4";
        let clean_trace = "<think>Compute 2+2=4. Therefore 4.</think>\n4";

        let imp = diff_traces(loop_trace, clean_trace, 5.0).unwrap();
        assert!(!imp.regression_detected);
        assert!(imp.token_delta < 0);
        assert!(imp.tax_delta_pct < 0.0);

        let reg = diff_traces(clean_trace, loop_trace, 5.0).unwrap();
        assert!(reg.regression_detected);
        assert!(reg.after_loop_detected);
    }
}
