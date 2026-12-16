use std::sync::Arc;

use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::Row;
use tokio_util::sync::CancellationToken;
use tracing::info;
use uuid::Uuid;

use crate::error::{ManjuError, ManjuResult};
use crate::providers::{AiProvider, AiRequest, AiTaskType, ChatMessage};
use crate::script::build_episode_context_pack;
use crate::service::ManjuCore;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewIssueDto {
    pub id: String,
    pub project_id: String,
    pub episode_id: String,
    pub script_version_id: Option<String>,
    pub scene_id: Option<String>,
    pub issue_type: String,
    pub severity: String, // critical | high | medium | low
    pub description: String,
    pub suggestion: String,
    pub evidence_id: Option<String>,
    pub status: String, // open | accepted | ignored | resolved
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunReviewInput {
    pub project_id: String,
    pub episode_id: String,
    pub script_version_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct ReviewTargetDto {
    pub id: String,
    pub version_number: i64,
    pub is_approved: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewResultDto {
    pub script_version_id: String,
    pub version_number: i64,
    pub skipped_reason: Option<String>,
    pub issues: Vec<ReviewIssueDto>,
}

fn review_issues_schema() -> Value {
    json!({
        "type": "object",
        "required": ["issues"],
        "properties": {
            "issues": {
                "type": "array",
                "items": {
                    "type": "object",
                    "required": ["issue_type", "severity", "description", "suggestion"],
                    "properties": {
                        "issue_type": { "type": "string" },
                        "severity": { "type": "string", "enum": ["critical", "high", "medium", "low"] },
                        "description": { "type": "string" },
                        "suggestion": { "type": "string" }
                    }
                }
            }
        }
    })
}

impl ManjuCore {
    pub async fn review_target(
        &self,
        project_id: &str,
        episode_id: &str,
    ) -> ManjuResult<Option<ReviewTargetDto>> {
        let pool = self.get_project_pool_for_id(project_id).await?;
        let query = format!(
            "SELECT id, version_number, is_approved FROM script_versions WHERE id = ({})",
            crate::script::service::DEFAULT_SCRIPT_VERSION_SQL
        );
        Ok(sqlx::query_as(&query)
            .bind(episode_id)
            .fetch_optional(&pool)
            .await?)
    }

    pub async fn run_episode_quality_review(
        &self,
        input: RunReviewInput,
    ) -> ManjuResult<Vec<ReviewIssueDto>> {
        Ok(self.run_episode_review(input).await?.issues)
    }

    pub async fn run_episode_review(&self, input: RunReviewInput) -> ManjuResult<ReviewResultDto> {
        let pool = self.get_project_pool_for_id(&input.project_id).await?;
        let episode_updated: String =
            sqlx::query_scalar("SELECT updated_at FROM episodes WHERE id = ?")
                .bind(&input.episode_id)
                .fetch_optional(&pool)
                .await?
                .ok_or_else(|| ManjuError::NotFound("指定分集不存在".to_string()))?;
        let target_version_id = match input
            .script_version_id
            .as_deref()
            .filter(|id| !id.trim().is_empty())
        {
            Some(id) => id.to_string(),
            None => {
                self.review_target(&input.project_id, &input.episode_id)
                    .await?
                    .ok_or_else(|| {
                        ManjuError::Validation(
                            "该分集尚未生成任何剧本版本，无法执行质量审核".to_string(),
                        )
                    })?
                    .id
            }
        };
        let version_revision: String = sqlx::query_scalar(
            "SELECT content_json FROM script_versions WHERE id = ? AND episode_id = ?",
        )
        .bind(&target_version_id)
        .bind(&input.episode_id)
        .fetch_optional(&pool)
        .await?
        .ok_or_else(|| ManjuError::Validation("待审核版本不属于当前分集".to_string()))?;
        let ver = self
            .get_script_version(&input.project_id, &target_version_id, None)
            .await?;

        let mut new_issues: Vec<(String, String, String, String)> = Vec::new();

        // 1. Deterministic duration compliance check (Dimension 12)
        if ver.duration_report.status == "too_long" {
            new_issues.push((
                "duration_compliance".to_string(),
                "high".to_string(),
                format!(
                    "本集预计时长 {} 秒，超过 180 秒漫剧单集上限。",
                    ver.duration_report.total_secs
                ),
                format!(
                    "建议精简候选场景 {:?} 或拆分为两集（人工确认后修改）。",
                    ver.duration_report.trim_candidate_scenes
                ),
            ));
        } else if ver.duration_report.status == "too_short" {
            new_issues.push((
                "duration_compliance".to_string(),
                "medium".to_string(),
                format!(
                    "本集预计时长 {} 秒，低于 60 秒单集建议下限。",
                    ver.duration_report.total_secs
                ),
                "建议补充核心冲突细节或合并相邻过渡场景，切忌无意义注水。".to_string(),
            ));
        }

        let resolved_provider = self
            .resolve_configured_provider_for_task(AiTaskType::QualityReview)
            .await?;
        let skipped_reason = resolved_provider
            .is_none()
            .then(|| "未配置质量审核模型，已跳过 11 项 AI 检查".to_string());
        if let Some((profile, provider)) = resolved_provider {
            let ctx = build_episode_context_pack(
                &pool,
                &input.project_id,
                &input.episode_id,
                profile.context_length as usize,
                None,
            )
            .await?;

            let script_json = serde_json::to_string_pretty(&ver.content).unwrap_or_default();
            let messages = vec![
                ChatMessage {
                    role: "system".to_string(),
                    content: "你是严格的漫剧剧本质量审核专家。请从以下维度逐项审查剧本，并严格按 JSON Schema 输出 issues 数组：\n\
1. 人物身份一致性 (character_identity)\n\
2. 人物性格一致性 (character_personality)\n\
3. 人物关系一致性 (character_relationship)\n\
4. 人物知情范围 (character_knowledge)\n\
5. 世界观冲突 (worldbuilding_conflict)\n\
6. 时间线冲突 (timeline_conflict)\n\
7. 剧情因果 (plot_causality)\n\
8. 原著关键情节遗漏 (missing_key_plot)\n\
9. 伏笔回收 (foreshadowing_continuity)\n\
10. 集数衔接 (episode_continuity)\n\
11. 对白自然度 (dialogue_naturalness)\n\
严重度限定为 critical / high / medium / low。仅输出真实存在的问题与可执行修改建议。".to_string(),
                },
                ChatMessage {
                    role: "user".to_string(),
                    content: format!(
                        "{}\n\n【待审核剧本 v{}】\n{}",
                        ctx.user_prompt, ver.version_number, script_json
                    ),
                },
            ];

            let parsed = invoke_review_json(
                &provider,
                &profile.model_name,
                messages,
                review_issues_schema(),
                0.2,
                profile.max_output_tokens as u32,
            )
            .await?;

            if let Some(arr) = parsed.get("issues").and_then(Value::as_array) {
                for item in arr {
                    let itype = str_or(item, "issue_type", "general_review");
                    let sev = match str_or(item, "severity", "medium").as_str() {
                        "critical" | "high" | "medium" | "low" => {
                            str_or(item, "severity", "medium")
                        }
                        _ => "medium".to_string(),
                    };
                    let desc = str_or(item, "description", "");
                    let sugg = str_or(item, "suggestion", "");
                    if !desc.is_empty() {
                        new_issues.push((itype, sev, desc, sugg));
                    }
                }
            }
        }

        // Persist issues (without touching script_versions!)
        let now = now_utc_iso();
        let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
        let (current_revision, current_episode_timestamp): (String, String) = sqlx::query_as(
            "SELECT v.content_json, e.updated_at FROM script_versions v
             JOIN episodes e ON e.id = v.episode_id WHERE v.id = ?",
        )
        .bind(&target_version_id)
        .fetch_one(&mut *tx)
        .await?;
        if current_revision != version_revision || current_episode_timestamp != episode_updated {
            return Err(ManjuError::Conflict(
                "审核期间剧本或分集上下文已变更，请重新审核".to_string(),
            ));
        }
        for (itype, sev, desc, sugg) in new_issues {
            sqlx::query(
                "INSERT INTO review_issues (
                    id, project_id, episode_id, script_version_id, issue_type, severity,
                    description, suggestion, status, created_at, updated_at
                 ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, 'open', ?, ?)",
            )
            .bind(Uuid::new_v4().to_string())
            .bind(&input.project_id)
            .bind(&input.episode_id)
            .bind(&target_version_id)
            .bind(&itype)
            .bind(&sev)
            .bind(&desc)
            .bind(&sugg)
            .bind(&now)
            .bind(&now)
            .execute(&mut *tx)
            .await?;
        }
        let default_version_id: Option<String> =
            sqlx::query_scalar(crate::script::service::DEFAULT_SCRIPT_VERSION_SQL)
                .bind(&input.episode_id)
                .fetch_one(&mut *tx)
                .await?;
        if skipped_reason.is_none() && default_version_id.as_deref() == Some(&target_version_id) {
            sqlx::query("UPDATE episodes SET needs_revalidation = 0, reviewed_script_version_id = ? WHERE id = ?")
                .bind(&target_version_id)
                .bind(&input.episode_id)
                .execute(&mut *tx)
                .await?;
        }
        tx.commit().await?;

        info!(episode_id = %input.episode_id, full_review = skipped_reason.is_none(), "Episode review finished");
        let issues = self
            .list_review_issues_for_version(
                &input.project_id,
                Some(&input.episode_id),
                Some(&target_version_id),
            )
            .await?;
        Ok(ReviewResultDto {
            script_version_id: target_version_id,
            version_number: ver.version_number,
            skipped_reason,
            issues,
        })
    }

    pub async fn list_review_issues(
        &self,
        project_id: &str,
        episode_id: Option<&str>,
    ) -> ManjuResult<Vec<ReviewIssueDto>> {
        self.list_review_issues_for_version(project_id, episode_id, None)
            .await
    }

    pub async fn list_review_issues_for_version(
        &self,
        project_id: &str,
        episode_id: Option<&str>,
        version_id: Option<&str>,
    ) -> ManjuResult<Vec<ReviewIssueDto>> {
        let pool = self.get_project_pool_for_id(project_id).await?;
        let rows = sqlx::query(
            "SELECT id, project_id, episode_id, script_version_id, scene_id, issue_type,
                    severity, description, suggestion, evidence_id, status, created_at, updated_at
             FROM review_issues WHERE project_id = ?
               AND (?2 IS NULL OR episode_id = ?2) AND (?3 IS NULL OR script_version_id = ?3)
             ORDER BY CASE severity WHEN 'critical' THEN 0 WHEN 'high' THEN 1 WHEN 'medium' THEN 2 ELSE 3 END, created_at DESC",
        )
        .bind(project_id).bind(episode_id).bind(version_id).fetch_all(&pool).await?;

        rows.into_iter()
            .map(|r| {
                Ok(ReviewIssueDto {
                    id: r.try_get("id")?,
                    project_id: r.try_get("project_id")?,
                    episode_id: r.try_get("episode_id")?,
                    script_version_id: r.try_get("script_version_id")?,
                    scene_id: r.try_get("scene_id")?,
                    issue_type: r.try_get("issue_type")?,
                    severity: r.try_get("severity")?,
                    description: r.try_get("description")?,
                    suggestion: r.try_get("suggestion")?,
                    evidence_id: r.try_get("evidence_id")?,
                    status: r.try_get("status")?,
                    created_at: r.try_get("created_at")?,
                    updated_at: r.try_get("updated_at")?,
                })
            })
            .collect::<Result<Vec<_>, sqlx::Error>>()
            .map_err(Into::into)
    }

    pub async fn update_review_issue_status(
        &self,
        project_id: &str,
        issue_id: &str,
        status: &str,
    ) -> ManjuResult<()> {
        if !matches!(status, "open" | "accepted" | "ignored" | "resolved") {
            return Err(ManjuError::Validation(format!(
                "无效的审核处理状态: {status}"
            )));
        }
        let pool = self.get_project_pool_for_id(project_id).await?;
        let now = now_utc_iso();
        let res = sqlx::query("UPDATE review_issues SET status = ?, updated_at = ? WHERE id = ?")
            .bind(status)
            .bind(&now)
            .bind(issue_id)
            .execute(&pool)
            .await?;
        if res.rows_affected() == 0 {
            return Err(ManjuError::NotFound(format!("审核问题 {issue_id} 不存在")));
        }
        Ok(())
    }
}

async fn invoke_review_json(
    provider: &Arc<dyn AiProvider>,
    model: &str,
    mut messages: Vec<ChatMessage>,
    schema: Value,
    temperature: f32,
    max_output_tokens: u32,
) -> ManjuResult<Value> {
    let mut attempt = 0_u32;
    loop {
        let res = provider
            .generate(
                AiRequest {
                    model: model.to_string(),
                    messages: messages.clone(),
                    temperature: Some(temperature),
                    max_output_tokens: Some(max_output_tokens),
                    json_schema: Some(schema.clone()),
                    stream: false,
                },
                CancellationToken::new(),
                None,
            )
            .await;

        match res {
            Ok(resp) => {
                return resp.parsed_json.ok_or_else(|| {
                    ManjuError::ProviderSchema("审核模型未返回合法 JSON".to_string())
                });
            }
            Err(ManjuError::ProviderSchema(e)) if attempt < 2 => {
                attempt += 1;
                messages.push(ChatMessage {
                    role: "user".to_string(),
                    content: format!("JSON 校验失败（{e}），请仅输出合法 JSON。"),
                });
            }
            Err(e) => return Err(e),
        }
    }
}

fn str_or(v: &Value, key: &str, default: &str) -> String {
    v.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(default)
        .to_string()
}

fn now_utc_iso() -> String {
    Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}
