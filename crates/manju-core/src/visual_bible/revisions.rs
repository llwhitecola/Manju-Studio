use chrono::Utc;
use serde_json::Value;
use sqlx::{Row, Sqlite, Transaction};
use uuid::Uuid;

use crate::error::{ManjuError, ManjuResult};
use crate::service::ManjuCore;
use crate::visual_bible::types::{
    BodyDetails, CharacterVisualProfileDto, CharacterVisualRevisionDto, EyeFeatures,
    FacialFeatures, HairFeatures, OtherVisualTraits, VisualAttributeEvidence, VisualColorPalette,
};

#[allow(clippy::too_many_arguments)]
pub async fn insert_visual_revision(
    tx: &mut Transaction<'_, Sqlite>,
    project_id: &str,
    character_id: &str,
    look_id: Option<&str>,
    snapshot: &Value,
    change_source: &str,
    change_reason: &str,
    approval_status: &str,
    now: &str,
) -> ManjuResult<i64> {
    let next_rev: i64 = sqlx::query_scalar(
        "SELECT COALESCE(MAX(revision_number), 0) + 1
         FROM character_visual_revisions
         WHERE project_id = ? AND character_id = ?",
    )
    .bind(project_id)
    .bind(character_id)
    .fetch_one(&mut **tx)
    .await?;

    sqlx::query(
        "INSERT INTO character_visual_revisions (
            id, project_id, character_id, look_id, revision_number, snapshot_json,
            change_source, change_reason, approval_status, created_at
         ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(Uuid::new_v4().to_string())
    .bind(project_id)
    .bind(character_id)
    .bind(look_id)
    .bind(next_rev)
    .bind(snapshot.to_string())
    .bind(change_source)
    .bind(change_reason)
    .bind(approval_status)
    .bind(now)
    .execute(&mut **tx)
    .await?;

    Ok(next_rev)
}

impl ManjuCore {
    pub async fn list_character_visual_revisions(
        &self,
        project_id: &str,
        character_id: &str,
    ) -> ManjuResult<Vec<CharacterVisualRevisionDto>> {
        let pool = self.get_project_pool_for_id(project_id).await?;
        let rows = sqlx::query(
            "SELECT id, project_id, character_id, look_id, revision_number, snapshot_json,
                    change_source, change_reason, approval_status, created_at
             FROM character_visual_revisions
             WHERE project_id = ? AND character_id = ?
             ORDER BY revision_number DESC",
        )
        .bind(project_id)
        .bind(character_id)
        .fetch_all(&pool)
        .await?;

        let mut list = Vec::with_capacity(rows.len());
        for r in rows {
            let snap_raw: String = r.try_get("snapshot_json")?;
            list.push(CharacterVisualRevisionDto {
                id: r.try_get("id")?,
                project_id: r.try_get("project_id")?,
                character_id: r.try_get("character_id")?,
                look_id: r.try_get("look_id")?,
                revision_number: r.try_get("revision_number")?,
                snapshot: serde_json::from_str(&snap_raw).unwrap_or(Value::Null),
                change_source: r.try_get("change_source")?,
                change_reason: r.try_get("change_reason")?,
                approval_status: r.try_get("approval_status")?,
                created_at: r.try_get("created_at")?,
            });
        }
        Ok(list)
    }

    /// 恢复指定历史版本（仅允许恢复人物基础视觉档案快照），并创建新的修订记录，绝不删除中间历史。
    pub async fn restore_character_visual_revision(
        &self,
        project_id: &str,
        revision_id: &str,
    ) -> ManjuResult<CharacterVisualProfileDto> {
        let pool = self.get_project_pool_for_id(project_id).await?;
        let rev_row = sqlx::query(
            "SELECT character_id, look_id, revision_number, snapshot_json
             FROM character_visual_revisions
             WHERE id = ? AND project_id = ?",
        )
        .bind(revision_id)
        .bind(project_id)
        .fetch_optional(&pool)
        .await?
        .ok_or_else(|| ManjuError::NotFound(format!("视觉历史版本 {revision_id} 不存在")))?;

        let character_id: String = rev_row.try_get("character_id")?;
        let look_id: Option<String> = rev_row.try_get("look_id")?;
        let rev_no: i64 = rev_row.try_get("revision_number")?;
        let snap_raw: String = rev_row.try_get("snapshot_json")?;
        let snap: Value = serde_json::from_str(&snap_raw)
            .map_err(|e| ManjuError::Internal(format!("历史快照解析失败: {e}")))?;

        if look_id.is_some() {
            return Err(ManjuError::Validation(
                "该版本为造型快照，请在造型记录中恢复或选择基础视觉档案版本".to_string(),
            ));
        }

        let now = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
        let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;

        let locked: Option<i64> = sqlx::query_scalar(
            "SELECT is_locked FROM character_visual_profiles WHERE project_id = ? AND character_id = ?",
        )
        .bind(project_id)
        .bind(&character_id)
        .fetch_optional(&mut *tx)
        .await?;

        if locked == Some(1) {
            return Err(ManjuError::Conflict(
                "人物基础视觉档案已锁定，请先解锁后再恢复历史版本".to_string(),
            ));
        }

        let get_s = |k: &str| {
            snap.get(k)
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string()
        };
        let facial: FacialFeatures = snap
            .get("facialFeatures")
            .and_then(|v| serde_json::from_value(v.clone()).ok())
            .unwrap_or_default();
        let eyes: EyeFeatures = snap
            .get("eyes")
            .and_then(|v| serde_json::from_value(v.clone()).ok())
            .unwrap_or_default();
        let hair: HairFeatures = snap
            .get("hair")
            .and_then(|v| serde_json::from_value(v.clone()).ok())
            .unwrap_or_default();
        let body_details: BodyDetails = snap
            .get("bodyDetails")
            .and_then(|v| serde_json::from_value(v.clone()).ok())
            .unwrap_or_default();
        let palette: VisualColorPalette = snap
            .get("colorPalette")
            .and_then(|v| serde_json::from_value(v.clone()).ok())
            .unwrap_or_default();
        let other: OtherVisualTraits = snap
            .get("otherTraits")
            .and_then(|v| serde_json::from_value(v.clone()).ok())
            .unwrap_or_default();
        let distinctive: Vec<String> = snap
            .get("distinctiveFeatures")
            .and_then(|v| serde_json::from_value(v.clone()).ok())
            .unwrap_or_default();
        let fixed: Vec<String> = snap
            .get("fixedTraits")
            .and_then(|v| serde_json::from_value(v.clone()).ok())
            .unwrap_or_default();
        let variable: Vec<String> = snap
            .get("variableTraits")
            .and_then(|v| serde_json::from_value(v.clone()).ok())
            .unwrap_or_default();
        let evidence: Vec<VisualAttributeEvidence> = snap
            .get("evidence")
            .and_then(|v| serde_json::from_value(v.clone()).ok())
            .unwrap_or_default();

        sqlx::query(
            "UPDATE character_visual_profiles
             SET apparent_age = ?, gender_expression = ?, height = ?, body_type = ?,
                 body_proportions = ?, temperament = ?, silhouette = ?, face_shape = ?,
                 facial_features_json = ?, eyes_json = ?, hair_json = ?, body_details_json = ?,
                 skin_tone = ?, distinctive_features_json = ?, color_palette_json = ?,
                 fixed_traits_json = ?, variable_traits_json = ?, other_traits_json = ?,
                 visual_style = ?, visual_description = ?, positive_prompt = ?, negative_prompt = ?,
                 evidence_json = ?, approval_status = 'modified', version = version + 1, updated_at = ?
             WHERE project_id = ? AND character_id = ?",
        )
        .bind(get_s("apparentAge"))
        .bind(get_s("genderExpression"))
        .bind(get_s("height"))
        .bind(get_s("bodyType"))
        .bind(get_s("bodyProportions"))
        .bind(get_s("temperament"))
        .bind(get_s("silhouette"))
        .bind(get_s("faceShape"))
        .bind(serde_json::to_string(&facial).unwrap_or_else(|_| "{}".to_string()))
        .bind(serde_json::to_string(&eyes).unwrap_or_else(|_| "{}".to_string()))
        .bind(serde_json::to_string(&hair).unwrap_or_else(|_| "{}".to_string()))
        .bind(serde_json::to_string(&body_details).unwrap_or_else(|_| "{}".to_string()))
        .bind(get_s("skinTone"))
        .bind(serde_json::to_string(&distinctive).unwrap_or_else(|_| "[]".to_string()))
        .bind(serde_json::to_string(&palette).unwrap_or_else(|_| "{}".to_string()))
        .bind(serde_json::to_string(&fixed).unwrap_or_else(|_| "[]".to_string()))
        .bind(serde_json::to_string(&variable).unwrap_or_else(|_| "[]".to_string()))
        .bind(serde_json::to_string(&other).unwrap_or_else(|_| "{}".to_string()))
        .bind(get_s("visualStyle"))
        .bind(get_s("visualDescription"))
        .bind(get_s("positivePrompt"))
        .bind(get_s("negativePrompt"))
        .bind(serde_json::to_string(&evidence).unwrap_or_else(|_| "[]".to_string()))
        .bind(&now)
        .bind(project_id)
        .bind(&character_id)
        .execute(&mut *tx)
        .await?;

        insert_visual_revision(
            &mut tx,
            project_id,
            &character_id,
            None,
            &snap,
            "restore",
            &format!("恢复历史版本 v{rev_no}"),
            "modified",
            &now,
        )
        .await?;

        tx.commit().await?;
        self.get_character_visual_profile(project_id, &character_id)
            .await?
            .ok_or_else(|| ManjuError::Internal("恢复历史版本后读取视觉档案失败".to_string()))
    }
}
