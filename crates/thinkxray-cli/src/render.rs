use thinkxray_core::model::{AnalysisReport, DiffReport};

pub fn render_analysis_text(report: &AnalysisReport, share_url: Option<&str>) -> String {
    let mut out = String::new();
    let conv = match report.first_convergence_step {
        Some(idx) => format!("step {}/{}", idx + 1, report.step_count),
        None => "n/a".to_string(),
    };
    out.push_str(&format!(
        "thinkxray — {} | est_think_tokens: {} | overthinking_tax: {:.1}% (~{} wasted) | backtracks: {} | loop: {}\n",
        report.format.display_name(),
        report.est_think_tokens,
        report.overthinking_tax_pct,
        report.wasted_tokens,
        report.backtrack_count,
        if report.loop_detected {
            format!("YES ({}x)", report.max_loop_repeats)
        } else {
            "no".to_string()
        }
    ));
    out.push_str(&format!(
        "Answer est_tokens: {} | First convergence: {} | Tool calls/results: {}/{} | Grounding mismatches: {}\n",
        report.est_answer_tokens,
        conv,
        report.tool_calls_count,
        report.tool_results_count,
        report.grounding_mismatches_count
    ));
    out.push_str(&format!(
        "Phase Mix (est tokens): Hypothesis={} | Verification={} | Backtrack={} | Oscillation={} | Synthesis={}\n",
        report.phases.hypothesis_tokens,
        report.phases.verification_tokens,
        report.phases.backtrack_tokens,
        report.phases.oscillation_tokens,
        report.phases.synthesis_tokens
    ));

    if !report.steps.is_empty() {
        out.push_str("\nSteps:\n");
        for step in &report.steps {
            let markers = if step.markers.is_empty() {
                String::new()
            } else {
                format!(" [{}]", step.markers.join(", "))
            };
            let conv_tag = if report.first_convergence_step == Some(step.index) {
                " *CONVERGED*"
            } else if step.is_post_convergence {
                " ~post-conv~"
            } else {
                ""
            };
            out.push_str(&format!(
                "  #{:<2} {:<12} ~{:>4} tok  {}{}{}\n",
                step.index + 1,
                step.phase.label(),
                step.est_tokens,
                step.excerpt,
                markers,
                conv_tag
            ));
        }
    }

    if !report.loops.is_empty() {
        out.push_str("\nDetected Loops:\n");
        for l in &report.loops {
            let steps: Vec<String> = l
                .step_indices
                .iter()
                .map(|i| format!("#{}", i + 1))
                .collect();
            out.push_str(&format!(
                "  - {}x repeats across [{}] (~{} wasted tokens): \"{}\"\n",
                l.repeats,
                steps.join(", "),
                l.wasted_tokens,
                l.pattern
            ));
        }
    }

    if !report.grounding_mismatches.is_empty() {
        out.push_str("\nTool-Output Grounding Mismatches:\n");
        for g in &report.grounding_mismatches {
            out.push_str(&format!(
                "  [{}] {}: {}\n    Evidence: {}\n",
                g.severity.as_str().to_uppercase(),
                g.kind,
                g.detail,
                g.evidence
            ));
        }
    }

    if !report.diagnostics.is_empty() {
        out.push_str("\nDiagnostics:\n");
        for d in &report.diagnostics {
            out.push_str(&format!(
                "  [{}] {}\n",
                d.severity.as_str().to_uppercase(),
                d.title
            ));
            out.push_str(&format!("         {}\n", d.detail));
            if let Some(sug) = &d.suggestion {
                out.push_str(&format!("         Fix: {sug}\n"));
            }
        }
    }

    if let Some(url) = share_url {
        out.push_str(&format!("\nShareable #trace= URL:\n  {url}\n"));
    }
    out
}

pub fn render_analysis_markdown(report: &AnalysisReport, share_url: Option<&str>) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "### thinkxray Report ({})\n\n",
        report.format.display_name()
    ));
    out.push_str("| Metric | Value |\n|---|---|\n");
    out.push_str(&format!(
        "| Est. Think Tokens | {} |\n",
        report.est_think_tokens
    ));
    out.push_str(&format!(
        "| Overthinking Tax | {:.1}% (~{} wasted tokens) |\n",
        report.overthinking_tax_pct, report.wasted_tokens
    ));
    out.push_str(&format!("| Backtracks | {} |\n", report.backtrack_count));
    out.push_str(&format!(
        "| Loop Detected | {} |\n",
        if report.loop_detected {
            format!("YES ({}x repeats)", report.max_loop_repeats)
        } else {
            "No".to_string()
        }
    ));
    out.push_str(&format!(
        "| Tool Grounding Mismatches | {} |\n",
        report.grounding_mismatches_count
    ));
    out.push_str(&format!(
        "| Unclosed `<think>` | {} |\n\n",
        if report.unclosed_think { "Yes" } else { "No" }
    ));

    if !report.grounding_mismatches.is_empty() {
        out.push_str("#### Tool-Output Grounding Mismatches\n\n");
        for g in &report.grounding_mismatches {
            out.push_str(&format!(
                "- **[{}]** `{}`: {} (`{}`)\n",
                g.severity.as_str().to_uppercase(),
                g.kind,
                g.detail,
                g.evidence
            ));
        }
        out.push('\n');
    }

    if !report.diagnostics.is_empty() {
        out.push_str("#### Diagnostics\n\n");
        for d in &report.diagnostics {
            out.push_str(&format!(
                "- **[{}]** {} — {}\n",
                d.severity.as_str().to_uppercase(),
                d.title,
                d.detail
            ));
        }
        out.push('\n');
    }

    if let Some(url) = share_url {
        out.push_str(&format!("[Open zero-upload trace timeline]({url})\n"));
    }
    out
}

pub fn render_diff_text(diff: &DiffReport, share_url: Option<&str>) -> String {
    let mut out = String::new();
    out.push_str(&format!("thinkxray diff — {}\n", diff.summary));
    out.push_str(&format!(
        "  Est Think Tokens : {} -> {} ({:+} / {:+.1}%)\n",
        diff.before_est_think_tokens,
        diff.after_est_think_tokens,
        diff.token_delta,
        diff.token_delta_pct
    ));
    out.push_str(&format!(
        "  Overthinking Tax : {:.1}% -> {:.1}% ({:+.1} pp)\n",
        diff.before_tax_pct, diff.after_tax_pct, diff.tax_delta_pct
    ));
    out.push_str(&format!(
        "  Backtracks       : {} -> {} ({:+})\n",
        diff.before_backtracks, diff.after_backtracks, diff.backtrack_delta
    ));
    out.push_str(&format!(
        "  Loop Detected    : {} -> {}\n",
        diff.before_loop_detected, diff.after_loop_detected
    ));
    out.push_str(&format!(
        "  Grounding Issues : {} -> {} ({:+})\n",
        diff.before_grounding_mismatches, diff.after_grounding_mismatches, diff.grounding_delta
    ));
    if let Some(url) = share_url {
        out.push_str(&format!("\nShareable #trace= URL (after):\n  {url}\n"));
    }
    out
}

pub fn render_diff_markdown(diff: &DiffReport, share_url: Option<&str>) -> String {
    let mut out = String::new();
    out.push_str(&format!("### thinkxray Diff — {}\n\n", diff.summary));
    out.push_str("| Metric | Before | After | Delta |\n|---|---|---|---|\n");
    out.push_str(&format!(
        "| Est. Think Tokens | {} | {} | {:+} ({:+.1}%) |\n",
        diff.before_est_think_tokens,
        diff.after_est_think_tokens,
        diff.token_delta,
        diff.token_delta_pct
    ));
    out.push_str(&format!(
        "| Overthinking Tax | {:.1}% | {:.1}% | {:+.1} pp |\n",
        diff.before_tax_pct, diff.after_tax_pct, diff.tax_delta_pct
    ));
    out.push_str(&format!(
        "| Backtracks | {} | {} | {:+} |\n",
        diff.before_backtracks, diff.after_backtracks, diff.backtrack_delta
    ));
    out.push_str(&format!(
        "| Loop Detected | {} | {} | - |\n",
        diff.before_loop_detected, diff.after_loop_detected
    ));
    out.push_str(&format!(
        "| Grounding Mismatches | {} | {} | {:+} |\n\n",
        diff.before_grounding_mismatches, diff.after_grounding_mismatches, diff.grounding_delta
    ));
    if let Some(url) = share_url {
        out.push_str(&format!("[Open zero-upload trace timeline]({url})\n"));
    }
    out
}
