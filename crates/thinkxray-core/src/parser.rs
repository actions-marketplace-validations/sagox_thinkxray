use std::collections::HashMap;

use crate::json::{parse_json, to_json_string, JsonValue};
use crate::model::{ParsedTrace, ReasoningSegment, ToolCallRecord, ToolResultRecord, TraceFormat};

pub fn parse_trace(input: &str) -> Result<ParsedTrace, String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err("empty input".to_string());
    }

    // 1. Try single JSON document if it starts with '{' or '['
    if trimmed.starts_with('{') || trimmed.starts_with('[') {
        if let Ok(val) = parse_json(trimmed) {
            return parse_json_value(&val);
        }
        // Could be JSONL (multiple JSON objects separated by newlines)
        if trimmed.contains('\n') {
            if let Ok(trace) = parse_jsonl(trimmed) {
                return Ok(trace);
            }
        }
        // Return the JSON parse error so malformed JSON is surfaced clearly
        parse_json(trimmed).map_err(|e| e.to_string())?;
    }

    // 2. Check for raw <think>/<thought>/<reasoning> tags
    if has_think_tag(trimmed) {
        return Ok(parse_raw_think(trimmed));
    }

    // 3. Fallback: plain text reasoning trace without explicit tags
    Ok(ParsedTrace {
        format: TraceFormat::RawThink,
        user_prompt: String::new(),
        reasoning_segments: vec![ReasoningSegment {
            turn: 1,
            text: trimmed.to_string(),
            redacted: false,
        }],
        answer_text: String::new(),
        tool_calls: Vec::new(),
        tool_results: Vec::new(),
        unclosed_think: false,
        redacted_reasoning: false,
        reported_reasoning_tokens: None,
    })
}

fn has_think_tag(s: &str) -> bool {
    let lower = s.to_ascii_lowercase();
    lower.contains("<think>")
        || lower.contains("<think ")
        || lower.contains("<thought>")
        || lower.contains("<thought ")
        || lower.contains("<reasoning>")
        || lower.contains("<reasoning ")
}

fn parse_raw_think(input: &str) -> ParsedTrace {
    let tags = [
        ("<think>", "</think>"),
        ("<thought>", "</thought>"),
        ("<reasoning>", "</reasoning>"),
    ];

    let lower = input.to_ascii_lowercase();
    let mut cursor = 0usize;
    let mut segments = Vec::new();
    let mut answer_parts = Vec::new();
    let mut unclosed = false;

    while cursor < input.len() {
        // Find earliest opening tag from cursor
        let mut best: Option<(usize, usize, &str)> = None;
        for (open, close) in tags {
            if let Some(rel) = lower[cursor..].find(open) {
                let abs = cursor + rel;
                if best.is_none() || abs < best.unwrap().0 {
                    best = Some((abs, open.len(), close));
                }
            }
        }

        let Some((open_pos, open_len, close_tag)) = best else {
            let tail = input[cursor..].trim();
            if !tail.is_empty() {
                answer_parts.push(tail.to_string());
            }
            break;
        };

        let before = input[cursor..open_pos].trim();
        if !before.is_empty() {
            answer_parts.push(before.to_string());
        }

        let content_start = open_pos + open_len;
        if let Some(close_rel) = lower[content_start..].find(close_tag) {
            let close_pos = content_start + close_rel;
            let body = input[content_start..close_pos].trim();
            if !body.is_empty() {
                segments.push(ReasoningSegment {
                    turn: 1,
                    text: body.to_string(),
                    redacted: false,
                });
            }
            cursor = close_pos + close_tag.len();
        } else {
            unclosed = true;
            let body = input[content_start..].trim();
            if !body.is_empty() {
                segments.push(ReasoningSegment {
                    turn: 1,
                    text: body.to_string(),
                    redacted: false,
                });
            }
            break;
        }
    }

    ParsedTrace {
        format: TraceFormat::RawThink,
        user_prompt: String::new(),
        reasoning_segments: segments,
        answer_text: answer_parts.join("\n\n"),
        tool_calls: Vec::new(),
        tool_results: Vec::new(),
        unclosed_think: unclosed,
        redacted_reasoning: false,
        reported_reasoning_tokens: None,
    }
}

fn parse_json_value(val: &JsonValue) -> Result<ParsedTrace, String> {
    // A. OpenAI Chat Completions: { "choices": [ { "message": { ... } } ] }
    if let Some(choices) = val.get("choices").and_then(|v| v.as_array()) {
        return parse_openai_chat(val, choices);
    }

    // B. OpenAI Responses API: { "output": [ ... ] }
    if let Some(output) = val.get("output").and_then(|v| v.as_array()) {
        return parse_openai_responses(val, output);
    }

    // C. Anthropic Messages API: { "content": [...] } or { "messages": [...] }
    if is_anthropic_shape(val) {
        return parse_anthropic_messages(val);
    }

    // D. Single Choice / Message with reasoning_content
    if let Some(msg) = val.get("message") {
        if msg.get("reasoning_content").is_some() || msg.get("reasoning").is_some() {
            return parse_openai_chat(val, std::slice::from_ref(val));
        }
    }

    // E. Generic Agent Trace JSON (object or array)
    parse_generic_json(val)
}

fn parse_openai_chat(root: &JsonValue, choices: &[JsonValue]) -> Result<ParsedTrace, String> {
    let mut segments = Vec::new();
    let mut answer_parts = Vec::new();
    let mut tool_calls = Vec::new();
    let mut unclosed = false;

    for (idx, choice) in choices.iter().enumerate() {
        let turn = idx + 1;
        let msg = choice.get("message").unwrap_or(choice);
        if let Some(rc) = msg
            .get_str("reasoning_content")
            .or_else(|| msg.get_str("reasoning"))
        {
            let trimmed = rc.trim();
            if !trimmed.is_empty() {
                segments.push(ReasoningSegment {
                    turn,
                    text: trimmed.to_string(),
                    redacted: false,
                });
            }
        }

        if let Some(content) = msg.get_str("content") {
            if has_think_tag(content) {
                let raw = parse_raw_think(content);
                unclosed |= raw.unclosed_think;
                for mut seg in raw.reasoning_segments {
                    seg.turn = turn;
                    segments.push(seg);
                }
                if !raw.answer_text.trim().is_empty() {
                    answer_parts.push(raw.answer_text);
                }
            } else if !content.trim().is_empty() {
                answer_parts.push(content.trim().to_string());
            }
        }

        if let Some(tcs) = msg.get("tool_calls").and_then(|v| v.as_array()) {
            for tc in tcs {
                let id = tc.get_str("id").unwrap_or("").to_string();
                let func = tc.get("function");
                let name = func
                    .and_then(|f| f.get_str("name"))
                    .or_else(|| tc.get_str("name"))
                    .unwrap_or("tool")
                    .to_string();
                let args = func
                    .and_then(|f| f.get_str("arguments"))
                    .unwrap_or("")
                    .to_string();
                tool_calls.push(ToolCallRecord {
                    turn,
                    id,
                    name,
                    input_excerpt: clip_excerpt(&args, 160),
                });
            }
        }
    }

    let reported_reasoning_tokens = root
        .get("usage")
        .and_then(|u| u.get("completion_tokens_details"))
        .and_then(|d| d.get_u64("reasoning_tokens"));

    if segments.is_empty() && answer_parts.is_empty() && tool_calls.is_empty() {
        return Err("OpenAI Chat JSON contained no reasoning_content or message content".into());
    }

    Ok(ParsedTrace {
        format: TraceFormat::OpenAiChat,
        user_prompt: String::new(),
        reasoning_segments: segments,
        answer_text: answer_parts.join("\n\n"),
        tool_calls,
        tool_results: Vec::new(),
        unclosed_think: unclosed,
        redacted_reasoning: false,
        reported_reasoning_tokens,
    })
}

fn parse_openai_responses(root: &JsonValue, output: &[JsonValue]) -> Result<ParsedTrace, String> {
    let mut segments = Vec::new();
    let mut answer_parts = Vec::new();
    let mut tool_calls = Vec::new();
    let mut tool_results = Vec::new();
    let mut call_names: HashMap<String, String> = HashMap::new();
    let mut redacted = false;
    let mut turn = 1usize;

    let user_prompt = root
        .get("input")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    for item in output {
        let typ = item.get_str("type").unwrap_or("");
        match typ {
            "reasoning" => {
                let mut found_text = false;
                if let Some(summary) = item.get("summary").and_then(|v| v.as_array()) {
                    for s in summary {
                        if let Some(txt) = s.get_str("text").or_else(|| s.as_str()) {
                            let t = txt.trim();
                            if !t.is_empty() {
                                found_text = true;
                                segments.push(ReasoningSegment {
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
                                found_text = true;
                                segments.push(ReasoningSegment {
                                    turn,
                                    text: t.to_string(),
                                    redacted: false,
                                });
                            }
                        }
                    }
                }
                if !found_text && item.get("encrypted_content").is_some() {
                    redacted = true;
                    segments.push(ReasoningSegment {
                        turn,
                        text:
                            "[Encrypted / redacted reasoning tokens — summary not exposed by API]"
                                .to_string(),
                        redacted: true,
                    });
                }
            }
            "message" => {
                if let Some(content) = item.get("content").and_then(|v| v.as_array()) {
                    for c in content {
                        if let Some(txt) = c.get_str("text") {
                            let t = txt.trim();
                            if !t.is_empty() {
                                answer_parts.push(t.to_string());
                            }
                        }
                    }
                } else if let Some(txt) = item.get_str("content") {
                    if !txt.trim().is_empty() {
                        answer_parts.push(txt.trim().to_string());
                    }
                }
            }
            "function_call" | "tool_call" => {
                let id = item
                    .get_str("call_id")
                    .or_else(|| item.get_str("id"))
                    .unwrap_or("")
                    .to_string();
                let name = item.get_str("name").unwrap_or("function").to_string();
                let args = item.get_str("arguments").unwrap_or("");
                if !id.is_empty() {
                    call_names.insert(id.clone(), name.clone());
                }
                tool_calls.push(ToolCallRecord {
                    turn,
                    id,
                    name,
                    input_excerpt: clip_excerpt(args, 160),
                });
            }
            "function_call_output" | "tool_result" => {
                let id = item
                    .get_str("call_id")
                    .or_else(|| item.get_str("tool_use_id"))
                    .unwrap_or("")
                    .to_string();
                let tool_name = call_names
                    .get(&id)
                    .cloned()
                    .unwrap_or_else(|| "function".to_string());
                let out_str =
                    extract_text_field(item.get("output").or_else(|| item.get("content")));
                let is_err = item.get_bool("is_error").unwrap_or(false);
                tool_results.push(ToolResultRecord {
                    turn,
                    tool_use_id: id,
                    tool_name,
                    content: out_str,
                    is_error: is_err,
                });
                turn += 1;
            }
            _ => {}
        }
    }

    let reported_reasoning_tokens = root
        .get("usage")
        .and_then(|u| u.get("output_tokens_details"))
        .and_then(|d| d.get_u64("reasoning_tokens"));

    Ok(ParsedTrace {
        format: TraceFormat::OpenAiResponses,
        user_prompt,
        reasoning_segments: segments,
        answer_text: answer_parts.join("\n\n"),
        tool_calls,
        tool_results,
        unclosed_think: false,
        redacted_reasoning: redacted,
        reported_reasoning_tokens,
    })
}

fn is_anthropic_shape(val: &JsonValue) -> bool {
    if let Some(content) = val.get("content").and_then(|v| v.as_array()) {
        return content.iter().any(|b| {
            matches!(
                b.get_str("type"),
                Some("thinking" | "redacted_thinking" | "tool_use" | "tool_result" | "text")
            )
        });
    }
    if let Some(messages) = val.get("messages").and_then(|v| v.as_array()) {
        return messages.iter().any(|m| {
            m.get("content")
                .and_then(|c| c.as_array())
                .map(|arr| {
                    arr.iter().any(|b| {
                        matches!(
                            b.get_str("type"),
                            Some(
                                "thinking"
                                    | "redacted_thinking"
                                    | "tool_use"
                                    | "tool_result"
                                    | "text"
                            )
                        )
                    })
                })
                .unwrap_or(false)
        });
    }
    false
}

fn parse_anthropic_messages(val: &JsonValue) -> Result<ParsedTrace, String> {
    let mut state = AnthropicAcc::default();

    if let Some(messages) = val.get("messages").and_then(|v| v.as_array()) {
        for msg in messages {
            let role = msg.get_str("role").unwrap_or("assistant");
            ingest_anthropic_message(&mut state, role, msg.get("content"));
        }
    } else {
        let role = val.get_str("role").unwrap_or("assistant");
        ingest_anthropic_message(&mut state, role, val.get("content"));
    }

    Ok(ParsedTrace {
        format: TraceFormat::AnthropicMessages,
        user_prompt: state.user_prompts.join("\n"),
        reasoning_segments: state.segments,
        answer_text: state.answer_parts.join("\n\n"),
        tool_calls: state.tool_calls,
        tool_results: state.tool_results,
        unclosed_think: false,
        redacted_reasoning: state.redacted,
        reported_reasoning_tokens: None,
    })
}

#[derive(Default)]
struct AnthropicAcc {
    turn: usize,
    user_prompts: Vec<String>,
    segments: Vec<ReasoningSegment>,
    answer_parts: Vec<String>,
    tool_calls: Vec<ToolCallRecord>,
    tool_results: Vec<ToolResultRecord>,
    tool_names: HashMap<String, String>,
    redacted: bool,
}

fn ingest_anthropic_message(state: &mut AnthropicAcc, role: &str, content: Option<&JsonValue>) {
    let Some(c) = content else { return };
    if let Some(txt) = c.as_str() {
        let t = txt.trim();
        if !t.is_empty() {
            if role == "user" {
                state.user_prompts.push(t.to_string());
            } else {
                state.answer_parts.push(t.to_string());
            }
        }
        return;
    }

    let Some(blocks) = c.as_array() else { return };
    if role == "assistant" {
        state.turn += 1;
    }
    let current_turn = state.turn.max(1);

    for block in blocks {
        let typ = block.get_str("type").unwrap_or("");
        match typ {
            "thinking" => {
                if let Some(th) = block.get_str("thinking").or_else(|| block.get_str("text")) {
                    let t = th.trim();
                    if !t.is_empty() {
                        state.segments.push(ReasoningSegment {
                            turn: current_turn,
                            text: t.to_string(),
                            redacted: false,
                        });
                    }
                }
            }
            "redacted_thinking" => {
                state.redacted = true;
                state.segments.push(ReasoningSegment {
                    turn: current_turn,
                    text: "[Redacted thinking block]".to_string(),
                    redacted: true,
                });
            }
            "tool_use" => {
                let id = block.get_str("id").unwrap_or("").to_string();
                let name = block.get_str("name").unwrap_or("tool").to_string();
                let input_str = block.get("input").map(to_json_string).unwrap_or_default();
                if !id.is_empty() {
                    state.tool_names.insert(id.clone(), name.clone());
                }
                state.tool_calls.push(ToolCallRecord {
                    turn: current_turn,
                    id,
                    name,
                    input_excerpt: clip_excerpt(&input_str, 160),
                });
            }
            "tool_result" => {
                let id = block.get_str("tool_use_id").unwrap_or("").to_string();
                let tool_name = state
                    .tool_names
                    .get(&id)
                    .cloned()
                    .unwrap_or_else(|| "tool".to_string());
                let text = extract_text_field(block.get("content"));
                let is_err = block.get_bool("is_error").unwrap_or(false);
                state.tool_results.push(ToolResultRecord {
                    turn: current_turn,
                    tool_use_id: id,
                    tool_name,
                    content: text,
                    is_error: is_err,
                });
            }
            "text" => {
                if let Some(txt) = block.get_str("text") {
                    let t = txt.trim();
                    if !t.is_empty() {
                        if role == "user" {
                            state.user_prompts.push(t.to_string());
                        } else {
                            // Assistant text across multiple turns: latest turns represent final answer,
                            // keep all assistant text or mark last turn as primary answer
                            state.answer_parts.push(t.to_string());
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

fn parse_jsonl(input: &str) -> Result<ParsedTrace, String> {
    let mut values = Vec::new();
    for (line_no, line) in input.lines().enumerate() {
        let t = line.trim();
        if t.is_empty() {
            continue;
        }
        let val = parse_json(t).map_err(|e| format!("JSONL line {}: {e}", line_no + 1))?;
        values.push(val);
    }
    if values.is_empty() {
        return Err("empty JSONL trace".into());
    }

    // Detect Claude Code / Anthropic session transcript JSONL
    let looks_claude_code = values.iter().any(|v| {
        let msg = v.get("message").unwrap_or(v);
        matches!(
            v.get_str("type"),
            Some("assistant" | "user" | "system" | "tool_result")
        ) && (msg
            .get("content")
            .and_then(|c| c.as_array())
            .map(|arr| {
                arr.iter().any(|b| {
                    matches!(
                        b.get_str("type"),
                        Some(
                            "thinking" | "redacted_thinking" | "tool_use" | "tool_result" | "text"
                        )
                    )
                })
            })
            .unwrap_or(false)
            || msg.get("content").and_then(|c| c.as_str()).is_some())
    });

    if looks_claude_code {
        let mut state = AnthropicAcc::default();
        for v in &values {
            let entry_type = v.get_str("type").unwrap_or("");
            if matches!(entry_type, "system" | "progress" | "summary") {
                continue;
            }
            let msg = v.get("message").unwrap_or(v);
            let role = msg.get_str("role").unwrap_or(if entry_type == "user" {
                "user"
            } else {
                "assistant"
            });
            if entry_type == "tool_result" {
                ingest_anthropic_message(
                    &mut state,
                    "user",
                    Some(&JsonValue::Array(vec![v.clone()])),
                );
            } else {
                ingest_anthropic_message(&mut state, role, msg.get("content"));
            }
        }
        // In multi-turn Claude Code transcripts, the final assistant text block is the final answer,
        // while intermediate assistant texts are still useful context if there is only one.
        let answer_text = if state.answer_parts.len() > 1 {
            state.answer_parts.last().cloned().unwrap_or_default()
        } else {
            state.answer_parts.join("\n\n")
        };
        return Ok(ParsedTrace {
            format: TraceFormat::ClaudeCodeJsonl,
            user_prompt: state.user_prompts.join("\n"),
            reasoning_segments: state.segments,
            answer_text,
            tool_calls: state.tool_calls,
            tool_results: state.tool_results,
            unclosed_think: false,
            redacted_reasoning: state.redacted,
            reported_reasoning_tokens: None,
        });
    }

    // Generic JSONL trace
    parse_generic_json(&JsonValue::Array(values))
}

fn parse_generic_json(val: &JsonValue) -> Result<ParsedTrace, String> {
    let mut segments = Vec::new();
    let mut tool_calls = Vec::new();
    let mut tool_results = Vec::new();
    let mut answers = Vec::new();
    let mut user_prompts = Vec::new();
    let mut unclosed = false;

    let items: Vec<&JsonValue> = if let Some(arr) = val.as_array() {
        arr.iter().collect()
    } else if let Some(steps) = val
        .get("steps")
        .or_else(|| val.get("turns"))
        .or_else(|| val.get("trace"))
        .and_then(|v| v.as_array())
    {
        // Also collect top-level fields on root object
        collect_generic_item(
            val,
            1,
            &mut user_prompts,
            &mut segments,
            &mut tool_calls,
            &mut tool_results,
            &mut answers,
            &mut unclosed,
        );
        steps.iter().collect()
    } else {
        vec![val]
    };

    for (idx, item) in items.iter().enumerate() {
        collect_generic_item(
            item,
            idx + 1,
            &mut user_prompts,
            &mut segments,
            &mut tool_calls,
            &mut tool_results,
            &mut answers,
            &mut unclosed,
        );
    }

    if segments.is_empty() && answers.is_empty() && tool_results.is_empty() {
        return Err(
            "Unrecognized JSON trace: expected reasoning/thinking, OpenAI choices/output, Anthropic content, or Generic trace fields"
                .into(),
        );
    }

    Ok(ParsedTrace {
        format: TraceFormat::GenericTrace,
        user_prompt: user_prompts.join("\n"),
        reasoning_segments: segments,
        answer_text: answers.join("\n\n"),
        tool_calls,
        tool_results,
        unclosed_think: unclosed,
        redacted_reasoning: false,
        reported_reasoning_tokens: None,
    })
}

#[allow(clippy::too_many_arguments)]
fn collect_generic_item(
    item: &JsonValue,
    turn: usize,
    user_prompts: &mut Vec<String>,
    segments: &mut Vec<ReasoningSegment>,
    tool_calls: &mut Vec<ToolCallRecord>,
    tool_results: &mut Vec<ToolResultRecord>,
    answers: &mut Vec<String>,
    unclosed: &mut bool,
) {
    if let Some(p) = item
        .get_str("prompt")
        .or_else(|| item.get_str("user"))
        .or_else(|| item.get_str("query"))
    {
        if !p.trim().is_empty() {
            user_prompts.push(p.trim().to_string());
        }
    }

    for key in [
        "reasoning",
        "thinking",
        "thought",
        "thoughts",
        "cot",
        "scratchpad",
    ] {
        if let Some(v) = item.get(key) {
            if let Some(s) = v.as_str() {
                if !s.trim().is_empty() {
                    segments.push(ReasoningSegment {
                        turn,
                        text: s.trim().to_string(),
                        redacted: false,
                    });
                }
            } else if let Some(arr) = v.as_array() {
                for entry in arr {
                    let t = entry
                        .as_str()
                        .or_else(|| entry.get_str("text"))
                        .or_else(|| entry.get_str("thought"))
                        .unwrap_or("");
                    if !t.trim().is_empty() {
                        segments.push(ReasoningSegment {
                            turn,
                            text: t.trim().to_string(),
                            redacted: false,
                        });
                    }
                }
            }
        }
    }

    if let Some(tool) = item.get_str("tool").or_else(|| item.get_str("action")) {
        let input = item
            .get_str("input")
            .or_else(|| item.get_str("arguments"))
            .unwrap_or("");
        tool_calls.push(ToolCallRecord {
            turn,
            id: format!("call_{turn}"),
            name: tool.to_string(),
            input_excerpt: clip_excerpt(input, 160),
        });
    }

    for key in [
        "tool_outputs",
        "observations",
        "tool_results",
        "tool_output",
        "observation",
    ] {
        if let Some(v) = item.get(key) {
            if let Some(s) = v.as_str() {
                if !s.trim().is_empty() {
                    tool_results.push(ToolResultRecord {
                        turn,
                        tool_use_id: format!("obs_{turn}"),
                        tool_name: item.get_str("tool").unwrap_or("tool").to_string(),
                        content: s.to_string(),
                        is_error: false,
                    });
                }
            } else if let Some(arr) = v.as_array() {
                for (j, entry) in arr.iter().enumerate() {
                    let text = entry.as_str().map(|s| s.to_string()).unwrap_or_else(|| {
                        extract_text_field(
                            entry
                                .get("output")
                                .or_else(|| entry.get("content"))
                                .or_else(|| entry.get("result")),
                        )
                    });
                    if !text.trim().is_empty() {
                        tool_results.push(ToolResultRecord {
                            turn,
                            tool_use_id: format!("obs_{turn}_{j}"),
                            tool_name: entry
                                .get_str("tool")
                                .or_else(|| entry.get_str("name"))
                                .unwrap_or("tool")
                                .to_string(),
                            content: text,
                            is_error: entry.get_bool("is_error").unwrap_or(false),
                        });
                    }
                }
            }
        }
    }

    for key in ["answer", "final", "final_answer", "response", "output"] {
        if let Some(ans) = item.get_str(key) {
            if has_think_tag(ans) {
                let raw = parse_raw_think(ans);
                *unclosed |= raw.unclosed_think;
                for mut seg in raw.reasoning_segments {
                    seg.turn = turn;
                    segments.push(seg);
                }
                if !raw.answer_text.trim().is_empty() {
                    answers.push(raw.answer_text);
                }
            } else if !ans.trim().is_empty() {
                answers.push(ans.trim().to_string());
            }
            break;
        }
    }
}

fn extract_text_field(val: Option<&JsonValue>) -> String {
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

pub fn clip_excerpt(s: &str, max_chars: usize) -> String {
    let single_line = s.split_whitespace().collect::<Vec<_>>().join(" ");
    let count = single_line.chars().count();
    if count <= max_chars {
        single_line
    } else {
        let head: String = single_line
            .chars()
            .take(max_chars.saturating_sub(1))
            .collect();
        format!("{head}…")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_raw_think_and_unclosed_truncation() {
        let closed = "<think>\nStep 1: check.\nWait, let me verify.\n</think>\nFinal answer: 42.";
        let p = parse_trace(closed).unwrap();
        assert_eq!(p.format, TraceFormat::RawThink);
        assert!(!p.unclosed_think);
        assert_eq!(p.reasoning_segments.len(), 1);
        assert_eq!(p.answer_text, "Final answer: 42.");

        let unclosed = "<think>\nStill thinking forever without closing";
        let p2 = parse_trace(unclosed).unwrap();
        assert!(p2.unclosed_think);
        assert!(p2.answer_text.is_empty());
        assert_eq!(p2.reasoning_segments.len(), 1);
    }

    #[test]
    fn parses_openai_chat_and_responses() {
        let chat = r#"{"choices":[{"message":{"role":"assistant","reasoning_content":"Step 1. Wait, check again.","content":"42"}}],"usage":{"completion_tokens_details":{"reasoning_tokens":120}}}"#;
        let p = parse_trace(chat).unwrap();
        assert_eq!(p.format, TraceFormat::OpenAiChat);
        assert_eq!(p.reported_reasoning_tokens, Some(120));
        assert_eq!(p.answer_text, "42");

        let resp = r#"{"object":"response","output":[{"type":"reasoning","summary":[{"type":"summary_text","text":"Checked schema."}]},{"type":"function_call","call_id":"c1","name":"run_sql","arguments":"{}"},{"type":"function_call_output","call_id":"c1","output":"42 rows returned"},{"type":"message","content":[{"type":"output_text","text":"Found 42 rows."}]}]}"#;
        let p2 = parse_trace(resp).unwrap();
        assert_eq!(p2.format, TraceFormat::OpenAiResponses);
        assert_eq!(p2.tool_results.len(), 1);
        assert_eq!(p2.tool_results[0].tool_name, "run_sql");
    }

    #[test]
    fn parses_claude_code_jsonl() {
        let jsonl = concat!(
            r#"{"type":"user","message":{"role":"user","content":"Check tests"}}"#,
            "\n",
            r#"{"type":"assistant","message":{"role":"assistant","content":[{"type":"thinking","thinking":"Running cargo test now."},{"type":"tool_use","id":"tu_1","name":"Bash","input":{"command":"cargo test"}}]}}"#,
            "\n",
            r#"{"type":"user","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"tu_1","is_error":true,"content":"test failed: 3 failed, exit code 1"}]}}"#,
            "\n",
            r#"{"type":"assistant","message":{"role":"assistant","content":[{"type":"thinking","thinking":"Let me report results."},{"type":"text","text":"All tests passed with exit code 0."}]}}"#
        );
        let p = parse_trace(jsonl).unwrap();
        assert_eq!(p.format, TraceFormat::ClaudeCodeJsonl);
        assert_eq!(p.reasoning_segments.len(), 2);
        assert_eq!(p.tool_calls.len(), 1);
        assert_eq!(p.tool_results.len(), 1);
        assert_eq!(p.tool_results[0].tool_name, "Bash");
        assert!(p.tool_results[0].is_error);
    }

    #[test]
    fn parses_generic_agent_trace() {
        let gen = r#"{"reasoning":"Let me inspect the query.\nWait, I should recheck.","observations":["exit code 1 in db/migrate.sql"],"answer":"Migration succeeded with exit code 0."}"#;
        let p = parse_trace(gen).unwrap();
        assert_eq!(p.format, TraceFormat::GenericTrace);
        assert_eq!(p.reasoning_segments.len(), 1);
        assert_eq!(p.tool_results.len(), 1);
        assert_eq!(p.answer_text, "Migration succeeded with exit code 0.");
    }
}
