use std::time::Duration;

use reqwest::{Client, Response, StatusCode, redirect};

use crate::error::{ManjuError, ManjuResult};

/// 构建安全 HTTP 客户端：
/// - 强制禁用自动重定向（防止纯本地模式 302 跳转外泄原文）
/// - 使用 `.read_timeout()` 避免误杀长时间流式生成的本地模型
/// - 回环地址自动启用 `.no_proxy()`，防止 Windows 系统代理劫持 `127.0.0.1` / `localhost`
/// - 使用 rustls 校验 HTTPS 证书
pub fn build_http_client(timeout_secs: u64) -> ManjuResult<Client> {
    build_http_client_with_proxy(timeout_secs, false)
}

pub fn build_http_client_with_proxy(timeout_secs: u64, is_loopback: bool) -> ManjuResult<Client> {
    let mut builder = Client::builder()
        .redirect(redirect::Policy::none())
        .read_timeout(Duration::from_secs(timeout_secs.max(5)))
        .connect_timeout(Duration::from_secs(15));
    if is_loopback {
        builder = builder.no_proxy();
    }
    builder
        .build()
        .map_err(|e| ManjuError::Internal(format!("初始化 HTTP 客户端失败: {e}")))
}

pub async fn check_http_response(resp: Response) -> ManjuResult<Response> {
    let status = resp.status();
    if status.is_success() {
        return Ok(resp);
    }

    if status.is_redirection() {
        return Err(ManjuError::Security(format!(
            "模型服务端返回 HTTP {} 重定向响应，出于隐私隔离安全策略已拒绝跟随跳转",
            status.as_u16()
        )));
    }

    let retry_after = resp
        .headers()
        .get("retry-after")
        .and_then(|v| v.to_str().ok())
        .map(ToString::to_string);

    let body_preview: String = resp
        .text()
        .await
        .unwrap_or_default()
        .chars()
        .take(300)
        .collect();

    match status {
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => Err(ManjuError::ProviderAuth(format!(
            "鉴权失败（HTTP {}）：请检查 API Key 或服务权限",
            status.as_u16()
        ))),
        StatusCode::TOO_MANY_REQUESTS => {
            let hint = retry_after
                .map(|r| format!("（Retry-After: {r}s）"))
                .unwrap_or_default();
            Err(ManjuError::ProviderRateLimit(format!(
                "触发模型服务限流（HTTP 429）{hint}: {body_preview}"
            )))
        }
        other => Err(ManjuError::Provider(format!(
            "模型服务返回错误 HTTP {}: {}",
            other.as_u16(),
            body_preview
        ))),
    }
}
