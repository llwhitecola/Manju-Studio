use serde_json::Value;

use crate::error::{ManjuError, ManjuResult};

/// 提取模型输出中的 JSON（自动剥离 `<think>...</think>` 思考块、Markdown 代码围栏与前后说明文字）
/// 并按 JSON Schema 严格校验。
pub fn extract_and_validate_json(raw: &str, schema: &Value) -> ManjuResult<Value> {
    let without_think = strip_thinking_blocks(raw);
    let candidate = extract_json_candidate(&without_think);
    let parsed: Value = serde_json::from_str(candidate)
        .map_err(|e| ManjuError::ProviderSchema(format!("模型输出非合法 JSON: {e}")))?;

    let validator = jsonschema::validator_for(schema)
        .map_err(|e| ManjuError::Internal(format!("内置 JSON Schema 定义无效: {e}")))?;

    let errors: Vec<String> = validator
        .iter_errors(&parsed)
        .take(5)
        .map(|err| format!("{}: {}", err.instance_path, err))
        .collect();

    if !errors.is_empty() {
        return Err(ManjuError::ProviderSchema(format!(
            "JSON Schema 校验未通过: {}",
            errors.join("; ")
        )));
    }

    Ok(parsed)
}

/// 剥离推理模型（DeepSeek-R1 / Qwen3 / QwQ 等）输出的 `<think>...</think>` 思考过程块。
pub fn strip_thinking_blocks(input: &str) -> String {
    let mut out = input.to_string();
    loop {
        let lower = out.to_ascii_lowercase();
        let Some(start) = lower.find("<think>") else {
            break;
        };
        if let Some(rel_end) = lower[start..].find("</think>") {
            let end = start + rel_end + "</think>".len();
            out.replace_range(start..end, "");
        } else {
            // Unclosed <think> tag: discard from <think> to end only if something precedes it
            if start > 0 {
                out.truncate(start);
            }
            break;
        }
    }
    out
}

fn extract_json_candidate(input: &str) -> &str {
    let s = input.trim();

    // 1. Direct JSON object/array fast path
    if (s.starts_with('{') && s.ends_with('}')) || (s.starts_with('[') && s.ends_with(']')) {
        return s;
    }

    // 2. Fenced code block anywhere in the output (```json ... ``` or ``` ... ```)
    if let Some(fence_start) = s.find("```") {
        let after_open = &s[fence_start + 3..];
        let body_start = after_open.find('\n').map(|i| i + 1).unwrap_or(0);
        let body = &after_open[body_start..];
        if let Some(fence_end) = body.find("```") {
            let inner = body[..fence_end].trim();
            if !inner.is_empty() {
                return inner;
            }
        }
    }

    // 3. Balanced outermost `{ ... }` scan (respecting JSON string literals & escapes)
    if let Some(obj_slice) = find_balanced_json_object(s) {
        return obj_slice;
    }

    s
}

fn find_balanced_json_object(s: &str) -> Option<&str> {
    let bytes = s.as_bytes();
    let start = bytes.iter().position(|&b| b == b'{')?;
    let mut depth = 0_usize;
    let mut in_string = false;
    let mut escaped = false;

    for (idx, &b) in bytes[start..].iter().enumerate() {
        if in_string {
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == b'"' {
                in_string = false;
            }
            continue;
        }

        match b {
            b'"' => in_string = true,
            b'{' => depth += 1,
            b'}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(&s[start..start + idx + 1]);
                }
            }
            _ => {}
        }
    }
    None
}
