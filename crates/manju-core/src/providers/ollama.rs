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

pub struct OllamaProvider {
    id: String,
    base_url: String,
    client: Client,
    max_context_tokens: u32,
}

impl OllamaProvider {
    pub fn new(
        id: String,
        base_url: String,
        timeout_secs: u64,
        max_context_tokens: u32,
    ) -> ManjuResult<Self> {
        let is_loopback = url::Url::parse(&base_url)
            .map(|u| crate::security::is_loopback_url(&u))
            .unwrap_or(false);
        let client =
            crate::providers::http::build_http_client_with_proxy(timeout_secs, is_loopback)?;
        Ok(Self {
            id,
            base_url: base_url.trim_end_matches('/').to_string(),
            client,
            max_context_tokens,
        })
    }
}

#[async_trait]
impl AiProvider for OllamaProvider {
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
            message: format!("Ollama 服务连接正常，共发现 {} 个本地模型", models.len()),
            models_count: Some(models.len()),
        })
    }

    async fn list_models(&self) -> ManjuResult<Vec<ModelInfo>> {
        let url = format!("{}/api/tags", self.base_url);
        let resp = self
            .client
            .get(&url)
            .send()
            .await
            .map_err(|e| ManjuError::Provider(format!("无法连接 Ollama 服务 ({url}): {e}")))?;

        let resp = check_http_response(resp).await?;
        let body: Value = resp
            .json()
            .await
            .map_err(|e| ManjuError::Provider(format!("解析 Ollama /api/tags 响应失败: {e}")))?;

        let mut list = Vec::new();
        if let Some(arr) = body.get("models").and_then(Value::as_array) {
            for item in arr {
                if let Some(name) = item.get("name").and_then(Value::as_str) {
                    list.push(ModelInfo {
                        id: name.to_string(),
                        display_name: name.to_string(),
                        size_bytes: item.get("size").and_then(Value::as_u64),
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
        let url = format!("{}/api/chat", self.base_url);
        let messages_json: Vec<Value> = request
            .messages
            .iter()
            .map(|m| json!({ "role": m.role, "content": m.content }))
            .collect();

        let mut options = serde_json::Map::new();
        options.insert("num_ctx".to_string(), json!(self.max_context_tokens));
        if let Some(t) = request.temperature {
            options.insert("temperature".to_string(), json!(t));
        }
        if let Some(max_tok) = request.max_output_tokens {
            options.insert("num_predict".to_string(), json!(max_tok));
        }

        let mut payload = json!({
            "model": request.model,
            "messages": messages_json,
            "stream": request.stream,
            "options": Value::Object(options),
        });
        if let Some(schema) = &request.json_schema
            && let Some(obj) = payload.as_object_mut()
        {
            obj.insert("format".to_string(), schema.clone());
        }

        let send_fut = self.client.post(&url).json(&payload).send();
        let resp = tokio::select! {
            _ = cancel.cancelled() => {
                return Err(ManjuError::Cancelled("AI 请求已取消".to_string()));
            }
            res = send_fut => {
                res.map_err(|e| ManjuError::Provider(format!("Ollama 请求失败: {e}")))?
            }
        };

        let resp = check_http_response(resp).await?;

        let mut full_content = String::new();
        let mut usage = TokenUsage::default();

        if request.stream {
            let mut stream = resp.bytes_stream();
            let mut byte_buf: Vec<u8> = Vec::new();

            loop {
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
                    .map_err(|e| ManjuError::Provider(format!("读取 Ollama 流式数据失败: {e}")))?;
                byte_buf.extend_from_slice(&bytes);

                while let Some(nl_pos) = byte_buf.iter().position(|&b| b == b'\n') {
                    let line_bytes: Vec<u8> = byte_buf.drain(..=nl_pos).collect();
                    let line = String::from_utf8_lossy(&line_bytes).trim().to_string();
                    if line.is_empty() {
                        continue;
                    }
                    process_ollama_ndjson_line(&line, &mut full_content, &mut usage, &chunks).await;
                }
            }

            if !byte_buf.is_empty() {
                let trailing = String::from_utf8_lossy(&byte_buf).trim().to_string();
                if !trailing.is_empty() {
                    process_ollama_ndjson_line(&trailing, &mut full_content, &mut usage, &chunks)
                        .await;
                }
            }
        } else {
            let body: Value = tokio::select! {
                _ = cancel.cancelled() => {
                    return Err(ManjuError::Cancelled("AI 响应读取已取消".to_string()));
                }
                res = resp.json::<Value>() => {
                    res.map_err(|e| ManjuError::Provider(format!("解析 Ollama JSON 响应失败: {e}")))?
                }
            };
            if let Some(text) = body
                .get("message")
                .and_then(|m| m.get("content"))
                .and_then(Value::as_str)
            {
                full_content.push_str(text);
            }
            usage.input_tokens = body
                .get("prompt_eval_count")
                .and_then(Value::as_u64)
                .unwrap_or(0);
            usage.output_tokens = body.get("eval_count").and_then(Value::as_u64).unwrap_or(0);
        }

        let parsed_json = match &request.json_schema {
            Some(schema) => Some(extract_and_validate_json(&full_content, schema)?),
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

async fn process_ollama_ndjson_line(
    line: &str,
    full_content: &mut String,
    usage: &mut TokenUsage,
    chunks: &Option<mpsc::Sender<AiChunk>>,
) {
    if let Ok(val) = serde_json::from_str::<Value>(line) {
        if let Some(delta) = val
            .get("message")
            .and_then(|m| m.get("content"))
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
        if val.get("done").and_then(Value::as_bool).unwrap_or(false) {
            usage.input_tokens = val
                .get("prompt_eval_count")
                .and_then(Value::as_u64)
                .unwrap_or(0);
            usage.output_tokens = val.get("eval_count").and_then(Value::as_u64).unwrap_or(0);
            if let Some(tx) = chunks {
                let _ = tx
                    .send(AiChunk {
                        delta: String::new(),
                        done: true,
                    })
                    .await;
            }
        }
    }
}
