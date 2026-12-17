use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use chrono::{Duration as ChronoDuration, Utc};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::{Row, SqlitePool};
use tokio::sync::{RwLock, Semaphore};
use tokio_util::sync::CancellationToken;
use tracing::{info, warn};
use uuid::Uuid;

use crate::analysis::schemas::{
    book_synthesis_schema, build_book_synthesis_messages, build_chapter_analysis_messages,
    chapter_extraction_schema, chunk_segments,
};
use crate::analysis::types::{
    AiRunRawOutputDto, AnalysisDashboardDto, ApprovalStatus, BookAnalysisDto,
    ChapterAnalysisDetailDto, JobStepDto,
};
use crate::domain::JobSummary;
use crate::error::{ManjuError, ManjuResult};
use crate::providers::{AiProvider, AiRequest, AiResponse, AiTaskType, ChatMessage};
use crate::service::ManjuCore;

#[derive(Default)]
pub struct JobControlRegistry {
    model_semaphores: RwLock<HashMap<String, (usize, Arc<Semaphore>)>>,
    active_tokens: RwLock<HashMap<String, CancellationToken>>,
}

impl JobControlRegistry {
    pub async fn semaphore_for_model(
        &self,
        profile_id: &str,
        max_concurrency: usize,
    ) -> Arc<Semaphore> {
        let permits = max_concurrency.max(1);
        let mut map = self.model_semaphores.write().await;
        if let Some((cached_permits, sem)) = map.get(profile_id)
            && *cached_permits == permits
        {
            return sem.clone();
        }
        let sem = Arc::new(Semaphore::new(permits));
        map.insert(profile_id.to_string(), (permits, sem.clone()));
        sem
    }

    pub async fn register_job(&self, job_id: &str) -> CancellationToken {
        let token = CancellationToken::new();
        self.active_tokens
            .write()
            .await
            .insert(job_id.to_string(), token.clone());
        token
    }

    pub async fn unregister_job(&self, job_id: &str) {
        self.active_tokens.write().await.remove(job_id);
    }

    pub async fn cancel_active_job(&self, job_id: &str) -> bool {
        if let Some(token) = self.active_tokens.read().await.get(job_id) {
            token.cancel();
            return true;
        }
        false
    }

    pub async fn has_active_job(&self, job_id: &str) -> bool {
        self.active_tokens.read().await.contains_key(job_id)
    }
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AnalysisDispatchPlan {
    pub confirmation_key: String,
    pub requires_confirmation: bool,
    pub model_name: String,
    pub destination: String,
    pub config_revision: i64,
    pub document_version: i64,
    pub chapters: Vec<String>,
    pub word_count: i64,
}

#[derive(serde::Serialize, sqlx::FromRow)]
struct AnalysisChapter {
    id: String,
    chapter_number: i64,
    title: String,
    word_count: i64,
    content: String,
    segment_ids: String,
}

#[derive(sqlx::FromRow)]
struct AnalysisStep {
    id: String,
    target_ref: String,
    status: String,
}

impl AnalysisStep {
    fn chapter_id(&self) -> &str {
        self.target_ref.split('|').next().unwrap_or_default()
    }

    fn is_finished(&self) -> bool {
        matches!(self.status.as_str(), "completed" | "skipped")
    }
}

struct AnalysisScope {
    document_id: String,
    document_version: i64,
    chapters: Vec<AnalysisChapter>,
}

enum ChapterRunOutcome {
    Completed,
    Interrupted,
}

pub struct AnalysisExecution {
    project: crate::domain::ProjectDetail,
    pool: SqlitePool,
    job_id: String,
    attempt: i64,
    document_id: String,
    chapters: HashMap<String, String>,
    profile: crate::providers::ModelProfileDetail,
    provider: Arc<dyn AiProvider>,
}

async fn analysis_steps(
    conn: &mut sqlx::SqliteConnection,
    job_id: &str,
) -> ManjuResult<Vec<AnalysisStep>> {
    Ok(sqlx::query_as(
        "SELECT id, COALESCE(target_ref, '') AS target_ref, status
         FROM job_steps WHERE job_id = ? ORDER BY step_no",
    )
    .bind(job_id)
    .fetch_all(conn)
    .await?)
}

async fn analysis_scope(
    conn: &mut sqlx::SqliteConnection,
    project_id: &str,
    chapter_ids: Option<&[String]>,
) -> ManjuResult<AnalysisScope> {
    let (document_id, document_version): (String, i64) = sqlx::query_as(
        "SELECT id, doc_version FROM source_documents WHERE project_id = ? ORDER BY doc_version DESC LIMIT 1",
    )
    .bind(project_id)
    .fetch_optional(&mut *conn)
    .await?
    .ok_or_else(|| ManjuError::Validation("请先导入小说并确认章节目录".to_string()))?;
    let ids_json = chapter_ids.map(|ids| json!(ids).to_string());
    let chapters: Vec<AnalysisChapter> = sqlx::query_as(
        "SELECT id, chapter_number, title, word_count, content, COALESCE((
             SELECT group_concat(id, ',') FROM (
                 SELECT id FROM source_segments WHERE chapter_id = chapters.id ORDER BY segment_index
             )
         ), '') AS segment_ids FROM chapters
         WHERE document_id = ? AND is_ignored = 0
           AND (?2 IS NULL OR id IN (SELECT value FROM json_each(?2)))
         ORDER BY chapter_number, id",
    )
    .bind(&document_id)
    .bind(ids_json)
    .fetch_all(conn)
    .await?;
    if chapter_ids.is_some_and(|ids| {
        chapters.len() != ids.iter().collect::<std::collections::HashSet<_>>().len()
    }) {
        return Err(ManjuError::Conflict(
            "任务包含已忽略、已删除或旧版原著章节，请重新选择分析范围".to_string(),
        ));
    }
    Ok(AnalysisScope {
        document_id,
        document_version,
        chapters,
    })
}

impl AnalysisScope {
    fn dispatch_plan(
        &self,
        project_id: &str,
        profile: &crate::providers::ModelProfileDetail,
    ) -> ManjuResult<AnalysisDispatchPlan> {
        let (mut url, local) = crate::security::validate_provider_base_url(&profile.base_url)?;
        url.set_query(None);
        url.set_fragment(None);
        let content_keys: Vec<_> = self.chapters.iter().map(chapter_scope_key).collect();
        let confirmation_key = sha256_hex(
            &json!([
                project_id,
                self.document_id,
                content_keys,
                profile.id,
                profile.config_revision,
                profile.base_url,
                profile.api_path,
                profile.model_name,
            ])
            .to_string(),
        );
        Ok(AnalysisDispatchPlan {
            confirmation_key,
            requires_confirmation: !local && !self.chapters.is_empty(),
            model_name: profile.model_name.clone(),
            destination: url.origin().ascii_serialization(),
            config_revision: profile.config_revision,
            document_version: self.document_version,
            chapters: self
                .chapters
                .iter()
                .map(|c| format!("第 {} 章《{}》", c.chapter_number, c.title))
                .collect(),
            word_count: self.chapters.iter().map(|c| c.word_count).sum(),
        })
    }
}

fn chapter_scope_key(chapter: &AnalysisChapter) -> String {
    sha256_hex(
        &json!([
            chapter.id,
            chapter.chapter_number,
            chapter.title,
            sha256_hex(&chapter.content),
            chapter.segment_ids,
        ])
        .to_string(),
    )
}

fn verify_dispatch(plan: &AnalysisDispatchPlan, confirmation_key: Option<&str>) -> ManjuResult<()> {
    match confirmation_key {
        Some(key) if key == plan.confirmation_key => Ok(()),
        None if !plan.requires_confirmation => Ok(()),
        _ => Err(ManjuError::Conflict(
            "模型或发送范围尚未确认或已变更，请重新核对逐章分析计划".to_string(),
        )),
    }
}

fn lease_deadline() -> String {
    (Utc::now() + ChronoDuration::minutes(10)).to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

async fn verify_execution(
    conn: &mut sqlx::SqliteConnection,
    job_id: &str,
    attempt: i64,
) -> ManjuResult<()> {
    let owns_job: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM jobs WHERE id = ? AND attempt = ? AND status = 'running')",
    )
    .bind(job_id)
    .bind(attempt)
    .fetch_one(conn)
    .await?;
    if !owns_job {
        return Err(ManjuError::Conflict("任务执行权已释放".to_string()));
    }
    Ok(())
}

impl ManjuCore {
    /// 恢复因应用异常退出而租约过期的 `running` 任务：
    /// - 若存在在途 `running` 子步骤（可能已向云端/本地发送请求但尚未写库），标记为 `unknown_outcome`，
    ///   绝不静默重发以避免重复计费，由用户显式选择重试或跳过；
    /// - 若无在途子步骤（在步骤间隙退出），安全重置为 `pending` 供继续执行。
    pub async fn recover_stale_jobs(&self, project_id: &str) -> ManjuResult<i64> {
        let pool = self.get_project_pool_for_id(project_id).await?;
        let now = now_utc_iso();

        let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
        let stale_ids: Vec<String> = sqlx::query_scalar(
            "SELECT id FROM jobs
             WHERE status = 'running' AND (lease_until IS NULL OR lease_until < ?)",
        )
        .bind(&now)
        .fetch_all(&mut *tx)
        .await?;

        let mut recovered = 0_i64;
        for jid in stale_ids {
            let inflight_steps: i64 = sqlx::query_scalar(
                "SELECT COUNT(*) FROM job_steps WHERE job_id = ? AND status = 'running'",
            )
            .bind(&jid)
            .fetch_one(&mut *tx)
            .await?;

            // Reset any chapter stuck in 'running' state for this stale job back to 'pending'
            sqlx::query(
                "UPDATE chapters SET analysis_status = 'pending', updated_at = ?
                 WHERE analysis_status = 'running' AND id IN (
                     SELECT substr(target_ref, 1, instr(target_ref, '|') - 1)
                     FROM job_steps WHERE job_id = ? AND status = 'running'
                 )",
            )
            .bind(&now)
            .bind(&jid)
            .execute(&mut *tx)
            .await?;

            if inflight_steps > 0 {
                let reason = "应用在 AI 请求返回前异常退出，请求结果未知（为防止重复计费已暂停自动重发，请手动选择重试或跳过）";
                sqlx::query(
                    "UPDATE job_steps
                     SET status = 'unknown_outcome', last_error = ?, updated_at = ?
                     WHERE job_id = ? AND status = 'running'",
                )
                .bind(reason)
                .bind(&now)
                .bind(&jid)
                .execute(&mut *tx)
                .await?;

                sqlx::query(
                    "UPDATE jobs
                     SET status = 'unknown_outcome', lease_until = NULL, control_request = NULL,
                         current_step = '存在结果未知的 AI 请求，待人工确认重试或跳过',
                         last_error = ?, updated_at = ?
                     WHERE id = ?",
                )
                .bind(reason)
                .bind(&now)
                .bind(&jid)
                .execute(&mut *tx)
                .await?;
            } else {
                sqlx::query(
                    "UPDATE jobs
                     SET status = CASE control_request WHEN 'pause' THEN 'paused' WHEN 'cancel' THEN 'cancelled' ELSE 'pending' END,
                         lease_until = NULL, control_request = NULL, updated_at = ?
                     WHERE id = ?",
                )
                .bind(&now)
                .bind(&jid)
                .execute(&mut *tx)
                .await?;
            }
            recovered += 1;
        }

        tx.commit().await?;
        Ok(recovered)
    }

    /// 人工处理 `unknown_outcome`（请求结果未知）子步骤：支持 `retry`（重新执行）或 `skip`（跳过该步）。
    pub async fn resolve_unknown_outcome_step(
        &self,
        project_id: &str,
        job_id: &str,
        step_id: &str,
        action: &str,
    ) -> ManjuResult<JobSummary> {
        let next_step_status = match action {
            "retry" => "pending",
            "skip" => "skipped",
            other => {
                return Err(ManjuError::Validation(format!(
                    "不支持的未知结果处理动作：{other}（仅支持 retry 或 skip）"
                )));
            }
        };

        let pool = self.get_project_pool_for_id(project_id).await?;
        let now = now_utc_iso();
        let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
        let res = sqlx::query(
            "UPDATE job_steps SET status = ?, last_error = NULL, updated_at = ?
             WHERE id = ? AND job_id = ? AND status = 'unknown_outcome'",
        )
        .bind(next_step_status)
        .bind(&now)
        .bind(step_id)
        .bind(job_id)
        .execute(&mut *tx)
        .await?;

        if res.rows_affected() == 0 {
            return Err(ManjuError::Validation(
                "指定子步骤不存在或不处于 unknown_outcome 状态".to_string(),
            ));
        }

        let remaining_unknown: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM job_steps WHERE job_id = ? AND status = 'unknown_outcome'",
        )
        .bind(job_id)
        .fetch_one(&mut *tx)
        .await?;

        if remaining_unknown == 0 {
            sqlx::query(
                "UPDATE jobs
                 SET status = 'pending', current_step = '已确认未知步骤，待继续执行', last_error = NULL, updated_at = ?
                 WHERE id = ? AND status = 'unknown_outcome'",
            )
            .bind(&now)
            .bind(job_id)
            .execute(&mut *tx)
            .await?;
        }

        tx.commit().await?;
        self.get_job_summary(project_id, job_id).await
    }

    /// 批量处理指定任务（或当前项目全部历史任务）中所有处于 `unknown_outcome` 状态的步骤。
    /// `action` 支持 `"skip"`（跳过并解除阻塞）或 `"retry"`（重置为待执行）。
    pub async fn resolve_all_unknown_steps(
        &self,
        project_id: &str,
        job_id: Option<&str>,
        action: &str,
    ) -> ManjuResult<i64> {
        let next_step_status = match action {
            "retry" => "pending",
            "skip" => "skipped",
            other => {
                return Err(ManjuError::Validation(format!(
                    "不支持的批量处理动作：{other}（仅支持 retry 或 skip）"
                )));
            }
        };

        let pool = self.get_project_pool_for_id(project_id).await?;
        let now = now_utc_iso();
        let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;

        let affected = if let Some(jid) = job_id {
            sqlx::query(
                "UPDATE job_steps SET status = ?, last_error = NULL, updated_at = ?
                 WHERE job_id = ? AND status = 'unknown_outcome'",
            )
            .bind(next_step_status)
            .bind(&now)
            .bind(jid)
            .execute(&mut *tx)
            .await?
            .rows_affected()
        } else {
            sqlx::query(
                "UPDATE job_steps SET status = ?, last_error = NULL, updated_at = ?
                 WHERE status = 'unknown_outcome'",
            )
            .bind(next_step_status)
            .bind(&now)
            .execute(&mut *tx)
            .await?
            .rows_affected()
        };

        // Transition jobs that no longer have any unknown_outcome steps out of 'unknown_outcome'
        let next_job_status = if action == "skip" && job_id.is_none() {
            "cancelled"
        } else {
            "pending"
        };
        let next_job_msg = if next_job_status == "cancelled" {
            "已一键跳过全部未知步骤并解除阻塞"
        } else {
            "已确认全部未知步骤，待继续执行"
        };

        if let Some(jid) = job_id {
            sqlx::query(
                "UPDATE jobs SET status = ?, current_step = ?, last_error = NULL, updated_at = ?
                 WHERE id = ? AND status = 'unknown_outcome'
                   AND NOT EXISTS (SELECT 1 FROM job_steps WHERE job_id = jobs.id AND status = 'unknown_outcome')",
            )
            .bind(next_job_status)
            .bind(next_job_msg)
            .bind(&now)
            .bind(jid)
            .execute(&mut *tx)
            .await?;
        } else {
            sqlx::query(
                "UPDATE jobs SET status = ?, current_step = ?, last_error = NULL, updated_at = ?
                 WHERE status = 'unknown_outcome'
                   AND NOT EXISTS (SELECT 1 FROM job_steps WHERE job_id = jobs.id AND status = 'unknown_outcome')",
            )
            .bind(next_job_status)
            .bind(next_job_msg)
            .bind(&now)
            .execute(&mut *tx)
            .await?;
        }

        tx.commit().await?;
        Ok(affected as i64)
    }

    /// 清理已结束的历史任务（仅允许删除 `completed` / `failed` / `cancelled` 且不含在途或未知步骤的任务）。
    pub async fn delete_finished_jobs(
        &self,
        project_id: &str,
        job_id: Option<&str>,
    ) -> ManjuResult<i64> {
        let pool = self.get_project_pool_for_id(project_id).await?;
        let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;

        let deleted = if let Some(jid) = job_id {
            let res = sqlx::query(
                "DELETE FROM jobs
                 WHERE id = ? AND status IN ('completed', 'failed', 'cancelled')
                   AND NOT EXISTS (
                       SELECT 1 FROM job_steps WHERE job_id = jobs.id AND status IN ('running', 'unknown_outcome')
                   )",
            )
            .bind(jid)
            .execute(&mut *tx)
            .await?;
            if res.rows_affected() == 0 {
                return Err(ManjuError::Conflict(
                    "仅可删除已完成、已失败或已取消且不含未知步骤的任务".to_string(),
                ));
            }
            res.rows_affected()
        } else {
            sqlx::query(
                "DELETE FROM jobs
                 WHERE status IN ('completed', 'failed', 'cancelled')
                   AND NOT EXISTS (
                       SELECT 1 FROM job_steps WHERE job_id = jobs.id AND status IN ('running', 'unknown_outcome')
                   )",
            )
            .execute(&mut *tx)
            .await?
            .rows_affected()
        };

        tx.commit().await?;
        Ok(deleted as i64)
    }

    pub async fn preview_analysis_dispatch(
        &self,
        project_id: &str,
        chapter_ids: Option<Vec<String>>,
        job_id: Option<&str>,
    ) -> ManjuResult<AnalysisDispatchPlan> {
        let pool = self.get_project_pool_for_id(project_id).await?;
        let (profile, _) = self
            .resolve_provider_for_task(AiTaskType::ChapterSummary)
            .await?;
        let mut tx = pool.begin().await?;
        let scope = if let Some(job_id) = job_id {
            let steps = analysis_steps(&mut tx, job_id).await?;
            let ids: Vec<_> = steps
                .iter()
                .filter(|step| !step.is_finished())
                .map(|step| step.chapter_id().to_string())
                .collect();
            analysis_scope(&mut tx, project_id, Some(&ids)).await?
        } else {
            analysis_scope(&mut tx, project_id, chapter_ids.as_deref()).await?
        };
        tx.commit().await?;
        scope.dispatch_plan(project_id, &profile)
    }

    pub async fn enqueue_novel_analysis_job(
        &self,
        project_id: &str,
        chapter_ids: Option<Vec<String>>,
        force_rerun: bool,
    ) -> ManjuResult<JobSummary> {
        self.enqueue_confirmed_analysis_job(project_id, chapter_ids, force_rerun, None)
            .await
    }

    pub async fn enqueue_confirmed_analysis_job(
        &self,
        project_id: &str,
        chapter_ids: Option<Vec<String>>,
        force_rerun: bool,
        confirmation_key: Option<&str>,
    ) -> ManjuResult<JobSummary> {
        let pool = self.get_project_pool_for_id(project_id).await?;
        let (profile, _) = self
            .resolve_provider_for_task(AiTaskType::ChapterSummary)
            .await?;
        let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
        let scope = analysis_scope(&mut tx, project_id, chapter_ids.as_deref()).await?;
        if scope.chapters.is_empty() {
            return Err(ManjuError::Validation(
                "没有可分析的有效章节，请先确认章节目录".to_string(),
            ));
        }
        let plan = scope.dispatch_plan(project_id, &profile)?;
        verify_dispatch(&plan, confirmation_key)?;
        let scope_key = &plan.confirmation_key;

        let existing: Option<String> = sqlx::query_scalar(
            "SELECT id FROM jobs WHERE json_extract(input_json, '$.scopeKey') = ?
             AND status IN ('running', 'pending', 'paused', 'unknown_outcome')
             ORDER BY created_at DESC LIMIT 1",
        )
        .bind(scope_key)
        .fetch_optional(&mut *tx)
        .await?;
        if let Some(id) = existing {
            tx.commit().await?;
            return self.get_job_summary(project_id, &id).await;
        }

        let target_ids: Vec<_> = scope.chapters.iter().map(|chapter| &chapter.id).collect();
        let conflict: Option<(String, i64, Option<String>, String)> = sqlx::query_as(
            "SELECT job_id, step_no, target_ref, status FROM job_steps
             WHERE status IN ('running', 'unknown_outcome')
               AND substr(target_ref, 1, instr(target_ref, '|') - 1) IN (SELECT value FROM json_each(?))
             ORDER BY updated_at DESC LIMIT 1",
        )
        .bind(json!(target_ids).to_string())
        .fetch_optional(&mut *tx)
        .await?;
        if let Some((conflict_job_id, step_no, target_ref, conflict_status)) = conflict {
            let short_id: String = conflict_job_id.chars().take(8).collect();
            let chapter_label = format_target_ref_label(target_ref.as_deref(), step_no);
            let status_label = if conflict_status == "running" {
                "进行中"
            } else {
                "结果未知"
            };
            return Err(ManjuError::Conflict(format!(
                "所选章节被任务 #{short_id} 的{chapter_label}（{status_label}）阻塞，请先在「AI 任务中心」处理或一键跳过全部未知步骤"
            )));
        }

        if !force_rerun {
            let legacy_targets = target_ids
                .iter()
                .map(|id| id.as_str())
                .collect::<Vec<_>>()
                .join(",");
            let legacy_key = sha256_hex(&format!(
                "{project_id}|novel_analysis|{legacy_targets}|{}|v1",
                profile.config_revision
            ));
            if let Some(id) = sqlx::query_scalar::<_, String>(
                "SELECT id FROM jobs WHERE idempotency_key = ? AND status != 'cancelled'
                 AND json_extract(input_json, '$.modelProfileId') = ?",
            )
            .bind(legacy_key)
            .bind(&profile.id)
            .fetch_optional(&mut *tx)
            .await?
            {
                tx.commit().await?;
                return self.get_job_summary(project_id, &id).await;
            }
        }
        let job_id = Uuid::new_v4().to_string();
        let idem_key = if force_rerun {
            format!("{scope_key}:{job_id}")
        } else {
            scope_key.clone()
        };
        if let Some((id, status)) = sqlx::query_as::<_, (String, String)>(
            "SELECT id, status FROM jobs WHERE idempotency_key = ?",
        )
        .bind(&idem_key)
        .fetch_optional(&mut *tx)
        .await?
        {
            if status != "cancelled" {
                tx.commit().await?;
                return self.get_job_summary(project_id, &id).await;
            }
            sqlx::query(
                "UPDATE jobs SET idempotency_key = idempotency_key || ':' || id WHERE id = ?",
            )
            .bind(&id)
            .execute(&mut *tx)
            .await?;
        }
        let now = now_utc_iso();
        let input_json = json!({
            "chapterCount": scope.chapters.len(),
            "forceRerun": force_rerun,
            "modelProfileId": profile.id,
            "scopeKey": scope_key,
        })
        .to_string();
        sqlx::query(
            "INSERT INTO jobs (
                id, project_id, task_type, target_id, idempotency_key, status,
                priority, attempt, max_attempts, progress, current_step, input_json,
                created_at, updated_at
             ) VALUES (?, ?, 'novel_analysis', ?, ?, 'pending', 10, 0, 3, 0.0, '等待执行', ?, ?, ?)",
        )
        .bind(&job_id).bind(project_id).bind(&scope.document_id).bind(&idem_key)
        .bind(&input_json).bind(&now).bind(&now)
        .execute(&mut *tx).await?;
        for (idx, chapter) in scope.chapters.iter().enumerate() {
            let target_ref = format!(
                "{}|{}|{}",
                chapter.id, chapter.chapter_number, chapter.title
            );
            sqlx::query(
                "INSERT INTO job_steps (
                    id, job_id, step_no, step_type, target_ref, status, attempt, updated_at
                 ) VALUES (?, ?, ?, 'chapter_analysis', ?, 'pending', 0, ?)",
            )
            .bind(Uuid::new_v4().to_string())
            .bind(&job_id)
            .bind((idx + 1) as i64)
            .bind(target_ref)
            .bind(&now)
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        self.get_job_summary(project_id, &job_id).await
    }

    pub async fn start_analysis_execution(
        &self,
        project_id: &str,
        job_id: &str,
        retry: bool,
        confirmation_key: Option<&str>,
    ) -> ManjuResult<AnalysisExecution> {
        let project = self.get_project(project_id).await?;
        let pool = self.get_project_pool_for_id(project_id).await?;
        // This provider instance is also the one that executes the approved requests.
        let (profile, provider) = self
            .resolve_provider_for_task(AiTaskType::ChapterSummary)
            .await?;
        let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
        let (status, document_id): (String, Option<String>) = sqlx::query_as(
            "SELECT status, target_id FROM jobs WHERE id = ? AND task_type = 'novel_analysis'",
        )
        .bind(job_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| ManjuError::NotFound(format!("分析任务 {job_id} 不存在")))?;
        if !(if retry {
            matches!(status.as_str(), "failed" | "cancelled")
        } else {
            matches!(status.as_str(), "pending" | "paused")
        }) {
            return Err(ManjuError::Conflict(format!(
                "任务当前状态为「{status}」，无法启动"
            )));
        }
        let steps = analysis_steps(&mut tx, job_id).await?;
        if steps
            .iter()
            .any(|step| matches!(step.status.as_str(), "running" | "unknown_outcome"))
        {
            return Err(ManjuError::Conflict(
                "存在结果未知的步骤，请先在任务中心确认处理".to_string(),
            ));
        }
        let ids: Vec<_> = steps
            .iter()
            .filter(|step| !step.is_finished())
            .map(|step| step.chapter_id().to_string())
            .collect();
        let scope = analysis_scope(&mut tx, project_id, Some(&ids)).await?;
        if document_id.is_some_and(|id| id != scope.document_id) {
            return Err(ManjuError::Conflict(
                "任务对应旧版原著，请从当前版本开始分析".to_string(),
            ));
        }
        verify_dispatch(
            &scope.dispatch_plan(project_id, &profile)?,
            confirmation_key,
        )?;
        let now = now_utc_iso();
        let attempt: i64 = sqlx::query_scalar(
            "UPDATE jobs SET status = 'running', attempt = attempt + 1, target_id = ?,
                lease_until = ?, heartbeat_at = ?, last_error = NULL, control_request = NULL,
                current_step = '等待执行章节', updated_at = ? WHERE id = ? RETURNING attempt",
        )
        .bind(&scope.document_id)
        .bind(lease_deadline())
        .bind(&now)
        .bind(&now)
        .bind(job_id)
        .fetch_one(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(AnalysisExecution {
            project,
            pool,
            job_id: job_id.to_string(),
            attempt,
            document_id: scope.document_id,
            chapters: scope
                .chapters
                .iter()
                .map(|c| (c.id.clone(), chapter_scope_key(c)))
                .collect(),
            profile,
            provider,
        })
    }

    pub async fn run_analysis_job(
        &self,
        project_id: &str,
        job_id: &str,
    ) -> ManjuResult<JobSummary> {
        let job = self.get_job_summary(project_id, job_id).await?;
        if job.status == "unknown_outcome" {
            return Ok(job);
        }
        let execution = self
            .start_analysis_execution(project_id, job_id, job.status == "failed", None)
            .await?;
        self.execute_analysis_job(execution).await
    }

    pub async fn execute_analysis_job(
        &self,
        execution: AnalysisExecution,
    ) -> ManjuResult<JobSummary> {
        self.execute_analysis_job_with_progress(execution, |_| {})
            .await
    }

    pub async fn execute_analysis_job_with_progress<F>(
        &self,
        execution: AnalysisExecution,
        on_progress: F,
    ) -> ManjuResult<JobSummary>
    where
        F: Fn(&str) + Send + Sync,
    {
        let pool = &execution.pool;
        let job_id = &execution.job_id;
        let cancel_token = self.job_controls().register_job(job_id).await;
        let heartbeat = async {
            loop {
                tokio::time::sleep(Duration::from_secs(30)).await;
                let result = sqlx::query(
                    "UPDATE jobs SET heartbeat_at = ?, lease_until = ?
                     WHERE id = ? AND attempt = ? AND status = 'running'",
                )
                .bind(now_utc_iso())
                .bind(lease_deadline())
                .bind(job_id)
                .bind(execution.attempt)
                .execute(pool)
                .await?;
                if result.rows_affected() == 0 {
                    return Err(ManjuError::Conflict("任务执行权已释放".to_string()));
                }
            }
        };
        let result = tokio::select! {
            biased;
            result = self.execute_analysis_steps(&execution, &cancel_token, &on_progress) => result,
            result = heartbeat => result,
        };
        self.job_controls().unregister_job(job_id).await;
        if let Err(err) = result {
            self.record_analysis_execution_error(&execution, &err)
                .await?;
            on_progress(job_id);
            return Err(err);
        }
        self.get_job_summary(&execution.project.id, job_id).await
    }

    async fn record_analysis_execution_error(
        &self,
        run: &AnalysisExecution,
        err: &ManjuError,
    ) -> ManjuResult<()> {
        let mut tx = run.pool.begin_with("BEGIN IMMEDIATE").await?;
        match verify_execution(&mut tx, &run.job_id, run.attempt).await {
            Ok(()) => {}
            Err(ManjuError::Conflict(_)) => return Ok(()),
            Err(err) => return Err(err),
        }
        let now = now_utc_iso();
        let affected = sqlx::query(
            "UPDATE job_steps SET status = 'unknown_outcome', last_error = ?, updated_at = ?
             WHERE job_id = ? AND status = 'running'",
        )
        .bind("执行异常，AI 请求结果未知，请确认重试或跳过")
        .bind(&now)
        .bind(&run.job_id)
        .execute(&mut *tx)
        .await?
        .rows_affected();
        let (status, message) = if affected > 0 {
            (
                "unknown_outcome",
                "存在结果未知的 AI 请求，待人工确认重试或跳过",
            )
        } else {
            ("failed", "分析执行失败")
        };
        sqlx::query(
            "UPDATE jobs SET status = ?, current_step = ?, last_error = ?,
                 lease_until = NULL, control_request = NULL, updated_at = ? WHERE id = ? AND attempt = ?",
        )
        .bind(status).bind(message).bind(err.to_string()).bind(&now)
        .bind(&run.job_id).bind(run.attempt).execute(&mut *tx).await?;
        tx.commit().await?;
        Ok(())
    }

    async fn execute_analysis_steps<F>(
        &self,
        run: &AnalysisExecution,
        cancel_token: &CancellationToken,
        on_progress: &F,
    ) -> ManjuResult<()>
    where
        F: Fn(&str) + Send + Sync,
    {
        let semaphore = self
            .job_controls()
            .semaphore_for_model(&run.profile.id, run.profile.max_concurrency as usize)
            .await;
        let steps = analysis_steps(&mut *run.pool.acquire().await?, &run.job_id).await?;
        let total = steps.len().max(1);
        let mut completed = 0;
        let mut last_error = None;

        for step in &steps {
            if step.is_finished() {
                completed += 1;
                continue;
            }
            let permit = loop {
                match tokio::time::timeout(Duration::from_millis(250), semaphore.acquire()).await {
                    Ok(result) => {
                        break Some(result.map_err(|e| ManjuError::Internal(e.to_string()))?);
                    }
                    Err(_) => {
                        let request: Option<String> = sqlx::query_scalar(
                            "SELECT control_request FROM jobs WHERE id = ? AND attempt = ? AND status = 'running'",
                        ).bind(&run.job_id).bind(run.attempt).fetch_optional(&run.pool).await?.flatten();
                        if request.is_some() {
                            break None;
                        }
                    }
                }
            };
            let Some(_permit) = permit else { break };
            let mut tx = run.pool.begin_with("BEGIN IMMEDIATE").await?;
            verify_execution(&mut tx, &run.job_id, run.attempt).await?;
            let request: Option<String> =
                sqlx::query_scalar("SELECT control_request FROM jobs WHERE id = ?")
                    .bind(&run.job_id)
                    .fetch_one(&mut *tx)
                    .await?;
            if request.is_some() {
                break;
            }
            let outstanding: Option<(String, i64, Option<String>, String)> = sqlx::query_as(
                "SELECT job_id, step_no, target_ref, status FROM job_steps
                 WHERE job_id != ? AND status IN ('running', 'unknown_outcome')
                   AND substr(target_ref, 1, instr(target_ref, '|') - 1) = ?
                 ORDER BY updated_at DESC LIMIT 1",
            )
            .bind(&run.job_id)
            .bind(step.chapter_id())
            .fetch_optional(&mut *tx)
            .await?;
            if let Some((conflict_job_id, step_no, target_ref, conflict_status)) = outstanding {
                let short_id: String = conflict_job_id.chars().take(8).collect();
                let chapter_label = format_target_ref_label(target_ref.as_deref(), step_no);
                let status_label = if conflict_status == "running" {
                    "进行中"
                } else {
                    "结果未知"
                };
                return Err(ManjuError::Conflict(format!(
                    "{chapter_label}被另一任务 #{short_id}（{status_label}）阻塞，请先在「AI 任务中心」处理"
                )));
            }
            let chapter_ids = [step.chapter_id().to_string()];
            let scope = analysis_scope(&mut tx, &run.project.id, Some(&chapter_ids)).await?;
            let chapter = &scope.chapters[0];
            if scope.document_id != run.document_id
                || run.chapters.get(&chapter.id) != Some(&chapter_scope_key(chapter))
            {
                return Err(ManjuError::Conflict(
                    "章节内容或范围已变更，请重新确认分析计划".to_string(),
                ));
            }
            let segments: Vec<(String, String)> = sqlx::query_as(
                "SELECT id, content FROM source_segments WHERE chapter_id = ? ORDER BY segment_index",
            )
            .bind(&chapter.id).fetch_all(&mut *tx).await?;
            let now = now_utc_iso();
            let claimed = sqlx::query(
                "UPDATE job_steps SET status = 'running', attempt = attempt + 1, updated_at = ?
                 WHERE id = ? AND status IN ('pending', 'failed', 'paused', 'cancelled')",
            )
            .bind(&now)
            .bind(&step.id)
            .execute(&mut *tx)
            .await?;
            if claimed.rows_affected() != 1 {
                return Err(ManjuError::Conflict(
                    "该章节步骤已有执行者或需人工处理".to_string(),
                ));
            }
            sqlx::query(
                "UPDATE chapters SET analysis_status = 'running', updated_at = ?
                 WHERE id = ? AND analysis_status != 'completed'",
            )
            .bind(&now)
            .bind(&chapter.id)
            .execute(&mut *tx)
            .await?;
            sqlx::query(
                "UPDATE jobs SET current_step = ?, updated_at = ? WHERE id = ? AND attempt = ?",
            )
            .bind(format!(
                "正在分析第 {} 章：{}",
                chapter.chapter_number, chapter.title
            ))
            .bind(&now)
            .bind(&run.job_id)
            .bind(run.attempt)
            .execute(&mut *tx)
            .await?;
            tx.commit().await?;
            on_progress(&run.job_id);

            let result = self
                .analyze_single_chapter(run, step, chapter, segments, cancel_token, on_progress)
                .await;
            match result {
                Ok(ChapterRunOutcome::Completed) => completed += 1,
                Ok(ChapterRunOutcome::Interrupted) => break,
                Err(err)
                    if matches!(
                        err,
                        ManjuError::Conflict(_) | ManjuError::Database(_) | ManjuError::Internal(_)
                    ) =>
                {
                    return Err(err);
                }
                Err(err) => {
                    let err_msg = err.to_string();
                    warn!(chapter_id = %chapter.id, error = %err_msg, "Chapter analysis step failed");
                    let mut tx = run.pool.begin_with("BEGIN IMMEDIATE").await?;
                    verify_execution(&mut tx, &run.job_id, run.attempt).await?;
                    let now = now_utc_iso();
                    sqlx::query("UPDATE job_steps SET status = 'failed', last_error = ?, updated_at = ? WHERE id = ?")
                        .bind(&err_msg).bind(&now).bind(&step.id).execute(&mut *tx).await?;
                    sqlx::query("UPDATE chapters SET analysis_status = 'failed', updated_at = ? WHERE id = ?")
                        .bind(&now).bind(&chapter.id).execute(&mut *tx).await?;
                    tx.commit().await?;
                    last_error = Some(err_msg);
                    on_progress(&run.job_id);
                    if matches!(err, ManjuError::ProviderAuth(_) | ManjuError::Security(_)) {
                        break;
                    }
                }
            }
            sqlx::query("UPDATE jobs SET progress = ?, updated_at = ? WHERE id = ? AND attempt = ? AND status = 'running'")
                .bind(completed as f64 / total as f64).bind(now_utc_iso())
                .bind(&run.job_id).bind(run.attempt).execute(&run.pool).await?;
            on_progress(&run.job_id);
        }

        let mut tx = run.pool.begin_with("BEGIN IMMEDIATE").await?;
        verify_execution(&mut tx, &run.job_id, run.attempt).await?;
        let (request, completed): (Option<String>, i64) = sqlx::query_as(
            "SELECT control_request, (SELECT COUNT(*) FROM job_steps WHERE job_id = jobs.id
                 AND status IN ('completed', 'skipped')) FROM jobs WHERE id = ?",
        )
        .bind(&run.job_id)
        .fetch_one(&mut *tx)
        .await?;
        let (status, message) = match request.as_deref() {
            Some("cancel") => ("cancelled", "已取消".to_string()),
            _ if completed as usize == total => {
                ("completed", format!("全部 {completed} 章分析完成"))
            }
            Some("pause") => ("paused", "已暂停".to_string()),
            _ => (
                "failed",
                format!("完成 {completed}/{total} 章，请检查失败步骤"),
            ),
        };
        sqlx::query(
            "UPDATE jobs SET status = ?, progress = ?, lease_until = NULL, control_request = NULL,
                current_step = ?, last_error = ?, updated_at = ? WHERE id = ? AND attempt = ?",
        )
        .bind(status)
        .bind(completed as f64 / total as f64)
        .bind(message)
        .bind(last_error)
        .bind(now_utc_iso())
        .bind(&run.job_id)
        .bind(run.attempt)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        on_progress(&run.job_id);
        Ok(())
    }

    pub async fn pause_job(&self, project_id: &str, job_id: &str) -> ManjuResult<JobSummary> {
        let pool = self.get_project_pool_for_id(project_id).await?;
        let now = now_utc_iso();
        let row: Option<(String, Option<String>)> =
            sqlx::query_as("SELECT status, control_request FROM jobs WHERE id = ?")
                .bind(job_id)
                .fetch_optional(&pool)
                .await?;
        if let Some((status, control_request)) = row
            && status == "running"
        {
            if !self.job_controls().has_active_job(job_id).await {
                // Zombie 'running' job with no active worker in this process (e.g. after crash)
                let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
                let inflight: i64 = sqlx::query_scalar(
                    "SELECT COUNT(*) FROM job_steps WHERE job_id = ? AND status = 'running'",
                )
                .bind(job_id)
                .fetch_one(&mut *tx)
                .await?;
                if inflight > 0 {
                    let reason = "原执行进程已不在，在途请求结果未知（请手动确认重跑或跳过）";
                    sqlx::query(
                        "UPDATE job_steps SET status = 'unknown_outcome', last_error = ?, updated_at = ?
                         WHERE job_id = ? AND status = 'running'",
                    )
                    .bind(reason)
                    .bind(&now)
                    .bind(job_id)
                    .execute(&mut *tx)
                    .await?;
                    sqlx::query(
                        "UPDATE jobs SET status = 'unknown_outcome', lease_until = NULL, control_request = NULL,
                            current_step = '存在结果未知的 AI 请求，待人工确认重试或跳过', last_error = ?, updated_at = ?
                         WHERE id = ?",
                    )
                    .bind(reason)
                    .bind(&now)
                    .bind(job_id)
                    .execute(&mut *tx)
                    .await?;
                } else {
                    sqlx::query(
                        "UPDATE jobs SET status = 'paused', lease_until = NULL, control_request = NULL,
                            current_step = '已暂停', updated_at = ? WHERE id = ?",
                    )
                    .bind(&now)
                    .bind(job_id)
                    .execute(&mut *tx)
                    .await?;
                }
                tx.commit().await?;
                return self.get_job_summary(project_id, job_id).await;
            }
            if control_request.as_deref() == Some("pause") {
                // Second pause click while waiting: force-abort the hung in-flight request
                sqlx::query(
                    "UPDATE jobs SET current_step = '正在强制中止当前请求并暂停', updated_at = ?
                     WHERE id = ? AND status = 'running'",
                )
                .bind(&now)
                .bind(job_id)
                .execute(&pool)
                .await?;
                self.job_controls().cancel_active_job(job_id).await;
                return self.get_job_summary(project_id, job_id).await;
            }
        }

        sqlx::query(
            "UPDATE jobs SET status = CASE status WHEN 'pending' THEN 'paused' ELSE status END,
                control_request = CASE status WHEN 'running' THEN 'pause' END,
                current_step = CASE status WHEN 'running' THEN '等待当前章节结束后暂停' ELSE '已暂停' END,
                updated_at = ? WHERE id = ? AND status IN ('pending', 'running') AND control_request IS NULL",
        )
        .bind(&now)
        .bind(job_id)
        .execute(&pool)
        .await?;
        self.get_job_summary(project_id, job_id).await
    }

    pub async fn cancel_job(&self, project_id: &str, job_id: &str) -> ManjuResult<JobSummary> {
        let pool = self.get_project_pool_for_id(project_id).await?;
        let now = now_utc_iso();
        let status_opt: Option<String> = sqlx::query_scalar("SELECT status FROM jobs WHERE id = ?")
            .bind(job_id)
            .fetch_optional(&pool)
            .await?;

        if status_opt.as_deref() == Some("running") {
            let has_worker = self.job_controls().has_active_job(job_id).await;
            if has_worker {
                sqlx::query(
                    "UPDATE jobs SET control_request = 'cancel',
                        current_step = '正在中止当前请求并取消任务', updated_at = ?
                     WHERE id = ? AND status = 'running'",
                )
                .bind(&now)
                .bind(job_id)
                .execute(&pool)
                .await?;
                // Immediately abort the in-flight HTTP request so cancel never hangs
                self.job_controls().cancel_active_job(job_id).await;
            } else {
                // Zombie 'running' job with no active worker: finalize immediately
                let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
                sqlx::query(
                    "UPDATE chapters SET analysis_status = 'pending', updated_at = ?
                     WHERE analysis_status = 'running' AND id IN (
                         SELECT substr(target_ref, 1, instr(target_ref, '|') - 1)
                         FROM job_steps WHERE job_id = ? AND status = 'running'
                     )",
                )
                .bind(&now)
                .bind(job_id)
                .execute(&mut *tx)
                .await?;
                sqlx::query(
                    "UPDATE job_steps SET status = 'unknown_outcome',
                        last_error = '任务取消时原执行进程已不在，请求结果未知（请手动确认重跑或跳过）',
                        updated_at = ?
                     WHERE job_id = ? AND status = 'running'",
                )
                .bind(&now)
                .bind(job_id)
                .execute(&mut *tx)
                .await?;
                sqlx::query(
                    "UPDATE jobs SET status = 'cancelled', lease_until = NULL, control_request = NULL,
                        current_step = '已取消', updated_at = ? WHERE id = ?",
                )
                .bind(&now)
                .bind(job_id)
                .execute(&mut *tx)
                .await?;
                tx.commit().await?;
            }
            return self.get_job_summary(project_id, job_id).await;
        }

        sqlx::query(
            "UPDATE jobs SET status = 'cancelled', control_request = NULL,
                current_step = '已取消', updated_at = ?
             WHERE id = ? AND status IN ('pending', 'paused')",
        )
        .bind(&now)
        .bind(job_id)
        .execute(&pool)
        .await?;
        self.get_job_summary(project_id, job_id).await
    }

    pub async fn reset_failed_steps_for_retry(
        &self,
        project_id: &str,
        job_id: &str,
    ) -> ManjuResult<JobSummary> {
        let pool = self.get_project_pool_for_id(project_id).await?;
        let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
        let now = now_utc_iso();
        let res = sqlx::query(
            "UPDATE jobs SET status = 'pending', last_error = NULL, updated_at = ?
             WHERE id = ? AND status IN ('failed', 'cancelled') AND NOT EXISTS (
                 SELECT 1 FROM job_steps WHERE job_id = jobs.id AND status IN ('running', 'unknown_outcome')
             )",
        ).bind(&now).bind(job_id).execute(&mut *tx).await?;
        if res.rows_affected() != 1 {
            return Err(ManjuError::Conflict(
                "任务当前无法重试，请先处理结果未知的步骤".to_string(),
            ));
        }
        sqlx::query(
            "UPDATE job_steps SET status = 'pending', last_error = NULL, updated_at = ?
             WHERE job_id = ? AND status IN ('failed', 'cancelled')",
        )
        .bind(&now)
        .bind(job_id)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        self.get_job_summary(project_id, job_id).await
    }

    pub async fn list_job_steps(
        &self,
        project_id: &str,
        job_id: &str,
    ) -> ManjuResult<Vec<JobStepDto>> {
        let pool = self.get_project_pool_for_id(project_id).await?;
        let rows = sqlx::query(
            "SELECT id, job_id, step_no, step_type, target_ref, status, attempt, last_error, updated_at
             FROM job_steps WHERE job_id = ? ORDER BY step_no ASC",
        )
        .bind(job_id)
        .fetch_all(&pool)
        .await?;

        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            out.push(JobStepDto {
                id: r.try_get("id")?,
                job_id: r.try_get("job_id")?,
                step_no: r.try_get("step_no")?,
                step_type: r.try_get("step_type")?,
                target_ref: r.try_get("target_ref")?,
                status: r.try_get("status")?,
                attempt: r.try_get("attempt")?,
                last_error: r.try_get("last_error")?,
                updated_at: r.try_get("updated_at")?,
            });
        }
        Ok(out)
    }

    pub async fn get_job_summary(&self, project_id: &str, job_id: &str) -> ManjuResult<JobSummary> {
        let pool = self.get_project_pool_for_id(project_id).await?;
        let r = sqlx::query(
            "SELECT id, project_id, task_type, status, progress, current_step, last_error, created_at, updated_at
             FROM jobs WHERE id = ?",
        )
        .bind(job_id)
        .fetch_optional(&pool)
        .await?
        .ok_or_else(|| ManjuError::NotFound(format!("任务 {job_id} 不存在")))?;

        Ok(JobSummary {
            id: r.try_get("id")?,
            project_id: r.try_get("project_id")?,
            task_type: r.try_get("task_type")?,
            status: r.try_get("status")?,
            progress: r.try_get("progress")?,
            current_step: r.try_get("current_step")?,
            last_error: r.try_get("last_error")?,
            created_at: r.try_get("created_at")?,
            updated_at: r.try_get("updated_at")?,
        })
    }

    /// 第三层：跨章节人物消歧、别名合并、时间线重排与伏笔统计
    pub async fn run_cross_chapter_merge(&self, project_id: &str) -> ManjuResult<usize> {
        let pool = self.get_project_pool_for_id(project_id).await?;
        let mut merged_count = 0_usize;
        let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;

        // Find characters whose name matches an alias of another (earlier/approved) character,
        // while avoiding false merges of distinct homonyms (same name, conflicting non-empty identities).
        let chars: Vec<(String, String, String, String)> = sqlx::query(
            "SELECT id, name, COALESCE(identity, '') AS identity, approval_status
             FROM characters WHERE project_id = ? ORDER BY
             CASE WHEN approval_status IN ('approved','modified') THEN 0 ELSE 1 END, created_at ASC",
        )
        .bind(project_id)
        .fetch_all(&mut *tx)
        .await?
        .into_iter()
        .map(|r| {
            Ok((
                r.try_get::<String, _>("id")?,
                r.try_get::<String, _>("name")?,
                r.try_get::<String, _>("identity")?,
                r.try_get::<String, _>("approval_status")?,
            ))
        })
        .collect::<Result<Vec<_>, sqlx::Error>>()?;

        let aliases: Vec<(String, String)> =
            sqlx::query("SELECT character_id, alias FROM character_aliases")
                .fetch_all(&mut *tx)
                .await?
                .into_iter()
                .map(|r| Ok((r.try_get("character_id")?, r.try_get("alias")?)))
                .collect::<Result<Vec<_>, sqlx::Error>>()?;

        let mut identity_by_id: HashMap<String, String> = HashMap::new();
        let mut canonical_by_name: HashMap<String, String> = HashMap::new();
        let mut canonical_by_alias: HashMap<String, String> = HashMap::new();
        for (cid, name, identity, status) in &chars {
            if status == "conflict" {
                continue;
            }
            identity_by_id.insert(cid.clone(), identity.trim().to_string());
            canonical_by_name
                .entry(name.trim().to_string())
                .or_insert_with(|| cid.clone());
        }
        for (cid, alias) in &aliases {
            if !identity_by_id.contains_key(cid) {
                continue;
            }
            canonical_by_alias
                .entry(alias.trim().to_string())
                .or_insert_with(|| cid.clone());
        }

        let mut deleted_ids: std::collections::HashSet<String> = std::collections::HashSet::new();
        for (cid, name, identity, status) in &chars {
            // Never auto-merge/delete an approved character or an already deleted character
            if ApprovalStatus::parse(status).is_protected()
                || status == "conflict"
                || deleted_ids.contains(cid)
            {
                continue;
            }
            let trimmed_name = name.trim();
            // 1. Prefer alias match (different canonical character explicitly lists this name as alias)
            // 2. Otherwise same-name match ONLY if identities do not explicitly conflict
            let target_opt = canonical_by_alias
                .get(trimmed_name)
                .filter(|tid| *tid != cid && !deleted_ids.contains(*tid))
                .or_else(|| {
                    canonical_by_name.get(trimmed_name).filter(|tid| {
                        if *tid == cid || deleted_ids.contains(*tid) {
                            return false;
                        }
                        let target_ident =
                            identity_by_id.get(*tid).map(String::as_str).unwrap_or("");
                        let cur_ident = identity.trim();
                        cur_ident.is_empty() || target_ident.is_empty() || cur_ident == target_ident
                    })
                });

            if let Some(target_id) = target_opt {
                let protected: bool = sqlx::query_scalar(
                    "SELECT EXISTS (
                        SELECT 1 FROM character_relationships
                        WHERE (source_character_id = ?1 OR target_character_id = ?1)
                          AND approval_status IN ('approved', 'modified')
                        UNION ALL
                        SELECT 1 FROM factions WHERE leader_character_id = ?1 AND approval_status IN ('approved', 'modified')
                        UNION ALL
                        SELECT 1 FROM props WHERE owner_character_id = ?1 AND approval_status IN ('approved', 'modified')
                    )",
                )
                .bind(cid)
                .fetch_one(&mut *tx)
                .await?;
                if protected {
                    if status != "conflict" {
                        let now = now_utc_iso();
                        sqlx::query("UPDATE characters SET approval_status = 'conflict', updated_at = ? WHERE id = ?")
                            .bind(&now).bind(cid).execute(&mut *tx).await?;
                        record_entity_revision(
                            &mut tx, project_id, "character", cid, "conflict",
                            "人物归并涉及已确认或已修改的关系、势力或道具，需人工处理",
                            &json!({ "mergeTargetId": target_id, "name": name, "identity": identity }),
                            &now,
                        )
                        .await?;
                    }
                    deleted_ids.insert(cid.clone());
                    continue;
                }
                // Redirect relationships (remove self-loops that would result from merge)
                sqlx::query(
                    "DELETE FROM character_relationships
                     WHERE (source_character_id = ?1 AND target_character_id = ?2)
                        OR (source_character_id = ?2 AND target_character_id = ?1)",
                )
                .bind(cid)
                .bind(target_id)
                .execute(&mut *tx)
                .await?;
                sqlx::query(
                    "UPDATE character_relationships SET source_character_id = ? WHERE source_character_id = ?",
                )
                .bind(target_id)
                .bind(cid)
                .execute(&mut *tx)
                .await?;
                sqlx::query(
                    "UPDATE character_relationships SET target_character_id = ? WHERE target_character_id = ?",
                )
                .bind(target_id)
                .bind(cid)
                .execute(&mut *tx)
                .await?;
                // Migrate aliases, factions leader, props owner, and evidence_links
                sqlx::query("UPDATE character_aliases SET character_id = ? WHERE character_id = ?")
                    .bind(target_id)
                    .bind(cid)
                    .execute(&mut *tx)
                    .await?;
                sqlx::query(
                    "UPDATE factions SET leader_character_id = ? WHERE leader_character_id = ?",
                )
                .bind(target_id)
                .bind(cid)
                .execute(&mut *tx)
                .await?;
                sqlx::query("UPDATE props SET owner_character_id = ? WHERE owner_character_id = ?")
                    .bind(target_id)
                    .bind(cid)
                    .execute(&mut *tx)
                    .await?;
                sqlx::query(
                    "UPDATE evidence_links SET target_id = ? WHERE target_type = 'character' AND target_id = ?",
                )
                .bind(target_id)
                .bind(cid)
                .execute(&mut *tx)
                .await?;
                sqlx::query("DELETE FROM characters WHERE id = ?")
                    .bind(cid)
                    .execute(&mut *tx)
                    .await?;
                deleted_ids.insert(cid.clone());
                merged_count += 1;
            }
        }
        tx.commit().await?;
        info!(project_id = %project_id, merged = merged_count, "Cross-chapter disambiguation finished");
        Ok(merged_count)
    }

    /// 第四层：全书综合分析（基于各章摘要与小说圣经）
    pub async fn run_book_synthesis(&self, project_id: &str) -> ManjuResult<BookAnalysisDto> {
        let project = self.get_project(project_id).await?;
        let pool = self.get_project_pool_for_id(project_id).await?;
        let document_id: String = sqlx::query_scalar(
            "SELECT id FROM source_documents WHERE project_id = ? ORDER BY doc_version DESC LIMIT 1",
        )
        .bind(project_id)
        .fetch_optional(&pool)
        .await?
        .ok_or_else(|| ManjuError::Validation("请先导入小说并完成逐章分析".to_string()))?;
        let summary_rows = sqlx::query(
            "SELECT c.id, c.chapter_number, c.title, cs.summary
             FROM chapters c JOIN chapter_summaries cs ON cs.chapter_id = c.id
             WHERE c.document_id = ? AND c.is_ignored = 0
               AND cs.analysis_version = (SELECT MAX(s.analysis_version) FROM chapter_summaries s WHERE s.chapter_id = c.id)
             ORDER BY c.chapter_number ASC",
        )
        .bind(&document_id)
        .fetch_all(&pool)
        .await?;
        if summary_rows.is_empty() {
            return Err(ManjuError::Validation(
                "当前原著版本暂无章节摘要，请先完成逐章分析".to_string(),
            ));
        }
        let mut summaries_digest = String::new();
        for r in summary_rows {
            let num: i64 = r.try_get("chapter_number")?;
            let title: String = r.try_get("title")?;
            let sum: String = r.try_get("summary")?;
            summaries_digest.push_str(&format!("第{num}章《{title}》：{sum}\n"));
            if summaries_digest.chars().count() > 18000 {
                break;
            }
        }

        let char_names: Vec<String> = sqlx::query_scalar(
            "SELECT name || '：' || COALESCE(identity, '') || ' ' || description FROM characters
             WHERE approval_status IN ('approved', 'modified') OR EXISTS (
                 SELECT 1 FROM chapters c WHERE c.document_id = ? AND c.is_ignored = 0 AND c.id = characters.last_chapter_id
             ) LIMIT 60",
        )
        .bind(&document_id)
        .fetch_all(&pool)
        .await?;
        let world_items: Vec<String> = sqlx::query_scalar(
            "SELECT title || '：' || description FROM world_rules
             WHERE approval_status IN ('approved', 'modified') OR EXISTS (
                 SELECT 1 FROM evidence_links e JOIN chapters c ON c.id = e.chapter_id
                 WHERE e.target_type = 'world_rule' AND e.target_id = world_rules.id
                   AND c.document_id = ? AND c.is_ignored = 0
             ) LIMIT 40",
        )
        .bind(&document_id)
        .fetch_all(&pool)
        .await?;

        let (profile, provider) = self
            .resolve_provider_for_task(AiTaskType::WorldbuildingAnalysis)
            .await?;
        let messages = build_book_synthesis_messages(
            &summaries_digest,
            &char_names.join("\n"),
            &world_items.join("\n"),
        );

        let resp = invoke_with_json_repair(
            &provider,
            &profile.model_name,
            messages,
            book_synthesis_schema(),
            profile.temperature as f32,
            profile.max_output_tokens as u32,
            CancellationToken::new(),
        )
        .await?;

        let parsed = resp.parsed_json.clone().unwrap_or_else(|| json!({}));

        let id = Uuid::new_v4().to_string();
        let now = now_utc_iso();
        let synopsis = json_str(&parsed, "synopsis");
        let core_theme = json_str(&parsed, "core_theme");
        let main_storyline = json_str(&parsed, "main_storyline");
        let subplots = parsed.get("subplots").cloned().unwrap_or_else(|| json!([]));
        let character_arcs = parsed
            .get("character_arcs")
            .cloned()
            .unwrap_or_else(|| json!([]));
        let world_overview = json_str(&parsed, "world_overview");
        let faction_dynamics = json_str(&parsed, "faction_dynamics");
        let turning_points = parsed
            .get("turning_points")
            .cloned()
            .unwrap_or_else(|| json!([]));
        let climax_analysis = json_str(&parsed, "climax_analysis");
        let ending_analysis = json_str(&parsed, "ending_analysis");
        let foreshadowing_overview = parsed
            .get("foreshadowing_overview")
            .cloned()
            .unwrap_or_else(|| json!([]));

        let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
        let next_ver: i64 = sqlx::query_scalar(
            "SELECT COALESCE(MAX(analysis_version), 0) + 1 FROM book_analyses WHERE project_id = ?",
        )
        .bind(project_id)
        .fetch_one(&mut *tx)
        .await?;

        sqlx::query(
            "INSERT INTO book_analyses (
                id, project_id, synopsis, core_theme, main_storyline, subplots_json,
                character_arcs_json, world_overview, faction_dynamics, turning_points_json,
                climax_analysis, ending_analysis, foreshadowing_overview_json, model_id,
                analysis_version, approval_status, created_at, updated_at, document_id
             ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 'pending', ?, ?, ?)",
        )
        .bind(&id)
        .bind(project_id)
        .bind(&synopsis)
        .bind(&core_theme)
        .bind(&main_storyline)
        .bind(subplots.to_string())
        .bind(character_arcs.to_string())
        .bind(&world_overview)
        .bind(&faction_dynamics)
        .bind(turning_points.to_string())
        .bind(&climax_analysis)
        .bind(&ending_analysis)
        .bind(foreshadowing_overview.to_string())
        .bind(&profile.model_name)
        .bind(next_ver)
        .bind(&now)
        .bind(&now)
        .bind(&document_id)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;

        // Save raw output for audit
        let _ = save_ai_run_record(
            &pool,
            Path::new(&project.root_path),
            project_id,
            None,
            "book_synthesis",
            &profile.id,
            &profile.model_name,
            &resp,
        )
        .await;

        Ok(BookAnalysisDto {
            id,
            project_id: project_id.to_string(),
            synopsis,
            core_theme,
            main_storyline,
            subplots,
            character_arcs,
            world_overview,
            faction_dynamics,
            turning_points,
            climax_analysis,
            ending_analysis,
            foreshadowing_overview,
            model_id: Some(profile.model_name),
            analysis_version: next_ver,
            approval_status: ApprovalStatus::Pending,
            updated_at: now,
        })
    }

    pub async fn get_latest_book_analysis(
        &self,
        project_id: &str,
    ) -> ManjuResult<Option<BookAnalysisDto>> {
        let pool = self.get_project_pool_for_id(project_id).await?;
        let row = sqlx::query(
            "SELECT id, project_id, synopsis, core_theme, main_storyline, subplots_json,
                    character_arcs_json, world_overview, faction_dynamics, turning_points_json,
                    climax_analysis, ending_analysis, foreshadowing_overview_json, model_id,
                    analysis_version, approval_status, updated_at
             FROM book_analyses
             WHERE project_id = ? AND document_id = (SELECT id FROM source_documents ORDER BY doc_version DESC LIMIT 1)
             ORDER BY analysis_version DESC
             LIMIT 1",
        )
        .bind(project_id)
        .fetch_optional(&pool)
        .await?;

        let Some(r) = row else {
            return Ok(None);
        };

        Ok(Some(BookAnalysisDto {
            id: r.try_get("id")?,
            project_id: r.try_get("project_id")?,
            synopsis: r.try_get("synopsis")?,
            core_theme: r.try_get("core_theme")?,
            main_storyline: r.try_get("main_storyline")?,
            subplots: serde_json::from_str(&r.try_get::<String, _>("subplots_json")?)
                .unwrap_or_else(|_| json!([])),
            character_arcs: serde_json::from_str(&r.try_get::<String, _>("character_arcs_json")?)
                .unwrap_or_else(|_| json!([])),
            world_overview: r.try_get("world_overview")?,
            faction_dynamics: r.try_get("faction_dynamics")?,
            turning_points: serde_json::from_str(&r.try_get::<String, _>("turning_points_json")?)
                .unwrap_or_else(|_| json!([])),
            climax_analysis: r.try_get("climax_analysis")?,
            ending_analysis: r.try_get("ending_analysis")?,
            foreshadowing_overview: serde_json::from_str(
                &r.try_get::<String, _>("foreshadowing_overview_json")?,
            )
            .unwrap_or_else(|_| json!([])),
            model_id: r.try_get("model_id")?,
            analysis_version: r.try_get("analysis_version")?,
            approval_status: ApprovalStatus::parse(&r.try_get::<String, _>("approval_status")?),
            updated_at: r.try_get("updated_at")?,
        }))
    }

    pub async fn get_analysis_dashboard(
        &self,
        project_id: &str,
    ) -> ManjuResult<AnalysisDashboardDto> {
        let pool = self.get_project_pool_for_id(project_id).await?;
        let total_chapters: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM chapters
             WHERE is_ignored = 0
               AND document_id = (SELECT id FROM source_documents ORDER BY doc_version DESC LIMIT 1)",
        )
        .fetch_one(&pool)
        .await?;
        let analyzed_chapters: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM chapters
             WHERE is_ignored = 0 AND analysis_status = 'completed'
               AND document_id = (SELECT id FROM source_documents ORDER BY doc_version DESC LIMIT 1)",
        )
        .fetch_one(&pool)
        .await?;
        let failed_chapters: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM chapters
             WHERE is_ignored = 0 AND analysis_status = 'failed'
               AND document_id = (SELECT id FROM source_documents ORDER BY doc_version DESC LIMIT 1)",
        )
        .fetch_one(&pool)
        .await?;
        let pending_chapters = (total_chapters - analyzed_chapters - failed_chapters).max(0);

        let character_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM characters")
            .fetch_one(&pool)
            .await?;
        let relationship_count: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM character_relationships")
                .fetch_one(&pool)
                .await?;
        let world_rule_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM world_rules")
            .fetch_one(&pool)
            .await?;
        let faction_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM factions")
            .fetch_one(&pool)
            .await?;
        let timeline_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM timeline_events")
            .fetch_one(&pool)
            .await?;
        let foreshadowing_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM foreshadowing")
            .fetch_one(&pool)
            .await?;
        let book_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM book_analyses WHERE document_id = (SELECT id FROM source_documents ORDER BY doc_version DESC LIMIT 1)")
            .fetch_one(&pool)
            .await?;
        let recent_jobs = self.list_project_jobs(project_id).await?;

        Ok(AnalysisDashboardDto {
            total_chapters,
            analyzed_chapters,
            failed_chapters,
            pending_chapters,
            character_count,
            relationship_count,
            world_rule_count,
            faction_count,
            timeline_count,
            foreshadowing_count,
            has_book_analysis: book_count > 0,
            recent_jobs,
        })
    }

    pub async fn get_chapter_analysis_detail(
        &self,
        project_id: &str,
        chapter_id: &str,
    ) -> ManjuResult<Option<ChapterAnalysisDetailDto>> {
        let pool = self.get_project_pool_for_id(project_id).await?;
        let row = sqlx::query(
            "SELECT cs.id, cs.chapter_id, c.chapter_number, c.title AS chapter_title,
                    cs.summary, cs.events_json, cs.characters_json, cs.locations_json,
                    cs.foreshadowing_json, cs.world_info_json, cs.props_json,
                    cs.model_id, cs.analysis_version, cs.status, cs.updated_at
             FROM chapter_summaries cs
             JOIN chapters c ON c.id = cs.chapter_id
             WHERE cs.chapter_id = ?
             ORDER BY cs.analysis_version DESC
             LIMIT 1",
        )
        .bind(chapter_id)
        .fetch_optional(&pool)
        .await?;

        let Some(r) = row else {
            return Ok(None);
        };

        Ok(Some(ChapterAnalysisDetailDto {
            id: r.try_get("id")?,
            chapter_id: r.try_get("chapter_id")?,
            chapter_number: r.try_get("chapter_number")?,
            chapter_title: r.try_get("chapter_title")?,
            summary: r.try_get("summary")?,
            events: serde_json::from_str(&r.try_get::<String, _>("events_json")?)
                .unwrap_or_else(|_| json!([])),
            characters: serde_json::from_str(&r.try_get::<String, _>("characters_json")?)
                .unwrap_or_else(|_| json!([])),
            locations: serde_json::from_str(&r.try_get::<String, _>("locations_json")?)
                .unwrap_or_else(|_| json!([])),
            foreshadowing: serde_json::from_str(&r.try_get::<String, _>("foreshadowing_json")?)
                .unwrap_or_else(|_| json!([])),
            world_info: serde_json::from_str(&r.try_get::<String, _>("world_info_json")?)
                .unwrap_or_else(|_| json!([])),
            props: serde_json::from_str(&r.try_get::<String, _>("props_json")?)
                .unwrap_or_else(|_| json!([])),
            model_id: r.try_get("model_id")?,
            analysis_version: r.try_get("analysis_version")?,
            status: ApprovalStatus::parse(&r.try_get::<String, _>("status")?),
            updated_at: r.try_get("updated_at")?,
        }))
    }

    pub async fn list_recent_ai_runs(
        &self,
        project_id: &str,
        limit: Option<i64>,
    ) -> ManjuResult<Vec<AiRunRawOutputDto>> {
        let pool = self.get_project_pool_for_id(project_id).await?;
        let rows = sqlx::query(
            "SELECT id, task_type, model_id, status, input_tokens, output_tokens, duration_ms, raw_output_path, created_at
             FROM ai_runs ORDER BY created_at DESC LIMIT ?",
        )
        .bind(limit.unwrap_or(20).clamp(1, 100))
        .fetch_all(&pool)
        .await?;

        let project = self.get_project(project_id).await?;
        let raw_base =
            dunce::canonicalize(Path::new(&project.root_path).join("analysis").join("raw")).ok();
        let mut list = Vec::with_capacity(rows.len());
        for r in rows {
            let raw_path: Option<String> = r.try_get("raw_output_path")?;
            let raw_output = raw_path
                .as_deref()
                .and_then(|p| {
                    let base = raw_base.as_ref()?;
                    let candidate = if Path::new(p).is_absolute() {
                        Path::new(p).to_path_buf()
                    } else {
                        Path::new(&project.root_path).join(p)
                    };
                    let canon = dunce::canonicalize(&candidate).ok()?;
                    if canon.starts_with(base) {
                        std::fs::read_to_string(&canon).ok()
                    } else {
                        None
                    }
                })
                .unwrap_or_default();
            list.push(AiRunRawOutputDto {
                run_id: r.try_get("id")?,
                task_type: r.try_get("task_type")?,
                model_id: r.try_get("model_id")?,
                status: r.try_get("status")?,
                input_tokens: r.try_get("input_tokens")?,
                output_tokens: r.try_get("output_tokens")?,
                duration_ms: r.try_get("duration_ms")?,
                raw_output,
                created_at: r.try_get("created_at")?,
            });
        }
        Ok(list)
    }

    async fn analyze_single_chapter<F>(
        &self,
        run: &AnalysisExecution,
        step: &AnalysisStep,
        chapter: &AnalysisChapter,
        segments: Vec<(String, String)>,
        cancel_token: &CancellationToken,
        on_progress: &F,
    ) -> ManjuResult<ChapterRunOutcome>
    where
        F: Fn(&str) + Send + Sync,
    {
        let pool = &run.pool;
        let project_root = Path::new(&run.project.root_path);
        let project_id = run.project.id.as_str();
        let job_id = &run.job_id;
        let chapter_id = chapter.id.as_str();
        let chapter_number = chapter.chapter_number;
        let chapter_title = &chapter.title;
        let profile = &run.profile;
        let provider = &run.provider;

        if segments.is_empty() {
            let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
            verify_execution(&mut tx, job_id, run.attempt).await?;
            complete_analysis_step(&mut tx, &step.id, &now_utc_iso()).await?;
            tx.commit().await?;
            return Ok(ChapterRunOutcome::Completed);
        }

        // Chunk chapter based on model context budget (~1.2 chars per token, reserve 50% for prompt/output)
        let max_chunk_chars = ((profile.context_length as usize) * 3 / 5).clamp(2000, 12000);
        let chunks = chunk_segments(&segments, max_chunk_chars);
        let schema = chapter_extraction_schema();

        let mut merged_summaries = Vec::new();
        let mut all_characters = Vec::new();
        let mut all_relationships = Vec::new();
        let mut all_locations = Vec::new();
        let mut all_factions = Vec::new();
        let mut all_world_rules = Vec::new();
        let mut all_props = Vec::new();
        let mut all_events = Vec::new();
        let mut all_foreshadowing = Vec::new();

        for (idx, chunk_text) in chunks.iter().enumerate() {
            // Respect pause/cancel requests between chunks of a long chapter so we don't waste
            // tokens on remaining chunks, while safely reverting this step to 'pending' for resume.
            let pending_ctrl: Option<String> = sqlx::query_scalar(
                "SELECT control_request FROM jobs WHERE id = ? AND attempt = ? AND status = 'running'",
            )
            .bind(job_id)
            .bind(run.attempt)
            .fetch_optional(pool)
            .await?
            .flatten();
            if pending_ctrl.is_some() {
                let now = now_utc_iso();
                let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
                verify_execution(&mut tx, job_id, run.attempt).await?;
                sqlx::query(
                    "UPDATE job_steps SET status = 'pending', updated_at = ?
                     WHERE id = ? AND status = 'running'",
                )
                .bind(&now)
                .bind(&step.id)
                .execute(&mut *tx)
                .await?;
                sqlx::query(
                    "UPDATE chapters SET analysis_status = 'pending', updated_at = ?
                     WHERE id = ? AND analysis_status = 'running'",
                )
                .bind(&now)
                .bind(chapter_id)
                .execute(&mut *tx)
                .await?;
                tx.commit().await?;
                on_progress(job_id);
                return Ok(ChapterRunOutcome::Interrupted);
            }

            if chunks.len() > 1 {
                let _ = sqlx::query(
                    "UPDATE jobs SET current_step = ?, updated_at = ? WHERE id = ? AND attempt = ? AND status = 'running'",
                )
                .bind(format!(
                    "正在分析第 {} 章：{}（第 {}/{} 块）",
                    chapter_number,
                    chapter_title,
                    idx + 1,
                    chunks.len()
                ))
                .bind(now_utc_iso())
                .bind(job_id)
                .bind(run.attempt)
                .execute(pool)
                .await;
                on_progress(job_id);
            }

            verify_execution(&mut *pool.acquire().await?, job_id, run.attempt).await?;
            crate::security::enforce_privacy_policy(
                self.get_privacy_mode().await?,
                &profile.base_url,
            )?;
            let messages = build_chapter_analysis_messages(
                chapter_number,
                chapter_title,
                chunk_text,
                idx,
                chunks.len(),
            );
            let resp = match invoke_with_json_repair(
                provider,
                &profile.model_name,
                messages,
                schema.clone(),
                profile.temperature as f32,
                profile.max_output_tokens as u32,
                cancel_token.clone(),
            )
            .await
            {
                Ok(resp) => resp,
                Err(ManjuError::Cancelled(_)) => {
                    let now = now_utc_iso();
                    let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
                    verify_execution(&mut tx, job_id, run.attempt).await?;
                    if profile.is_local {
                        sqlx::query(
                            "UPDATE job_steps SET status = 'pending', last_error = NULL, updated_at = ?
                             WHERE id = ? AND status = 'running'",
                        )
                        .bind(&now)
                        .bind(&step.id)
                        .execute(&mut *tx)
                        .await?;
                    } else {
                        sqlx::query(
                            "UPDATE job_steps SET status = 'unknown_outcome',
                                last_error = '用户已中止在途远程请求，请求结果未知（防重复计费，请手动确认重跑或跳过）',
                                updated_at = ?
                             WHERE id = ? AND status = 'running'",
                        )
                        .bind(&now)
                        .bind(&step.id)
                        .execute(&mut *tx)
                        .await?;
                    }
                    sqlx::query(
                        "UPDATE chapters SET analysis_status = 'pending', updated_at = ?
                         WHERE id = ? AND analysis_status = 'running'",
                    )
                    .bind(&now)
                    .bind(chapter_id)
                    .execute(&mut *tx)
                    .await?;
                    tx.commit().await?;
                    on_progress(job_id);
                    return Ok(ChapterRunOutcome::Interrupted);
                }
                Err(err) => return Err(err),
            };

            let _ = save_ai_run_record(
                pool,
                project_root,
                project_id,
                Some(job_id),
                "chapter_summary",
                &profile.id,
                &profile.model_name,
                &resp,
            )
            .await;

            if let Some(val) = resp.parsed_json {
                let s = json_str(&val, "summary");
                if !s.is_empty() {
                    merged_summaries.push(s);
                }
                extend_json_array(&val, "characters", &mut all_characters);
                extend_json_array(&val, "relationships", &mut all_relationships);
                extend_json_array(&val, "locations", &mut all_locations);
                extend_json_array(&val, "factions", &mut all_factions);
                extend_json_array(&val, "world_rules", &mut all_world_rules);
                extend_json_array(&val, "props", &mut all_props);
                extend_json_array(&val, "events", &mut all_events);
                extend_json_array(&val, "foreshadowing", &mut all_foreshadowing);
            }
        }

        // Deduplicate named entities extracted across multiple chunks of the same chapter
        if chunks.len() > 1 {
            all_locations = dedup_json_objects_by_field(all_locations, "name");
            all_factions = dedup_json_objects_by_field(all_factions, "name");
            all_props = dedup_json_objects_by_field(all_props, "name");
        }

        // Persist chapter summary + Story Bible candidates + verified evidence in a short atomic transaction
        let now = now_utc_iso();
        let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
        verify_execution(&mut tx, job_id, run.attempt).await?;
        let next_ver: i64 = sqlx::query_scalar(
            "SELECT COALESCE(MAX(analysis_version), 0) + 1 FROM chapter_summaries WHERE chapter_id = ?",
        )
        .bind(chapter_id)
        .fetch_one(&mut *tx)
        .await?;

        let fallback_seg_id = segments[0].0.clone();

        sqlx::query(
            "INSERT INTO chapter_summaries (
                id, chapter_id, summary, events_json, characters_json, locations_json,
                foreshadowing_json, world_info_json, props_json, model_id, analysis_version,
                status, created_at, updated_at
             ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 'pending', ?, ?)",
        )
        .bind(Uuid::new_v4().to_string())
        .bind(chapter_id)
        .bind(merged_summaries.join("\n"))
        .bind(Value::Array(all_events.clone()).to_string())
        .bind(Value::Array(all_characters.clone()).to_string())
        .bind(Value::Array(all_locations.clone()).to_string())
        .bind(Value::Array(all_foreshadowing.clone()).to_string())
        .bind(Value::Array(all_world_rules.clone()).to_string())
        .bind(Value::Array(all_props.clone()).to_string())
        .bind(&profile.model_name)
        .bind(next_ver)
        .bind(&now)
        .bind(&now)
        .execute(&mut *tx)
        .await?;

        // Characters (protect approved/modified records from overwrite!)
        let mut char_id_by_name: HashMap<String, String> = HashMap::new();
        for ch in &all_characters {
            let name = json_str(ch, "name");
            if name.is_empty() {
                continue;
            }
            let existing = sqlx::query(
                "SELECT id, approval_status, COALESCE(identity, '') AS identity, current_status
                 FROM characters WHERE project_id = ? AND name = ? LIMIT 1",
            )
            .bind(project_id)
            .bind(&name)
            .fetch_optional(&mut *tx)
            .await?;

            let char_id = if let Some(row) = existing {
                let cid: String = row.try_get("id")?;
                let st = ApprovalStatus::parse(&row.try_get::<String, _>("approval_status")?);
                let prev_identity: String = row.try_get("identity")?;
                let prev_status: String = row.try_get("current_status")?;
                let new_identity = json_str(ch, "identity");
                let new_status = json_str(ch, "current_status");
                if st.is_protected() {
                    // Approved/modified: DO NOT overwrite confirmed fields!
                    // Record AI suggestion in entity_revisions if identity/status differs.
                    if (!new_identity.is_empty() && new_identity != prev_identity)
                        || (!new_status.is_empty() && new_status != prev_status)
                    {
                        record_entity_revision(
                            &mut tx,
                            project_id,
                            "character",
                            &cid,
                            "conflict",
                            &format!(
                                "第 {chapter_number} 章 AI 重新分析冲突建议（未覆盖已确认设定）"
                            ),
                            &json!({
                                "suggestedIdentity": new_identity,
                                "suggestedStatus": new_status,
                                "chapterId": chapter_id,
                            }),
                            &now,
                        )
                        .await?;
                    }
                    sqlx::query(
                        "UPDATE characters SET last_chapter_id = ?, updated_at = ? WHERE id = ?",
                    )
                    .bind(chapter_id)
                    .bind(&now)
                    .bind(&cid)
                    .execute(&mut *tx)
                    .await?;
                } else {
                    // Preserve history snapshot before mutating identity or status
                    if (!new_identity.is_empty()
                        && !prev_identity.is_empty()
                        && new_identity != prev_identity)
                        || (!new_status.is_empty()
                            && !prev_status.is_empty()
                            && new_status != prev_status)
                    {
                        record_entity_revision(
                            &mut tx,
                            project_id,
                            "character",
                            &cid,
                            "pending",
                            &format!("第 {chapter_number} 章人物身份/状态演进前快照"),
                            &json!({
                                "identity": prev_identity,
                                "currentStatus": prev_status,
                                "nextIdentity": new_identity,
                                "nextStatus": new_status,
                                "chapterId": chapter_id,
                            }),
                            &now,
                        )
                        .await?;
                    }
                    sqlx::query(
                        "UPDATE characters
                         SET identity = COALESCE(NULLIF(?, ''), identity),
                             personality = COALESCE(NULLIF(?, ''), personality),
                             appearance = COALESCE(NULLIF(?, ''), appearance),
                             motivation = COALESCE(NULLIF(?, ''), motivation),
                             goal = COALESCE(NULLIF(?, ''), goal),
                             current_status = COALESCE(NULLIF(?, ''), current_status),
                             last_chapter_id = ?, updated_at = ?
                         WHERE id = ?",
                    )
                    .bind(&new_identity)
                    .bind(json_str(ch, "personality"))
                    .bind(json_str(ch, "appearance"))
                    .bind(json_str(ch, "motivation"))
                    .bind(json_str(ch, "goal"))
                    .bind(&new_status)
                    .bind(chapter_id)
                    .bind(&now)
                    .bind(&cid)
                    .execute(&mut *tx)
                    .await?;
                }
                cid
            } else {
                let cid = Uuid::new_v4().to_string();
                sqlx::query(
                    "INSERT INTO characters (
                        id, project_id, name, identity, personality, appearance, motivation, goal,
                        current_status, first_chapter_id, last_chapter_id, approval_status,
                        created_at, updated_at
                     ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 'pending', ?, ?)",
                )
                .bind(&cid)
                .bind(project_id)
                .bind(&name)
                .bind(json_str(ch, "identity"))
                .bind(json_str(ch, "personality"))
                .bind(json_str(ch, "appearance"))
                .bind(json_str(ch, "motivation"))
                .bind(json_str(ch, "goal"))
                .bind(json_str(ch, "current_status"))
                .bind(chapter_id)
                .bind(chapter_id)
                .bind(&now)
                .bind(&now)
                .execute(&mut *tx)
                .await?;
                cid
            };

            // Aliases
            if let Some(arr) = ch.get("aliases").and_then(Value::as_array) {
                for a in arr.iter().filter_map(Value::as_str) {
                    let alias = a.trim();
                    if alias.is_empty() || alias == name {
                        continue;
                    }
                    let exists: i64 = sqlx::query_scalar(
                        "SELECT COUNT(*) FROM character_aliases WHERE character_id = ? AND alias = ?",
                    )
                    .bind(&char_id)
                    .bind(alias)
                    .fetch_one(&mut *tx)
                    .await?;
                    if exists == 0 {
                        sqlx::query(
                            "INSERT INTO character_aliases (id, character_id, alias, source_chapter_id, confidence, created_at, updated_at)
                             VALUES (?, ?, ?, ?, 0.85, ?, ?)",
                        )
                        .bind(Uuid::new_v4().to_string())
                        .bind(&char_id)
                        .bind(alias)
                        .bind(chapter_id)
                        .bind(&now)
                        .bind(&now)
                        .execute(&mut *tx)
                        .await?;
                    }
                }
            }

            let quote = json_str(ch, "quote");
            if !quote.is_empty() {
                insert_verified_evidence(
                    &mut tx,
                    project_id,
                    "character",
                    &char_id,
                    "character_fact",
                    &quote,
                    chapter_id,
                    &segments,
                    &fallback_seg_id,
                    &now,
                )
                .await?;
            }

            char_id_by_name.insert(name, char_id);
        }

        // Relationships (temporal valid_from_chapter)
        for rel in &all_relationships {
            let src_name = json_str(rel, "source");
            let dst_name = json_str(rel, "target");
            let rel_type = json_str(rel, "relationship_type");
            if src_name.is_empty() || dst_name.is_empty() || rel_type.is_empty() {
                continue;
            }
            let src_id =
                resolve_or_lookup_char(&mut tx, project_id, &src_name, &char_id_by_name).await?;
            let dst_id =
                resolve_or_lookup_char(&mut tx, project_id, &dst_name, &char_id_by_name).await?;
            if let (Some(sid), Some(did)) = (src_id, dst_id) {
                let new_desc = json_str(rel, "description");
                let existing_rel = sqlx::query(
                    "SELECT id, relationship_type, description, approval_status
                     FROM character_relationships
                     WHERE project_id = ? AND source_character_id = ? AND target_character_id = ?
                       AND COALESCE(valid_from_chapter, -1) = ?
                     LIMIT 1",
                )
                .bind(project_id)
                .bind(&sid)
                .bind(&did)
                .bind(chapter_number)
                .fetch_optional(&mut *tx)
                .await?;

                let rel_id = if let Some(row) = existing_rel {
                    let rid: String = row.try_get("id")?;
                    let prev_type: String = row.try_get("relationship_type")?;
                    let prev_desc: String = row.try_get("description")?;
                    let st = ApprovalStatus::parse(&row.try_get::<String, _>("approval_status")?);
                    if st.is_protected() {
                        if prev_type != rel_type || (!new_desc.is_empty() && prev_desc != new_desc)
                        {
                            record_entity_revision(
                                &mut tx,
                                project_id,
                                "relationship",
                                &rid,
                                "conflict",
                                &format!("第 {chapter_number} 章 AI 重新分析关系冲突建议（未覆盖已确认设定）"),
                                &json!({
                                    "suggestedType": rel_type,
                                    "suggestedDescription": new_desc,
                                    "chapterId": chapter_id,
                                }),
                                &now,
                            )
                            .await?;
                        }
                    } else {
                        sqlx::query(
                            "UPDATE character_relationships
                             SET relationship_type = ?, description = COALESCE(NULLIF(?, ''), description), updated_at = ?
                             WHERE id = ?",
                        )
                        .bind(&rel_type)
                        .bind(&new_desc)
                        .bind(&now)
                        .bind(&rid)
                        .execute(&mut *tx)
                        .await?;
                    }
                    rid
                } else {
                    let rid = Uuid::new_v4().to_string();
                    sqlx::query(
                        "INSERT INTO character_relationships (
                            id, project_id, source_character_id, target_character_id, relationship_type,
                            description, valid_from_chapter, approval_status, created_at, updated_at
                         ) VALUES (?, ?, ?, ?, ?, ?, ?, 'pending', ?, ?)",
                    )
                    .bind(&rid)
                    .bind(project_id)
                    .bind(&sid)
                    .bind(&did)
                    .bind(&rel_type)
                    .bind(&new_desc)
                    .bind(chapter_number)
                    .bind(&now)
                    .bind(&now)
                    .execute(&mut *tx)
                    .await?;
                    rid
                };

                let quote = json_str(rel, "quote");
                if !quote.is_empty() {
                    insert_verified_evidence(
                        &mut tx,
                        project_id,
                        "relationship",
                        &rel_id,
                        "relationship_fact",
                        &quote,
                        chapter_id,
                        &segments,
                        &fallback_seg_id,
                        &now,
                    )
                    .await?;
                }
            }
        }

        // Locations
        for loc in &all_locations {
            let name = json_str(loc, "name");
            if name.is_empty() {
                continue;
            }
            let exists: i64 = sqlx::query_scalar(
                "SELECT COUNT(*) FROM locations WHERE project_id = ? AND name = ?",
            )
            .bind(project_id)
            .bind(&name)
            .fetch_one(&mut *tx)
            .await?;
            if exists == 0 {
                sqlx::query(
                    "INSERT INTO locations (id, project_id, name, description, source_chapter_id, approval_status, created_at, updated_at)
                     VALUES (?, ?, ?, ?, ?, 'pending', ?, ?)",
                )
                .bind(Uuid::new_v4().to_string())
                .bind(project_id)
                .bind(&name)
                .bind(json_str(loc, "description"))
                .bind(chapter_id)
                .bind(&now)
                .bind(&now)
                .execute(&mut *tx)
                .await?;
            }
        }

        // Factions (protect approved/modified records from silent overwrite)
        for fac in &all_factions {
            let name = json_str(fac, "name");
            if name.is_empty() {
                continue;
            }
            let new_desc = json_str(fac, "description");
            let existing = sqlx::query(
                "SELECT id, description, approval_status FROM factions WHERE project_id = ? AND name = ? LIMIT 1",
            )
            .bind(project_id)
            .bind(&name)
            .fetch_optional(&mut *tx)
            .await?;
            if let Some(row) = existing {
                let fid: String = row.try_get("id")?;
                let prev_desc: String = row.try_get("description")?;
                let st = ApprovalStatus::parse(&row.try_get::<String, _>("approval_status")?);
                if st.is_protected() && !new_desc.is_empty() && new_desc != prev_desc {
                    record_entity_revision(
                        &mut tx,
                        project_id,
                        "faction",
                        &fid,
                        "conflict",
                        &format!(
                            "第 {chapter_number} 章 AI 重新分析势力冲突建议（未覆盖已确认设定）"
                        ),
                        &json!({ "suggestedDescription": new_desc, "chapterId": chapter_id }),
                        &now,
                    )
                    .await?;
                }
            } else {
                sqlx::query(
                    "INSERT INTO factions (id, project_id, name, description, source_chapter_id, approval_status, created_at, updated_at)
                     VALUES (?, ?, ?, ?, ?, 'pending', ?, ?)",
                )
                .bind(Uuid::new_v4().to_string())
                .bind(project_id)
                .bind(&name)
                .bind(&new_desc)
                .bind(chapter_id)
                .bind(&now)
                .bind(&now)
                .execute(&mut *tx)
                .await?;
            }
        }

        // World Rules (protect approved/modified records from overwrite & deduplicate)
        for wr in &all_world_rules {
            let title = json_str(wr, "title");
            if title.is_empty() {
                continue;
            }
            let new_desc = json_str(wr, "description");
            let new_lim = json_str(wr, "limitations");
            let category = {
                let c = json_str(wr, "category");
                if c.is_empty() {
                    "世界规则".to_string()
                } else {
                    c
                }
            };

            let existing = sqlx::query(
                "SELECT id, description, limitations, approval_status
                 FROM world_rules WHERE project_id = ? AND title = ? LIMIT 1",
            )
            .bind(project_id)
            .bind(&title)
            .fetch_optional(&mut *tx)
            .await?;

            let wr_id = if let Some(row) = existing {
                let wid: String = row.try_get("id")?;
                let prev_desc: String = row.try_get("description")?;
                let prev_lim: String = row.try_get("limitations")?;
                let st = ApprovalStatus::parse(&row.try_get::<String, _>("approval_status")?);
                if st.is_protected() {
                    if (!new_desc.is_empty() && new_desc != prev_desc)
                        || (!new_lim.is_empty() && new_lim != prev_lim)
                    {
                        record_entity_revision(
                            &mut tx,
                            project_id,
                            "world_rule",
                            &wid,
                            "conflict",
                            &format!("第 {chapter_number} 章 AI 重新分析世界观冲突建议（未覆盖已确认设定）"),
                            &json!({
                                "suggestedDescription": new_desc,
                                "suggestedLimitations": new_lim,
                                "chapterId": chapter_id,
                            }),
                            &now,
                        )
                        .await?;
                    }
                } else {
                    sqlx::query(
                        "UPDATE world_rules
                         SET description = COALESCE(NULLIF(?, ''), description),
                             limitations = COALESCE(NULLIF(?, ''), limitations),
                             updated_at = ?
                         WHERE id = ?",
                    )
                    .bind(&new_desc)
                    .bind(&new_lim)
                    .bind(&now)
                    .bind(&wid)
                    .execute(&mut *tx)
                    .await?;
                }
                wid
            } else {
                let wid = Uuid::new_v4().to_string();
                sqlx::query(
                    "INSERT INTO world_rules (id, project_id, category, title, description, limitations, source_chapter_id, approval_status, created_at, updated_at)
                     VALUES (?, ?, ?, ?, ?, ?, ?, 'pending', ?, ?)",
                )
                .bind(&wid)
                .bind(project_id)
                .bind(&category)
                .bind(&title)
                .bind(&new_desc)
                .bind(&new_lim)
                .bind(chapter_id)
                .bind(&now)
                .bind(&now)
                .execute(&mut *tx)
                .await?;
                wid
            };

            let quote = json_str(wr, "quote");
            if !quote.is_empty() {
                insert_verified_evidence(
                    &mut tx,
                    project_id,
                    "world_rule",
                    &wr_id,
                    "world_rule_fact",
                    &quote,
                    chapter_id,
                    &segments,
                    &fallback_seg_id,
                    &now,
                )
                .await?;
            }
        }

        // Timeline Events (protect approved/modified records from overwrite & deduplicate)
        for (idx, ev) in all_events.iter().enumerate() {
            let title = json_str(ev, "title");
            if title.is_empty() {
                continue;
            }
            let new_desc = json_str(ev, "description");
            let story_time = {
                let st = json_str(ev, "story_time");
                if st.is_empty() { None } else { Some(st) }
            };
            let uncertain = ev
                .get("is_time_uncertain")
                .and_then(Value::as_bool)
                .unwrap_or(story_time.is_none());

            let existing = sqlx::query(
                "SELECT id, description, story_time, approval_status
                 FROM timeline_events WHERE project_id = ? AND title = ? LIMIT 1",
            )
            .bind(project_id)
            .bind(&title)
            .fetch_optional(&mut *tx)
            .await?;

            let ev_id = if let Some(row) = existing {
                let eid: String = row.try_get("id")?;
                let prev_desc: String = row.try_get("description")?;
                let prev_time: Option<String> = row.try_get("story_time")?;
                let st = ApprovalStatus::parse(&row.try_get::<String, _>("approval_status")?);
                if st.is_protected() {
                    if (!new_desc.is_empty() && new_desc != prev_desc)
                        || (story_time.is_some() && story_time != prev_time)
                    {
                        record_entity_revision(
                            &mut tx,
                            project_id,
                            "timeline_event",
                            &eid,
                            "conflict",
                            &format!("第 {chapter_number} 章 AI 重新分析时间线冲突建议（未覆盖已确认设定）"),
                            &json!({
                                "suggestedDescription": new_desc,
                                "suggestedStoryTime": story_time,
                                "chapterId": chapter_id,
                            }),
                            &now,
                        )
                        .await?;
                    }
                } else {
                    sqlx::query(
                        "UPDATE timeline_events
                         SET description = COALESCE(NULLIF(?, ''), description), updated_at = ?
                         WHERE id = ?",
                    )
                    .bind(&new_desc)
                    .bind(&now)
                    .bind(&eid)
                    .execute(&mut *tx)
                    .await?;
                }
                eid
            } else {
                let eid = Uuid::new_v4().to_string();
                sqlx::query(
                    "INSERT INTO timeline_events (
                        id, project_id, title, description, story_time, narrative_order,
                        source_chapter_id, is_time_uncertain, confidence, approval_status,
                        created_at, updated_at
                     ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, 0.85, 'pending', ?, ?)",
                )
                .bind(&eid)
                .bind(project_id)
                .bind(&title)
                .bind(&new_desc)
                .bind(&story_time)
                .bind(chapter_number * 100 + idx as i64)
                .bind(chapter_id)
                .bind(if uncertain { 1_i64 } else { 0_i64 })
                .bind(&now)
                .bind(&now)
                .execute(&mut *tx)
                .await?;
                eid
            };

            let quote = json_str(ev, "quote");
            if !quote.is_empty() {
                insert_verified_evidence(
                    &mut tx,
                    project_id,
                    "timeline_event",
                    &ev_id,
                    "event_fact",
                    &quote,
                    chapter_id,
                    &segments,
                    &fallback_seg_id,
                    &now,
                )
                .await?;
            }
        }

        // Foreshadowing (protect approved/modified records from overwrite & deduplicate)
        for fs in &all_foreshadowing {
            let title = json_str(fs, "title");
            if title.is_empty() {
                continue;
            }
            let new_desc = json_str(fs, "description");
            let st_raw = json_str(fs, "status");
            let fs_status = match st_raw.as_str() {
                "resolved" | "partial" | "uncertain" | "not_foreshadowing" => st_raw.as_str(),
                _ => "open",
            };

            let existing = sqlx::query(
                "SELECT id, description, status, approval_status
                 FROM foreshadowing WHERE project_id = ? AND title = ? LIMIT 1",
            )
            .bind(project_id)
            .bind(&title)
            .fetch_optional(&mut *tx)
            .await?;

            let fs_id = if let Some(row) = existing {
                let fid: String = row.try_get("id")?;
                let prev_desc: String = row.try_get("description")?;
                let prev_st: String = row.try_get("status")?;
                let st = ApprovalStatus::parse(&row.try_get::<String, _>("approval_status")?);
                if st.is_protected() {
                    if (!new_desc.is_empty() && new_desc != prev_desc) || fs_status != prev_st {
                        record_entity_revision(
                            &mut tx,
                            project_id,
                            "foreshadowing",
                            &fid,
                            "conflict",
                            &format!(
                                "第 {chapter_number} 章 AI 重新分析伏笔冲突建议（未覆盖已确认设定）"
                            ),
                            &json!({
                                "suggestedDescription": new_desc,
                                "suggestedStatus": fs_status,
                                "chapterId": chapter_id,
                            }),
                            &now,
                        )
                        .await?;
                    }
                } else {
                    sqlx::query(
                        "UPDATE foreshadowing
                         SET description = COALESCE(NULLIF(?, ''), description), status = ?, updated_at = ?
                         WHERE id = ?",
                    )
                    .bind(&new_desc)
                    .bind(fs_status)
                    .bind(&now)
                    .bind(&fid)
                    .execute(&mut *tx)
                    .await?;
                }
                fid
            } else {
                let fid = Uuid::new_v4().to_string();
                sqlx::query(
                    "INSERT INTO foreshadowing (
                        id, project_id, title, description, first_chapter_id, status,
                        approval_status, created_at, updated_at
                     ) VALUES (?, ?, ?, ?, ?, ?, 'pending', ?, ?)",
                )
                .bind(&fid)
                .bind(project_id)
                .bind(&title)
                .bind(&new_desc)
                .bind(chapter_id)
                .bind(fs_status)
                .bind(&now)
                .bind(&now)
                .execute(&mut *tx)
                .await?;
                fid
            };

            let quote = json_str(fs, "quote");
            if !quote.is_empty() {
                insert_verified_evidence(
                    &mut tx,
                    project_id,
                    "foreshadowing",
                    &fs_id,
                    "foreshadowing_fact",
                    &quote,
                    chapter_id,
                    &segments,
                    &fallback_seg_id,
                    &now,
                )
                .await?;
            }
        }

        sqlx::query(
            "UPDATE chapters SET analysis_status = 'completed', updated_at = ? WHERE id = ?",
        )
        .bind(&now)
        .bind(chapter_id)
        .execute(&mut *tx)
        .await?;

        complete_analysis_step(&mut tx, &step.id, &now).await?;
        tx.commit().await?;
        Ok(ChapterRunOutcome::Completed)
    }
}

async fn complete_analysis_step(
    conn: &mut sqlx::SqliteConnection,
    step_id: &str,
    now: &str,
) -> ManjuResult<()> {
    sqlx::query("UPDATE job_steps SET status = 'completed', last_error = NULL, updated_at = ? WHERE id = ? AND status = 'running'")
        .bind(now).bind(step_id).execute(conn).await?;
    Ok(())
}

async fn invoke_with_json_repair(
    provider: &Arc<dyn AiProvider>,
    model: &str,
    mut messages: Vec<ChatMessage>,
    schema: Value,
    temperature: f32,
    max_output_tokens: u32,
    cancel: CancellationToken,
) -> ManjuResult<AiResponse> {
    let mut attempt = 0_u32;
    loop {
        if cancel.is_cancelled() {
            return Err(ManjuError::Cancelled("AI 请求已取消".to_string()));
        }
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
                cancel.clone(),
                None,
            )
            .await;

        match res {
            Ok(resp) => return Ok(resp),
            Err(ManjuError::ProviderSchema(schema_err)) if attempt < 2 => {
                attempt += 1;
                // Maintain alternating user -> assistant -> user chat template structure
                messages.push(ChatMessage {
                    role: "assistant".to_string(),
                    content: "（上一次输出未通过 JSON Schema 校验）".to_string(),
                });
                messages.push(ChatMessage {
                    role: "user".to_string(),
                    content: format!(
                        "上一次输出未通过 JSON Schema 校验（{schema_err}）。请严格按照系统提示中的字段名与以下 JSON Schema 仅输出修正后的合法 JSON 对象，不要附加任何说明文字、Markdown 代码块或 <think> 标签：\n{schema}"
                    ),
                });
            }
            Err(ManjuError::ProviderRateLimit(msg)) if attempt < 2 => {
                attempt += 1;
                warn!(attempt, error = %msg, "Rate limited, backing off");
                tokio::select! {
                    _ = cancel.cancelled() => return Err(ManjuError::Cancelled("重试等待中取消".to_string())),
                    _ = tokio::time::sleep(Duration::from_secs(2_u64.pow(attempt))) => {}
                }
            }
            Err(err) => return Err(err),
        }
    }
}

#[allow(clippy::too_many_arguments)]
async fn insert_verified_evidence(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    project_id: &str,
    target_type: &str,
    target_id: &str,
    evidence_type: &str,
    quote: &str,
    chapter_id: &str,
    segments: &[(String, String)],
    fallback_seg_id: &str,
    now: &str,
) -> ManjuResult<()> {
    let trimmed = quote.trim();
    if trimmed.is_empty() {
        return Ok(());
    }
    let matched = segments
        .iter()
        .find(|(_, content)| content.contains(trimmed));

    let (seg_id, is_verified) = match matched {
        Some((sid, _)) => (sid.as_str(), 1_i64),
        None => (fallback_seg_id, 0_i64),
    };

    // Deduplicate identical evidence links on rerun without losing existing records
    let already_exists: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM evidence_links
         WHERE target_type = ? AND target_id = ? AND segment_id = ? AND quote = ?",
    )
    .bind(target_type)
    .bind(target_id)
    .bind(seg_id)
    .bind(trimmed)
    .fetch_one(&mut **tx)
    .await?;
    if already_exists > 0 {
        return Ok(());
    }

    sqlx::query(
        "INSERT INTO evidence_links (
            id, project_id, source_type, source_id, target_type, target_id,
            evidence_type, quote, chapter_id, segment_id, is_verified, confidence,
            created_at, updated_at
         ) VALUES (?, ?, 'source_segment', ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(Uuid::new_v4().to_string())
    .bind(project_id)
    .bind(seg_id)
    .bind(target_type)
    .bind(target_id)
    .bind(evidence_type)
    .bind(trimmed)
    .bind(chapter_id)
    .bind(seg_id)
    .bind(is_verified)
    .bind(if is_verified == 1 { 0.95 } else { 0.4 })
    .bind(now)
    .bind(now)
    .execute(&mut **tx)
    .await?;

    Ok(())
}

async fn resolve_or_lookup_char(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    project_id: &str,
    name: &str,
    cache: &HashMap<String, String>,
) -> ManjuResult<Option<String>> {
    if let Some(id) = cache.get(name) {
        return Ok(Some(id.clone()));
    }
    let found: Option<String> =
        sqlx::query_scalar("SELECT id FROM characters WHERE project_id = ? AND name = ? LIMIT 1")
            .bind(project_id)
            .bind(name)
            .fetch_optional(&mut **tx)
            .await?;
    Ok(found)
}

#[allow(clippy::too_many_arguments)]
async fn save_ai_run_record(
    pool: &SqlitePool,
    project_root: &Path,
    project_id: &str,
    job_id: Option<&str>,
    task_type: &str,
    provider_id: &str,
    model_id: &str,
    resp: &AiResponse,
) -> ManjuResult<()> {
    let run_id = Uuid::new_v4().to_string();
    let raw_dir = project_root.join("analysis").join("raw");
    std::fs::create_dir_all(&raw_dir)?;
    let rel_raw_path = format!("analysis/raw/{run_id}.txt");
    let raw_path = raw_dir.join(format!("{run_id}.txt"));
    std::fs::write(&raw_path, &resp.content)?;

    let now = now_utc_iso();
    sqlx::query(
        "INSERT INTO ai_runs (
            id, project_id, job_id, task_type, provider_id, model_id, model_snapshot_json,
            input_tokens, output_tokens, duration_ms, status, raw_output_path, created_at
         ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 'completed', ?, ?)",
    )
    .bind(&run_id)
    .bind(project_id)
    .bind(job_id)
    .bind(task_type)
    .bind(provider_id)
    .bind(model_id)
    .bind(json!({ "model": model_id }).to_string())
    .bind(resp.usage.input_tokens as i64)
    .bind(resp.usage.output_tokens as i64)
    .bind(resp.duration_ms as i64)
    .bind(&rel_raw_path)
    .bind(&now)
    .execute(pool)
    .await?;

    Ok(())
}

fn json_str(v: &Value, key: &str) -> String {
    v.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or_default()
        .to_string()
}

fn extend_json_array(v: &Value, key: &str, out: &mut Vec<Value>) {
    if let Some(arr) = v.get(key).and_then(Value::as_array) {
        out.extend(arr.iter().cloned());
    }
}

fn dedup_json_objects_by_field(items: Vec<Value>, field: &str) -> Vec<Value> {
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let key = json_str(&item, field);
        if key.is_empty() || seen.insert(key) {
            out.push(item);
        }
    }
    out
}

fn format_target_ref_label(target_ref: Option<&str>, step_no: i64) -> String {
    if let Some(raw) = target_ref {
        let mut parts = raw.splitn(3, '|');
        let _id = parts.next();
        if let (Some(ch_no), Some(title)) = (parts.next(), parts.next()) {
            let ch_no = ch_no.trim();
            let title = title.trim();
            if !ch_no.is_empty() && !title.is_empty() {
                return format!("第 {ch_no} 章《{title}》");
            }
        }
    }
    format!("第 {step_no} 步")
}

fn sha256_hex(input: &str) -> String {
    let mut h = Sha256::new();
    h.update(input.as_bytes());
    hex::encode(h.finalize())
}

fn now_utc_iso() -> String {
    Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

#[allow(clippy::too_many_arguments)]
async fn record_entity_revision(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    project_id: &str,
    entity_type: &str,
    entity_id: &str,
    approval_status: &str,
    note: &str,
    snapshot: &Value,
    now: &str,
) -> ManjuResult<()> {
    let next_rev: i64 = sqlx::query_scalar(
        "SELECT COALESCE(MAX(revision_no), 0) + 1 FROM entity_revisions
         WHERE entity_type = ? AND entity_id = ?",
    )
    .bind(entity_type)
    .bind(entity_id)
    .fetch_one(&mut **tx)
    .await?;

    sqlx::query(
        "INSERT INTO entity_revisions (
            id, project_id, entity_type, entity_id, revision_no, snapshot_json,
            approval_status, revision_note, created_at
         ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(Uuid::new_v4().to_string())
    .bind(project_id)
    .bind(entity_type)
    .bind(entity_id)
    .bind(next_rev)
    .bind(snapshot.to_string())
    .bind(approval_status)
    .bind(note)
    .bind(now)
    .execute(&mut **tx)
    .await?;
    Ok(())
}
