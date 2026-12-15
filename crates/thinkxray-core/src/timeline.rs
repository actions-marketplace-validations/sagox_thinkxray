use crate::model::{AnalysisReport, Phase};
use crate::parser::clip_excerpt;

pub fn render_timeline_svg(report: &AnalysisReport, width: u32) -> String {
    let svg_w = width.max(680) as f64;
    let pad = 18.0;
    let inner_w = svg_w - pad * 2.0;

    let header_h = 62.0;
    let phase_bar_y = header_h + 18.0;
    let phase_bar_h = 26.0;
    let strip_y = phase_bar_y + phase_bar_h + 34.0;
    let strip_h = 46.0;
    let heatmap_y = strip_y + strip_h + 18.0;
    let heatmap_h = 14.0;
    let footer_h = 44.0;
    let svg_h = heatmap_y + heatmap_h + footer_h;

    let total_think = report.est_think_tokens.max(1) as f64;

    let mut out = String::new();
    out.push_str(&format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {svg_w:.0} {svg_h:.0}" width="100%" role="img" aria-label="thinkxray Reasoning Phase Strip and Loop Heatmap">"##
    ));
    out.push('\n');
    out.push_str(
        r##"<style>
  .bg { fill: #0d1117; }
  .title { fill: #e6edf3; font: 600 15px ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace; }
  .subtitle { fill: #8b949e; font: 12px ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace; }
  .section-label { fill: #c9d1d9; font: 600 11px ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace; }
  .bar-text { fill: #0d1117; font: 700 11px ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace; pointer-events: none; }
  .seg { stroke: #0d1117; stroke-width: 1.2; rx: 3; ry: 3; transition: opacity 0.12s; }
  .seg:hover { opacity: 0.85; stroke: #ffffff; stroke-width: 1.6; }
  .legend-text { fill: #c9d1d9; font: 11px ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace; }
</style>
"##,
    );

    out.push_str(&format!(
        r##"<rect class="bg" x="0" y="0" width="{svg_w:.0}" height="{svg_h:.0}" rx="8" />"##
    ));
    out.push('\n');

    let conv_label = match report.first_convergence_step {
        Some(idx) => format!("conv@step {}", idx + 1),
        None => "no convergence".to_string(),
    };
    out.push_str(&format!(
        r##"<text class="title" x="{pad}" y="28">thinkxray Reasoning Timeline — {} (~{} est think tokens)</text>"##,
        escape_xml(report.format.display_name()),
        report.est_think_tokens
    ));
    out.push('\n');
    out.push_str(&format!(
        r##"<text class="subtitle" x="{pad}" y="48">overthinking tax: {:.1}% (~{} wasted) · backtracks: {} · loop: {} · grounding mismatches: {} · {}</text>"##,
        report.overthinking_tax_pct,
        report.wasted_tokens,
        report.backtrack_count,
        if report.loop_detected {
            format!("YES ({}x)", report.max_loop_repeats)
        } else {
            "no".to_string()
        },
        report.grounding_mismatches_count,
        escape_xml(&conv_label)
    ));
    out.push('\n');

    // Row 1: Aggregated Phase Distribution Stacked Bar
    out.push_str(&format!(
        r##"<text class="section-label" x="{pad}" y="{:.1}">AGGREGATED PHASE MIX</text>"##,
        phase_bar_y - 6.0
    ));
    out.push('\n');

    let phase_buckets = [
        (Phase::Hypothesis, report.phases.hypothesis_tokens),
        (Phase::Verification, report.phases.verification_tokens),
        (Phase::Backtrack, report.phases.backtrack_tokens),
        (Phase::Oscillation, report.phases.oscillation_tokens),
        (Phase::Synthesis, report.phases.synthesis_tokens),
    ];

    if report.steps.is_empty() {
        out.push_str(&format!(
            r##"<rect class="seg" x="{pad:.2}" y="{phase_bar_y:.2}" width="{inner_w:.2}" height="{phase_bar_h:.2}" fill="#30363d" />"##
        ));
        out.push('\n');
    } else {
        let mut cursor_x = pad;
        for (phase, tokens) in phase_buckets {
            if tokens == 0 {
                continue;
            }
            let pct = (tokens as f64 / total_think) * 100.0;
            let w = ((tokens as f64 / total_think) * inner_w).max(3.0);
            let clamped_w = w.min((pad + inner_w) - cursor_x).max(0.0);
            if clamped_w <= 0.0 {
                continue;
            }
            let tip = format!("{}: ~{} est tokens ({:.1}%)", phase.label(), tokens, pct);
            out.push_str(&format!(
                r#"<g><title>{}</title><rect class="seg" x="{:.2}" y="{:.2}" width="{:.2}" height="{:.2}" fill="{}" />"#,
                escape_xml(&tip),
                cursor_x,
                phase_bar_y,
                clamped_w,
                phase_bar_h,
                phase_color(phase)
            ));
            if clamped_w >= 66.0 {
                let txt = format!("{} {:.0}%", phase.label(), pct);
                let max_chars = ((clamped_w - 8.0) / 6.8).floor() as usize;
                out.push_str(&format!(
                    r#"<text class="bar-text" x="{:.2}" y="{:.2}">{}</text>"#,
                    cursor_x + 6.0,
                    phase_bar_y + 17.0,
                    escape_xml(&clip_excerpt(&txt, max_chars))
                ));
            }
            out.push_str("</g>\n");
            cursor_x += clamped_w;
        }
    }

    // Row 2: Chronological Step Strip + Loop / Post-Convergence Heatmap
    out.push_str(&format!(
        r##"<text class="section-label" x="{pad}" y="{:.1}">CHRONOLOGICAL STEP STRIP &amp; LOOP HEATMAP ({} steps)</text>"##,
        strip_y - 6.0,
        report.steps.len()
    ));
    out.push('\n');

    let mut step_x = pad;
    let sum_step_tokens: usize = report.steps.iter().map(|s| s.est_tokens.max(1)).sum();
    let step_denom = sum_step_tokens.max(1) as f64;

    for step in &report.steps {
        let share = (step.est_tokens as f64 / total_think) * 100.0;
        let raw_w = (step.est_tokens.max(1) as f64 / step_denom) * inner_w;
        let w = raw_w.min((pad + inner_w) - step_x).max(2.0);
        let markers_str = if step.markers.is_empty() {
            "none".to_string()
        } else {
            step.markers.join(", ")
        };
        let conv_note = if report.first_convergence_step == Some(step.index) {
            " [FIRST CONVERGENCE]"
        } else if step.is_post_convergence {
            " [POST-CONVERGENCE CHURN]"
        } else {
            ""
        };
        let tip = format!(
            "Step {} (turn {}) | {} | ~{} est tokens ({:.1}%) | markers: {}{} | {}",
            step.index + 1,
            step.turn,
            step.phase.label(),
            step.est_tokens,
            share,
            markers_str,
            conv_note,
            step.excerpt
        );

        out.push_str(&format!(
            r#"<g><title>{}</title><rect class="seg" x="{:.2}" y="{:.2}" width="{:.2}" height="{:.2}" fill="{}" />"#,
            escape_xml(&tip),
            step_x,
            strip_y,
            w,
            strip_h,
            phase_color(step.phase)
        ));

        if w >= 52.0 {
            let txt = format!("#{} {:.0}%", step.index + 1, share);
            let max_chars = ((w - 8.0) / 6.8).floor() as usize;
            out.push_str(&format!(
                r#"<text class="bar-text" x="{:.2}" y="{:.2}">{}</text>"#,
                step_x + 5.0,
                strip_y + 27.0,
                escape_xml(&clip_excerpt(&txt, max_chars))
            ));
        }
        out.push_str("</g>\n");

        // Heatmap track underneath each step: Red = oscillation, Amber = backtrack/post-conv churn, Dark = clean
        let heat_color = if step.phase == Phase::Oscillation {
            "#ff6b6b"
        } else if step.phase == Phase::Backtrack || step.is_post_convergence {
            "#f7b267"
        } else if report.first_convergence_step == Some(step.index) {
            "#4ecdc4"
        } else {
            "#21262d"
        };
        out.push_str(&format!(
            r#"<g><title>{}</title><rect class="seg" x="{:.2}" y="{:.2}" width="{:.2}" height="{:.2}" fill="{}" /></g>"#,
            escape_xml(&tip),
            step_x,
            heatmap_y,
            w,
            heatmap_h,
            heat_color
        ));
        out.push('\n');

        // Pin marker above first convergence step
        if report.first_convergence_step == Some(step.index) {
            let pin_x = step_x + (w / 2.0).min(12.0);
            out.push_str(&format!(
                r##"<line x1="{pin_x:.2}" y1="{:.2}" x2="{pin_x:.2}" y2="{:.2}" stroke="#ffffff" stroke-width="1.5" stroke-dasharray="3,2" />"##,
                strip_y - 3.0,
                heatmap_y + heatmap_h + 2.0
            ));
            out.push('\n');
        }

        step_x += w;
    }

    // Legend footer
    let legend_y = svg_h - 14.0;
    let legend_items = [
        (Phase::Hypothesis, "Hypothesis"),
        (Phase::Verification, "Verification"),
        (Phase::Backtrack, "Backtrack"),
        (Phase::Oscillation, "Oscillation Loop"),
        (Phase::Synthesis, "Synthesis"),
    ];
    let mut lx = pad;
    for (phase, label) in legend_items {
        out.push_str(&format!(
            r##"<rect x="{lx:.1}" y="{:.1}" width="10" height="10" rx="2" fill="{}" />"##,
            legend_y - 9.0,
            phase_color(phase)
        ));
        out.push_str(&format!(
            r##"<text class="legend-text" x="{:.1}" y="{legend_y:.1}">{label}</text>"##,
            lx + 14.0
        ));
        lx += 24.0 + (label.len() as f64) * 6.8 + 14.0;
    }

    out.push_str("\n</svg>\n");
    out
}

fn phase_color(phase: Phase) -> &'static str {
    match phase {
        Phase::Hypothesis => "#7dd3fc",
        Phase::Verification => "#4ecdc4",
        Phase::Backtrack => "#f7b267",
        Phase::Oscillation => "#ff6b6b",
        Phase::Synthesis => "#c084fc",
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
    use crate::analyzer::analyze_str;

    #[test]
    fn renders_valid_timeline_svg() {
        let trace =
            "<think>Initial check.\n\nWait, let me double-check.\n\nTherefore 42.</think>\n42";
        let rep = analyze_str(trace).unwrap();
        let svg = render_timeline_svg(&rep, 1100);
        assert!(svg.starts_with("<svg "));
        assert!(svg.contains("thinkxray Reasoning Timeline"));
        assert!(svg.contains("Oscillation Loop"));
        assert!(svg.contains("</svg>"));
    }
}
