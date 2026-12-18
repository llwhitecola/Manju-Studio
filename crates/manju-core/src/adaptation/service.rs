use std::collections::HashMap;
use std::sync::Arc;

use chrono::Utc;
use serde_json::{Value, json};
use sqlx::{Row, SqlitePool};
use tokio_util::sync::CancellationToken;
use tracing::info;
use uuid::Uuid;

use crate::adaptation::schemas::{
    adaptation_plan_schema, build_adaptation_plan_messages, build_episode_outlines_messages,
    episode_outlines_schema,
};
use crate::adaptation::types::{
    AdaptationChangeDto, AdaptationPlanDto, EpisodeBeatDto, EpisodeOutlineDto,
    GenerateAdaptationPlanInput, GenerateEpisodesInput, SeasonDto, UpdateAdaptationPlanInput,
    UpsertEpisodeOutlineInput, UpsertSeasonInput,
};
use crate::analysis::types::ApprovalStatus;
use crate::error::{ManjuError, ManjuResult};
use crate::providers::{AiProvider, AiRequest, AiTaskType, ChatMessage};
use crate::service::ManjuCore;

impl ManjuCore {
    pub async fn generate_adaptation_plan(
        &self,
        input: GenerateAdaptationPlanInput,
    ) -> ManjuResult<AdaptationPlanDto> {
        let mode = match input.adaptation_mode.as_str() {
            "faithful" | "balanced" | "creative" => input.adaptation_mode.as_str(),
            other => {
                return Err(ManjuError::Validation(format!("不支持的改编模式: {other}")));
            }
        };
        if !(1..=500).contains(&input.target_episode_count) {
            return Err(ManjuError::Validation(
                "目标集数需在 1～500 之间".to_string(),
            ));
        }
        if !(60..=180).contains(&input.target_episode_duration) {
            return Err(ManjuError::Validation(
                "单集目标时长需在 60～180 秒之间".to_string(),
            ));
        }

        let pool = self.get_project_pool_for_id(&input.project_id).await?;
        let (profile, provider) = self
            .resolve_provider_for_task(AiTaskType::AdaptationOutline)
            .await?;

        let (bible_digest, book_digest, chapters_digest, chap_num_to_id) =
            gather_adaptation_context(&pool, &input.project_id).await?;

        let mode_label = match mode {
            "faithful" => "高度还原原著",
            "balanced" => "保留主线，合理删减",
            _ => "较大幅度影视化改编",
        };
        let pacing = input.pacing.as_deref().unwrap_or("中快节奏");
        let instructions = format!(
            "{} {}",
            input
                .subplot_ratio
                .as_deref()
                .map(|r| format!("主支线比例：{r}。"))
                .unwrap_or_default(),
            input.user_instructions.as_deref().unwrap_or("无额外要求")
        );

        let messages = build_adaptation_plan_messages(
            mode_label,
            input.target_episode_count,
            input.target_episode_duration,
            pacing,
            &bible_digest,
            &book_digest,
            &chapters_digest,
            instructions.trim(),
        );

        let parsed = call_structured_json(
            &provider,
            &profile.model_name,
            messages,
            adaptation_plan_schema(),
            profile.temperature as f32,
            profile.max_output_tokens as u32,
        )
        .await?;

        let plan_id = Uuid::new_v4().to_string();
        let now = now_utc_iso();
        let next_rev: i64 = sqlx::query_scalar(
            "SELECT COALESCE(MAX(revision), 0) + 1 FROM adaptation_plans WHERE project_id = ?",
        )
        .bind(&input.project_id)
        .fetch_one(&pool)
        .await?;

        let title = json_str(&parsed, "title", "漫剧改编总纲");
        let summary = json_str(&parsed, "summary", "");
        let theme = json_str(&parsed, "theme", "");
        let main_conflict = json_str(&parsed, "main_conflict", "");
        let protagonist_goal = json_str(&parsed, "protagonist_goal", "");
        let main_antagonist = json_str(&parsed, "main_antagonist", "");
        let main_storyline = json_str(&parsed, "main_storyline", "");
        let subplot_plan = json_str(&parsed, "subplot_plan", "");
        let turning_points = parsed
            .get("turning_points")
            .cloned()
            .unwrap_or_else(|| json!([]));
        let climax_design = json_str(&parsed, "climax_design", "");
        let ending_plan = json_str(&parsed, "ending_plan", "");

        let mut tx = pool.begin().await?;
        sqlx::query(
            "INSERT INTO adaptation_plans (
                id, project_id, title, adaptation_mode, summary, theme, main_conflict,
                protagonist_goal, main_antagonist, main_storyline, subplot_plan,
                turning_points_json, climax_design, ending_plan, revision, approval_status,
                created_at, updated_at
             ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 'pending', ?, ?)",
        )
        .bind(&plan_id)
        .bind(&input.project_id)
        .bind(&title)
        .bind(mode)
        .bind(&summary)
        .bind(&theme)
        .bind(&main_conflict)
        .bind(&protagonist_goal)
        .bind(&main_antagonist)
        .bind(&main_storyline)
        .bind(&subplot_plan)
        .bind(turning_points.to_string())
        .bind(&climax_design)
        .bind(&ending_plan)
        .bind(next_rev)
        .bind(&now)
        .bind(&now)
        .execute(&mut *tx)
        .await?;

        // Save adaptation changes with mapped source_chapter_ids
        if let Some(changes) = parsed.get("changes").and_then(Value::as_array) {
            for ch in changes {
                let ctype = match json_str(ch, "change_type", "keep").as_str() {
                    "keep" | "adjust" | "merge" | "remove" => json_str(ch, "change_type", "keep"),
                    _ => "adjust".to_string(),
                };
                let desc = json_str(ch, "description", "");
                if desc.is_empty() {
                    continue;
                }
                let rationale = json_str(ch, "rationale", "");
                let mapped_ids: Vec<String> = ch
                    .get("source_chapters")
                    .and_then(Value::as_array)
                    .map(|arr| {
                        arr.iter()
                            .filter_map(Value::as_i64)
                            .filter_map(|num| chap_num_to_id.get(&num).cloned())
                            .collect()
                    })
                    .unwrap_or_default();

                sqlx::query(
                    "INSERT INTO adaptation_changes (
                        id, project_id, adaptation_plan_id, change_type, description, rationale,
                        source_chapter_ids_json, approval_status, created_at, updated_at
                     ) VALUES (?, ?, ?, ?, ?, ?, ?, 'pending', ?, ?)",
                )
                .bind(Uuid::new_v4().to_string())
                .bind(&input.project_id)
                .bind(&plan_id)
                .bind(&ctype)
                .bind(&desc)
                .bind(&rationale)
                .bind(serde_json::to_string(&mapped_ids).unwrap_or_else(|_| "[]".to_string()))
                .bind(&now)
                .bind(&now)
                .execute(&mut *tx)
                .await?;
            }
        }

        // Save seasons
        if let Some(seasons) = parsed.get("seasons").and_then(Value::as_array) {
            for (idx, s) in seasons.iter().enumerate() {
                let snum = s
                    .get("season_number")
                    .and_then(Value::as_i64)
                    .unwrap_or((idx + 1) as i64);
                let stitle = json_str(s, "title", &format!("第 {snum} 季"));
                let ep_cnt = s
                    .get("episode_count")
                    .and_then(Value::as_i64)
                    .unwrap_or(input.target_episode_count)
                    .max(1);

                sqlx::query(
                    "INSERT INTO seasons (
                        id, project_id, adaptation_plan_id, season_number, title, synopsis,
                        core_conflict, episode_count, climax, ending_hook, bridge_to_next,
                        approval_status, created_at, updated_at
                     ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 'pending', ?, ?)",
                )
                .bind(Uuid::new_v4().to_string())
                .bind(&input.project_id)
                .bind(&plan_id)
                .bind(snum)
                .bind(&stitle)
                .bind(json_str(s, "synopsis", ""))
                .bind(json_str(s, "core_conflict", ""))
                .bind(ep_cnt)
                .bind(json_str(s, "climax", ""))
                .bind(json_str(s, "ending_hook", ""))
                .bind(json_str(s, "bridge_to_next", ""))
                .bind(&now)
                .bind(&now)
                .execute(&mut *tx)
                .await?;
            }
        }

        tx.commit().await?;
        info!(project_id = %input.project_id, plan_id = %plan_id, revision = next_rev, "Generated adaptation plan");

        self.list_adaptation_plans(&input.project_id)
            .await?
            .into_iter()
            .find(|p| p.id == plan_id)
            .ok_or_else(|| ManjuError::NotFound("读取新生成的改编总纲失败".to_string()))
    }

    pub async fn list_adaptation_plans(
        &self,
        project_id: &str,
    ) -> ManjuResult<Vec<AdaptationPlanDto>> {
        let pool = self.get_project_pool_for_id(project_id).await?;
        let rows = sqlx::query(
            "SELECT id, project_id, title, adaptation_mode, summary, theme, main_conflict,
                    protagonist_goal, main_antagonist, main_storyline, subplot_plan,
                    turning_points_json, climax_design, ending_plan, revision, approval_status,
                    updated_at
             FROM adaptation_plans
             WHERE project_id = ?
             ORDER BY revision DESC",
        )
        .bind(project_id)
        .fetch_all(&pool)
        .await?;

        let mut list = Vec::with_capacity(rows.len());
        for r in rows {
            let pid: String = r.try_get("id")?;
            let change_rows = sqlx::query(
                "SELECT id, adaptation_plan_id, change_type, description, rationale,
                        source_chapter_ids_json, approval_status, updated_at
                 FROM adaptation_changes WHERE adaptation_plan_id = ? ORDER BY created_at ASC",
            )
            .bind(&pid)
            .fetch_all(&pool)
            .await?;

            let mut changes = Vec::with_capacity(change_rows.len());
            for cr in change_rows {
                let ids_raw: String = cr.try_get("source_chapter_ids_json")?;
                let source_chapter_ids: Vec<String> =
                    serde_json::from_str(&ids_raw).unwrap_or_default();
                changes.push(AdaptationChangeDto {
                    id: cr.try_get("id")?,
                    adaptation_plan_id: cr.try_get("adaptation_plan_id")?,
                    change_type: cr.try_get("change_type")?,
                    description: cr.try_get("description")?,
                    rationale: cr.try_get("rationale")?,
                    source_chapter_ids,
                    approval_status: ApprovalStatus::parse(
                        &cr.try_get::<String, _>("approval_status")?,
                    ),
                    updated_at: cr.try_get("updated_at")?,
                });
            }

            list.push(AdaptationPlanDto {
                id: pid,
                project_id: r.try_get("project_id")?,
                title: r.try_get("title")?,
                adaptation_mode: r.try_get("adaptation_mode")?,
                summary: r.try_get("summary")?,
                theme: r.try_get("theme")?,
                main_conflict: r.try_get("main_conflict")?,
                protagonist_goal: r.try_get("protagonist_goal")?,
                main_antagonist: r.try_get("main_antagonist")?,
                main_storyline: r.try_get("main_storyline")?,
                subplot_plan: r.try_get("subplot_plan")?,
                turning_points: serde_json::from_str(
                    &r.try_get::<String, _>("turning_points_json")?,
                )
                .unwrap_or_else(|_| json!([])),
                climax_design: r.try_get("climax_design")?,
                ending_plan: r.try_get("ending_plan")?,
                revision: r.try_get("revision")?,
                approval_status: ApprovalStatus::parse(&r.try_get::<String, _>("approval_status")?),
                changes,
                updated_at: r.try_get("updated_at")?,
            });
        }
        Ok(list)
    }

    pub async fn update_adaptation_plan(
        &self,
        input: UpdateAdaptationPlanInput,
    ) -> ManjuResult<AdaptationPlanDto> {
        let pool = self.get_project_pool_for_id(&input.project_id).await?;
        let now = now_utc_iso();
        let status = input.approval_status.unwrap_or(ApprovalStatus::Modified);

        let res = sqlx::query(
            "UPDATE adaptation_plans
             SET title = ?, summary = ?, theme = ?, main_conflict = ?, protagonist_goal = ?,
                 main_antagonist = ?, main_storyline = ?, subplot_plan = ?, climax_design = ?,
                 ending_plan = ?, approval_status = ?, updated_at = ?
             WHERE id = ?",
        )
        .bind(input.title.trim())
        .bind(&input.summary)
        .bind(&input.theme)
        .bind(&input.main_conflict)
        .bind(&input.protagonist_goal)
        .bind(&input.main_antagonist)
        .bind(&input.main_storyline)
        .bind(&input.subplot_plan)
        .bind(&input.climax_design)
        .bind(&input.ending_plan)
        .bind(status.as_str())
        .bind(&now)
        .bind(&input.id)
        .execute(&pool)
        .await?;

        if res.rows_affected() == 0 {
            return Err(ManjuError::NotFound("改编总纲不存在".to_string()));
        }

        self.list_adaptation_plans(&input.project_id)
            .await?
            .into_iter()
            .find(|p| p.id == input.id)
            .ok_or_else(|| ManjuError::NotFound("读取改编总纲失败".to_string()))
    }

    pub async fn list_seasons(
        &self,
        project_id: &str,
        plan_id: Option<&str>,
    ) -> ManjuResult<Vec<SeasonDto>> {
        let pool = self.get_project_pool_for_id(project_id).await?;
        let rows = if let Some(pid) = plan_id {
            sqlx::query(
                "SELECT id, project_id, adaptation_plan_id, season_number, title, synopsis,
                        core_conflict, episode_count, climax, ending_hook, bridge_to_next,
                        approval_status, updated_at
                 FROM seasons WHERE adaptation_plan_id = ? ORDER BY season_number ASC",
            )
            .bind(pid)
            .fetch_all(&pool)
            .await?
        } else {
            sqlx::query(
                "SELECT id, project_id, adaptation_plan_id, season_number, title, synopsis,
                        core_conflict, episode_count, climax, ending_hook, bridge_to_next,
                        approval_status, updated_at
                 FROM seasons WHERE project_id = ? ORDER BY season_number ASC",
            )
            .bind(project_id)
            .fetch_all(&pool)
            .await?
        };

        rows.into_iter()
            .map(|r| {
                Ok(SeasonDto {
                    id: r.try_get("id")?,
                    project_id: r.try_get("project_id")?,
                    adaptation_plan_id: r.try_get("adaptation_plan_id")?,
                    season_number: r.try_get("season_number")?,
                    title: r.try_get("title")?,
                    synopsis: r.try_get("synopsis")?,
                    core_conflict: r.try_get("core_conflict")?,
                    episode_count: r.try_get("episode_count")?,
                    climax: r.try_get("climax")?,
                    ending_hook: r.try_get("ending_hook")?,
                    bridge_to_next: r.try_get("bridge_to_next")?,
                    approval_status: ApprovalStatus::parse(
                        &r.try_get::<String, _>("approval_status")?,
                    ),
                    updated_at: r.try_get("updated_at")?,
                })
            })
            .collect::<Result<Vec<_>, sqlx::Error>>()
            .map_err(Into::into)
    }

    pub async fn upsert_season(&self, input: UpsertSeasonInput) -> ManjuResult<SeasonDto> {
        let pool = self.get_project_pool_for_id(&input.project_id).await?;
        let now = now_utc_iso();
        let status = input.approval_status.unwrap_or(ApprovalStatus::Modified);

        let id = if let Some(existing) = input.id.as_deref().filter(|s| !s.is_empty()) {
            sqlx::query(
                "UPDATE seasons
                 SET season_number = ?, title = ?, synopsis = ?, core_conflict = ?,
                     episode_count = ?, climax = ?, ending_hook = ?, bridge_to_next = ?,
                     approval_status = ?, updated_at = ?
                 WHERE id = ?",
            )
            .bind(input.season_number)
            .bind(input.title.trim())
            .bind(&input.synopsis)
            .bind(&input.core_conflict)
            .bind(input.episode_count.max(1))
            .bind(&input.climax)
            .bind(&input.ending_hook)
            .bind(&input.bridge_to_next)
            .bind(status.as_str())
            .bind(&now)
            .bind(existing)
            .execute(&pool)
            .await?;
            existing.to_string()
        } else {
            let new_id = Uuid::new_v4().to_string();
            sqlx::query(
                "INSERT INTO seasons (
                    id, project_id, adaptation_plan_id, season_number, title, synopsis,
                    core_conflict, episode_count, climax, ending_hook, bridge_to_next,
                    approval_status, created_at, updated_at
                 ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(&new_id)
            .bind(&input.project_id)
            .bind(&input.adaptation_plan_id)
            .bind(input.season_number)
            .bind(input.title.trim())
            .bind(&input.synopsis)
            .bind(&input.core_conflict)
            .bind(input.episode_count.max(1))
            .bind(&input.climax)
            .bind(&input.ending_hook)
            .bind(&input.bridge_to_next)
            .bind(status.as_str())
            .bind(&now)
            .bind(&now)
            .execute(&pool)
            .await?;
            new_id
        };

        self.list_seasons(&input.project_id, Some(&input.adaptation_plan_id))
            .await?
            .into_iter()
            .find(|s| s.id == id)
            .ok_or_else(|| ManjuError::NotFound("季度读取失败".to_string()))
    }

    pub async fn generate_episode_outlines(
        &self,
        input: GenerateEpisodesInput,
    ) -> ManjuResult<Vec<EpisodeOutlineDto>> {
        if !(1..=200).contains(&input.episode_count) {
            return Err(ManjuError::Validation(
                "生成集数需在 1～200 之间".to_string(),
            ));
        }
        if !(60..=180).contains(&input.target_episode_duration) {
            return Err(ManjuError::Validation(
                "单集时长需在 60～180 秒之间".to_string(),
            ));
        }

        let pool = self.get_project_pool_for_id(&input.project_id).await?;
        let season_row = sqlx::query("SELECT title, synopsis FROM seasons WHERE id = ?")
            .bind(&input.season_id)
            .fetch_optional(&pool)
            .await?
            .ok_or_else(|| ManjuError::NotFound("目标季度不存在".to_string()))?;

        let season_title: String = season_row.try_get("title")?;
        let season_synopsis: String = season_row.try_get("synopsis")?;

        let (profile, provider) = self
            .resolve_provider_for_task(AiTaskType::EpisodeOutline)
            .await?;

        let (bible_digest, _, chapters_digest, chap_num_to_id) =
            gather_adaptation_context(&pool, &input.project_id).await?;

        // Determine starting episode number and previous ending hook for continuity
        let existing_last = sqlx::query(
            "SELECT episode_number, title, ending_hook, next_episode_impact
             FROM episodes WHERE season_id = ? ORDER BY episode_number DESC LIMIT 1",
        )
        .bind(&input.season_id)
        .fetch_optional(&pool)
        .await?;

        let mut next_ep_num: i64 = existing_last
            .as_ref()
            .and_then(|r| r.try_get::<i64, _>("episode_number").ok())
            .unwrap_or(0)
            + 1;
        let mut prev_continuity: Option<String> = existing_last.map(|r| {
            let num: i64 = r.try_get("episode_number").unwrap_or(0);
            let t: String = r.try_get("title").unwrap_or_default();
            let hook: String = r.try_get("ending_hook").unwrap_or_default();
            let impact: String = r.try_get("next_episode_impact").unwrap_or_default();
            format!("前序第 {num} 集《{t}》结尾悬念：{hook}；对下集影响：{impact}")
        });

        // Auto-batch into chunks of <= 8 episodes per AI call to avoid max_tokens truncation
        // while preserving inter-batch continuity and persisting each batch atomically.
        const BATCH_SIZE: i64 = 8;
        let mut remaining = input.episode_count;
        let base_instructions = input.user_instructions.as_deref().unwrap_or("无额外要求");

        while remaining > 0 {
            let batch_count = remaining.min(BATCH_SIZE);
            let start_num = next_ep_num;
            let end_num = start_num + batch_count - 1;
            let batch_instructions = match &prev_continuity {
                Some(prev) => format!(
                    "{base_instructions}\n【本批集数范围】请仅生成第 {start_num}～{end_num} 集（共 {batch_count} 集），必须紧承前情：{prev}"
                ),
                None if input.episode_count > BATCH_SIZE => format!(
                    "{base_instructions}\n【本批集数范围】请仅生成第 {start_num}～{end_num} 集（共 {batch_count} 集），为后续分集留出递进空间。"
                ),
                None => base_instructions.to_string(),
            };

            let messages = build_episode_outlines_messages(
                &season_title,
                &season_synopsis,
                batch_count,
                input.target_episode_duration,
                &bible_digest,
                &chapters_digest,
                &batch_instructions,
            );

            let parsed = call_structured_json(
                &provider,
                &profile.model_name,
                messages,
                episode_outlines_schema(),
                profile.temperature as f32,
                profile.max_output_tokens as u32,
            )
            .await?;

            let eps = parsed
                .get("episodes")
                .and_then(Value::as_array)
                .ok_or_else(|| {
                    ManjuError::ProviderSchema("返回 JSON 缺少 episodes 数组".to_string())
                })?;
            if eps.is_empty() {
                return Err(ManjuError::ProviderSchema(
                    "模型返回的 episodes 数组为空".to_string(),
                ));
            }

            let now = now_utc_iso();
            let mut tx = pool.begin().await?;
            let mut batch_written = 0_i64;

            for ep in eps.iter().take(batch_count as usize) {
                let ep_id = Uuid::new_v4().to_string();
                let ep_num = next_ep_num;
                next_ep_num += 1;
                batch_written += 1;

                let title = json_str(ep, "title", &format!("第 {ep_num} 集"));
                let ending_hook = json_str(ep, "ending_hook", "");
                let next_impact = json_str(ep, "next_episode_impact", "");
                let est_dur = ep
                    .get("estimated_duration")
                    .and_then(Value::as_i64)
                    .unwrap_or(input.target_episode_duration)
                    .clamp(60, 180);

                sqlx::query(
                    "INSERT INTO episodes (
                        id, project_id, season_id, episode_number, title, synopsis, core_conflict,
                        climax, ending_hook, next_episode_impact, estimated_duration, status,
                        created_at, updated_at
                     ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 'draft', ?, ?)",
                )
                .bind(&ep_id)
                .bind(&input.project_id)
                .bind(&input.season_id)
                .bind(ep_num)
                .bind(&title)
                .bind(json_str(ep, "synopsis", ""))
                .bind(json_str(ep, "core_conflict", ""))
                .bind(json_str(ep, "climax", ""))
                .bind(&ending_hook)
                .bind(&next_impact)
                .bind(est_dur)
                .bind(&now)
                .bind(&now)
                .execute(&mut *tx)
                .await?;

                if let Some(beats) = ep.get("beats").and_then(Value::as_array) {
                    for (bidx, beat) in beats.iter().enumerate() {
                        let btype = json_str(beat, "beat_type", "plot");
                        let bdesc = json_str(beat, "description", "");
                        if bdesc.is_empty() {
                            continue;
                        }
                        let src_chap_id = beat
                            .get("source_chapter_number")
                            .and_then(Value::as_i64)
                            .and_then(|n| chap_num_to_id.get(&n).cloned());

                        sqlx::query(
                            "INSERT INTO episode_beats (
                                id, episode_id, beat_number, beat_type, description, source_chapter_id,
                                created_at, updated_at
                             ) VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
                        )
                        .bind(Uuid::new_v4().to_string())
                        .bind(&ep_id)
                        .bind((bidx + 1) as i64)
                        .bind(&btype)
                        .bind(&bdesc)
                        .bind(&src_chap_id)
                        .bind(&now)
                        .bind(&now)
                        .execute(&mut *tx)
                        .await?;
                    }
                }

                prev_continuity = Some(format!(
                    "前序第 {ep_num} 集《{title}》结尾悬念：{ending_hook}；对下集影响：{next_impact}"
                ));
            }

            tx.commit().await?;
            remaining = remaining.saturating_sub(batch_written.max(1));
        }

        self.list_episodes(&input.project_id, &input.season_id)
            .await
    }

    pub async fn list_episodes(
        &self,
        project_id: &str,
        season_id: &str,
    ) -> ManjuResult<Vec<EpisodeOutlineDto>> {
        let pool = self.get_project_pool_for_id(project_id).await?;
        let rows = sqlx::query(
            "SELECT id, project_id, season_id, episode_number, title, synopsis, core_conflict,
                    climax, ending_hook, next_episode_impact, estimated_duration,
                    current_script_version_id, approved_script_version_id, needs_revalidation,
                    status, updated_at
             FROM episodes
             WHERE season_id = ?
             ORDER BY episode_number ASC",
        )
        .bind(season_id)
        .fetch_all(&pool)
        .await?;

        let mut list = Vec::with_capacity(rows.len());
        for r in rows {
            let eid: String = r.try_get("id")?;
            let beat_rows = sqlx::query(
                "SELECT id, episode_id, beat_number, beat_type, description, source_chapter_id
                 FROM episode_beats WHERE episode_id = ? ORDER BY beat_number ASC",
            )
            .bind(&eid)
            .fetch_all(&pool)
            .await?;

            let mut beats = Vec::with_capacity(beat_rows.len());
            for br in beat_rows {
                beats.push(EpisodeBeatDto {
                    id: br.try_get("id")?,
                    episode_id: br.try_get("episode_id")?,
                    beat_number: br.try_get("beat_number")?,
                    beat_type: br.try_get("beat_type")?,
                    description: br.try_get("description")?,
                    source_chapter_id: br.try_get("source_chapter_id")?,
                });
            }

            list.push(EpisodeOutlineDto {
                id: eid,
                project_id: r.try_get("project_id")?,
                season_id: r.try_get("season_id")?,
                episode_number: r.try_get("episode_number")?,
                title: r.try_get("title")?,
                synopsis: r.try_get("synopsis")?,
                core_conflict: r.try_get("core_conflict")?,
                climax: r.try_get("climax")?,
                ending_hook: r.try_get("ending_hook")?,
                next_episode_impact: r.try_get("next_episode_impact")?,
                estimated_duration: r.try_get("estimated_duration")?,
                current_script_version_id: r.try_get("current_script_version_id")?,
                approved_script_version_id: r.try_get("approved_script_version_id")?,
                needs_revalidation: r.try_get::<i64, _>("needs_revalidation")? != 0,
                status: r.try_get("status")?,
                beats,
                updated_at: r.try_get("updated_at")?,
            });
        }
        Ok(list)
    }

    pub async fn upsert_episode(
        &self,
        input: UpsertEpisodeOutlineInput,
    ) -> ManjuResult<EpisodeOutlineDto> {
        let title = input.title.trim();
        if title.is_empty() {
            return Err(ManjuError::Validation("分集标题不能为空".to_string()));
        }
        let pool = self.get_project_pool_for_id(&input.project_id).await?;
        let now = now_utc_iso();
        let status = input.status.as_deref().unwrap_or("draft");

        let id = if let Some(existing) = input.id.as_deref().filter(|s| !s.is_empty()) {
            sqlx::query(
                "UPDATE episodes
                 SET episode_number = ?, title = ?, synopsis = ?, core_conflict = ?, climax = ?,
                     ending_hook = ?, next_episode_impact = ?, estimated_duration = ?, status = ?,
                     updated_at = ?
                 WHERE id = ?",
            )
            .bind(input.episode_number)
            .bind(title)
            .bind(&input.synopsis)
            .bind(&input.core_conflict)
            .bind(&input.climax)
            .bind(&input.ending_hook)
            .bind(&input.next_episode_impact)
            .bind(input.estimated_duration.clamp(30, 300))
            .bind(status)
            .bind(&now)
            .bind(existing)
            .execute(&pool)
            .await?;
            existing.to_string()
        } else {
            let new_id = Uuid::new_v4().to_string();
            sqlx::query(
                "INSERT INTO episodes (
                    id, project_id, season_id, episode_number, title, synopsis, core_conflict,
                    climax, ending_hook, next_episode_impact, estimated_duration, status,
                    created_at, updated_at
                 ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(&new_id)
            .bind(&input.project_id)
            .bind(&input.season_id)
            .bind(input.episode_number)
            .bind(title)
            .bind(&input.synopsis)
            .bind(&input.core_conflict)
            .bind(&input.climax)
            .bind(&input.ending_hook)
            .bind(&input.next_episode_impact)
            .bind(input.estimated_duration.clamp(30, 300))
            .bind(status)
            .bind(&now)
            .bind(&now)
            .execute(&pool)
            .await?;
            new_id
        };

        self.list_episodes(&input.project_id, &input.season_id)
            .await?
            .into_iter()
            .find(|e| e.id == id)
            .ok_or_else(|| ManjuError::NotFound("分集大纲读取失败".to_string()))
    }

    pub async fn reorder_episodes(
        &self,
        project_id: &str,
        season_id: &str,
        ordered_episode_ids: &[String],
    ) -> ManjuResult<Vec<EpisodeOutlineDto>> {
        if ordered_episode_ids.is_empty() {
            return Err(ManjuError::Validation("分集排序列表不能为空".to_string()));
        }
        let pool = self.get_project_pool_for_id(project_id).await?;
        let now = now_utc_iso();
        let mut tx = pool.begin().await?;

        // Two-pass renumbering to avoid UNIQUE(season_id, episode_number) collisions
        for (idx, eid) in ordered_episode_ids.iter().enumerate() {
            sqlx::query("UPDATE episodes SET episode_number = ?, updated_at = ? WHERE id = ? AND season_id = ?")
                .bind(-((idx + 1) as i64))
                .bind(&now)
                .bind(eid)
                .bind(season_id)
                .execute(&mut *tx)
                .await?;
        }
        for (idx, eid) in ordered_episode_ids.iter().enumerate() {
            sqlx::query("UPDATE episodes SET episode_number = ?, updated_at = ? WHERE id = ? AND season_id = ?")
                .bind((idx + 1) as i64)
                .bind(&now)
                .bind(eid)
                .bind(season_id)
                .execute(&mut *tx)
                .await?;
        }

        tx.commit().await?;
        self.list_episodes(project_id, season_id).await
    }
}

async fn gather_adaptation_context(
    pool: &SqlitePool,
    project_id: &str,
) -> ManjuResult<(String, String, String, HashMap<i64, String>)> {
    // Confirmed Story Bible prioritized first
    let char_rows = sqlx::query(
        "SELECT name, identity, personality, goal, approval_status
         FROM characters WHERE project_id = ?
         ORDER BY CASE WHEN approval_status IN ('approved','modified') THEN 0 ELSE 1 END, updated_at DESC
         LIMIT 50",
    )
    .bind(project_id)
    .fetch_all(pool)
    .await?;

    let mut bible = String::new();
    for r in char_rows {
        let name: String = r.try_get("name")?;
        let ident: String = r
            .try_get::<Option<String>, _>("identity")?
            .unwrap_or_default();
        let pers: String = r.try_get("personality")?;
        let st: String = r.try_get("approval_status")?;
        let tag = if st == "approved" || st == "modified" {
            "[已确认]"
        } else {
            "[待审]"
        };
        bible.push_str(&format!("{tag} 人物 {name}：{ident} {pers}\n"));
    }

    let rule_rows = sqlx::query(
        "SELECT title, description, approval_status FROM world_rules WHERE project_id = ?
         ORDER BY CASE WHEN approval_status IN ('approved','modified') THEN 0 ELSE 1 END LIMIT 30",
    )
    .bind(project_id)
    .fetch_all(pool)
    .await?;
    for r in rule_rows {
        let t: String = r.try_get("title")?;
        let d: String = r.try_get("description")?;
        bible.push_str(&format!("世界规则 {t}：{d}\n"));
    }

    let document_id: Option<String> = sqlx::query_scalar(
        "SELECT id FROM source_documents WHERE project_id = ? ORDER BY doc_version DESC LIMIT 1",
    )
    .bind(project_id)
    .fetch_optional(pool)
    .await?;
    let book_row = sqlx::query(
        "SELECT synopsis, core_theme, main_storyline FROM book_analyses WHERE project_id = ? AND document_id = ? ORDER BY analysis_version DESC LIMIT 1",
    )
    .bind(project_id)
    .bind(&document_id)
    .fetch_optional(pool)
    .await?;

    let book_digest = match book_row {
        Some(r) => format!(
            "简介：{}\n主题：{}\n主线：{}",
            r.try_get::<String, _>("synopsis")?,
            r.try_get::<String, _>("core_theme")?,
            r.try_get::<String, _>("main_storyline")?
        ),
        None => "（尚未生成全书总览，参考下方章节摘要）".to_string(),
    };

    let chap_rows = sqlx::query(
        "SELECT c.id, c.chapter_number, c.title,
                (SELECT cs.summary FROM chapter_summaries cs WHERE cs.chapter_id = c.id ORDER BY cs.analysis_version DESC LIMIT 1) AS summary
         FROM chapters c
         WHERE c.is_ignored = 0 AND c.document_id = ?
         ORDER BY c.chapter_number ASC
         LIMIT 200",
    )
    .bind(&document_id)
    .fetch_all(pool)
    .await?;

    let mut chap_num_to_id = HashMap::new();
    let mut chapters_digest = String::new();
    for r in chap_rows {
        let cid: String = r.try_get("id")?;
        let num: i64 = r.try_get("chapter_number")?;
        let title: String = r.try_get("title")?;
        let sum: Option<String> = r.try_get("summary")?;
        chap_num_to_id.insert(num, cid);
        if chapters_digest.chars().count() < 12000 {
            chapters_digest.push_str(&format!(
                "第{num}章《{title}》：{}\n",
                sum.as_deref().unwrap_or("（无摘要）")
            ));
        }
    }

    Ok((bible, book_digest, chapters_digest, chap_num_to_id))
}

async fn call_structured_json(
    provider: &Arc<dyn AiProvider>,
    model: &str,
    mut messages: Vec<ChatMessage>,
    schema: Value,
    temperature: f32,
    max_output_tokens: u32,
) -> ManjuResult<Value> {
    let mut attempt = 0_u32;
    let mut effective_max_tokens = max_output_tokens.max(1024);
    loop {
        let res = provider
            .generate(
                AiRequest {
                    model: model.to_string(),
                    messages: messages.clone(),
                    temperature: Some(temperature),
                    max_output_tokens: Some(effective_max_tokens),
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
                    ManjuError::ProviderSchema("模型未返回可解析的结构化 JSON".to_string())
                });
            }
            Err(ManjuError::ProviderSchema(e)) if attempt < 2 => {
                attempt += 1;
                let is_truncated = e.contains("EOF while parsing")
                    || e.contains("中途截断")
                    || e.contains("不完整");
                if is_truncated {
                    effective_max_tokens = effective_max_tokens.saturating_mul(2).clamp(4096, 8192);
                    messages.push(ChatMessage {
                        role: "user".to_string(),
                        content: "上次输出的 JSON 因篇幅过长被中途截断，未能闭合。请大幅精简每个字段描述（每项 1～2 句话，减少冗余列表项），仅返回一个完整闭合的合法 JSON 对象。".to_string(),
                    });
                } else {
                    messages.push(ChatMessage {
                        role: "user".to_string(),
                        content: format!(
                            "JSON 校验失败（{e}），请仅返回符合字段要求的合法 JSON 对象。"
                        ),
                    });
                }
            }
            Err(e) => return Err(e),
        }
    }
}

fn json_str(v: &Value, key: &str, default: &str) -> String {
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
