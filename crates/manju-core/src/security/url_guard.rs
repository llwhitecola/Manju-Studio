use std::net::IpAddr;

use url::Url;

use crate::domain::PrivacyMode;
use crate::error::{ManjuError, ManjuResult};

pub fn validate_provider_base_url(raw: &str) -> ManjuResult<(Url, bool)> {
    let trimmed = raw.trim();
    let parsed = Url::parse(trimmed)
        .map_err(|e| ManjuError::Validation(format!("无效的服务地址 URL: {e}")))?;

    match parsed.scheme() {
        "http" | "https" => {}
        other => {
            return Err(ManjuError::Validation(format!(
                "服务地址仅支持 http 或 https 协议，当前为 {other}"
            )));
        }
    }

    if parsed.host_str().map(str::is_empty).unwrap_or(true) {
        return Err(ManjuError::Validation("服务地址缺少有效主机名".to_string()));
    }

    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err(ManjuError::Security(
            "服务地址 URL 不允许内嵌用户名或密码，请通过 API Key 安全字段配置".to_string(),
        ));
    }

    let is_loopback = is_loopback_url(&parsed);
    Ok((parsed, is_loopback))
}

pub fn is_loopback_url(url: &Url) -> bool {
    let Some(host) = url.host_str() else {
        return false;
    };
    let normalized = host.trim_matches(['[', ']']).to_ascii_lowercase();
    if normalized == "localhost" {
        return true;
    }
    if let Ok(ip) = normalized.parse::<IpAddr>() {
        return ip.is_loopback();
    }
    false
}

pub fn enforce_privacy_policy(privacy_mode: PrivacyMode, base_url: &str) -> ManjuResult<Url> {
    let (url, is_loopback) = validate_provider_base_url(base_url)?;
    if privacy_mode == PrivacyMode::LocalOnly && !is_loopback {
        return Err(ManjuError::Security(format!(
            "纯本地模式已拦截非本地回环地址（{}），如需使用远程或局域网模型请切换至混合或云端优先模式",
            url.host_str().unwrap_or("unknown")
        )));
    }
    Ok(url)
}
