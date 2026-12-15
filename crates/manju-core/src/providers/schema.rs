use serde_json::Value;

use crate::error::{ManjuError, ManjuResult};

/// 提取模型输出中的 JSON（自动剥离 ```json 代码围栏）并按 JSON Schema 严格校验。
pub fn extract_and_validate_json(raw: &str, schema: &Value) -> ManjuResult<Value> {
    let trimmed = strip_markdown_fences(raw.trim());
    let parsed: Value = serde_json::from_str(trimmed)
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

fn strip_markdown_fences(input: &str) -> &str {
    let s = input.trim();
    if let Some(rest) = s.strip_prefix("```json") {
        if let Some(inner) = rest.strip_suffix("```") {
            return inner.trim();
        }
    } else if let Some(rest) = s.strip_prefix("```")
        && let Some(inner) = rest.strip_suffix("```")
    {
        return inner.trim();
    }
    s
}
