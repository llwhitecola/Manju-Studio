use std::collections::HashMap;
use std::sync::Arc;

use chrono::Utc;
use serde_json::{Value, json};
use sqlx::{Row, SqlitePool};
use tokio_util::sync::CancellationToken;
use tracing::info;
use uuid::Uuid;

use crate::error::{ManjuError, ManjuResult};
use crate::providers::{AiProvider, AiRequest, AiTaskType, ChatMessage};
use crate::script::context_builder::build_episode_context_pack;
use crate::script::duration::estimate_script_duration;
use crate::script::types::{
    ActionItem, DialogueItem, GenerateScriptInput, RegenerateSceneInput, SaveScriptDraftInput,
    SceneItem, ScriptContentPayload, ScriptDiffDto, ScriptDiffItem, ScriptVersionDto,
};
use crate::service::ManjuCore;

fn episode_script_schema() -> Value {
    json!({
        "type": "object",
        "required": ["title", "scenes"],
        "properties": {
            "title": { "type": "string" },
            "synopsis": { "type": "string" },
            "ending_hook": { "type": "string" },
            "scenes": {
                "type": "array",
                "minItems": 1,
                "items": {
                    "type": "object",
                    "required": ["location", "time_description", "scene_description"],
                    "properties": {
                        "scene_number": { "type": "integer" },
                        "location": { "type": "string" },
                        "time_description": { "type": "string" },
                        "characters": { "type": "array", "items": { "type": "string" } },
                        "scene_description": { "type": "string" },
                        "actions": {
                            "type": "array",
                            "items": {
                                "type": "object",
                                "required": ["text"],
                                "properties": {
                                    "text": { "type": "string" },
                                    "duration_secs": { "type": "number" }
                                }
                            }
                        },
                        "expressions": { "type": "array", "items": { "type": "string" } },
                        "dialogues": {
                            "type": "array",
                            "items": {
                                "type": "object",
                                "required": ["character", "line"],
                                "properties": {
                                    "character": { "type": "string" },
                                    "line": { "type": "string" },
                                    "emotion": { "type": "string" }
                                }
                            }
                        },
                        "narration": { "type": "array", "items": { "type": "string" } },
                        "inner_monologue": {
                            "type": "array",
                            "items": {
                                "type": "object",
                                "required": ["character", "line"],
                                "properties": {
                                    "character": { "type": "string" },
                                    "line": { "type": "string" },
                                    "emotion": { "type": "string" }
                                }
                            }
                        },
                        "emotion_cues": { "type": "array", "items": { "type": "string" } },
                        "sound_effects": { "type": "array", "items": { "type": "string" } },
                        "transition": { "type": "string" },
                        "transition_secs": { "type": "number" },
                        "pause_secs": { "type": "number" }
                    }
                }
            }
        }
    })
}

fn single_scene_schema() -> Value {
    json!({
        "type": "object",
        "required": ["location", "time_description", "scene_description"],
        "properties": {
            "location": { "type": "string" },
            "time_description": { "type": "string" },
            "characters": { "type": "array", "items": { "type": "string" } },
            "scene_description": { "type": "string" },
            "actions": { "type": "array" },
            "expressions": { "type": "array", "items": { "type": "string" } },
            "dialogues": { "type": "array" },
            "narration": { "type": "array", "items": { "type": "string" } },
            "inner_monologue": { "type": "array" },
            "emotion_cues": { "type": "array", "items": { "type": "string" } },
            "sound_effects": { "type": "array", "items": { "type": "string" } },
            "transition": { "type": "string" },
            "transition_secs": { "type": "number" },
            "pause_secs": { "type": "number" }
        }
    })
}

pub(crate) const DEFAULT_SCRIPT_VERSION_SQL: &str =
    "SELECT COALESCE(approved_script_version_id, (
        SELECT id FROM script_versions WHERE episode_id = episodes.id ORDER BY version_number DESC LIMIT 1
    )) FROM episodes WHERE id = ?";

impl ManjuCore {
    pub async fn generate_episode_script(
        &self,
        input: GenerateScriptInput,
    ) -> ManjuResult<ScriptVersionDto> {
        let pool = self.get_project_pool_for_id(&input.project_id).await?;
        let (profile, provider) = self
            .resolve_provider_for_task(AiTaskType::EpisodeScript)
            .await?;

        let ctx = build_episode_context_pack(
            &pool,
            &input.project_id,
            &input.episode_id,
            profile.context_length as usize,
            input.user_instructions.as_deref(),
        )
        .await?;

        let messages = vec![
            ChatMessage {
                role: "system".to_string(),
                content: ctx.system_prompt.clone(),
            },
            ChatMessage {
                role: "user".to_string(),
                content: ctx.user_prompt.clone(),
            },
        ];

        let parsed = invoke_script_json(
            &provider,
            &profile.model_name,
            messages,
            episode_script_schema(),
            profile.temperature as f32,
            profile.max_output_tokens as u32,
        )
        .await?;

        let mut payload = parse_script_payload(&parsed)?;
        let report = estimate_script_duration(&mut payload.scenes, input.chars_per_minute);

        let version_id = insert_new_script_version(
            &pool,
            &input.episode_id,
            &payload,
            report.total_secs,
            Some(&ctx.user_prompt),
            Some(&profile.id),
            Some(&profile.model_name),
            Some("AI 全集生成"),
        )
        .await?;

        info!(
            episode_id = %input.episode_id,
            version_id = %version_id,
            duration = report.total_secs,
            "Generated new script version"
        );

        self.get_script_version(&input.project_id, &version_id, input.chars_per_minute)
            .await
    }

    pub async fn regenerate_single_scene(
        &self,
        input: RegenerateSceneInput,
    ) -> ManjuResult<ScriptVersionDto> {
        let pool = self.get_project_pool_for_id(&input.project_id).await?;
        let base = self
            .get_script_version(&input.project_id, &input.base_version_id, None)
            .await?;

        let target_idx = base
            .content
            .scenes
            .iter()
            .position(|s| s.scene_number == input.scene_number)
            .ok_or_else(|| ManjuError::NotFound(format!("未找到场景 #{}", input.scene_number)))?;

        let (profile, provider) = self
            .resolve_provider_for_task(AiTaskType::EpisodeScript)
            .await?;

        let ctx = build_episode_context_pack(
            &pool,
            &input.project_id,
            &input.episode_id,
            profile.context_length as usize,
            input.user_instructions.as_deref(),
        )
        .await?;

        let old_scene_json =
            serde_json::to_string_pretty(&base.content.scenes[target_idx]).unwrap_or_default();

        let messages = vec![
            ChatMessage {
                role: "system".to_string(),
                content: "你是 AI 漫剧编剧。请重写指定的单个场景，严格以单个场景 JSON 对象输出，保持与上下文人物和设定一致。".to_string(),
            },
            ChatMessage {
                role: "user".to_string(),
                content: format!(
                    "{}\n\n【需要重写的原场景 #{}】\n{}\n\n【重写指令】\n{}",
                    ctx.user_prompt,
                    input.scene_number,
                    old_scene_json,
                    input.user_instructions.as_deref().unwrap_or("增强画面表现力与对白张力")
                ),
            },
        ];

        let parsed = invoke_script_json(
            &provider,
            &profile.model_name,
            messages,
            single_scene_schema(),
            profile.temperature as f32,
            profile.max_output_tokens as u32,
        )
        .await?;

        let new_scene = parse_single_scene(&parsed, input.scene_number);
        let mut next_payload = base.content.clone();
        next_payload.scenes[target_idx] = new_scene;
        let report = estimate_script_duration(&mut next_payload.scenes, None);

        // Always create a NEW version so base_version is NEVER overwritten!
        let new_version_id = insert_new_script_version(
            &pool,
            &input.episode_id,
            &next_payload,
            report.total_secs,
            None,
            Some(&profile.id),
            Some(&profile.model_name),
            Some(&format!(
                "单场景 #{} 重写（基于 v{}）",
                input.scene_number, base.version_number
            )),
        )
        .await?;

        self.get_script_version(&input.project_id, &new_version_id, None)
            .await
    }

    pub async fn save_script_draft(
        &self,
        mut input: SaveScriptDraftInput,
    ) -> ManjuResult<ScriptVersionDto> {
        let pool = self.get_project_pool_for_id(&input.project_id).await?;
        // Validate any characterRefs (character_id must exist; look_id must belong to that character)
        for scene in &input.content.scenes {
            for cref in &scene.character_refs {
                let char_ok: bool = sqlx::query_scalar(
                    "SELECT EXISTS(SELECT 1 FROM characters WHERE id = ? AND project_id = ?)",
                )
                .bind(&cref.character_id)
                .bind(&input.project_id)
                .fetch_one(&pool)
                .await?;
                if !char_ok {
                    return Err(ManjuError::Validation(format!(
                        "场景 {} 关联的人物 ID {} 不存在",
                        scene.scene_number, cref.character_id
                    )));
                }
                if let Some(lid) = cref
                    .look_id
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    let look_ok: bool = sqlx::query_scalar(
                        "SELECT EXISTS(SELECT 1 FROM character_visual_looks WHERE id = ? AND project_id = ? AND character_id = ?)",
                    )
                    .bind(lid)
                    .bind(&input.project_id)
                    .bind(&cref.character_id)
                    .fetch_one(&pool)
                    .await?;
                    if !look_ok {
                        return Err(ManjuError::Validation(format!(
                            "场景 {} 为「{}」指定的造型 ID {} 不存在或不属于该人物",
                            scene.scene_number, cref.character_name, lid
                        )));
                    }
                }
            }
        }

        // Renumber scenes 1..=N sequentially
        for (idx, s) in input.content.scenes.iter_mut().enumerate() {
            s.scene_number = (idx + 1) as i64;
        }
        let report = estimate_script_duration(&mut input.content.scenes, input.chars_per_minute);

        // If version_id is provided AND not yet approved, update in place; otherwise fork a new version!
        let can_update_in_place = if let Some(vid) = input.version_id.as_deref() {
            let is_approved: Option<i64> =
                sqlx::query_scalar(
                    "SELECT is_approved OR EXISTS (
                        SELECT 1 FROM continuity_snapshots WHERE script_version_id = script_versions.id
                    ) FROM script_versions WHERE id = ?",
                )
                    .bind(vid)
                    .fetch_optional(&pool)
                    .await?;
            is_approved == Some(0)
        } else {
            false
        };

        let saved_version_id = if can_update_in_place {
            let vid = input.version_id.as_deref().unwrap().to_string();
            let now = now_utc_iso();
            let content_json = serde_json::to_string(&input.content)
                .map_err(|e| ManjuError::Internal(e.to_string()))?;

            let mut tx = pool.begin().await?;
            let upd = sqlx::query(
                "UPDATE script_versions
                 SET content_json = ?, estimated_duration = ?, revision_note = COALESCE(?, revision_note), updated_at = ?
                 WHERE id = ? AND episode_id = ? AND is_approved = 0 AND NOT EXISTS (
                     SELECT 1 FROM continuity_snapshots WHERE script_version_id = script_versions.id
                 )",
            )
            .bind(&content_json)
            .bind(report.total_secs)
            .bind(&input.revision_note)
            .bind(&now)
            .bind(&vid)
            .bind(&input.episode_id)
            .execute(&mut *tx)
            .await?;

            if upd.rows_affected() == 0 {
                return Err(ManjuError::Conflict(
                    "该剧本版本已批准定稿或不属于当前分集，禁止原地覆盖".to_string(),
                ));
            }

            sqlx::query("DELETE FROM scenes WHERE script_version_id = ?")
                .bind(&vid)
                .execute(&mut *tx)
                .await?;
            insert_scenes_rows(
                &mut tx,
                &input.episode_id,
                &vid,
                &input.content.scenes,
                &now,
            )
            .await?;

            sqlx::query("UPDATE episodes SET estimated_duration = ?, updated_at = ?,
                needs_revalidation = CASE WHEN approved_script_version_id IS NULL
                    AND reviewed_script_version_id = ? THEN 1 ELSE needs_revalidation END WHERE id = ?")
                .bind(report.total_secs)
                .bind(&now)
                .bind(&vid)
                .bind(&input.episode_id)
                .execute(&mut *tx)
                .await?;

            tx.commit().await?;
            vid
        } else {
            insert_new_script_version(
                &pool,
                &input.episode_id,
                &input.content,
                report.total_secs,
                None,
                None,
                None,
                Some(input.revision_note.as_deref().unwrap_or("人工编辑分支")),
            )
            .await?
        };

        // Mark downstream episodes in the same season as needing revalidation!
        mark_downstream_episodes_revalidation(&pool, &input.episode_id).await?;

        self.get_script_version(&input.project_id, &saved_version_id, input.chars_per_minute)
            .await
    }

    pub async fn approve_script_version(
        &self,
        project_id: &str,
        episode_id: &str,
        version_id: &str,
    ) -> ManjuResult<ScriptVersionDto> {
        let pool = self.get_project_pool_for_id(project_id).await?;
        let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
        let ver = read_script_version(&mut *tx, version_id, None).await?;
        if ver.episode_id != episode_id {
            return Err(ManjuError::Validation(
                "指定剧本版本不属于当前分集，无法批准定稿".to_string(),
            ));
        }
        let now = now_utc_iso();

        // Build continuity snapshot from approved script scenes
        let mut appearing_chars: Vec<String> = ver
            .content
            .scenes
            .iter()
            .flat_map(|s| s.characters.iter().cloned())
            .collect();
        appearing_chars.sort();
        appearing_chars.dedup();

        let char_states = json!({
            "presentCharacters": appearing_chars,
            "lastLocation": ver.content.scenes.last().map(|s| s.location.clone()).unwrap_or_default(),
        });
        let open_threads = json!([ver.content.ending_hook.clone()]);

        sqlx::query("UPDATE script_versions SET is_approved = 0 WHERE episode_id = ?")
            .bind(episode_id)
            .execute(&mut *tx)
            .await?;
        sqlx::query("UPDATE script_versions SET is_approved = 1, updated_at = ? WHERE id = ?")
            .bind(&now)
            .bind(version_id)
            .execute(&mut *tx)
            .await?;
        sqlx::query(
            "UPDATE episodes
             SET approved_script_version_id = ?, current_script_version_id = ?,
                 estimated_duration = ?, status = 'approved', updated_at = ?,
                 needs_revalidation = CASE WHEN reviewed_script_version_id IS NOT NULL
                                                AND reviewed_script_version_id != ? THEN 1 ELSE needs_revalidation END
             WHERE id = ?",
        )
        .bind(version_id)
        .bind(version_id)
        .bind(ver.duration_report.total_secs)
        .bind(&now)
        .bind(version_id)
        .bind(episode_id)
        .execute(&mut *tx)
        .await?;

        sqlx::query(
            "INSERT INTO continuity_snapshots (
                id, project_id, episode_id, script_version_id, character_states_json,
                knowledge_json, open_threads_json, prop_states_json, created_at
             ) VALUES (?, ?, ?, ?, ?, '{}', ?, '{}', ?)",
        )
        .bind(Uuid::new_v4().to_string())
        .bind(project_id)
        .bind(episode_id)
        .bind(version_id)
        .bind(char_states.to_string())
        .bind(open_threads.to_string())
        .bind(&now)
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;

        // Modifying/approving episode N invalidates continuity of episodes > N
        mark_downstream_episodes_revalidation(&pool, episode_id).await?;

        self.get_script_version(project_id, version_id, None).await
    }

    pub async fn list_script_versions(
        &self,
        project_id: &str,
        episode_id: &str,
    ) -> ManjuResult<Vec<ScriptVersionDto>> {
        let pool = self.get_project_pool_for_id(project_id).await?;
        let ids: Vec<String> = sqlx::query_scalar(
            "SELECT id FROM script_versions WHERE episode_id = ? ORDER BY version_number DESC",
        )
        .bind(episode_id)
        .fetch_all(&pool)
        .await?;

        let mut list = Vec::with_capacity(ids.len());
        for id in ids {
            list.push(self.get_script_version(project_id, &id, None).await?);
        }
        Ok(list)
    }

    pub async fn get_script_version(
        &self,
        project_id: &str,
        version_id: &str,
        chars_per_minute: Option<f64>,
    ) -> ManjuResult<ScriptVersionDto> {
        let pool = self.get_project_pool_for_id(project_id).await?;
        read_script_version(&pool, version_id, chars_per_minute).await
    }

    pub async fn diff_script_versions(
        &self,
        project_id: &str,
        version_a_id: &str,
        version_b_id: &str,
    ) -> ManjuResult<ScriptDiffDto> {
        let a = self
            .get_script_version(project_id, version_a_id, None)
            .await?;
        let b = self
            .get_script_version(project_id, version_b_id, None)
            .await?;

        let map_a: HashMap<i64, &SceneItem> = a
            .content
            .scenes
            .iter()
            .map(|s| (s.scene_number, s))
            .collect();
        let map_b: HashMap<i64, &SceneItem> = b
            .content
            .scenes
            .iter()
            .map(|s| (s.scene_number, s))
            .collect();

        let max_scene = a.content.scenes.len().max(b.content.scenes.len()) as i64;

        let mut items = Vec::new();
        for sn in 1..=max_scene {
            match (map_a.get(&sn), map_b.get(&sn)) {
                (Some(sa), Some(sb)) => {
                    let sum_a = format!(
                        "{} | {} | {} 句对白",
                        sa.location,
                        sa.scene_description,
                        sa.dialogues.len()
                    );
                    let sum_b = format!(
                        "{} | {} | {} 句对白",
                        sb.location,
                        sb.scene_description,
                        sb.dialogues.len()
                    );
                    let json_a = serde_json::to_value(sa).ok();
                    let json_b = serde_json::to_value(sb).ok();
                    let status = if json_a.is_some() && json_a == json_b {
                        "unchanged"
                    } else {
                        "modified"
                    };
                    items.push(ScriptDiffItem {
                        scene_number: sn,
                        status: status.to_string(),
                        summary_a: sum_a,
                        summary_b: sum_b,
                    });
                }
                (Some(sa), None) => items.push(ScriptDiffItem {
                    scene_number: sn,
                    status: "removed".to_string(),
                    summary_a: format!("{} | {}", sa.location, sa.scene_description),
                    summary_b: String::new(),
                }),
                (None, Some(sb)) => items.push(ScriptDiffItem {
                    scene_number: sn,
                    status: "added".to_string(),
                    summary_a: String::new(),
                    summary_b: format!("{} | {}", sb.location, sb.scene_description),
                }),
                (None, None) => {}
            }
        }

        Ok(ScriptDiffDto {
            version_a: a.version_number,
            version_b: b.version_number,
            duration_delta_secs: b.duration_report.total_secs - a.duration_report.total_secs,
            items,
        })
    }
}

async fn read_script_version<'a>(
    executor: impl sqlx::SqliteExecutor<'a>,
    version_id: &str,
    chars_per_minute: Option<f64>,
) -> ManjuResult<ScriptVersionDto> {
    let row = sqlx::query(
        "SELECT id, episode_id, version_number, content_json, provider_id, model_id,
                    revision_note, is_approved, created_at, updated_at
             FROM script_versions WHERE id = ?",
    )
    .bind(version_id)
    .fetch_optional(executor)
    .await?
    .ok_or_else(|| ManjuError::NotFound(format!("剧本版本 {version_id} 不存在")))?;

    let raw_json: String = row.try_get("content_json")?;
    let mut content: ScriptContentPayload = serde_json::from_str(&raw_json)
        .map_err(|e| ManjuError::Database(format!("剧本版本 JSON 损坏: {e}")))?;
    let report = estimate_script_duration(&mut content.scenes, chars_per_minute);

    Ok(ScriptVersionDto {
        id: row.try_get("id")?,
        episode_id: row.try_get("episode_id")?,
        version_number: row.try_get("version_number")?,
        content,
        duration_report: report,
        provider_id: row.try_get("provider_id")?,
        model_id: row.try_get("model_id")?,
        revision_note: row.try_get("revision_note")?,
        is_approved: row.try_get::<i64, _>("is_approved")? != 0,
        created_at: row.try_get("created_at")?,
        updated_at: row.try_get("updated_at")?,
    })
}

#[allow(clippy::too_many_arguments)]
async fn insert_new_script_version(
    pool: &SqlitePool,
    episode_id: &str,
    payload: &ScriptContentPayload,
    estimated_duration: i64,
    generation_prompt: Option<&str>,
    provider_id: Option<&str>,
    model_id: Option<&str>,
    revision_note: Option<&str>,
) -> ManjuResult<String> {
    let version_id = Uuid::new_v4().to_string();
    let now = now_utc_iso();
    let content_json =
        serde_json::to_string(payload).map_err(|e| ManjuError::Internal(e.to_string()))?;

    let mut tx = pool.begin().await?;
    let next_ver: i64 = sqlx::query_scalar(
        "SELECT COALESCE(MAX(version_number), 0) + 1 FROM script_versions WHERE episode_id = ?",
    )
    .bind(episode_id)
    .fetch_one(&mut *tx)
    .await?;

    sqlx::query(
        "INSERT INTO script_versions (
            id, episode_id, version_number, content_json, generation_prompt, provider_id,
            model_id, estimated_duration, revision_note, is_approved, created_at, updated_at
         ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, 0, ?, ?)",
    )
    .bind(&version_id)
    .bind(episode_id)
    .bind(next_ver)
    .bind(&content_json)
    .bind(generation_prompt)
    .bind(provider_id)
    .bind(model_id)
    .bind(estimated_duration)
    .bind(revision_note)
    .bind(&now)
    .bind(&now)
    .execute(&mut *tx)
    .await?;

    insert_scenes_rows(&mut tx, episode_id, &version_id, &payload.scenes, &now).await?;

    sqlx::query(
        "UPDATE episodes SET current_script_version_id = ?, estimated_duration = ?, updated_at = ?,
            needs_revalidation = CASE WHEN approved_script_version_id IS NULL
                AND reviewed_script_version_id IS NOT NULL THEN 1 ELSE needs_revalidation END WHERE id = ?",
    )
    .bind(&version_id)
    .bind(estimated_duration)
    .bind(&now)
    .bind(episode_id)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok(version_id)
}

async fn insert_scenes_rows(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    episode_id: &str,
    script_version_id: &str,
    scenes: &[SceneItem],
    now: &str,
) -> ManjuResult<()> {
    for scene in scenes {
        let chars_json =
            serde_json::to_string(&scene.characters).unwrap_or_else(|_| "[]".to_string());
        let scene_json = serde_json::to_string(scene).unwrap_or_else(|_| "{}".to_string());
        sqlx::query(
            "INSERT INTO scenes (
                id, episode_id, script_version_id, scene_number, location, time_description,
                scene_description, characters_json, estimated_duration, content_json,
                created_at, updated_at
             ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(Uuid::new_v4().to_string())
        .bind(episode_id)
        .bind(script_version_id)
        .bind(scene.scene_number)
        .bind(&scene.location)
        .bind(&scene.time_description)
        .bind(&scene.scene_description)
        .bind(&chars_json)
        .bind(scene.estimated_duration_secs)
        .bind(&scene_json)
        .bind(now)
        .bind(now)
        .execute(&mut **tx)
        .await?;
    }
    Ok(())
}

async fn mark_downstream_episodes_revalidation(
    pool: &SqlitePool,
    episode_id: &str,
) -> ManjuResult<()> {
    let row = sqlx::query("SELECT season_id, episode_number FROM episodes WHERE id = ?")
        .bind(episode_id)
        .fetch_optional(pool)
        .await?;
    if let Some(r) = row {
        let season_id: String = r.try_get("season_id")?;
        let ep_num: i64 = r.try_get("episode_number")?;
        let now = now_utc_iso();
        sqlx::query(
            "UPDATE episodes SET needs_revalidation = 1, updated_at = ?
             WHERE season_id = ? AND episode_number > ?",
        )
        .bind(&now)
        .bind(&season_id)
        .bind(ep_num)
        .execute(pool)
        .await?;
    }
    Ok(())
}

async fn invoke_script_json(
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
                    ManjuError::ProviderSchema("模型未返回结构化剧本 JSON".to_string())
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
                        content: "上次输出的剧本 JSON 因超长被中途截断，未能闭合。请精简场景描写与冗余字段，确保输出完整、正确闭合的合法 JSON 对象。".to_string(),
                    });
                } else {
                    messages.push(ChatMessage {
                        role: "user".to_string(),
                        content: format!(
                            "剧本 JSON 校验未通过（{e}），请仅输出修正后的合法 JSON 对象。"
                        ),
                    });
                }
            }
            Err(e) => return Err(e),
        }
    }
}

fn parse_script_payload(val: &Value) -> ManjuResult<ScriptContentPayload> {
    let title = str_field(val, "title", "未命名分集");
    let synopsis = str_field(val, "synopsis", "");
    let ending_hook = str_field(val, "ending_hook", "");
    let arr = val
        .get("scenes")
        .and_then(Value::as_array)
        .ok_or_else(|| ManjuError::ProviderSchema("剧本缺少 scenes 数组".to_string()))?;

    let mut scenes = Vec::with_capacity(arr.len());
    for (idx, s) in arr.iter().enumerate() {
        scenes.push(parse_single_scene(s, (idx + 1) as i64));
    }

    Ok(ScriptContentPayload {
        title,
        synopsis,
        ending_hook,
        scenes,
    })
}

fn parse_single_scene(v: &Value, default_num: i64) -> SceneItem {
    let actions = v
        .get("actions")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|a| {
                    if let Some(s) = a.as_str() {
                        Some(ActionItem {
                            text: s.to_string(),
                            duration_secs: 2.5,
                        })
                    } else {
                        let text = str_field(a, "text", "");
                        if text.is_empty() {
                            None
                        } else {
                            Some(ActionItem {
                                text,
                                duration_secs: a
                                    .get("duration_secs")
                                    .or_else(|| a.get("durationSecs"))
                                    .and_then(Value::as_f64)
                                    .unwrap_or(2.5),
                            })
                        }
                    }
                })
                .collect()
        })
        .unwrap_or_default();

    let parse_dialogues = |key: &str| -> Vec<DialogueItem> {
        v.get(key)
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(|d| {
                        let character = str_field(d, "character", "");
                        let line = str_field(d, "line", "");
                        if line.is_empty() {
                            None
                        } else {
                            Some(DialogueItem {
                                character,
                                line,
                                emotion: str_field(d, "emotion", ""),
                            })
                        }
                    })
                    .collect()
            })
            .unwrap_or_default()
    };

    SceneItem {
        scene_number: default_num,
        location: str_field(v, "location", "未指定地点"),
        time_description: str_field(v, "time_description", "日"),
        characters: str_array(v, "characters"),
        character_refs: Vec::new(),
        scene_description: str_field(v, "scene_description", ""),
        actions,
        expressions: str_array(v, "expressions"),
        dialogues: parse_dialogues("dialogues"),
        narration: str_array(v, "narration"),
        inner_monologue: parse_dialogues("inner_monologue"),
        emotion_cues: str_array(v, "emotion_cues"),
        sound_effects: str_array(v, "sound_effects"),
        transition: str_field(v, "transition", "切至"),
        transition_secs: v
            .get("transition_secs")
            .and_then(Value::as_f64)
            .unwrap_or(1.0),
        pause_secs: v.get("pause_secs").and_then(Value::as_f64).unwrap_or(1.5),
        estimated_duration_secs: 0,
    }
}

fn str_field(v: &Value, key: &str, default: &str) -> String {
    v.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(default)
        .to_string()
}

fn str_array(v: &Value, key: &str) -> Vec<String> {
    v.get(key)
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToString::to_string)
                .collect()
        })
        .unwrap_or_default()
}

fn now_utc_iso() -> String {
    Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}
