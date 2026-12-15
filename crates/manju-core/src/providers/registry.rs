use std::sync::Arc;

use crate::domain::PrivacyMode;
use crate::error::{ManjuError, ManjuResult};
use crate::providers::ollama::OllamaProvider;
use crate::providers::openai_compatible::OpenAiCompatibleProvider;
use crate::providers::traits::AiProvider;
use crate::providers::types::{ModelProfileDetail, ProviderType};
use crate::security::enforce_privacy_policy;

/// 根据模型配置和全局隐私策略实例化对应的 `AiProvider`。
pub fn build_provider(
    profile: &ModelProfileDetail,
    api_key: Option<String>,
    privacy_mode: PrivacyMode,
) -> ManjuResult<Arc<dyn AiProvider>> {
    if !profile.enabled {
        return Err(ManjuError::Validation(format!(
            "模型配置「{}」已停用，无法调用",
            profile.name
        )));
    }

    // 强制执行隐私策略（纯本地模式下拦截非 loopback 地址）
    let _ = enforce_privacy_policy(privacy_mode, &profile.base_url)?;

    let timeout_secs = profile.timeout_secs.max(5) as u64;
    let max_ctx = profile.context_length.max(512) as u32;

    match profile.provider_type {
        ProviderType::Ollama => Ok(Arc::new(OllamaProvider::new(
            profile.id.clone(),
            profile.base_url.clone(),
            timeout_secs,
            max_ctx,
        )?)),
        ProviderType::LmStudio | ProviderType::OpenaiCompatible | ProviderType::Openai => {
            Ok(Arc::new(OpenAiCompatibleProvider::new(
                profile.id.clone(),
                profile.base_url.clone(),
                profile.api_path.clone(),
                api_key,
                timeout_secs,
                max_ctx,
            )?))
        }
        ProviderType::Anthropic => Err(ManjuError::Validation(
            "Anthropic 原生适配器预留于后续扩展，首期请使用 Ollama / LM Studio / OpenAI 兼容接口"
                .to_string(),
        )),
    }
}
