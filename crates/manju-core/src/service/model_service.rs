use std::collections::HashMap;
use std::sync::Arc;

use chrono::Utc;
use sqlx::Row;
use tracing::info;
use uuid::Uuid;

use crate::error::{ManjuError, ManjuResult};
use crate::providers::{
    AiProvider, AiTaskType, ModelInfo, ModelProfileDetail, ProviderCapabilities, ProviderHealth,
    ProviderType, TaskRouteDto, UpsertModelProfileInput, build_provider,
};
use crate::security::validate_provider_base_url;
use crate::service::ManjuCore;

impl ManjuCore {
    pub async fn list_model_profiles_detail(&self) -> ManjuResult<Vec<ModelProfileDetail>> {
        let rows = sqlx::query(
            "SELECT id, name, provider_type, base_url, api_path, model_name, api_key_reference,
                    is_local, context_length, max_output_tokens, temperature, timeout_secs,
                    max_concurrency, capabilities_json, is_default, enabled, config_revision,
                    created_at, updated_at
             FROM model_profiles
             ORDER BY is_default DESC, name ASC",
        )
        .fetch_all(self.app_pool())
        .await?;

        let mut list = Vec::with_capacity(rows.len());
        for row in rows {
            list.push(row_to_model_profile(&row)?);
        }
        Ok(list)
    }

    pub async fn get_model_profile_detail(&self, id: &str) -> ManjuResult<ModelProfileDetail> {
        let row = sqlx::query(
            "SELECT id, name, provider_type, base_url, api_path, model_name, api_key_reference,
                    is_local, context_length, max_output_tokens, temperature, timeout_secs,
                    max_concurrency, capabilities_json, is_default, enabled, config_revision,
                    created_at, updated_at
             FROM model_profiles
             WHERE id = ?",
        )
        .bind(id)
        .fetch_optional(self.app_pool())
        .await?
        .ok_or_else(|| ManjuError::NotFound(format!("模型配置 {id} 不存在")))?;

        row_to_model_profile(&row)
    }

    pub async fn upsert_model_profile(
        &self,
        input: UpsertModelProfileInput,
    ) -> ManjuResult<ModelProfileDetail> {
        let name = input.name.trim();
        if name.is_empty() || name.chars().count() > 100 {
            return Err(ManjuError::Validation(
                "模型配置名称不能为空且不能超过 100 字符".to_string(),
            ));
        }
        let model_name = input.model_name.trim();
        if model_name.is_empty() || model_name.chars().count() > 160 {
            return Err(ManjuError::Validation("模型名称不能为空".to_string()));
        }
        let (parsed_url, is_loopback) = validate_provider_base_url(&input.base_url)?;
        let base_url = parsed_url.as_str().trim_end_matches('/').to_string();

        if input.context_length < 512 || input.context_length > 2_000_000 {
            return Err(ManjuError::Validation(
                "上下文长度需在 512～2,000,000 之间".to_string(),
            ));
        }
        if input.max_output_tokens < 64 || input.max_output_tokens > input.context_length {
            return Err(ManjuError::Validation(
                "最大输出长度需在 64 与上下文长度之间".to_string(),
            ));
        }
        if !(0.0..=2.0).contains(&input.temperature) {
            return Err(ManjuError::Validation(
                "温度参数必须在 0.0～2.0 之间".to_string(),
            ));
        }
        if !(5..=1800).contains(&input.timeout_secs) {
            return Err(ManjuError::Validation(
                "超时时间必须在 5～1800 秒之间".to_string(),
            ));
        }
        if !(1..=32).contains(&input.max_concurrency) {
            return Err(ManjuError::Validation(
                "并发数必须在 1～32 之间".to_string(),
            ));
        }

        if input.is_default && !input.enabled {
            return Err(ManjuError::Validation(
                "已停用的模型配置不能设为默认模型，请先启用该配置".to_string(),
            ));
        }

        let now = now_utc_iso();
        let caps = default_capabilities(input.provider_type, input.context_length as u32);
        let caps_json =
            serde_json::to_string(&caps).map_err(|e| ManjuError::Internal(e.to_string()))?;
        let api_path = input
            .api_path
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string);

        let existing_id = input
            .id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string);

        let profile_id = match &existing_id {
            Some(id) => {
                Uuid::parse_str(id).map_err(|_| {
                    ManjuError::Validation("模型配置 ID 必须为合法 UUID".to_string())
                })?;
                id.clone()
            }
            None => Uuid::new_v4().to_string(),
        };

        // Handle DPAPI encrypted API key cleanly before opening DB write tx
        let existing_key_ref: Option<String> = if existing_id.is_some() {
            sqlx::query_scalar("SELECT api_key_reference FROM model_profiles WHERE id = ?")
                .bind(&profile_id)
                .fetch_optional(self.app_pool())
                .await?
                .flatten()
        } else {
            None
        };

        // Stage new DPAPI secret without deleting the old one until DB commit succeeds
        let mut newly_created_ref: Option<String> = None;
        let mut old_ref_to_delete_after_commit: Option<String> = None;

        let new_key_ref: Option<String> = if input.clear_api_key {
            old_ref_to_delete_after_commit = existing_key_ref.clone();
            None
        } else if let Some(new_key) = input
            .api_key
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            let created = self.secret_store().store_secret(new_key)?;
            newly_created_ref = Some(created.clone());
            old_ref_to_delete_after_commit = existing_key_ref.clone();
            Some(created)
        } else {
            existing_key_ref
        };

        let mut tx = self.app_pool().begin().await?;

        let db_res: ManjuResult<()> = async {
            if input.is_default {
                sqlx::query("UPDATE model_profiles SET is_default = 0 WHERE id != ?")
                    .bind(&profile_id)
                    .execute(&mut *tx)
                    .await?;
            }

            if existing_id.is_some() {
                let res = sqlx::query(
                    "UPDATE model_profiles
                     SET name = ?, provider_type = ?, base_url = ?, api_path = ?, model_name = ?,
                         api_key_reference = ?, is_local = ?, context_length = ?, max_output_tokens = ?,
                         temperature = ?, timeout_secs = ?, max_concurrency = ?, capabilities_json = ?,
                         is_default = ?, enabled = ?, config_revision = config_revision + 1, updated_at = ?
                     WHERE id = ?",
                )
                .bind(name)
                .bind(input.provider_type.as_str())
                .bind(&base_url)
                .bind(&api_path)
                .bind(model_name)
                .bind(&new_key_ref)
                .bind(if is_loopback { 1_i64 } else { 0_i64 })
                .bind(input.context_length)
                .bind(input.max_output_tokens)
                .bind(input.temperature)
                .bind(input.timeout_secs)
                .bind(input.max_concurrency)
                .bind(&caps_json)
                .bind(if input.is_default { 1_i64 } else { 0_i64 })
                .bind(if input.enabled { 1_i64 } else { 0_i64 })
                .bind(&now)
                .bind(&profile_id)
                .execute(&mut *tx)
                .await?;

                if res.rows_affected() == 0 {
                    return Err(ManjuError::NotFound(format!(
                        "模型配置 {profile_id} 不存在"
                    )));
                }
            } else {
                sqlx::query(
                    "INSERT INTO model_profiles (
                        id, name, provider_type, base_url, api_path, model_name, api_key_reference,
                        is_local, context_length, max_output_tokens, temperature, timeout_secs,
                        max_concurrency, capabilities_json, is_default, enabled, config_revision,
                        created_at, updated_at
                     ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 1, ?, ?)",
                )
                .bind(&profile_id)
                .bind(name)
                .bind(input.provider_type.as_str())
                .bind(&base_url)
                .bind(&api_path)
                .bind(model_name)
                .bind(&new_key_ref)
                .bind(if is_loopback { 1_i64 } else { 0_i64 })
                .bind(input.context_length)
                .bind(input.max_output_tokens)
                .bind(input.temperature)
                .bind(input.timeout_secs)
                .bind(input.max_concurrency)
                .bind(&caps_json)
                .bind(if input.is_default { 1_i64 } else { 0_i64 })
                .bind(if input.enabled { 1_i64 } else { 0_i64 })
                .bind(&now)
                .bind(&now)
                .execute(&mut *tx)
                .await?;
            }

            tx.commit().await?;
            Ok(())
        }
        .await;

        if let Err(err) = db_res {
            if let Some(ref created) = newly_created_ref {
                let _ = self.secret_store().delete_secret(created);
            }
            return Err(err);
        }

        if let Some(ref old_ref) = old_ref_to_delete_after_commit {
            let _ = self.secret_store().delete_secret(old_ref);
        }

        info!(
            profile_id = %profile_id,
            provider = input.provider_type.as_str(),
            is_local = is_loopback,
            "Saved model profile"
        );
        self.get_model_profile_detail(&profile_id).await
    }

    pub async fn delete_model_profile(&self, id: &str) -> ManjuResult<()> {
        let route_count: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM task_routes WHERE model_profile_id = ?")
                .bind(id)
                .fetch_one(self.app_pool())
                .await?;
        if route_count > 0 {
            return Err(ManjuError::Conflict(format!(
                "该模型配置仍被 {route_count} 个任务路由引用，请先解除路由后再删除"
            )));
        }

        let key_ref: Option<String> =
            sqlx::query_scalar("SELECT api_key_reference FROM model_profiles WHERE id = ?")
                .bind(id)
                .fetch_optional(self.app_pool())
                .await?
                .flatten();

        let res = sqlx::query("DELETE FROM model_profiles WHERE id = ?")
            .bind(id)
            .execute(self.app_pool())
            .await?;

        if res.rows_affected() == 0 {
            return Err(ManjuError::NotFound(format!("模型配置 {id} 不存在")));
        }

        if let Some(r) = key_ref {
            let _ = self.secret_store().delete_secret(&r);
        }

        info!(profile_id = %id, "Deleted model profile");
        Ok(())
    }

    pub async fn test_model_profile(&self, id: &str) -> ManjuResult<ProviderHealth> {
        let (_, provider) = self.build_provider_by_id(id).await?;
        provider.test_connection().await
    }

    pub async fn list_remote_models(&self, id: &str) -> ManjuResult<Vec<ModelInfo>> {
        let (_, provider) = self.build_provider_by_id(id).await?;
        provider.list_models().await
    }

    pub async fn get_all_task_routes(&self) -> ManjuResult<Vec<TaskRouteDto>> {
        let rows = sqlx::query(
            "SELECT r.task_type, r.model_profile_id, r.config_revision,
                    m.name AS model_profile_name, m.is_local
             FROM task_routes r
             JOIN model_profiles m ON m.id = r.model_profile_id",
        )
        .fetch_all(self.app_pool())
        .await?;

        let mut map: HashMap<AiTaskType, TaskRouteDto> = HashMap::new();
        for row in rows {
            let task_str: String = row.try_get("task_type")?;
            if let Some(task_type) = AiTaskType::parse(&task_str) {
                map.insert(
                    task_type,
                    TaskRouteDto {
                        task_type,
                        model_profile_id: Some(row.try_get("model_profile_id")?),
                        model_profile_name: Some(row.try_get("model_profile_name")?),
                        is_local: Some(row.try_get::<i64, _>("is_local")? != 0),
                        config_revision: row.try_get("config_revision")?,
                    },
                );
            }
        }

        let mut result = Vec::with_capacity(AiTaskType::ALL.len());
        for task in AiTaskType::ALL {
            if let Some(existing) = map.remove(&task) {
                result.push(existing);
            } else {
                result.push(TaskRouteDto {
                    task_type: task,
                    model_profile_id: None,
                    model_profile_name: None,
                    is_local: None,
                    config_revision: 0,
                });
            }
        }
        Ok(result)
    }

    pub async fn set_task_route(
        &self,
        task_type: AiTaskType,
        model_profile_id: Option<String>,
    ) -> ManjuResult<Vec<TaskRouteDto>> {
        match model_profile_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            Some(pid) => {
                // Verify target profile exists
                let _ = self.get_model_profile_detail(pid).await?;
                let now = now_utc_iso();
                sqlx::query(
                    "INSERT INTO task_routes (task_type, model_profile_id, fallback_policy, config_revision, updated_at)
                     VALUES (?, ?, 'none', 1, ?)
                     ON CONFLICT(task_type) DO UPDATE SET
                        model_profile_id = excluded.model_profile_id,
                        config_revision = task_routes.config_revision + 1,
                        updated_at = excluded.updated_at",
                )
                .bind(task_type.as_str())
                .bind(pid)
                .bind(&now)
                .execute(self.app_pool())
                .await?;
            }
            None => {
                sqlx::query("DELETE FROM task_routes WHERE task_type = ?")
                    .bind(task_type.as_str())
                    .execute(self.app_pool())
                    .await?;
            }
        }

        self.get_all_task_routes().await
    }

    /// 按任务类型解析模型路由与隐私策略，构建对应的 `AiProvider`。
    /// 绝不静默将本地失败回退到云端，也绝不将云端失败静默切到其他云端。
    pub async fn resolve_provider_for_task(
        &self,
        task_type: AiTaskType,
    ) -> ManjuResult<(ModelProfileDetail, Arc<dyn AiProvider>)> {
        self.resolve_configured_provider_for_task(task_type)
            .await?
            .ok_or_else(|| {
                ManjuError::Validation(format!(
                    "任务「{}」未配置专属模型，且没有已启用的默认模型",
                    task_type.as_str()
                ))
            })
    }

    pub(crate) async fn resolve_configured_provider_for_task(
        &self,
        task_type: AiTaskType,
    ) -> ManjuResult<Option<(ModelProfileDetail, Arc<dyn AiProvider>)>> {
        let target_id: Option<String> = sqlx::query_scalar(
            "SELECT COALESCE(
                (SELECT model_profile_id FROM task_routes WHERE task_type = ?),
                (SELECT id FROM model_profiles WHERE is_default = 1 AND enabled = 1 LIMIT 1)
            )",
        )
        .bind(task_type.as_str())
        .fetch_one(self.app_pool())
        .await?;
        match target_id {
            Some(id) => Ok(Some(self.build_provider_by_id(&id).await?)),
            None => Ok(None),
        }
    }

    pub async fn build_provider_by_id(
        &self,
        profile_id: &str,
    ) -> ManjuResult<(ModelProfileDetail, Arc<dyn AiProvider>)> {
        let profile = self.get_model_profile_detail(profile_id).await?;
        let privacy_mode = self.get_privacy_mode().await?;

        let key_ref: Option<String> =
            sqlx::query_scalar("SELECT api_key_reference FROM model_profiles WHERE id = ?")
                .bind(profile_id)
                .fetch_optional(self.app_pool())
                .await?
                .flatten();

        let api_key = match key_ref {
            Some(r) if !r.is_empty() => Some(self.secret_store().load_secret(&r)?),
            _ => None,
        };

        let provider = build_provider(&profile, api_key, privacy_mode)?;
        Ok((profile, provider))
    }
}

fn row_to_model_profile(row: &sqlx::sqlite::SqliteRow) -> ManjuResult<ModelProfileDetail> {
    let provider_raw: String = row.try_get("provider_type")?;
    let caps_raw: String = row.try_get("capabilities_json")?;
    let key_ref: Option<String> = row.try_get("api_key_reference")?;

    Ok(ModelProfileDetail {
        id: row.try_get("id")?,
        name: row.try_get("name")?,
        provider_type: ProviderType::parse(&provider_raw).unwrap_or(ProviderType::OpenaiCompatible),
        base_url: row.try_get("base_url")?,
        api_path: row.try_get("api_path")?,
        model_name: row.try_get("model_name")?,
        is_local: row.try_get::<i64, _>("is_local")? != 0,
        context_length: row.try_get("context_length")?,
        max_output_tokens: row.try_get("max_output_tokens")?,
        temperature: row.try_get("temperature")?,
        timeout_secs: row.try_get("timeout_secs")?,
        max_concurrency: row.try_get("max_concurrency")?,
        capabilities: serde_json::from_str(&caps_raw).unwrap_or_default(),
        is_default: row.try_get::<i64, _>("is_default")? != 0,
        enabled: row.try_get::<i64, _>("enabled")? != 0,
        has_api_key: key_ref.is_some_and(|s| !s.is_empty()),
        config_revision: row.try_get("config_revision")?,
        created_at: row.try_get("created_at")?,
        updated_at: row.try_get("updated_at")?,
    })
}

fn default_capabilities(provider_type: ProviderType, max_context: u32) -> ProviderCapabilities {
    match provider_type {
        ProviderType::Ollama => ProviderCapabilities {
            streaming: true,
            structured_json_schema: true,
            json_object_mode: true,
            list_models: true,
            token_usage: true,
            max_context_tokens: Some(max_context),
        },
        _ => ProviderCapabilities {
            streaming: true,
            structured_json_schema: false,
            json_object_mode: true,
            list_models: true,
            token_usage: true,
            max_context_tokens: Some(max_context),
        },
    }
}

fn now_utc_iso() -> String {
    Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::PrivacyMode;

    #[tokio::test]
    async fn test_cloud_model_can_be_set_as_default_and_resolved_for_tasks() {
        let dir = tempfile::tempdir().expect("tempdir");
        let core = ManjuCore::initialize(dir.path().to_path_buf())
            .await
            .expect("init");

        let local = core
            .upsert_model_profile(UpsertModelProfileInput {
                id: None,
                name: "Local Ollama".to_string(),
                provider_type: ProviderType::Ollama,
                base_url: "http://127.0.0.1:11434".to_string(),
                api_path: None,
                model_name: "qwen3.5:4b".to_string(),
                api_key: None,
                clear_api_key: false,
                context_length: 16384,
                max_output_tokens: 4096,
                temperature: 0.3,
                timeout_secs: 120,
                max_concurrency: 2,
                is_default: true,
                enabled: true,
            })
            .await
            .expect("create local");
        assert!(local.is_default);

        // Create cloud profile initially non-default
        let cloud = core
            .upsert_model_profile(UpsertModelProfileInput {
                id: None,
                name: "DeepSeek Cloud".to_string(),
                provider_type: ProviderType::OpenaiCompatible,
                base_url: "https://api.deepseek.com".to_string(),
                api_path: None,
                model_name: "deepseek-chat".to_string(),
                api_key: Some("sk-test-cloud-key".to_string()),
                clear_api_key: false,
                context_length: 32768,
                max_output_tokens: 4096,
                temperature: 0.3,
                timeout_secs: 120,
                max_concurrency: 2,
                is_default: false,
                enabled: true,
            })
            .await
            .expect("create cloud");
        assert!(!cloud.is_default);
        assert!(!cloud.is_local);

        // Promote cloud profile to default
        let cloud_default = core
            .upsert_model_profile(UpsertModelProfileInput {
                id: Some(cloud.id.clone()),
                name: cloud.name.clone(),
                provider_type: cloud.provider_type,
                base_url: cloud.base_url.clone(),
                api_path: cloud.api_path.clone(),
                model_name: cloud.model_name.clone(),
                api_key: None,
                clear_api_key: false,
                context_length: cloud.context_length,
                max_output_tokens: cloud.max_output_tokens,
                temperature: cloud.temperature,
                timeout_secs: cloud.timeout_secs,
                max_concurrency: cloud.max_concurrency,
                is_default: true,
                enabled: true,
            })
            .await
            .expect("promote cloud to default");
        assert!(cloud_default.is_default);
        assert!(cloud_default.has_api_key);

        let local_after = core
            .get_model_profile_detail(&local.id)
            .await
            .expect("fetch local");
        assert!(
            !local_after.is_default,
            "previous default local model must be demoted"
        );

        // Under hybrid mode, default task resolution must pick the cloud default model
        core.set_privacy_mode(PrivacyMode::Hybrid)
            .await
            .expect("set hybrid");
        let (resolved, _) = core
            .resolve_provider_for_task(AiTaskType::ChapterSummary)
            .await
            .expect("resolve cloud default");
        assert_eq!(resolved.id, cloud.id);
        assert!(resolved.is_default);

        core.shutdown().await;
    }
}
