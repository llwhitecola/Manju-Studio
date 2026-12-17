use chrono::Utc;
use serde_json::{Value, json};
use sqlx::Row;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::error::{ManjuError, ManjuResult};
use crate::providers::{AiRequest, AiTaskType, ChatMessage};
use crate::service::ManjuCore;
use crate::visual_bible::revisions::insert_visual_revision;
use crate::visual_bible::types::{
    BodyDetails, CharacterVisualProfileDto, ColorSwatch, EyeFeatures, FacialFeatures, HairFeatures,
    OtherVisualTraits, UpsertCharacterVisualProfileInput, VisualAttributeEvidence,
    VisualColorPalette,
};

fn visual_extraction_schema() -> Value {
    json!({
        "type": "object",
        "required": ["visual_description", "fixed_traits"],
        "properties": {
            "apparent_age": { "type": "string" },
            "gender_expression": { "type": "string" },
            "height": { "type": "string" },
            "body_type": { "type": "string" },
            "body_proportions": { "type": "string" },
            "temperament": { "type": "string" },
            "silhouette": { "type": "string" },
            "face_shape": { "type": "string" },
            "skin_tone": { "type": "string" },
            "eye_shape": { "type": "string" },
            "pupil_color": { "type": "string" },
            "hair_style": { "type": "string" },
            "hair_color": { "type": "string" },
            "hair_length": { "type": "string" },
            "scars_or_marks": { "type": "string" },
            "primary_color_name": { "type": "string" },
            "visual_style": { "type": "string" },
            "visual_description": { "type": "string" },
            "fixed_traits": { "type": "array", "items": { "type": "string" } },
            "variable_traits": { "type": "array", "items": { "type": "string" } },
            "suggested_looks": {
                "type": "array",
                "items": {
                    "type": "object",
                    "required": ["look_name"],
                    "properties": {
                        "look_name": { "type": "string" },
                        "look_type": { "type": "string" },
                        "outfit": { "type": "string" },
                        "age_stage": { "type": "string" }
                    }
                }
            },
            "evidence": {
                "type": "array",
                "items": {
                    "type": "object",
                    "required": ["field", "value", "source"],
                    "properties": {
                        "field": { "type": "string" },
                        "value": { "type": "string" },
                        "source": { "type": "string", "enum": ["novel_explicit", "ai_inferred"] },
                        "quote": { "type": "string" }
                    }
                }
            }
        }
    })
}

fn jstr(v: &Value, key: &str) -> String {
    v.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or_default()
        .to_string()
}

fn jstr_vec(v: &Value, key: &str) -> Vec<String> {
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

impl ManjuCore {
    /// AI 文本辅助提取人物视觉信息（纯文字，绝不发送或生成图片）。
    /// - 严格复用现有 AI Provider、任务路由与隐私策略；
    /// - 若该人物视觉档案已锁定或已确认（approved/modified），绝不覆盖已确认字段，
    ///   仅将 AI 提取建议记录至 `character_visual_revisions` 供人工核对。
    pub async fn extract_character_visual_with_ai(
        &self,
        project_id: &str,
        character_id: &str,
    ) -> ManjuResult<CharacterVisualProfileDto> {
        let pool = self.get_project_pool_for_id(project_id).await?;
        let char_row = sqlx::query(
            "SELECT id, name, gender, age, identity, description, appearance, personality, growth_arc
             FROM characters WHERE id = ? AND project_id = ?",
        )
        .bind(character_id)
        .bind(project_id)
        .fetch_optional(&pool)
        .await?
        .ok_or_else(|| ManjuError::NotFound(format!("人物 {character_id} 不存在")))?;

        let char_name: String = char_row.try_get("name")?;
        let gender: String = char_row
            .try_get::<Option<String>, _>("gender")?
            .unwrap_or_default();
        let age: String = char_row
            .try_get::<Option<String>, _>("age")?
            .unwrap_or_default();
        let identity: String = char_row
            .try_get::<Option<String>, _>("identity")?
            .unwrap_or_default();
        let description: String = char_row.try_get("description")?;
        let appearance: String = char_row.try_get("appearance")?;
        let personality: String = char_row.try_get("personality")?;
        let growth_arc: String = char_row.try_get("growth_arc")?;

        let evidence_quotes: Vec<String> = sqlx::query_scalar(
            "SELECT quote FROM evidence_links
             WHERE project_id = ? AND target_type = 'character' AND target_id = ?
             ORDER BY is_verified DESC, created_at ASC LIMIT 12",
        )
        .bind(project_id)
        .bind(character_id)
        .fetch_all(&pool)
        .await?;

        let (profile_cfg, provider) = self
            .resolve_provider_for_task(AiTaskType::CharacterExtraction)
            .await?;
        crate::security::enforce_privacy_policy(
            self.get_privacy_mode().await?,
            &profile_cfg.base_url,
        )?;

        let system = r#"你是专业的漫剧人物视觉设定整理助手。请仅根据下方提供的人物文学档案与原著摘录，严格输出一个合法 JSON 对象（不要输出额外说明或思考过程）。
规则：
1. 原著明确提及的外貌信息在 evidence 中标记 source="novel_explicit" 并附原文 quote；合理推测项标记 source="ai_inferred"，严禁将推测当作原著事实。
2. 未提及的字段请留空字符串 ""，不要编造。
3. 严格使用以下字段名：
{
  "apparent_age": "外观年龄",
  "gender_expression": "性别表现",
  "height": "身高",
  "body_type": "体型",
  "body_proportions": "身材比例",
  "temperament": "整体气质",
  "silhouette": "轮廓特征",
  "face_shape": "脸型",
  "skin_tone": "肤色",
  "eye_shape": "眼型",
  "pupil_color": "瞳孔颜色",
  "hair_style": "发型",
  "hair_color": "发色",
  "hair_length": "发长",
  "scars_or_marks": "面部或身体特殊标志/伤疤",
  "primary_color_name": "代表主色名称",
  "visual_style": "建议视觉风格定位",
  "visual_description": "完整客观的中文视觉描述（必填）",
  "fixed_traits": ["固定视觉特征1", "固定视觉特征2"],
  "variable_traits": ["可变服装或阶段特征"],
  "suggested_looks": [{"look_name": "造型名", "look_type": "daily", "outfit": "服装", "age_stage": "时期"}],
  "evidence": [{"field": "hair_color", "value": "黑发", "source": "novel_explicit", "quote": "原文摘录"}]
}"#;

        let user = format!(
            "人物姓名：{char_name}\n性别：{gender}\n原著年龄：{age}\n身份：{identity}\n性格：{personality}\n原著外貌描述：{appearance}\n综合简介：{description}\n成长轨迹：{growth_arc}\n原著证据摘录：\n{}",
            if evidence_quotes.is_empty() {
                "（暂无原文证据摘录）".to_string()
            } else {
                evidence_quotes
                    .iter()
                    .map(|q| format!("- {q}"))
                    .collect::<Vec<_>>()
                    .join("\n")
            }
        );

        let resp = provider
            .generate(
                AiRequest {
                    model: profile_cfg.model_name.clone(),
                    messages: vec![
                        ChatMessage {
                            role: "system".to_string(),
                            content: system.to_string(),
                        },
                        ChatMessage {
                            role: "user".to_string(),
                            content: user,
                        },
                    ],
                    temperature: Some(profile_cfg.temperature as f32),
                    max_output_tokens: Some(profile_cfg.max_output_tokens as u32),
                    json_schema: Some(visual_extraction_schema()),
                    stream: false,
                },
                CancellationToken::new(),
                None,
            )
            .await?;

        let now = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
        let _ = sqlx::query(
            "INSERT INTO ai_runs (
                id, project_id, job_id, task_type, provider_id, model_id, model_snapshot_json,
                input_tokens, output_tokens, duration_ms, status, raw_output_path, created_at
             ) VALUES (?, ?, NULL, 'character_visual_extraction', ?, ?, ?, ?, ?, ?, 'completed', NULL, ?)",
        )
        .bind(Uuid::new_v4().to_string())
        .bind(project_id)
        .bind(&profile_cfg.id)
        .bind(&profile_cfg.model_name)
        .bind(json!({ "model": profile_cfg.model_name }).to_string())
        .bind(resp.usage.input_tokens as i64)
        .bind(resp.usage.output_tokens as i64)
        .bind(resp.duration_ms as i64)
        .bind(&now)
        .execute(&pool)
        .await;

        let val = resp.parsed_json.unwrap_or_else(|| json!({}));

        let evidence: Vec<VisualAttributeEvidence> = val
            .get("evidence")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .map(|e| {
                        let src = jstr(e, "source");
                        let norm_src = if src == "novel_explicit" {
                            "novel_explicit"
                        } else {
                            "ai_inferred"
                        };
                        VisualAttributeEvidence {
                            field: jstr(e, "field"),
                            value: jstr(e, "value"),
                            source: norm_src.to_string(),
                            chapter_number: None,
                            quote: jstr(e, "quote"),
                            confidence: if norm_src == "novel_explicit" {
                                0.9
                            } else {
                                0.6
                            },
                            approval_status: "pending".to_string(),
                        }
                    })
                    .filter(|e| !e.field.is_empty() && !e.value.is_empty())
                    .collect()
            })
            .unwrap_or_default();

        // Check existing profile lock / approval protection
        if let Some(existing) = self
            .get_character_visual_profile(project_id, character_id)
            .await?
            && (existing.is_locked
                || existing.approval_status == "approved"
                || existing.approval_status == "modified")
        {
            let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
            insert_visual_revision(
                &mut tx,
                project_id,
                character_id,
                None,
                &val,
                "ai_extract",
                "AI 重新提取视觉建议（因档案已锁定/已确认，未覆盖现有设定）",
                "conflict",
                &now,
            )
            .await?;
            if !existing.is_locked {
                sqlx::query(
                    "UPDATE character_visual_profiles SET approval_status = 'conflict', updated_at = ?
                     WHERE project_id = ? AND character_id = ?",
                )
                .bind(&now)
                .bind(project_id)
                .bind(character_id)
                .execute(&mut *tx)
                .await?;
            }
            tx.commit().await?;
            return self
                .get_character_visual_profile(project_id, character_id)
                .await?
                .ok_or_else(|| ManjuError::NotFound("人物视觉档案不存在".to_string()));
        }

        let input = UpsertCharacterVisualProfileInput {
            project_id: project_id.to_string(),
            character_id: character_id.to_string(),
            apparent_age: jstr(&val, "apparent_age"),
            gender_expression: jstr(&val, "gender_expression"),
            height: jstr(&val, "height"),
            body_type: jstr(&val, "body_type"),
            body_proportions: jstr(&val, "body_proportions"),
            temperament: jstr(&val, "temperament"),
            silhouette: jstr(&val, "silhouette"),
            face_shape: jstr(&val, "face_shape"),
            facial_features: FacialFeatures {
                special_marks: jstr(&val, "scars_or_marks"),
                ..Default::default()
            },
            eyes: EyeFeatures {
                shape: jstr(&val, "eye_shape"),
                pupil_color: jstr(&val, "pupil_color"),
                ..Default::default()
            },
            hair: HairFeatures {
                style: jstr(&val, "hair_style"),
                color: jstr(&val, "hair_color"),
                length: jstr(&val, "hair_length"),
                ..Default::default()
            },
            body_details: BodyDetails {
                scars: jstr(&val, "scars_or_marks"),
                ..Default::default()
            },
            skin_tone: jstr(&val, "skin_tone"),
            distinctive_features: jstr_vec(&val, "fixed_traits"),
            color_palette: VisualColorPalette {
                primary: ColorSwatch {
                    name: jstr(&val, "primary_color_name"),
                    hex: String::new(),
                },
                ..Default::default()
            },
            fixed_traits: jstr_vec(&val, "fixed_traits"),
            variable_traits: jstr_vec(&val, "variable_traits"),
            other_traits: OtherVisualTraits::default(),
            visual_style: jstr(&val, "visual_style"),
            visual_description: jstr(&val, "visual_description"),
            positive_prompt: String::new(),
            negative_prompt: String::new(),
            evidence,
            change_reason: Some(format!(
                "AI 视觉信息提取（模型：{}，待人工审核）",
                profile_cfg.model_name
            )),
        };

        let saved = self.upsert_character_visual_profile(input).await?;
        // Ensure newly AI-extracted profile stays 'pending' (never auto-approved)
        if saved.approval_status != "pending" {
            return self
                .approve_character_visual_profile(project_id, character_id, "pending")
                .await;
        }
        Ok(saved)
    }
}
