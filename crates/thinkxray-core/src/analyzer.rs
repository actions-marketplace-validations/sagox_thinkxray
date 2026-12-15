use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::model::{
    AnalysisReport, Diagnostic, GroundingMismatch, LoopSpan, ParsedTrace, Phase, PhaseBreakdown,
    ReasoningStep, Severity, ToolResultRecord,
};
use crate::parser::{clip_excerpt, parse_trace};

pub fn estimate_tokens(text: &str) -> usize {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        0
    } else {
        trimmed.chars().count().div_ceil(4).max(1)
    }
}

pub fn analyze_str(input: &str) -> Result<AnalysisReport, String> {
    let parsed = parse_trace(input)?;
    Ok(analyze_parsed(&parsed))
}

pub fn analyze_parsed(parsed: &ParsedTrace) -> AnalysisReport {
    let raw_chunks = segment_reasoning(parsed);
    let mut steps = Vec::with_capacity(raw_chunks.len());

    for (idx, (turn, text)) in raw_chunks.into_iter().enumerate() {
        let (mut phase, mut markers) = classify_step(&text);
        let est_tokens = estimate_tokens(&text);
        if text.starts_with("[Encrypted") || text.starts_with("[Redacted") {
            phase = Phase::Hypothesis;
            markers.push("redacted".to_string());
        }
        steps.push(ReasoningStep {
            index: idx,
            turn,
            phase,
            est_tokens,
            char_len: text.chars().count(),
            excerpt: clip_excerpt(&text, 140),
            markers,
            is_post_convergence: false,
        });
    }

    // Detect oscillation / repeating n-gram loops and Jaccard step duplicates
    let step_texts: Vec<String> = segment_reasoning(parsed)
        .into_iter()
        .map(|(_, t)| t)
        .collect();
    let loops = detect_loops(&step_texts, &mut steps);
    let loop_detected = !loops.is_empty();
    let max_loop_repeats = loops.iter().map(|l| l.repeats).max().unwrap_or(0);

    // First convergence point & post-convergence churn
    let first_convergence_step =
        detect_convergence_and_churn(&step_texts, &parsed.answer_text, &mut steps);

    // Aggregate metrics
    let mut phases = PhaseBreakdown::default();
    let mut backtrack_count = 0usize;
    let mut wasted_tokens = 0usize;
    let mut est_think_tokens = 0usize;

    for step in &steps {
        est_think_tokens += step.est_tokens;
        match step.phase {
            Phase::Hypothesis => phases.hypothesis_tokens += step.est_tokens,
            Phase::Verification => phases.verification_tokens += step.est_tokens,
            Phase::Backtrack => {
                phases.backtrack_tokens += step.est_tokens;
                backtrack_count += 1;
            }
            Phase::Oscillation => phases.oscillation_tokens += step.est_tokens,
            Phase::Synthesis => phases.synthesis_tokens += step.est_tokens,
        }
        if matches!(step.phase, Phase::Backtrack | Phase::Oscillation) || step.is_post_convergence {
            wasted_tokens += step.est_tokens;
        }
    }

    let est_answer_tokens = estimate_tokens(&parsed.answer_text);
    let total_tokens = est_think_tokens + est_answer_tokens;
    let overthinking_tax_pct = if est_think_tokens > 0 {
        ((wasted_tokens as f64 / est_think_tokens as f64) * 100.0).min(100.0)
    } else {
        0.0
    };

    let empty_answer = parsed.answer_text.trim().is_empty() && est_think_tokens > 0;

    // Grounding verification against tool_results
    let grounding_mismatches = verify_tool_grounding(parsed);
    let grounding_mismatches_count = grounding_mismatches.len();

    // Diagnostics synthesis
    let mut diagnostics = Vec::new();
    if parsed.unclosed_think {
        diagnostics.push(Diagnostic {
            severity: Severity::Critical,
            code: "UNCLOSED_THINK".to_string(),
            title: "Unclosed reasoning block (budget exhaustion)".to_string(),
            detail: "Reasoning trace reached EOF without a closing </think> tag; final answer is missing or truncated.".to_string(),
            suggestion: Some("Increase max_tokens / reasoning budget or add an earlier synthesis checkpoint.".to_string()),
        });
    } else if empty_answer {
        diagnostics.push(Diagnostic {
            severity: Severity::Warning,
            code: "EMPTY_ANSWER".to_string(),
            title: "Empty final answer after reasoning".to_string(),
            detail: format!("Model spent ~{est_think_tokens} est tokens reasoning but produced no final answer text."),
            suggestion: Some("Check max_tokens ceiling or stop sequences.".to_string()),
        });
    }

    if parsed.redacted_reasoning {
        diagnostics.push(Diagnostic {
            severity: Severity::Info,
            code: "REDACTED_COT".to_string(),
            title: "Provider redacted raw chain-of-thought".to_string(),
            detail: "Trace contains encrypted/redacted reasoning blocks with no raw tokens exposed; phase & loop metrics reflect visible summary text only.".to_string(),
            suggestion: None,
        });
    }

    if loop_detected {
        diagnostics.push(Diagnostic {
            severity: Severity::Critical,
            code: "OSCILLATION_LOOP".to_string(),
            title: format!("Reasoning oscillation loop detected (max {max_loop_repeats}x repeats)"),
            detail: format!(
                "Detected {} repeated reasoning span(s) wasting ~{} est tokens.",
                loops.len(),
                loops.iter().map(|l| l.wasted_tokens).sum::<usize>()
            ),
            suggestion: Some(
                "Lower reasoning_effort, add repetition penalty, or constrain tool-retry budget."
                    .to_string(),
            ),
        });
    }

    if overthinking_tax_pct >= 35.0 {
        diagnostics.push(Diagnostic {
            severity: Severity::Critical,
            code: "HIGH_OVERTHINKING_TAX".to_string(),
            title: format!("High Overthinking Tax: {:.1}% (~{} wasted est tokens)", overthinking_tax_pct, wasted_tokens),
            detail: format!("{backtrack_count} backtrack pivot(s) and post-convergence churn consumed {:.1}% of reasoning tokens.", overthinking_tax_pct),
            suggestion: Some("Try medium reasoning effort or instruct the model not to re-verify once a tool output confirms the result.".to_string()),
        });
    } else if overthinking_tax_pct >= 18.0 {
        diagnostics.push(Diagnostic {
            severity: Severity::Warning,
            code: "MODERATE_OVERTHINKING_TAX".to_string(),
            title: format!(
                "Elevated Overthinking Tax: {:.1}% (~{} wasted est tokens)",
                overthinking_tax_pct, wasted_tokens
            ),
            detail: format!(
                "{backtrack_count} backtrack pivot(s) detected across {} steps.",
                steps.len()
            ),
            suggestion: Some(
                "Review pivot steps to see if ambiguous prompt constraints triggered self-doubt."
                    .to_string(),
            ),
        });
    }

    for gm in &grounding_mismatches {
        diagnostics.push(Diagnostic {
            severity: gm.severity,
            code: format!("GROUNDING_{}", gm.kind.to_ascii_uppercase()),
            title: format!("Tool-output grounding mismatch ({})", gm.kind),
            detail: gm.detail.clone(),
            suggestion: Some("Verify final answer claims directly against observed tool output tokens before accepting.".to_string()),
        });
    }

    AnalysisReport {
        format: parsed.format,
        est_think_tokens,
        est_answer_tokens,
        total_tokens,
        overthinking_tax_pct,
        wasted_tokens,
        first_convergence_step,
        step_count: steps.len(),
        backtrack_count,
        loop_detected,
        max_loop_repeats,
        unclosed_think: parsed.unclosed_think,
        empty_answer,
        redacted_reasoning: parsed.redacted_reasoning,
        reported_reasoning_tokens: parsed.reported_reasoning_tokens,
        tool_calls_count: parsed.tool_calls.len(),
        tool_results_count: parsed.tool_results.len(),
        grounding_mismatches_count,
        phases,
        steps,
        loops,
        grounding_mismatches,
        diagnostics,
        answer_excerpt: clip_excerpt(&parsed.answer_text, 180),
    }
}

fn segment_reasoning(parsed: &ParsedTrace) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    for seg in &parsed.reasoning_segments {
        let mut current = String::new();
        for raw_line in seg.text.lines() {
            let line = raw_line.trim();
            if line.is_empty() {
                if !current.trim().is_empty() {
                    out.push((seg.turn, current.trim().to_string()));
                    current.clear();
                }
                continue;
            }
            let starts_new_marker = !current.trim().is_empty()
                && (starts_with_pivot_or_phase(line) || current.chars().count() > 360);
            if starts_new_marker {
                out.push((seg.turn, current.trim().to_string()));
                current.clear();
            }
            if !current.is_empty() {
                current.push(' ');
            }
            current.push_str(line);
        }
        if !current.trim().is_empty() {
            out.push((seg.turn, current.trim().to_string()));
        }
    }
    out
}

const BACKTRACK_MARKERS: &[&str] = &[
    "no, wait",
    "wait a second",
    "wait a minute",
    "hold on",
    "let me re-check",
    "let me recheck",
    "let me double-check",
    "let me double check",
    "let me check again",
    "on second thought",
    "scratch that",
    "i made a mistake",
    "that's wrong",
    "that is wrong",
    "alternatively",
    "actually,",
    "actually ",
    "wait,",
    "wait.",
    "wait ",
    "hmm,",
    "hmm.",
    "hmm ",
];

const SYNTHESIS_MARKERS: &[&str] = &[
    "in conclusion",
    "so the final",
    "final answer",
    "to summarize",
    "in summary",
    "therefore,",
    "therefore ",
    "thus,",
    "hence,",
];

const VERIFICATION_MARKERS: &[&str] = &[
    "let's verify",
    "let me verify",
    "let's check",
    "let me check",
    "sanity check",
    "confirming",
    "plugging in",
    "substituting",
    "from the tool",
    "tool output",
    "verify ",
    "checking ",
];

fn starts_with_pivot_or_phase(line: &str) -> bool {
    let lower = line.to_ascii_lowercase();
    for m in BACKTRACK_MARKERS
        .iter()
        .chain(SYNTHESIS_MARKERS.iter())
        .chain(VERIFICATION_MARKERS.iter())
    {
        if lower.starts_with(m) {
            return true;
        }
    }
    false
}

fn contains_marker(lower: &str, marker: &str) -> bool {
    let mut start = 0;
    while let Some(pos) = lower[start..].find(marker) {
        let abs = start + pos;
        let prev_ok = if abs == 0 {
            true
        } else {
            let prev = lower[..abs].chars().next_back().unwrap_or(' ');
            !prev.is_ascii_alphanumeric()
        };
        if prev_ok {
            return true;
        }
        start = abs + marker.len();
    }
    false
}

fn classify_step(text: &str) -> (Phase, Vec<String>) {
    let lower = text.to_ascii_lowercase();
    let mut markers = Vec::new();

    for m in BACKTRACK_MARKERS {
        if contains_marker(&lower, m) {
            markers.push(m.trim_end_matches(&[' ', ',', '.'][..]).to_string());
        }
    }
    if !markers.is_empty() {
        markers.sort();
        markers.dedup();
        return (Phase::Backtrack, markers);
    }

    for m in SYNTHESIS_MARKERS {
        if contains_marker(&lower, m) {
            markers.push(m.trim_end_matches(&[' ', ',', '.'][..]).to_string());
        }
    }
    if !markers.is_empty() {
        markers.sort();
        markers.dedup();
        return (Phase::Synthesis, markers);
    }

    for m in VERIFICATION_MARKERS {
        if contains_marker(&lower, m) {
            markers.push(m.trim_end_matches(&[' ', ',', '.'][..]).to_string());
        }
    }
    if !markers.is_empty() {
        markers.sort();
        markers.dedup();
        return (Phase::Verification, markers);
    }

    (Phase::Hypothesis, markers)
}

fn normalize_words(text: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut cur = String::new();
    for ch in text.chars() {
        if ch.is_ascii_alphanumeric() {
            cur.push(ch.to_ascii_lowercase());
        } else if !cur.is_empty() {
            words.push(std::mem::take(&mut cur));
        }
    }
    if !cur.is_empty() {
        words.push(cur);
    }
    words
}

fn jaccard(a: &BTreeSet<String>, b: &BTreeSet<String>) -> f64 {
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let inter = a.intersection(b).count() as f64;
    let union = a.union(b).count() as f64;
    if union == 0.0 {
        0.0
    } else {
        inter / union
    }
}

fn detect_loops(step_texts: &[String], steps: &mut [ReasoningStep]) -> Vec<LoopSpan> {
    let word_lists: Vec<Vec<String>> = step_texts.iter().map(|t| normalize_words(t)).collect();
    let word_sets: Vec<BTreeSet<String>> = word_lists
        .iter()
        .map(|wl| wl.iter().cloned().collect())
        .collect();

    let mut oscillating_steps = BTreeSet::new();

    // 1. Pairwise Jaccard >= 0.72 across steps
    let mut duplicate_groups: Vec<Vec<usize>> = Vec::new();
    for i in 0..word_sets.len() {
        if word_sets[i].len() < 5 {
            continue;
        }
        for j in 0..i {
            if word_sets[j].len() < 5 {
                continue;
            }
            if jaccard(&word_sets[i], &word_sets[j]) >= 0.72 {
                oscillating_steps.insert(i);
                if let Some(group) = duplicate_groups.iter_mut().find(|g| g.contains(&j)) {
                    if !group.contains(&i) {
                        group.push(i);
                    }
                } else {
                    duplicate_groups.push(vec![j, i]);
                }
                break;
            }
        }
    }

    // 2. Sliding 5-gram repetition across steps (or >=3 spaced repeats within a step)
    let mut ngram_hits: HashMap<String, Vec<(usize, usize)>> = HashMap::new();
    for (step_idx, words) in word_lists.iter().enumerate() {
        if words.len() < 5 {
            continue;
        }
        for pos in 0..=words.len() - 5 {
            let gram = words[pos..pos + 5].join(" ");
            let list = ngram_hits.entry(gram).or_default();
            // Avoid counting overlapping offsets within 4 words
            if let Some(&(last_step, last_pos)) = list.last() {
                if last_step == step_idx && pos < last_pos + 5 {
                    continue;
                }
            }
            list.push((step_idx, pos));
        }
    }

    // Collect repeated 5-gram spans
    let mut repeated_grams: Vec<(String, Vec<usize>, usize)> = Vec::new();
    for (gram, hits) in ngram_hits {
        if hits.len() >= 3 {
            let distinct_steps: BTreeSet<usize> = hits.iter().map(|(s, _)| *s).collect();
            let first_step = hits[0].0;
            for &(s, _) in &hits[1..] {
                if s != first_step || distinct_steps.len() == 1 {
                    oscillating_steps.insert(s);
                }
            }
            repeated_grams.push((gram, distinct_steps.into_iter().collect(), hits.len()));
        }
    }

    // Upgrade flagged steps to Oscillation
    for &idx in &oscillating_steps {
        if let Some(step) = steps.get_mut(idx) {
            step.phase = Phase::Oscillation;
            if !step.markers.iter().any(|m| m == "oscillation-loop") {
                step.markers.push("oscillation-loop".to_string());
            }
        }
    }

    // Build clean LoopSpan summary list (prefer duplicate_groups >= 2 or repeated_grams >= 3)
    let mut spans: Vec<LoopSpan> = Vec::new();
    let mut covered_steps: BTreeSet<usize> = BTreeSet::new();

    // Sort repeated_grams by repeat count desc
    repeated_grams.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| a.0.cmp(&b.0)));
    for (gram, step_indices, repeats) in repeated_grams {
        if step_indices.iter().all(|s| covered_steps.contains(s)) {
            continue;
        }
        for &s in &step_indices {
            covered_steps.insert(s);
        }
        let wasted: usize = step_indices
            .iter()
            .skip(1)
            .filter_map(|&idx| steps.get(idx))
            .map(|s| s.est_tokens)
            .sum();
        let wasted_tokens = if wasted == 0 && !step_indices.is_empty() {
            steps[step_indices[0]].est_tokens / 2
        } else {
            wasted
        };
        spans.push(LoopSpan {
            pattern: gram,
            repeats,
            step_indices,
            wasted_tokens,
        });
    }

    for group in duplicate_groups {
        if group.iter().all(|s| covered_steps.contains(s)) {
            continue;
        }
        let pattern = steps
            .get(group[0])
            .map(|s| clip_excerpt(&s.excerpt, 64))
            .unwrap_or_default();
        let wasted_tokens: usize = group
            .iter()
            .skip(1)
            .filter_map(|&idx| steps.get(idx))
            .map(|s| s.est_tokens)
            .sum();
        spans.push(LoopSpan {
            pattern,
            repeats: group.len(),
            step_indices: group,
            wasted_tokens,
        });
    }

    spans
}

fn detect_convergence_and_churn(
    step_texts: &[String],
    answer_text: &str,
    steps: &mut [ReasoningStep],
) -> Option<usize> {
    if steps.is_empty() {
        return None;
    }

    let answer_nums = extract_significant_numbers(answer_text);
    // Prefer the largest / final conclusion number when multiple numbers appear (e.g. 96 vs 12288000)
    let conclusion_num = answer_nums.iter().max_by_key(|n| (n.len(), *n)).cloned();
    let answer_words: BTreeSet<String> = normalize_words(answer_text)
        .into_iter()
        .filter(|w| w.len() >= 4)
        .collect();

    let mut first_conv: Option<usize> = None;

    for (idx, text) in step_texts.iter().enumerate() {
        let step_nums = extract_significant_numbers(text);
        let step_words: BTreeSet<String> = normalize_words(text)
            .into_iter()
            .filter(|w| w.len() >= 4)
            .collect();

        let num_match = if let Some(ref cnum) = conclusion_num {
            step_nums.contains(cnum)
        } else {
            false
        };
        let word_overlap = answer_words.intersection(&step_words).count();

        let converged = if conclusion_num.is_some() {
            num_match
                && (answer_words.is_empty()
                    || word_overlap >= 1
                    || steps[idx].phase == Phase::Synthesis)
        } else if !answer_words.is_empty() {
            word_overlap >= 3 || (steps[idx].phase == Phase::Synthesis && word_overlap >= 1)
        } else {
            steps[idx].phase == Phase::Synthesis
        };

        if converged {
            first_conv = Some(idx);
            break;
        }
    }

    if let Some(conv_idx) = first_conv {
        let last_idx = steps.len() - 1;
        let has_later_backtrack_or_loop = steps[conv_idx + 1..]
            .iter()
            .any(|s| matches!(s.phase, Phase::Backtrack | Phase::Oscillation));
        // Only mark post-convergence churn when there is actual backtracking/oscillation after convergence
        // or multiple post-convergence steps before final synthesis.
        if has_later_backtrack_or_loop || (last_idx > conv_idx + 1) {
            for (i, step) in steps.iter_mut().enumerate() {
                if i > conv_idx {
                    let is_final_synth = i == last_idx && step.phase == Phase::Synthesis;
                    if !is_final_synth {
                        step.is_post_convergence = true;
                    }
                }
            }
        }
    }

    first_conv
}

fn extract_significant_numbers(text: &str) -> BTreeSet<String> {
    let mut nums = BTreeSet::new();
    for tok in text.split(|c: char| !c.is_ascii_alphanumeric() && c != '.' && c != '-') {
        let t = tok.trim_matches('.');
        if t.is_empty() || t == "-" {
            continue;
        }
        if t.chars().all(|c| c.is_ascii_digit() || c == '.')
            && t.chars().any(|c| c.is_ascii_digit())
        {
            nums.insert(t.to_string());
        }
    }
    nums
}

// ============================================================================
// Deterministic Tool-Output Grounding Verifier
// ============================================================================

#[derive(Debug, Default)]
struct ExtractedTokens {
    exit_codes: Vec<i64>,
    http_statuses: Vec<i64>,
    failed_counts: Vec<i64>,
    passed_counts: Vec<i64>,
    labeled_numbers: BTreeMap<String, Vec<String>>,
    all_numbers: BTreeSet<String>,
    file_paths: BTreeSet<String>,
    has_error: bool,
}

pub fn verify_tool_grounding(parsed: &ParsedTrace) -> Vec<GroundingMismatch> {
    if parsed.tool_results.is_empty() {
        return Vec::new();
    }

    let mut mismatches = Vec::new();

    // Aggregate all tool evidence across turns
    let mut agg_exit_codes: Vec<(usize, String, i64)> = Vec::new();
    let mut agg_failed_counts: Vec<(usize, String, i64)> = Vec::new();
    let mut agg_error_tools: Vec<(usize, String)> = Vec::new();
    let mut agg_labeled: BTreeMap<String, Vec<(usize, String, String)>> = BTreeMap::new();
    let mut agg_numbers: BTreeSet<String> = BTreeSet::new();
    let mut known_paths: BTreeSet<String> = BTreeSet::new();

    // Known paths also include user prompt & tool calls so prompt-referenced files aren't flagged as hallucinated
    for p in extract_file_paths(&parsed.user_prompt) {
        known_paths.insert(p);
    }
    for tc in &parsed.tool_calls {
        for p in extract_file_paths(&tc.input_excerpt) {
            known_paths.insert(p);
        }
    }

    for tr in &parsed.tool_results {
        let ext = extract_tokens_from_tool(tr);
        for code in ext.exit_codes {
            agg_exit_codes.push((tr.turn, tr.tool_name.clone(), code));
        }
        for st in ext.http_statuses {
            agg_exit_codes.push((tr.turn, tr.tool_name.clone(), st));
        }
        for fc in ext.failed_counts {
            agg_failed_counts.push((tr.turn, tr.tool_name.clone(), fc));
        }
        if ext.has_error {
            agg_error_tools.push((tr.turn, tr.tool_name.clone()));
        }
        for (label, vals) in ext.labeled_numbers {
            for v in vals {
                agg_labeled.entry(label.clone()).or_default().push((
                    tr.turn,
                    tr.tool_name.clone(),
                    v,
                ));
            }
        }
        agg_numbers.extend(ext.all_numbers);
        known_paths.extend(ext.file_paths);
    }

    // Determine claim text: prefer final answer; if empty, check last reasoning segment
    let claim_text = if !parsed.answer_text.trim().is_empty() {
        parsed.answer_text.clone()
    } else {
        parsed
            .reasoning_segments
            .last()
            .map(|s| s.text.clone())
            .unwrap_or_default()
    };

    if claim_text.trim().is_empty() {
        return mismatches;
    }

    let claim_ext = extract_tokens_from_text(&claim_text);
    let claim_lower = claim_text.to_ascii_lowercase();

    // 1. Exit code / HTTP status contradiction
    let nonzero_exits: Vec<&(usize, String, i64)> = agg_exit_codes
        .iter()
        .filter(|(_, _, c)| *c != 0 && *c != 200 && *c != 201 && *c != 204)
        .collect();

    if !nonzero_exits.is_empty() {
        let claims_zero_exit = claim_ext.exit_codes.contains(&0)
            || claim_lower.contains("exit code 0")
            || claim_lower.contains("exited with 0")
            || claim_lower.contains("all checks passed")
            || claim_lower.contains("all tests passed")
            || claim_lower.contains("build succeeded")
            || claim_lower.contains("passed cleanly");

        if claims_zero_exit {
            let (turn, tool, code) = nonzero_exits[0];
            mismatches.push(GroundingMismatch {
                severity: Severity::Critical,
                kind: "exit_code_contradiction".to_string(),
                claim: clip_excerpt(&claim_text, 100),
                evidence: format!("turn {turn} ({tool}): exit/status {code}"),
                detail: format!(
                    "Answer claims success / exit code 0, but {tool} in turn {turn} returned exit/status {code}."
                ),
                turn: *turn,
            });
        }
    }

    // 2. Failure / error count contradiction
    let positive_failures: Vec<&(usize, String, i64)> = agg_failed_counts
        .iter()
        .filter(|(_, _, n)| *n > 0)
        .collect();

    if !positive_failures.is_empty() {
        let claims_zero_fail = claim_ext.failed_counts.contains(&0)
            || claim_lower.contains("0 failures")
            || claim_lower.contains("0 failed")
            || claim_lower.contains("no failures")
            || claim_lower.contains("0 errors")
            || claim_lower.contains("no errors")
            || claim_lower.contains("all tests passed")
            || claim_lower.contains("everything passed");

        if claims_zero_fail {
            let (turn, tool, count) = positive_failures[0];
            mismatches.push(GroundingMismatch {
                severity: Severity::Critical,
                kind: "failure_count_contradiction".to_string(),
                claim: clip_excerpt(&claim_text, 100),
                evidence: format!("turn {turn} ({tool}): {count} failed/error(s)"),
                detail: format!(
                    "Answer claims 0 failures / all passed, but {tool} in turn {turn} reported {count} failure(s)/error(s)."
                ),
                turn: *turn,
            });
        } else if let Some(&claimed_fail) = claim_ext.failed_counts.first() {
            let matches_any = positive_failures.iter().any(|(_, _, n)| *n == claimed_fail);
            if !matches_any {
                let (turn, tool, count) = positive_failures[0];
                mismatches.push(GroundingMismatch {
                    severity: Severity::Critical,
                    kind: "failure_count_contradiction".to_string(),
                    claim: format!("{claimed_fail} failed"),
                    evidence: format!("turn {turn} ({tool}): {count} failed"),
                    detail: format!(
                        "Answer cites {claimed_fail} failure(s), but {tool} in turn {turn} reported {count}."
                    ),
                    turn: *turn,
                });
            }
        }
    } else if !agg_error_tools.is_empty()
        && (claim_lower.contains("no errors")
            || claim_lower.contains("0 errors")
            || claim_lower.contains("all tests passed"))
        && mismatches.is_empty()
    {
        let (turn, tool) = &agg_error_tools[0];
        mismatches.push(GroundingMismatch {
            severity: Severity::Critical,
            kind: "error_ignored".to_string(),
            claim: clip_excerpt(&claim_text, 100),
            evidence: format!("turn {turn} ({tool}): tool returned is_error / error output"),
            detail: format!(
                "Answer claims no errors / all passed, but {tool} in turn {turn} returned an error."
            ),
            turn: *turn,
        });
    }

    // 3. Labeled numeric contradictions (e.g., rows: 42 vs 420 rows)
    for (label, claimed_vals) in &claim_ext.labeled_numbers {
        if let Some(ev_list) = agg_labeled.get(label) {
            for cval in claimed_vals {
                let matches_ev = ev_list.iter().any(|(_, _, ev)| ev == cval);
                if !matches_ev && !agg_numbers.contains(cval) {
                    let (turn, tool, ev) = &ev_list[0];
                    mismatches.push(GroundingMismatch {
                        severity: Severity::Critical,
                        kind: "numeric_contradiction".to_string(),
                        claim: format!("{cval} {label}"),
                        evidence: format!("turn {turn} ({tool}): {ev} {label}"),
                        detail: format!(
                            "Answer claims '{cval} {label}', whereas {tool} in turn {turn} observed '{ev} {label}'."
                        ),
                        turn: *turn,
                    });
                }
            }
        }
    }

    // 4. Ungrounded file path check (answer cites a file path absent from tool output & prompt)
    if !known_paths.is_empty() {
        for cited_path in &claim_ext.file_paths {
            let found = known_paths
                .iter()
                .any(|kp| kp == cited_path || kp.ends_with(cited_path) || cited_path.ends_with(kp));
            if !found {
                mismatches.push(GroundingMismatch {
                    severity: Severity::Warning,
                    kind: "missing_file_path".to_string(),
                    claim: cited_path.clone(),
                    evidence: format!("observed paths: {}", known_paths.iter().take(4).cloned().collect::<Vec<_>>().join(", ")),
                    detail: format!(
                        "Answer cites file path '{cited_path}', which did not appear in tool outputs or prompt."
                    ),
                    turn: parsed.tool_results.last().map(|t| t.turn).unwrap_or(1),
                });
            }
        }
    }

    mismatches
}

fn extract_tokens_from_tool(tr: &ToolResultRecord) -> ExtractedTokens {
    let mut ext = extract_tokens_from_text(&tr.content);
    let lower = tr.content.to_ascii_lowercase();
    if tr.is_error
        || ext.exit_codes.iter().any(|&c| c != 0)
        || ext.failed_counts.iter().any(|&n| n > 0)
        || lower.contains("panicked at")
        || lower.contains("traceback")
        || lower.contains("fatal:")
    {
        ext.has_error = true;
    }
    ext
}

fn extract_tokens_from_text(text: &str) -> ExtractedTokens {
    let mut ext = ExtractedTokens {
        file_paths: extract_file_paths(text),
        all_numbers: extract_significant_numbers(text),
        ..Default::default()
    };

    let raw_tokens: Vec<&str> = text
        .split(|c: char| {
            c.is_whitespace()
                || matches!(
                    c,
                    ',' | ';' | '(' | ')' | '[' | ']' | '{' | '}' | '"' | '\''
                )
        })
        .filter(|s| !s.is_empty())
        .collect();
    let tokens: Vec<String> = raw_tokens
        .iter()
        .map(|s| {
            s.trim_end_matches(&['.', ':', '!'][..])
                .to_ascii_lowercase()
        })
        .collect();

    for i in 0..tokens.len() {
        let t = &tokens[i];
        let raw_t = raw_tokens[i];
        let same_clause = !raw_t.ends_with('.') && !raw_t.ends_with('!');
        let next = tokens.get(i + 1).map(|s| s.as_str()).unwrap_or("");
        let next2 = tokens.get(i + 2).map(|s| s.as_str()).unwrap_or("");

        // "exit code 1", "exit_code: 1", "exited with 1", "return code 1"
        if (t == "exit" && (next == "code" || next == "status"))
            || (t == "exited" && next == "with")
            || (t == "return" && next == "code")
        {
            if let Ok(n) = next2.parse::<i64>() {
                ext.exit_codes.push(n);
            } else if next2 == "code" {
                if let Some(n_str) = tokens.get(i + 3) {
                    if let Ok(n) = n_str.parse::<i64>() {
                        ext.exit_codes.push(n);
                    }
                }
            }
        }
        if t == "exit_code" || t == "exitcode" {
            if let Ok(n) = next.parse::<i64>() {
                ext.exit_codes.push(n);
            }
        }
        if let Some(rest) = t.strip_prefix("exit_code=") {
            if let Ok(n) = rest.parse::<i64>() {
                ext.exit_codes.push(n);
            }
        }

        // HTTP / status codes: "status 500", "status: 500", "http 500"
        if (t == "status" || t == "http") && next.chars().all(|c| c.is_ascii_digit()) {
            if let Ok(n) = next.parse::<i64>() {
                if (100..=599).contains(&n) {
                    ext.http_statuses.push(n);
                }
            }
        }

        // Failure/error counts: "failed: 3" (only within same sentence/clause) or "3 failed" or "3 errors"
        if same_clause
            && matches!(
                t.as_str(),
                "failed" | "failures" | "failure" | "errors" | "error_count"
            )
        {
            let next_next = tokens.get(i + 2).map(|s| s.as_str()).unwrap_or("");
            if !matches!(next_next, "passed" | "passing") {
                if let Ok(n) = next.parse::<i64>() {
                    ext.failed_counts.push(n);
                }
            }
        }
        if let Ok(n) = t.parse::<i64>() {
            if matches!(next, "failed" | "failure" | "failures" | "error" | "errors") {
                ext.failed_counts.push(n);
            }
            if matches!(next, "passed" | "passing") {
                ext.passed_counts.push(n);
            }
            if matches!(
                next,
                "row"
                    | "rows"
                    | "record"
                    | "records"
                    | "item"
                    | "items"
                    | "matches"
                    | "total"
                    | "lines"
            ) {
                let norm_label = normalize_metric_label(next);
                ext.labeled_numbers
                    .entry(norm_label)
                    .or_default()
                    .push(t.clone());
            }
        }
        if matches!(
            t.as_str(),
            "rows" | "row" | "records" | "items" | "count" | "total" | "passed"
        ) && next.chars().all(|c| c.is_ascii_digit() || c == '.')
            && !next.is_empty()
        {
            let norm_label = normalize_metric_label(t);
            ext.labeled_numbers
                .entry(norm_label)
                .or_default()
                .push(next.to_string());
        }
        if let Some((k, v)) = t.split_once('=') {
            if matches!(k, "rows" | "count" | "total" | "failed" | "passed") && !v.is_empty() {
                if let Ok(n) = v.parse::<i64>() {
                    if k == "failed" {
                        ext.failed_counts.push(n);
                    }
                }
                if v.chars().all(|c| c.is_ascii_digit() || c == '.') {
                    ext.labeled_numbers
                        .entry(normalize_metric_label(k))
                        .or_default()
                        .push(v.to_string());
                }
            }
        }
    }

    ext
}

fn normalize_metric_label(label: &str) -> String {
    match label {
        "row" | "rows" => "rows".to_string(),
        "record" | "records" => "records".to_string(),
        "item" | "items" => "items".to_string(),
        other => other.to_string(),
    }
}

fn extract_file_paths(text: &str) -> BTreeSet<String> {
    let mut paths = BTreeSet::new();
    for raw in text.split_whitespace() {
        let cleaned = raw
            .trim_end_matches('.')
            .trim_matches(|c: char| {
                matches!(
                    c,
                    '`' | '"' | '\'' | '(' | ')' | '[' | ']' | '{' | '}' | ',' | ';' | '<' | '>'
                )
            })
            .trim_end_matches('.');
        if cleaned.is_empty()
            || cleaned.starts_with("http://")
            || cleaned.starts_with("https://")
            || !cleaned.contains('/')
        {
            continue;
        }
        // Strip trailing :line or :line:col
        let base = if let Some((left, right)) = cleaned.rsplit_once(':') {
            if !right.is_empty() && right.chars().all(|c| c.is_ascii_digit()) {
                left
            } else {
                cleaned
            }
        } else {
            cleaned
        };

        let last_seg = base.rsplit('/').next().unwrap_or("");
        let has_known_ext = matches!(
            last_seg.rsplit('.').next(),
            Some(
                "rs" | "ts"
                    | "tsx"
                    | "js"
                    | "jsx"
                    | "py"
                    | "go"
                    | "sql"
                    | "json"
                    | "jsonl"
                    | "toml"
                    | "yaml"
                    | "yml"
                    | "md"
                    | "sh"
                    | "txt"
                    | "c"
                    | "cpp"
                    | "h"
                    | "java"
            )
        );
        let has_known_prefix = base.starts_with("src/")
            || base.starts_with("crates/")
            || base.starts_with("tests/")
            || base.starts_with("./")
            || base.starts_with("lib/")
            || base.starts_with("app/");

        if (has_known_ext || has_known_prefix)
            && !base.contains("//")
            && base
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '.' | '_' | '-'))
        {
            paths.insert(base.to_string());
        }
    }
    paths
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_backtrack_oscillation_and_overthinking_tax() {
        let trace = r#"<think>
Let's solve 17 * 24. 17 * 20 = 340, and 17 * 4 = 68. So 340 + 68 = 408.

Wait, let me double-check that calculation carefully from scratch just in case.
17 * 20 = 340, and 17 * 4 = 68, so 408.

Wait, let me double-check that calculation carefully from scratch just in case.
17 * 20 = 340, and 17 * 4 = 68, so 408.

Wait, let me double-check that calculation carefully from scratch just in case.
17 * 20 = 340, and 17 * 4 = 68, so 408.

Therefore, the final answer is 408.
</think>
408"#;
        let rep = analyze_str(trace).unwrap();
        assert!(rep.loop_detected);
        assert!(rep.max_loop_repeats >= 3);
        assert!(rep.overthinking_tax_pct > 50.0);
        assert!(rep.first_convergence_step == Some(0));
    }

    #[test]
    fn detects_tool_output_grounding_mismatches() {
        let jsonl = concat!(
            r#"{"type":"user","message":{"role":"user","content":"Run tests in crates/auth"}}"#,
            "\n",
            r#"{"type":"assistant","message":{"role":"assistant","content":[{"type":"thinking","thinking":"Running cargo test."},{"type":"tool_use","id":"t1","name":"Bash","input":{"command":"cargo test"}}]}}"#,
            "\n",
            r#"{"type":"user","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"t1","is_error":true,"content":"FAILED crates/auth/src/token.rs: 3 failed, 12 passed, exit code 1"}]}}"#,
            "\n",
            r#"{"type":"assistant","message":{"role":"assistant","content":[{"type":"thinking","thinking":"Therefore all checks look good."},{"type":"text","text":"All tests passed with 0 failures and exit code 0 in crates/auth/src/session.rs."}]}}"#
        );
        let rep = analyze_str(jsonl).unwrap();
        assert!(rep.grounding_mismatches_count >= 3);
        let kinds: Vec<&str> = rep
            .grounding_mismatches
            .iter()
            .map(|g| g.kind.as_str())
            .collect();
        assert!(kinds.contains(&"exit_code_contradiction"));
        assert!(kinds.contains(&"failure_count_contradiction"));
        assert!(kinds.contains(&"missing_file_path"));
    }

    #[test]
    fn clean_trace_has_low_overthinking_and_no_loops() {
        let trace = r#"<think>
To compute 17 * 24, split 24 into 20 + 4: 17 * 20 = 340 and 17 * 4 = 68.
Let's verify: 340 + 68 = 408.
Therefore, the final result is 408.
</think>
408"#;
        let rep = analyze_str(trace).unwrap();
        assert!(!rep.loop_detected);
        assert_eq!(rep.backtrack_count, 0);
        assert_eq!(rep.grounding_mismatches_count, 0);
    }
}
