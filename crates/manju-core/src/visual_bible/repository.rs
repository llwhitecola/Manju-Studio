use std::collections::HashMap;

use chrono::Utc;
use serde_json::json;
use sqlx::Row;
use uuid::Uuid;

use crate::error::{ManjuError, ManjuResult};
use crate::service::ManjuCore;
use crate::visual_bible::revisions::insert_visual_revision;
use crate::visual_bible::types::{
    CharacterVisualLookDto, CharacterVisualOverviewItem, CharacterVisualProfileDto,
    UpsertCharacterVisualLookInput, UpsertCharacterVisualProfileInput, VisualLockedSections,
};
use crate::visual_bible::validation::{
    compose_visual_prompt_text, compute_completion_percent, detect_look_range_overlaps,
    validate_approval_status, validate_color_palette, validate_hex_color, validate_range,
};

fn now_utc_iso() -> String {
    Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

impl ManjuCore {
    pub async fn list_character_visual_profiles(
        &self,
        project_id: &str,
    ) -> ManjuResult<Vec<CharacterVisualOverviewItem>> {
        let pool = self.get_project_pool_for_id(project_id).await?;

        let char_rows = sqlx::query(
            "SELECT c.id, c.name, c.gender, c.age, c.identity, c.first_chapter_id, c.last_chapter_id,
                    c.updated_at AS char_updated_at,
                    fc.chapter_number AS first_chapter_number
             FROM characters c
             LEFT JOIN chapters fc ON fc.id = c.first_chapter_id
             WHERE c.project_id = ? AND c.approval_status != 'rejected'
             ORDER BY COALESCE(fc.chapter_number, 999999) ASC, c.created_at ASC",
        )
        .bind(project_id)
        .fetch_all(&pool)
        .await?;

        let alias_rows = sqlx::query("SELECT character_id, alias FROM character_aliases")
            .fetch_all(&pool)
            .await?;
        let mut alias_map: HashMap<String, Vec<String>> = HashMap::new();
        for r in alias_rows {
            let cid: String = r.try_get("character_id")?;
            let al: String = r.try_get("alias")?;
            alias_map.entry(cid).or_default().push(al);
        }

        let look_rows = sqlx::query(
            "SELECT character_id, id, look_name, is_default
             FROM character_visual_looks
             WHERE project_id = ?
             ORDER BY is_default DESC, sort_order ASC, created_at ASC",
        )
        .bind(project_id)
        .fetch_all(&pool)
        .await?;
        let mut look_count_map: HashMap<String, i64> = HashMap::new();
        let mut default_look_map: HashMap<String, (String, String)> = HashMap::new();
        for r in look_rows {
            let cid: String = r.try_get("character_id")?;
            let lid: String = r.try_get("id")?;
            let lname: String = r.try_get("look_name")?;
            *look_count_map.entry(cid.clone()).or_insert(0) += 1;
            default_look_map.entry(cid).or_insert((lid, lname));
        }

        let asset_rows = sqlx::query(
            "SELECT character_id, id, asset_type, relative_path
             FROM character_visual_assets
             WHERE project_id = ?
             ORDER BY CASE asset_type WHEN 'portrait' THEN 0 WHEN 'face_reference' THEN 1 ELSE 2 END, sort_order ASC",
        )
        .bind(project_id)
        .fetch_all(&pool)
        .await?;
        let mut asset_count_map: HashMap<String, i64> = HashMap::new();
        let mut portrait_map: HashMap<String, (String, String)> = HashMap::new();
        for r in asset_rows {
            let cid: String = r.try_get("character_id")?;
            let aid: String = r.try_get("id")?;
            let rel: String = r.try_get("relative_path")?;
            *asset_count_map.entry(cid.clone()).or_insert(0) += 1;
            portrait_map.entry(cid).or_insert((aid, rel));
        }

        let mut list = Vec::with_capacity(char_rows.len());
        for r in char_rows {
            let cid: String = r.try_get("id")?;
            let profile_opt = self.get_character_visual_profile(project_id, &cid).await?;
            let (
                has_visual_profile,
                apparent_age,
                visual_status,
                completion_percent,
                is_locked,
                updated_at,
            ) = match profile_opt {
                Some(p) => {
                    let pct = compute_completion_percent(&p);
                    let st = if p.approval_status == "pending" && pct < 40 {
                        "incomplete".to_string()
                    } else {
                        p.approval_status
                    };
                    (true, p.apparent_age, st, pct, p.is_locked, p.updated_at)
                }
                None => (
                    false,
                    String::new(),
                    "not_created".to_string(),
                    0,
                    false,
                    r.try_get::<String, _>("char_updated_at")?,
                ),
            };

            let (default_look_id, default_look_name) = default_look_map
                .get(&cid)
                .map(|(i, n)| (Some(i.clone()), Some(n.clone())))
                .unwrap_or((None, None));
            let (portrait_asset_id, portrait_relative_path) = portrait_map
                .get(&cid)
                .map(|(i, p)| (Some(i.clone()), Some(p.clone())))
                .unwrap_or((None, None));

            list.push(CharacterVisualOverviewItem {
                character_id: cid.clone(),
                name: r.try_get("name")?,
                aliases: alias_map.remove(&cid).unwrap_or_default(),
                gender: r.try_get("gender")?,
                age: r.try_get("age")?,
                identity: r.try_get("identity")?,
                first_chapter_id: r.try_get("first_chapter_id")?,
                first_chapter_number: r.try_get("first_chapter_number")?,
                last_chapter_id: r.try_get("last_chapter_id")?,
                has_visual_profile,
                apparent_age,
                default_look_id,
                default_look_name,
                portrait_asset_id,
                portrait_relative_path,
                look_count: look_count_map.get(&cid).copied().unwrap_or(0),
                asset_count: asset_count_map.get(&cid).copied().unwrap_or(0),
                visual_status,
                completion_percent,
                is_locked,
                updated_at,
            });
        }

        Ok(list)
    }

    pub async fn get_character_visual_profile(
        &self,
        project_id: &str,
        character_id: &str,
    ) -> ManjuResult<Option<CharacterVisualProfileDto>> {
        let pool = self.get_project_pool_for_id(project_id).await?;
        let row = sqlx::query(
            "SELECT p.id, p.project_id, p.character_id,
                    c.name AS character_name, c.gender, c.age AS original_age, c.identity,
                    c.appearance AS original_appearance,
                    fc.chapter_number AS first_chapter_number,
                    lc.chapter_number AS last_chapter_number,
                    p.apparent_age, p.gender_expression, p.height, p.body_type, p.body_proportions,
                    p.temperament, p.silhouette, p.face_shape, p.facial_features_json, p.eyes_json,
                    p.hair_json, p.body_details_json, p.skin_tone, p.distinctive_features_json,
                    p.color_palette_json, p.fixed_traits_json, p.variable_traits_json,
                    p.other_traits_json, p.visual_style, p.visual_description, p.positive_prompt,
                    p.negative_prompt, p.evidence_json, p.locked_sections_json, p.approval_status,
                    p.is_locked, p.version, p.created_at, p.updated_at
             FROM character_visual_profiles p
             JOIN characters c ON c.id = p.character_id
             LEFT JOIN chapters fc ON fc.id = c.first_chapter_id
             LEFT JOIN chapters lc ON lc.id = c.last_chapter_id
             WHERE p.project_id = ? AND p.character_id = ?",
        )
        .bind(project_id)
        .bind(character_id)
        .fetch_optional(&pool)
        .await?;

        let Some(r) = row else {
            return Ok(None);
        };

        let aliases: Vec<String> =
            sqlx::query_scalar("SELECT alias FROM character_aliases WHERE character_id = ?")
                .bind(character_id)
                .fetch_all(&pool)
                .await?;

        Ok(Some(CharacterVisualProfileDto {
            id: r.try_get("id")?,
            project_id: r.try_get("project_id")?,
            character_id: r.try_get("character_id")?,
            character_name: r.try_get("character_name")?,
            aliases,
            gender: r.try_get("gender")?,
            original_age: r.try_get("original_age")?,
            identity: r.try_get("identity")?,
            original_appearance: r.try_get("original_appearance")?,
            first_chapter_number: r.try_get("first_chapter_number")?,
            last_chapter_number: r.try_get("last_chapter_number")?,
            apparent_age: r.try_get("apparent_age")?,
            gender_expression: r.try_get("gender_expression")?,
            height: r.try_get("height")?,
            body_type: r.try_get("body_type")?,
            body_proportions: r.try_get("body_proportions")?,
            temperament: r.try_get("temperament")?,
            silhouette: r.try_get("silhouette")?,
            face_shape: r.try_get("face_shape")?,
            facial_features: serde_json::from_str(&r.try_get::<String, _>("facial_features_json")?)
                .unwrap_or_default(),
            eyes: serde_json::from_str(&r.try_get::<String, _>("eyes_json")?).unwrap_or_default(),
            hair: serde_json::from_str(&r.try_get::<String, _>("hair_json")?).unwrap_or_default(),
            body_details: serde_json::from_str(&r.try_get::<String, _>("body_details_json")?)
                .unwrap_or_default(),
            skin_tone: r.try_get("skin_tone")?,
            distinctive_features: serde_json::from_str(
                &r.try_get::<String, _>("distinctive_features_json")?,
            )
            .unwrap_or_default(),
            color_palette: serde_json::from_str(&r.try_get::<String, _>("color_palette_json")?)
                .unwrap_or_default(),
            fixed_traits: serde_json::from_str(&r.try_get::<String, _>("fixed_traits_json")?)
                .unwrap_or_default(),
            variable_traits: serde_json::from_str(&r.try_get::<String, _>("variable_traits_json")?)
                .unwrap_or_default(),
            other_traits: serde_json::from_str(&r.try_get::<String, _>("other_traits_json")?)
                .unwrap_or_default(),
            visual_style: r.try_get("visual_style")?,
            visual_description: r.try_get("visual_description")?,
            positive_prompt: r.try_get("positive_prompt")?,
            negative_prompt: r.try_get("negative_prompt")?,
            evidence: serde_json::from_str(&r.try_get::<String, _>("evidence_json")?)
                .unwrap_or_default(),
            locked_sections: serde_json::from_str(&r.try_get::<String, _>("locked_sections_json")?)
                .unwrap_or_default(),
            approval_status: r.try_get("approval_status")?,
            is_locked: r.try_get::<i64, _>("is_locked")? != 0,
            version: r.try_get("version")?,
            created_at: r.try_get("created_at")?,
            updated_at: r.try_get("updated_at")?,
        }))
    }

    pub async fn upsert_character_visual_profile(
        &self,
        input: UpsertCharacterVisualProfileInput,
    ) -> ManjuResult<CharacterVisualProfileDto> {
        validate_color_palette(&input.color_palette)?;
        validate_hex_color(&input.eyes.pupil_hex, "瞳孔色")?;
        validate_hex_color(&input.hair.color_hex, "发色")?;

        let pool = self.get_project_pool_for_id(&input.project_id).await?;
        let now = now_utc_iso();
        let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;

        let char_exists: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM characters WHERE id = ? AND project_id = ?)",
        )
        .bind(&input.character_id)
        .bind(&input.project_id)
        .fetch_one(&mut *tx)
        .await?;
        if !char_exists {
            return Err(ManjuError::NotFound(format!(
                "人物 {} 不存在或不属于当前项目",
                input.character_id
            )));
        }

        let existing: Option<(String, i64)> = sqlx::query_as(
            "SELECT id, is_locked FROM character_visual_profiles
             WHERE project_id = ? AND character_id = ?",
        )
        .bind(&input.project_id)
        .bind(&input.character_id)
        .fetch_optional(&mut *tx)
        .await?;

        if let Some((_, is_locked)) = &existing
            && *is_locked != 0
        {
            return Err(ManjuError::Conflict(
                "该人物基础视觉档案已锁定，请先解锁后再修改".to_string(),
            ));
        }

        let facial_json = serde_json::to_string(&input.facial_features)
            .map_err(|e| ManjuError::Internal(e.to_string()))?;
        let eyes_json =
            serde_json::to_string(&input.eyes).map_err(|e| ManjuError::Internal(e.to_string()))?;
        let hair_json =
            serde_json::to_string(&input.hair).map_err(|e| ManjuError::Internal(e.to_string()))?;
        let body_details_json = serde_json::to_string(&input.body_details)
            .map_err(|e| ManjuError::Internal(e.to_string()))?;
        let distinctive_json = serde_json::to_string(&input.distinctive_features)
            .map_err(|e| ManjuError::Internal(e.to_string()))?;
        let palette_json = serde_json::to_string(&input.color_palette)
            .map_err(|e| ManjuError::Internal(e.to_string()))?;
        let fixed_json = serde_json::to_string(&input.fixed_traits)
            .map_err(|e| ManjuError::Internal(e.to_string()))?;
        let variable_json = serde_json::to_string(&input.variable_traits)
            .map_err(|e| ManjuError::Internal(e.to_string()))?;
        let other_json = serde_json::to_string(&input.other_traits)
            .map_err(|e| ManjuError::Internal(e.to_string()))?;
        let evidence_json = serde_json::to_string(&input.evidence)
            .map_err(|e| ManjuError::Internal(e.to_string()))?;

        let approval_status = if existing.is_some() {
            "modified"
        } else {
            "pending"
        };

        if let Some((profile_id, _)) = existing {
            sqlx::query(
                "UPDATE character_visual_profiles
                 SET apparent_age = ?, gender_expression = ?, height = ?, body_type = ?,
                     body_proportions = ?, temperament = ?, silhouette = ?, face_shape = ?,
                     facial_features_json = ?, eyes_json = ?, hair_json = ?, body_details_json = ?,
                     skin_tone = ?, distinctive_features_json = ?, color_palette_json = ?,
                     fixed_traits_json = ?, variable_traits_json = ?, other_traits_json = ?,
                     visual_style = ?, visual_description = ?, positive_prompt = ?, negative_prompt = ?,
                     evidence_json = ?, approval_status = ?, version = version + 1, updated_at = ?
                 WHERE id = ?",
            )
            .bind(input.apparent_age.trim())
            .bind(input.gender_expression.trim())
            .bind(input.height.trim())
            .bind(input.body_type.trim())
            .bind(input.body_proportions.trim())
            .bind(input.temperament.trim())
            .bind(input.silhouette.trim())
            .bind(input.face_shape.trim())
            .bind(&facial_json)
            .bind(&eyes_json)
            .bind(&hair_json)
            .bind(&body_details_json)
            .bind(input.skin_tone.trim())
            .bind(&distinctive_json)
            .bind(&palette_json)
            .bind(&fixed_json)
            .bind(&variable_json)
            .bind(&other_json)
            .bind(input.visual_style.trim())
            .bind(input.visual_description.trim())
            .bind(input.positive_prompt.trim())
            .bind(input.negative_prompt.trim())
            .bind(&evidence_json)
            .bind(approval_status)
            .bind(&now)
            .bind(&profile_id)
            .execute(&mut *tx)
            .await?;
        } else {
            sqlx::query(
                "INSERT INTO character_visual_profiles (
                    id, project_id, character_id, apparent_age, gender_expression, height,
                    body_type, body_proportions, temperament, silhouette, face_shape,
                    facial_features_json, eyes_json, hair_json, body_details_json, skin_tone,
                    distinctive_features_json, color_palette_json, fixed_traits_json,
                    variable_traits_json, other_traits_json, visual_style, visual_description,
                    positive_prompt, negative_prompt, evidence_json, locked_sections_json,
                    approval_status, is_locked, version, created_at, updated_at
                 ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, '{}', 'pending', 0, 1, ?, ?)",
            )
            .bind(Uuid::new_v4().to_string())
            .bind(&input.project_id)
            .bind(&input.character_id)
            .bind(input.apparent_age.trim())
            .bind(input.gender_expression.trim())
            .bind(input.height.trim())
            .bind(input.body_type.trim())
            .bind(input.body_proportions.trim())
            .bind(input.temperament.trim())
            .bind(input.silhouette.trim())
            .bind(input.face_shape.trim())
            .bind(&facial_json)
            .bind(&eyes_json)
            .bind(&hair_json)
            .bind(&body_details_json)
            .bind(input.skin_tone.trim())
            .bind(&distinctive_json)
            .bind(&palette_json)
            .bind(&fixed_json)
            .bind(&variable_json)
            .bind(&other_json)
            .bind(input.visual_style.trim())
            .bind(input.visual_description.trim())
            .bind(input.positive_prompt.trim())
            .bind(input.negative_prompt.trim())
            .bind(&evidence_json)
            .bind(&now)
            .bind(&now)
            .execute(&mut *tx)
            .await?;
        }

        let snapshot = serde_json::to_value(&input).unwrap_or_else(|_| json!({}));
        insert_visual_revision(
            &mut tx,
            &input.project_id,
            &input.character_id,
            None,
            &snapshot,
            "user",
            input
                .change_reason
                .as_deref()
                .unwrap_or("人工编辑人物基础视觉档案"),
            approval_status,
            &now,
        )
        .await?;

        tx.commit().await?;
        self.get_character_visual_profile(&input.project_id, &input.character_id)
            .await?
            .ok_or_else(|| ManjuError::Internal("保存后未能读取人物视觉档案".to_string()))
    }

    pub async fn delete_character_visual_profile(
        &self,
        project_id: &str,
        character_id: &str,
    ) -> ManjuResult<()> {
        let pool = self.get_project_pool_for_id(project_id).await?;
        let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;

        let locked: Option<i64> = sqlx::query_scalar(
            "SELECT is_locked FROM character_visual_profiles WHERE project_id = ? AND character_id = ?",
        )
        .bind(project_id)
        .bind(character_id)
        .fetch_optional(&mut *tx)
        .await?;
        let Some(is_locked) = locked else {
            return Err(ManjuError::NotFound("人物视觉档案不存在".to_string()));
        };
        if is_locked != 0 {
            return Err(ManjuError::Conflict(
                "人物视觉档案已锁定，请先解锁后再删除".to_string(),
            ));
        }

        let look_count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM character_visual_looks WHERE project_id = ? AND character_id = ?",
        )
        .bind(project_id)
        .bind(character_id)
        .fetch_one(&mut *tx)
        .await?;
        let asset_count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM character_visual_assets WHERE project_id = ? AND character_id = ?",
        )
        .bind(project_id)
        .bind(character_id)
        .fetch_one(&mut *tx)
        .await?;
        if look_count > 0 || asset_count > 0 {
            return Err(ManjuError::Conflict(format!(
                "该人物仍关联 {look_count} 套造型与 {asset_count} 张参考图片，请先解除或删除后再删除视觉档案"
            )));
        }

        sqlx::query(
            "DELETE FROM character_visual_profiles WHERE project_id = ? AND character_id = ?",
        )
        .bind(project_id)
        .bind(character_id)
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;
        Ok(())
    }

    pub async fn approve_character_visual_profile(
        &self,
        project_id: &str,
        character_id: &str,
        status: &str,
    ) -> ManjuResult<CharacterVisualProfileDto> {
        validate_approval_status(status)?;
        let pool = self.get_project_pool_for_id(project_id).await?;
        let now = now_utc_iso();
        let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
        let res = sqlx::query(
            "UPDATE character_visual_profiles SET approval_status = ?, updated_at = ?
             WHERE project_id = ? AND character_id = ?",
        )
        .bind(status)
        .bind(&now)
        .bind(project_id)
        .bind(character_id)
        .execute(&mut *tx)
        .await?;
        if res.rows_affected() == 0 {
            return Err(ManjuError::NotFound(
                "人物尚未建立视觉档案，无法更新审核状态".to_string(),
            ));
        }
        insert_visual_revision(
            &mut tx,
            project_id,
            character_id,
            None,
            &json!({ "approvalStatus": status }),
            "user",
            &format!("更新视觉档案审核状态为 {status}"),
            status,
            &now,
        )
        .await?;
        tx.commit().await?;
        self.get_character_visual_profile(project_id, character_id)
            .await?
            .ok_or_else(|| ManjuError::NotFound("人物视觉档案不存在".to_string()))
    }

    pub async fn set_character_visual_profile_lock(
        &self,
        project_id: &str,
        character_id: &str,
        locked: bool,
        sections: Option<VisualLockedSections>,
    ) -> ManjuResult<CharacterVisualProfileDto> {
        let pool = self.get_project_pool_for_id(project_id).await?;
        let now = now_utc_iso();
        let sections_val = sections.unwrap_or(VisualLockedSections {
            base: locked,
            face: locked,
            hair: locked,
            body: locked,
            colors: locked,
        });
        let sections_json = serde_json::to_string(&sections_val)
            .map_err(|e| ManjuError::Internal(e.to_string()))?;

        let res = sqlx::query(
            "UPDATE character_visual_profiles
             SET is_locked = ?, locked_sections_json = ?, updated_at = ?
             WHERE project_id = ? AND character_id = ?",
        )
        .bind(if locked { 1_i64 } else { 0_i64 })
        .bind(&sections_json)
        .bind(&now)
        .bind(project_id)
        .bind(character_id)
        .execute(&pool)
        .await?;
        if res.rows_affected() == 0 {
            return Err(ManjuError::NotFound("人物视觉档案不存在".to_string()));
        }
        self.get_character_visual_profile(project_id, character_id)
            .await?
            .ok_or_else(|| ManjuError::NotFound("人物视觉档案不存在".to_string()))
    }

    pub async fn list_character_visual_looks(
        &self,
        project_id: &str,
        character_id: &str,
    ) -> ManjuResult<Vec<CharacterVisualLookDto>> {
        let pool = self.get_project_pool_for_id(project_id).await?;
        let rows = sqlx::query(
            "SELECT id, project_id, character_id, look_name, look_type, age_stage,
                    chapter_start, chapter_end, episode_start, episode_end, story_stage,
                    outfit, hairstyle, accessories_json, footwear, body_condition,
                    color_palette_json, visual_description, positive_prompt, negative_prompt,
                    is_default, sort_order, approval_status, is_locked, version,
                    created_at, updated_at
             FROM character_visual_looks
             WHERE project_id = ? AND character_id = ?
             ORDER BY is_default DESC, sort_order ASC, created_at ASC",
        )
        .bind(project_id)
        .bind(character_id)
        .fetch_all(&pool)
        .await?;

        let mut list = Vec::with_capacity(rows.len());
        for r in rows {
            list.push(CharacterVisualLookDto {
                id: r.try_get("id")?,
                project_id: r.try_get("project_id")?,
                character_id: r.try_get("character_id")?,
                look_name: r.try_get("look_name")?,
                look_type: r.try_get("look_type")?,
                age_stage: r.try_get("age_stage")?,
                chapter_start: r.try_get("chapter_start")?,
                chapter_end: r.try_get("chapter_end")?,
                episode_start: r.try_get("episode_start")?,
                episode_end: r.try_get("episode_end")?,
                story_stage: r.try_get("story_stage")?,
                outfit: r.try_get("outfit")?,
                hairstyle: r.try_get("hairstyle")?,
                accessories: serde_json::from_str(&r.try_get::<String, _>("accessories_json")?)
                    .unwrap_or_default(),
                footwear: r.try_get("footwear")?,
                body_condition: r.try_get("body_condition")?,
                color_palette: serde_json::from_str(&r.try_get::<String, _>("color_palette_json")?)
                    .unwrap_or_default(),
                visual_description: r.try_get("visual_description")?,
                positive_prompt: r.try_get("positive_prompt")?,
                negative_prompt: r.try_get("negative_prompt")?,
                is_default: r.try_get::<i64, _>("is_default")? != 0,
                sort_order: r.try_get("sort_order")?,
                approval_status: r.try_get("approval_status")?,
                is_locked: r.try_get::<i64, _>("is_locked")? != 0,
                version: r.try_get("version")?,
                range_overlap_warnings: Vec::new(),
                created_at: r.try_get("created_at")?,
                updated_at: r.try_get("updated_at")?,
            });
        }

        let snapshot = list.clone();
        for item in &mut list {
            item.range_overlap_warnings = detect_look_range_overlaps(item, &snapshot);
        }

        Ok(list)
    }

    pub async fn get_character_visual_look(
        &self,
        project_id: &str,
        look_id: &str,
    ) -> ManjuResult<Option<CharacterVisualLookDto>> {
        let pool = self.get_project_pool_for_id(project_id).await?;
        let char_id: Option<String> = sqlx::query_scalar(
            "SELECT character_id FROM character_visual_looks WHERE id = ? AND project_id = ?",
        )
        .bind(look_id)
        .bind(project_id)
        .fetch_optional(&pool)
        .await?;
        let Some(cid) = char_id else {
            return Ok(None);
        };
        let list = self.list_character_visual_looks(project_id, &cid).await?;
        Ok(list.into_iter().find(|l| l.id == look_id))
    }

    pub async fn upsert_character_visual_look(
        &self,
        input: UpsertCharacterVisualLookInput,
    ) -> ManjuResult<CharacterVisualLookDto> {
        let look_name = input.look_name.trim();
        if look_name.is_empty() || look_name.chars().count() > 80 {
            return Err(ManjuError::Validation(
                "造型名称不能为空且不能超过 80 字符".to_string(),
            ));
        }
        let look_type = input.look_type.trim();
        if look_type.is_empty() || look_type.chars().count() > 40 {
            return Err(ManjuError::Validation("造型类型不能为空".to_string()));
        }
        validate_range(input.chapter_start, input.chapter_end, "适用章节")?;
        validate_range(input.episode_start, input.episode_end, "适用集数")?;
        validate_color_palette(&input.color_palette)?;

        let pool = self.get_project_pool_for_id(&input.project_id).await?;
        let now = now_utc_iso();
        let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;

        let char_exists: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM characters WHERE id = ? AND project_id = ?)",
        )
        .bind(&input.character_id)
        .bind(&input.project_id)
        .fetch_one(&mut *tx)
        .await?;
        if !char_exists {
            return Err(ManjuError::NotFound(format!(
                "人物 {} 不存在",
                input.character_id
            )));
        }

        let acc_json = serde_json::to_string(&input.accessories)
            .map_err(|e| ManjuError::Internal(e.to_string()))?;
        let pal_json = serde_json::to_string(&input.color_palette)
            .map_err(|e| ManjuError::Internal(e.to_string()))?;

        let existing_id = input
            .id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string);

        let look_id = if let Some(ref lid) = existing_id {
            let row: Option<(String, i64)> = sqlx::query_as(
                "SELECT character_id, is_locked FROM character_visual_looks
                 WHERE id = ? AND project_id = ?",
            )
            .bind(lid)
            .bind(&input.project_id)
            .fetch_optional(&mut *tx)
            .await?;
            let Some((owner_cid, is_locked)) = row else {
                return Err(ManjuError::NotFound(format!("造型 {lid} 不存在")));
            };
            if owner_cid != input.character_id {
                return Err(ManjuError::Security("禁止跨人物修改造型归属".to_string()));
            }
            if is_locked != 0 {
                return Err(ManjuError::Conflict(
                    "该造型已锁定，请先解锁后再修改".to_string(),
                ));
            }
            lid.clone()
        } else {
            Uuid::new_v4().to_string()
        };

        if input.is_default {
            sqlx::query(
                "UPDATE character_visual_looks SET is_default = 0
                 WHERE project_id = ? AND character_id = ? AND id != ?",
            )
            .bind(&input.project_id)
            .bind(&input.character_id)
            .bind(&look_id)
            .execute(&mut *tx)
            .await?;
        }

        let approval_status = if existing_id.is_some() {
            "modified"
        } else {
            "pending"
        };

        if existing_id.is_some() {
            sqlx::query(
                "UPDATE character_visual_looks
                 SET look_name = ?, look_type = ?, age_stage = ?, chapter_start = ?, chapter_end = ?,
                     episode_start = ?, episode_end = ?, story_stage = ?, outfit = ?, hairstyle = ?,
                     accessories_json = ?, footwear = ?, body_condition = ?, color_palette_json = ?,
                     visual_description = ?, positive_prompt = ?, negative_prompt = ?, is_default = ?,
                     sort_order = COALESCE(?, sort_order), approval_status = ?,
                     version = version + 1, updated_at = ?
                 WHERE id = ? AND project_id = ?",
            )
            .bind(look_name)
            .bind(look_type)
            .bind(input.age_stage.trim())
            .bind(input.chapter_start)
            .bind(input.chapter_end)
            .bind(input.episode_start)
            .bind(input.episode_end)
            .bind(input.story_stage.trim())
            .bind(input.outfit.trim())
            .bind(input.hairstyle.trim())
            .bind(&acc_json)
            .bind(input.footwear.trim())
            .bind(input.body_condition.trim())
            .bind(&pal_json)
            .bind(input.visual_description.trim())
            .bind(input.positive_prompt.trim())
            .bind(input.negative_prompt.trim())
            .bind(if input.is_default { 1_i64 } else { 0_i64 })
            .bind(input.sort_order)
            .bind(approval_status)
            .bind(&now)
            .bind(&look_id)
            .bind(&input.project_id)
            .execute(&mut *tx)
            .await?;
        } else {
            let next_order: i64 = match input.sort_order {
                Some(o) => o,
                None => {
                    sqlx::query_scalar(
                        "SELECT COALESCE(MAX(sort_order), -1) + 1 FROM character_visual_looks
                         WHERE project_id = ? AND character_id = ?",
                    )
                    .bind(&input.project_id)
                    .bind(&input.character_id)
                    .fetch_one(&mut *tx)
                    .await?
                }
            };
            sqlx::query(
                "INSERT INTO character_visual_looks (
                    id, project_id, character_id, look_name, look_type, age_stage,
                    chapter_start, chapter_end, episode_start, episode_end, story_stage,
                    outfit, hairstyle, accessories_json, footwear, body_condition,
                    color_palette_json, visual_description, positive_prompt, negative_prompt,
                    is_default, sort_order, approval_status, is_locked, version,
                    created_at, updated_at
                 ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 'pending', 0, 1, ?, ?)",
            )
            .bind(&look_id)
            .bind(&input.project_id)
            .bind(&input.character_id)
            .bind(look_name)
            .bind(look_type)
            .bind(input.age_stage.trim())
            .bind(input.chapter_start)
            .bind(input.chapter_end)
            .bind(input.episode_start)
            .bind(input.episode_end)
            .bind(input.story_stage.trim())
            .bind(input.outfit.trim())
            .bind(input.hairstyle.trim())
            .bind(&acc_json)
            .bind(input.footwear.trim())
            .bind(input.body_condition.trim())
            .bind(&pal_json)
            .bind(input.visual_description.trim())
            .bind(input.positive_prompt.trim())
            .bind(input.negative_prompt.trim())
            .bind(if input.is_default { 1_i64 } else { 0_i64 })
            .bind(next_order)
            .bind(&now)
            .bind(&now)
            .execute(&mut *tx)
            .await?;
        }

        let snapshot = serde_json::to_value(&input).unwrap_or_else(|_| json!({}));
        insert_visual_revision(
            &mut tx,
            &input.project_id,
            &input.character_id,
            Some(&look_id),
            &snapshot,
            "user",
            input
                .change_reason
                .as_deref()
                .unwrap_or(if existing_id.is_some() {
                    "更新人物造型"
                } else {
                    "新建人物造型"
                }),
            approval_status,
            &now,
        )
        .await?;

        tx.commit().await?;
        self.get_character_visual_look(&input.project_id, &look_id)
            .await?
            .ok_or_else(|| ManjuError::Internal("保存后未能读取人物造型".to_string()))
    }

    pub async fn set_character_visual_look_lock(
        &self,
        project_id: &str,
        look_id: &str,
        locked: bool,
    ) -> ManjuResult<CharacterVisualLookDto> {
        let pool = self.get_project_pool_for_id(project_id).await?;
        let res = sqlx::query(
            "UPDATE character_visual_looks SET is_locked = ?, updated_at = ?
             WHERE id = ? AND project_id = ?",
        )
        .bind(if locked { 1_i64 } else { 0_i64 })
        .bind(now_utc_iso())
        .bind(look_id)
        .bind(project_id)
        .execute(&pool)
        .await?;
        if res.rows_affected() == 0 {
            return Err(ManjuError::NotFound(format!("造型 {look_id} 不存在")));
        }
        self.get_character_visual_look(project_id, look_id)
            .await?
            .ok_or_else(|| ManjuError::NotFound(format!("造型 {look_id} 不存在")))
    }

    pub async fn approve_character_visual_look(
        &self,
        project_id: &str,
        look_id: &str,
        status: &str,
    ) -> ManjuResult<CharacterVisualLookDto> {
        validate_approval_status(status)?;
        let pool = self.get_project_pool_for_id(project_id).await?;
        let res = sqlx::query(
            "UPDATE character_visual_looks SET approval_status = ?, updated_at = ?
             WHERE id = ? AND project_id = ?",
        )
        .bind(status)
        .bind(now_utc_iso())
        .bind(look_id)
        .bind(project_id)
        .execute(&pool)
        .await?;
        if res.rows_affected() == 0 {
            return Err(ManjuError::NotFound(format!("造型 {look_id} 不存在")));
        }
        self.get_character_visual_look(project_id, look_id)
            .await?
            .ok_or_else(|| ManjuError::NotFound(format!("造型 {look_id} 不存在")))
    }

    pub async fn delete_character_visual_look(
        &self,
        project_id: &str,
        look_id: &str,
    ) -> ManjuResult<()> {
        let pool = self.get_project_pool_for_id(project_id).await?;
        let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;

        let locked: Option<i64> = sqlx::query_scalar(
            "SELECT is_locked FROM character_visual_looks WHERE id = ? AND project_id = ?",
        )
        .bind(look_id)
        .bind(project_id)
        .fetch_optional(&mut *tx)
        .await?;
        let Some(is_locked) = locked else {
            return Err(ManjuError::NotFound(format!("造型 {look_id} 不存在")));
        };
        if is_locked != 0 {
            return Err(ManjuError::Conflict(
                "该造型已锁定，请先解锁后再删除".to_string(),
            ));
        }

        // Prevent deleting a look actively referenced by scenes
        let ref_count: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM scenes WHERE content_json LIKE ?")
                .bind(format!("%{look_id}%"))
                .fetch_one(&mut *tx)
                .await?;
        if ref_count > 0 {
            return Err(ManjuError::Conflict(format!(
                "该造型已被 {ref_count} 个剧本场景引用，请先在剧本编辑器中更换造型后再删除"
            )));
        }

        sqlx::query("DELETE FROM character_visual_looks WHERE id = ? AND project_id = ?")
            .bind(look_id)
            .bind(project_id)
            .execute(&mut *tx)
            .await?;

        tx.commit().await?;
        Ok(())
    }

    pub async fn compose_character_visual_prompt(
        &self,
        project_id: &str,
        character_id: &str,
        look_id: Option<&str>,
    ) -> ManjuResult<String> {
        let profile = self
            .get_character_visual_profile(project_id, character_id)
            .await?
            .ok_or_else(|| ManjuError::NotFound("请先为该人物创建基础视觉档案".to_string()))?;
        let look = match look_id {
            Some(lid) if !lid.trim().is_empty() => {
                let l = self
                    .get_character_visual_look(project_id, lid)
                    .await?
                    .ok_or_else(|| ManjuError::NotFound(format!("造型 {lid} 不存在")))?;
                if l.character_id != character_id {
                    return Err(ManjuError::Security("造型不属于当前人物".to_string()));
                }
                Some(l)
            }
            _ => None,
        };
        Ok(compose_visual_prompt_text(&profile, look.as_ref()))
    }
}
