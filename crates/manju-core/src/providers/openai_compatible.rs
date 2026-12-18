use std::time::Instant;

use async_trait::async_trait;
use futures_util::StreamExt;
use reqwest::Client;
use serde_json::{Value, json};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::error::{ManjuError, ManjuResult};
use crate::providers::http::check_http_response;
use crate::providers::schema::extract_and_validate_json;
use crate::providers::traits::AiProvider;
use crate::providers::types::{
    AiChunk, AiRequest, AiResponse, ModelInfo, ProviderCapabilities, ProviderHealth, TokenUsage,
};

pub struct OpenAiCompatibleProvider {
    id: String,
    base_url: String,
    chat_path: String,
    api_key: Option<String>,
    client: Client,
    max_context_tokens: u32,
}

impl OpenAiCompatibleProvider {
    pub fn new(
        id: String,
        base_url: String,
        api_path: Option<String>,
        api_key: Option<String>,
        timeout_secs: u64,
        max_context_tokens: u32,
    ) -> ManjuResult<Self> {
        let is_loopback = url::Url::parse(&base_url)
            .map(|u| crate::security::is_loopback_url(&u))
            .unwrap_or(false);
        let client =
            crate::providers::http::build_http_client_with_proxy(timeout_secs, is_loopback)?;
        let chat_path = api_path
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| {
                if s.starts_with('/') {
                    s.to_string()
                } else {
                    format!("/{s}")
                }
            })
            .unwrap_or_else(|| "/v1/chat/completions".to_string());

        Ok(Self {
            id,
            base_url: base_url.trim_end_matches('/').to_string(),
            chat_path,
            api_key,
            client,
            max_context_tokens,
        })
    }

    fn models_url(&self) -> String {
        if self.base_url.ends_with("/v1") {
            format!("{}/models", self.base_url)
        } else {
            format!("{}/v1/models", self.base_url)
        }
    }

    fn chat_url(&self) -> String {
        if self.base_url.ends_with("/v1") && self.chat_path.starts_with("/v1/") {
            format!("{}{}", self.base_url, &self.chat_path[3..])
        } else {
            format!("{}{}", self.base_url, self.chat_path)
        }
    }

    fn apply_auth(&self, builder: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        if let Some(key) = &self.api_key {
            builder.bearer_auth(key)
        } else {
            builder
        }
    }
}

#[async_trait]
impl AiProvider for OpenAiCompatibleProvider {
    fn id(&self) -> &str {
        &self.id
    }

    fn capabilities(&self) -> ProviderCapabilities {
        ProviderCapabilities {
            streaming: true,
            structured_json_schema: true,
            json_object_mode: true,
            list_models: true,
            token_usage: true,
            max_context_tokens: Some(self.max_context_tokens),
        }
    }

    async fn test_connection(&self) -> ManjuResult<ProviderHealth> {
        let start = Instant::now();
        let models = self.list_models().await?;
        let latency_ms = start.elapsed().as_millis() as u64;
        Ok(ProviderHealth {
            ok: true,
            latency_ms,
            message: format!("服务连接正常，共发现 {} 个可用模型", models.len()),
            models_count: Some(models.len()),
        })
    }

    async fn list_models(&self) -> ManjuResult<Vec<ModelInfo>> {
        let url = self.models_url();
        let req = self.apply_auth(self.client.get(&url));
        let resp = req
            .send()
            .await
            .map_err(|e| ManjuError::Provider(format!("无法连接模型服务 ({url}): {e}")))?;

        let resp = check_http_response(resp).await?;
        let body: Value = resp
            .json()
            .await
            .map_err(|e| ManjuError::Provider(format!("解析模型列表响应失败: {e}")))?;

        let mut list = Vec::new();
        if let Some(arr) = body.get("data").and_then(Value::as_array) {
            for item in arr {
                if let Some(id) = item.get("id").and_then(Value::as_str) {
                    list.push(ModelInfo {
                        id: id.to_string(),
                        display_name: id.to_string(),
                        size_bytes: None,
                    });
                }
            }
        }
        Ok(list)
    }

    async fn generate(
        &self,
        request: AiRequest,
        cancel: CancellationToken,
        chunks: Option<mpsc::Sender<AiChunk>>,
    ) -> ManjuResult<AiResponse> {
        if cancel.is_cancelled() {
            return Err(ManjuError::Cancelled("AI 请求在发送前已取消".to_string()));
        }

        let start = Instant::now();
        let url = self.chat_url();
        let messages_json: Vec<Value> = request
            .messages
            .iter()
            .map(|m| json!({ "role": m.role, "content": m.content }))
            .collect();

        let mut payload = json!({
            "model": request.model,
            "messages": messages_json,
            "stream": request.stream,
        });

        if let Some(obj) = payload.as_object_mut() {
            if let Some(t) = request.temperature {
                obj.insert("temperature".to_string(), json!(t));
            }
            if let Some(max_tok) = request.max_output_tokens {
                obj.insert("max_tokens".to_string(), json!(max_tok));
            }
            if request.json_schema.is_some() {
                obj.insert(
                    "response_format".to_string(),
                    json!({ "type": "json_object" }),
                );
            }
        }

        let req = self.apply_auth(self.client.post(&url).json(&payload));
        let resp = tokio::select! {
            _ = cancel.cancelled() => {
                return Err(ManjuError::Cancelled("AI 请求已取消".to_string()));
            }
            res = req.send() => {
                res.map_err(|e| ManjuError::Provider(format!("OpenAI 兼容请求失败: {e}")))?
            }
        };

        let resp = check_http_response(resp).await?;

        let mut full_content = String::new();
        let mut usage = TokenUsage::default();
        let mut finish_reason: Option<String> = None;

        if request.stream {
            let mut stream = resp.bytes_stream();
            let mut byte_buf: Vec<u8> = Vec::new();

            'stream_loop: loop {
                let next_item = tokio::select! {
                    _ = cancel.cancelled() => {
                        return Err(ManjuError::Cancelled("AI 流式生成已取消".to_string()));
                    }
                    item = stream.next() => item,
                };

                let Some(chunk_res) = next_item else {
                    break;
                };
                let bytes = chunk_res
                    .map_err(|e| ManjuError::Provider(format!("读取 SSE 流式数据失败: {e}")))?;
                byte_buf.extend_from_slice(&bytes);

                while let Some(nl_pos) = byte_buf.iter().position(|&b| b == b'\n') {
                    let line_bytes: Vec<u8> = byte_buf.drain(..=nl_pos).collect();
                    let raw_line = String::from_utf8_lossy(&line_bytes).trim().to_string();
                    if process_sse_line(
                        &raw_line,
                        &mut full_content,
                        &mut usage,
                        &mut finish_reason,
                        &chunks,
                    )
                    .await
                    {
                        break 'stream_loop;
                    }
                }
            }

            if !byte_buf.is_empty() {
                let trailing = String::from_utf8_lossy(&byte_buf).trim().to_string();
                if !trailing.is_empty() {
                    let _ = process_sse_line(
                        &trailing,
                        &mut full_content,
                        &mut usage,
                        &mut finish_reason,
                        &chunks,
                    )
                    .await;
                }
            }
        } else {
            let body: Value = tokio::select! {
                _ = cancel.cancelled() => {
                    return Err(ManjuError::Cancelled("AI 响应读取已取消".to_string()));
                }
                res = resp.json::<Value>() => {
                    res.map_err(|e| ManjuError::Provider(format!("解析 OpenAI 兼容响应失败: {e}")))?
                }
            };
            if let Some(choice) = body
                .get("choices")
                .and_then(Value::as_array)
                .and_then(|a| a.first())
            {
                if let Some(text) = choice
                    .get("message")
                    .and_then(|m| m.get("content"))
                    .and_then(Value::as_str)
                {
                    full_content.push_str(text);
                }
                if let Some(reason) = choice.get("finish_reason").and_then(Value::as_str)
                    && !reason.is_empty()
                {
                    finish_reason = Some(reason.to_string());
                }
            }
            if let Some(u) = body.get("usage") {
                usage.input_tokens = u.get("prompt_tokens").and_then(Value::as_u64).unwrap_or(0);
                usage.output_tokens = u
                    .get("completion_tokens")
                    .and_then(Value::as_u64)
                    .unwrap_or(0);
            }
        }

        let parsed_json = match &request.json_schema {
            Some(schema) => match extract_and_validate_json(&full_content, schema) {
                Ok(v) => Some(v),
                Err(ManjuError::ProviderSchema(msg))
                    if finish_reason.as_deref() == Some("length")
                        || msg.contains("EOF while parsing") =>
                {
                    let limit_hint = request
                        .max_output_tokens
                        .map(|n| format!("当前最大输出 Token={n}"))
                        .unwrap_or_else(|| "已达到模型最大输出长度".to_string());
                    return Err(ManjuError::ProviderSchema(format!(
                        "模型输出因长度上限被中途截断（{limit_hint}），导致 JSON 不完整：{msg}。建议在「模型管理」中调大「最大输出 Token」（如 4096～8192）后重试"
                    )));
                }
                Err(e) => return Err(e),
            },
            None => None,
        };

        Ok(AiResponse {
            content: full_content,
            parsed_json,
            usage,
            duration_ms: start.elapsed().as_millis() as u64,
            model: request.model,
        })
    }
}

/// Returns `true` when `[DONE]` sentinel is encountered.
async fn process_sse_line(
    raw_line: &str,
    full_content: &mut String,
    usage: &mut TokenUsage,
    finish_reason: &mut Option<String>,
    chunks: &Option<mpsc::Sender<AiChunk>>,
) -> bool {
    let Some(data) = raw_line.strip_prefix("data:") else {
        return false;
    };
    let data = data.trim();
    if data.is_empty() {
        return false;
    }
    if data == "[DONE]" {
        if let Some(tx) = chunks {
            let _ = tx
                .send(AiChunk {
                    delta: String::new(),
                    done: true,
                })
                .await;
        }
        return true;
    }
    if let Ok(val) = serde_json::from_str::<Value>(data) {
        if let Some(choice) = val
            .get("choices")
            .and_then(Value::as_array)
            .and_then(|a| a.first())
        {
            if let Some(reason) = choice.get("finish_reason").and_then(Value::as_str)
                && !reason.is_empty()
            {
                *finish_reason = Some(reason.to_string());
            }
            if let Some(delta) = choice
                .get("delta")
                .and_then(|d| d.get("content"))
                .and_then(Value::as_str)
                && !delta.is_empty()
            {
                full_content.push_str(delta);
                if let Some(tx) = chunks {
                    let _ = tx
                        .send(AiChunk {
                            delta: delta.to_string(),
                            done: false,
                        })
                        .await;
                }
            }
        }
        if let Some(u) = val.get("usage") {
            usage.input_tokens = u.get("prompt_tokens").and_then(Value::as_u64).unwrap_or(0);
            usage.output_tokens = u
                .get("completion_tokens")
                .and_then(Value::as_u64)
                .unwrap_or(0);
        }
    }
    false
}
