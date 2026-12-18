use chrono::Utc;
use serde_json::json;
use sqlx::Row;
use uuid::Uuid;

use crate::analysis::types::{
    ApprovalStatus, CharacterDto, EvidenceItemDto, FactionDto, ForeshadowingDto, RelationshipDto,
    TimelineEventDto, UpsertCharacterInput, UpsertFactionInput, UpsertForeshadowingInput,
    UpsertRelationshipInput, UpsertTimelineEventInput, UpsertWorldRuleInput, WorldRuleDto,
};
use crate::error::{ManjuError, ManjuResult};
use crate::service::ManjuCore;

impl ManjuCore {
    pub async fn list_characters(&self, project_id: &str) -> ManjuResult<Vec<CharacterDto>> {
        let pool = self.get_project_pool_for_id(project_id).await?;
        let rows = sqlx::query(
            "SELECT id, name, gender, age, identity, description, personality, background,
                    abilities, faction_id, motivation, goal, growth_arc, appearance,
                    current_status, first_chapter_id, last_chapter_id, approval_status, updated_at
             FROM characters WHERE project_id = ? ORDER BY updated_at DESC",
        )
        .bind(project_id)
        .fetch_all(&pool)
        .await?;

        let mut list = Vec::with_capacity(rows.len());
        for r in rows {
            let cid: String = r.try_get("id")?;
            let aliases: Vec<String> = sqlx::query_scalar(
                "SELECT alias FROM character_aliases WHERE character_id = ? ORDER BY alias ASC",
            )
            .bind(&cid)
            .fetch_all(&pool)
            .await?;

            list.push(CharacterDto {
                id: cid,
                name: r.try_get("name")?,
                aliases,
                gender: r.try_get("gender")?,
                age: r.try_get("age")?,
                identity: r.try_get("identity")?,
                description: r.try_get("description")?,
                personality: r.try_get("personality")?,
                background: r.try_get("background")?,
                abilities: r.try_get("abilities")?,
                faction_id: r.try_get("faction_id")?,
                motivation: r.try_get("motivation")?,
                goal: r.try_get("goal")?,
                growth_arc: r.try_get("growth_arc")?,
                appearance: r.try_get("appearance")?,
                current_status: r.try_get("current_status")?,
                first_chapter_id: r.try_get("first_chapter_id")?,
                last_chapter_id: r.try_get("last_chapter_id")?,
                approval_status: ApprovalStatus::parse(&r.try_get::<String, _>("approval_status")?),
                updated_at: r.try_get("updated_at")?,
            });
        }
        Ok(list)
    }

    pub async fn upsert_character(&self, input: UpsertCharacterInput) -> ManjuResult<CharacterDto> {
        let name = input.name.trim();
        if name.is_empty() || name.chars().count() > 100 {
            return Err(ManjuError::Validation(
                "人物姓名不能为空且不超过 100 字符".to_string(),
            ));
        }
        let pool = self.get_project_pool_for_id(&input.project_id).await?;
        let now = now_utc_iso();
        let status = input.approval_status.unwrap_or(ApprovalStatus::Modified);

        let mut tx = pool.begin().await?;
        let char_id = if let Some(id) = input.id.as_deref().filter(|s| !s.is_empty()) {
            sqlx::query(
                "UPDATE characters
                 SET name = ?, gender = ?, age = ?, identity = ?, description = ?, personality = ?,
                     background = ?, abilities = ?, motivation = ?, goal = ?, growth_arc = ?,
                     appearance = ?, current_status = ?, approval_status = ?, updated_at = ?
                 WHERE id = ?",
            )
            .bind(name)
            .bind(&input.gender)
            .bind(&input.age)
            .bind(&input.identity)
            .bind(&input.description)
            .bind(&input.personality)
            .bind(&input.background)
            .bind(&input.abilities)
            .bind(&input.motivation)
            .bind(&input.goal)
            .bind(&input.growth_arc)
            .bind(&input.appearance)
            .bind(&input.current_status)
            .bind(status.as_str())
            .bind(&now)
            .bind(id)
            .execute(&mut *tx)
            .await?;
            id.to_string()
        } else {
            let id = Uuid::new_v4().to_string();
            sqlx::query(
                "INSERT INTO characters (
                    id, project_id, name, gender, age, identity, description, personality,
                    background, abilities, motivation, goal, growth_arc, appearance,
                    current_status, approval_status, created_at, updated_at
                 ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(&id)
            .bind(&input.project_id)
            .bind(name)
            .bind(&input.gender)
            .bind(&input.age)
            .bind(&input.identity)
            .bind(&input.description)
            .bind(&input.personality)
            .bind(&input.background)
            .bind(&input.abilities)
            .bind(&input.motivation)
            .bind(&input.goal)
            .bind(&input.growth_arc)
            .bind(&input.appearance)
            .bind(&input.current_status)
            .bind(status.as_str())
            .bind(&now)
            .bind(&now)
            .execute(&mut *tx)
            .await?;
            id
        };

        // Sync aliases
        sqlx::query("DELETE FROM character_aliases WHERE character_id = ?")
            .bind(&char_id)
            .execute(&mut *tx)
            .await?;
        for alias in &input.aliases {
            let trimmed = alias.trim();
            if trimmed.is_empty() || trimmed == name {
                continue;
            }
            sqlx::query(
                "INSERT INTO character_aliases (id, character_id, alias, confidence, created_at, updated_at)
                 VALUES (?, ?, ?, 1.0, ?, ?)",
            )
            .bind(Uuid::new_v4().to_string())
            .bind(&char_id)
            .bind(trimmed)
            .bind(&now)
            .bind(&now)
            .execute(&mut *tx)
            .await?;
        }

        record_entity_revision(
            &mut tx,
            &input.project_id,
            "character",
            &char_id,
            status,
            json!({ "name": name, "identity": input.identity, "personality": input.personality }),
            &now,
        )
        .await?;

        tx.commit().await?;

        self.list_characters(&input.project_id)
            .await?
            .into_iter()
            .find(|c| c.id == char_id)
            .ok_or_else(|| ManjuError::NotFound("保存人物后读取失败".to_string()))
    }

    pub async fn list_relationships(&self, project_id: &str) -> ManjuResult<Vec<RelationshipDto>> {
        let pool = self.get_project_pool_for_id(project_id).await?;
        let rows = sqlx::query(
            "SELECT r.id, r.source_character_id, c1.name AS source_name,
                    r.target_character_id, c2.name AS target_name,
                    r.relationship_type, r.description, r.valid_from_chapter, r.valid_to_chapter,
                    r.approval_status, r.updated_at
             FROM character_relationships r
             JOIN characters c1 ON c1.id = r.source_character_id
             JOIN characters c2 ON c2.id = r.target_character_id
             WHERE r.project_id = ?
             ORDER BY COALESCE(r.valid_from_chapter, 0) ASC, r.updated_at DESC",
        )
        .bind(project_id)
        .fetch_all(&pool)
        .await?;

        let mut list = Vec::with_capacity(rows.len());
        for r in rows {
            list.push(RelationshipDto {
                id: r.try_get("id")?,
                source_character_id: r.try_get("source_character_id")?,
                source_character_name: r.try_get("source_name")?,
                target_character_id: r.try_get("target_character_id")?,
                target_character_name: r.try_get("target_name")?,
                relationship_type: r.try_get("relationship_type")?,
                description: r.try_get("description")?,
                valid_from_chapter: r.try_get("valid_from_chapter")?,
                valid_to_chapter: r.try_get("valid_to_chapter")?,
                approval_status: ApprovalStatus::parse(&r.try_get::<String, _>("approval_status")?),
                updated_at: r.try_get("updated_at")?,
            });
        }
        Ok(list)
    }

    pub async fn upsert_relationship(
        &self,
        input: UpsertRelationshipInput,
    ) -> ManjuResult<RelationshipDto> {
        if input.source_character_id == input.target_character_id {
            return Err(ManjuError::Validation(
                "人物关系的源人物与目标人物不能相同".to_string(),
            ));
        }
        let rel_type = input.relationship_type.trim();
        if rel_type.is_empty() {
            return Err(ManjuError::Validation("关系类型不能为空".to_string()));
        }
        let pool = self.get_project_pool_for_id(&input.project_id).await?;
        let now = now_utc_iso();
        let status = input.approval_status.unwrap_or(ApprovalStatus::Modified);

        let id = if let Some(existing) = input.id.as_deref().filter(|s| !s.is_empty()) {
            sqlx::query(
                "UPDATE character_relationships
                 SET source_character_id = ?, target_character_id = ?, relationship_type = ?,
                     description = ?, valid_from_chapter = ?, valid_to_chapter = ?,
                     approval_status = ?, updated_at = ?
                 WHERE id = ?",
            )
            .bind(&input.source_character_id)
            .bind(&input.target_character_id)
            .bind(rel_type)
            .bind(&input.description)
            .bind(input.valid_from_chapter)
            .bind(input.valid_to_chapter)
            .bind(status.as_str())
            .bind(&now)
            .bind(existing)
            .execute(&pool)
            .await?;
            existing.to_string()
        } else {
            let new_id = Uuid::new_v4().to_string();
            sqlx::query(
                "INSERT INTO character_relationships (
                    id, project_id, source_character_id, target_character_id, relationship_type,
                    description, valid_from_chapter, valid_to_chapter, approval_status,
                    created_at, updated_at
                 ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(&new_id)
            .bind(&input.project_id)
            .bind(&input.source_character_id)
            .bind(&input.target_character_id)
            .bind(rel_type)
            .bind(&input.description)
            .bind(input.valid_from_chapter)
            .bind(input.valid_to_chapter)
            .bind(status.as_str())
            .bind(&now)
            .bind(&now)
            .execute(&pool)
            .await?;
            new_id
        };

        self.list_relationships(&input.project_id)
            .await?
            .into_iter()
            .find(|r| r.id == id)
            .ok_or_else(|| ManjuError::NotFound("人物关系读取失败".to_string()))
    }

    pub async fn list_world_rules(&self, project_id: &str) -> ManjuResult<Vec<WorldRuleDto>> {
        let pool = self.get_project_pool_for_id(project_id).await?;
        let rows = sqlx::query(
            "SELECT id, category, title, description, scope, limitations, source_chapter_id, approval_status, updated_at
             FROM world_rules WHERE project_id = ? ORDER BY category ASC, updated_at DESC",
        )
        .bind(project_id)
        .fetch_all(&pool)
        .await?;

        rows.into_iter()
            .map(|r| {
                Ok(WorldRuleDto {
                    id: r.try_get("id")?,
                    category: r.try_get("category")?,
                    title: r.try_get("title")?,
                    description: r.try_get("description")?,
                    scope: r.try_get("scope")?,
                    limitations: r.try_get("limitations")?,
                    source_chapter_id: r.try_get("source_chapter_id")?,
                    approval_status: ApprovalStatus::parse(
                        &r.try_get::<String, _>("approval_status")?,
                    ),
                    updated_at: r.try_get("updated_at")?,
                })
            })
            .collect::<Result<Vec<_>, sqlx::Error>>()
            .map_err(Into::into)
    }

    pub async fn upsert_world_rule(
        &self,
        input: UpsertWorldRuleInput,
    ) -> ManjuResult<WorldRuleDto> {
        let title = input.title.trim();
        if title.is_empty() {
            return Err(ManjuError::Validation("世界规则标题不能为空".to_string()));
        }
        let category = if input.category.trim().is_empty() {
            "世界规则"
        } else {
            input.category.trim()
        };
        let pool = self.get_project_pool_for_id(&input.project_id).await?;
        let now = now_utc_iso();
        let status = input.approval_status.unwrap_or(ApprovalStatus::Modified);

        let id = if let Some(existing) = input.id.as_deref().filter(|s| !s.is_empty()) {
            sqlx::query(
                "UPDATE world_rules SET category = ?, title = ?, description = ?, scope = ?, limitations = ?, approval_status = ?, updated_at = ? WHERE id = ?",
            )
            .bind(category)
            .bind(title)
            .bind(&input.description)
            .bind(&input.scope)
            .bind(&input.limitations)
            .bind(status.as_str())
            .bind(&now)
            .bind(existing)
            .execute(&pool)
            .await?;
            existing.to_string()
        } else {
            let new_id = Uuid::new_v4().to_string();
            sqlx::query(
                "INSERT INTO world_rules (id, project_id, category, title, description, scope, limitations, approval_status, created_at, updated_at)
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(&new_id)
            .bind(&input.project_id)
            .bind(category)
            .bind(title)
            .bind(&input.description)
            .bind(&input.scope)
            .bind(&input.limitations)
            .bind(status.as_str())
            .bind(&now)
            .bind(&now)
            .execute(&pool)
            .await?;
            new_id
        };

        self.list_world_rules(&input.project_id)
            .await?
            .into_iter()
            .find(|w| w.id == id)
            .ok_or_else(|| ManjuError::NotFound("世界规则读取失败".to_string()))
    }

    pub async fn list_factions(&self, project_id: &str) -> ManjuResult<Vec<FactionDto>> {
        let pool = self.get_project_pool_for_id(project_id).await?;
        let rows = sqlx::query(
            "SELECT id, name, description, source_chapter_id, approval_status, updated_at
             FROM factions WHERE project_id = ? ORDER BY updated_at DESC",
        )
        .bind(project_id)
        .fetch_all(&pool)
        .await?;

        rows.into_iter()
            .map(|r| {
                Ok(FactionDto {
                    id: r.try_get("id")?,
                    name: r.try_get("name")?,
                    description: r.try_get("description")?,
                    source_chapter_id: r.try_get("source_chapter_id")?,
                    approval_status: ApprovalStatus::parse(
                        &r.try_get::<String, _>("approval_status")?,
                    ),
                    updated_at: r.try_get("updated_at")?,
                })
            })
            .collect::<Result<Vec<_>, sqlx::Error>>()
            .map_err(Into::into)
    }

    pub async fn upsert_faction(&self, input: UpsertFactionInput) -> ManjuResult<FactionDto> {
        let name = input.name.trim();
        if name.is_empty() {
            return Err(ManjuError::Validation("势力名称不能为空".to_string()));
        }
        let pool = self.get_project_pool_for_id(&input.project_id).await?;
        let now = now_utc_iso();
        let status = input.approval_status.unwrap_or(ApprovalStatus::Modified);

        let id = if let Some(existing) = input.id.as_deref().filter(|s| !s.is_empty()) {
            sqlx::query(
                "UPDATE factions SET name = ?, description = ?, approval_status = ?, updated_at = ? WHERE id = ?",
            )
            .bind(name)
            .bind(&input.description)
            .bind(status.as_str())
            .bind(&now)
            .bind(existing)
            .execute(&pool)
            .await?;
            existing.to_string()
        } else {
            let new_id = Uuid::new_v4().to_string();
            sqlx::query(
                "INSERT INTO factions (id, project_id, name, description, approval_status, created_at, updated_at)
                 VALUES (?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(&new_id)
            .bind(&input.project_id)
            .bind(name)
            .bind(&input.description)
            .bind(status.as_str())
            .bind(&now)
            .bind(&now)
            .execute(&pool)
            .await?;
            new_id
        };

        self.list_factions(&input.project_id)
            .await?
            .into_iter()
            .find(|f| f.id == id)
            .ok_or_else(|| ManjuError::NotFound("势力读取失败".to_string()))
    }

    pub async fn list_timeline_events(
        &self,
        project_id: &str,
    ) -> ManjuResult<Vec<TimelineEventDto>> {
        let pool = self.get_project_pool_for_id(project_id).await?;
        let rows = sqlx::query(
            "SELECT id, title, description, story_time, narrative_order, source_chapter_id,
                    is_time_uncertain, confidence, approval_status, updated_at
             FROM timeline_events WHERE project_id = ? ORDER BY narrative_order ASC, created_at ASC",
        )
        .bind(project_id)
        .fetch_all(&pool)
        .await?;

        rows.into_iter()
            .map(|r| {
                Ok(TimelineEventDto {
                    id: r.try_get("id")?,
                    title: r.try_get("title")?,
                    description: r.try_get("description")?,
                    story_time: r.try_get("story_time")?,
                    narrative_order: r.try_get("narrative_order")?,
                    source_chapter_id: r.try_get("source_chapter_id")?,
                    is_time_uncertain: r.try_get::<i64, _>("is_time_uncertain")? != 0,
                    confidence: r.try_get("confidence")?,
                    approval_status: ApprovalStatus::parse(
                        &r.try_get::<String, _>("approval_status")?,
                    ),
                    updated_at: r.try_get("updated_at")?,
                })
            })
            .collect::<Result<Vec<_>, sqlx::Error>>()
            .map_err(Into::into)
    }

    pub async fn upsert_timeline_event(
        &self,
        input: UpsertTimelineEventInput,
    ) -> ManjuResult<TimelineEventDto> {
        let title = input.title.trim();
        if title.is_empty() {
            return Err(ManjuError::Validation("事件名称不能为空".to_string()));
        }
        let pool = self.get_project_pool_for_id(&input.project_id).await?;
        let now = now_utc_iso();
        let status = input.approval_status.unwrap_or(ApprovalStatus::Modified);

        let id = if let Some(existing) = input.id.as_deref().filter(|s| !s.is_empty()) {
            sqlx::query(
                "UPDATE timeline_events SET title = ?, description = ?, story_time = ?, narrative_order = ?, is_time_uncertain = ?, approval_status = ?, updated_at = ? WHERE id = ?",
            )
            .bind(title)
            .bind(&input.description)
            .bind(&input.story_time)
            .bind(input.narrative_order)
            .bind(if input.is_time_uncertain { 1_i64 } else { 0_i64 })
            .bind(status.as_str())
            .bind(&now)
            .bind(existing)
            .execute(&pool)
            .await?;
            existing.to_string()
        } else {
            let new_id = Uuid::new_v4().to_string();
            sqlx::query(
                "INSERT INTO timeline_events (id, project_id, title, description, story_time, narrative_order, is_time_uncertain, confidence, approval_status, created_at, updated_at)
                 VALUES (?, ?, ?, ?, ?, ?, ?, 1.0, ?, ?, ?)",
            )
            .bind(&new_id)
            .bind(&input.project_id)
            .bind(title)
            .bind(&input.description)
            .bind(&input.story_time)
            .bind(input.narrative_order)
            .bind(if input.is_time_uncertain { 1_i64 } else { 0_i64 })
            .bind(status.as_str())
            .bind(&now)
            .bind(&now)
            .execute(&pool)
            .await?;
            new_id
        };

        self.list_timeline_events(&input.project_id)
            .await?
            .into_iter()
            .find(|e| e.id == id)
            .ok_or_else(|| ManjuError::NotFound("时间线事件读取失败".to_string()))
    }

    pub async fn list_foreshadowing(&self, project_id: &str) -> ManjuResult<Vec<ForeshadowingDto>> {
        let pool = self.get_project_pool_for_id(project_id).await?;
        let rows = sqlx::query(
            "SELECT id, title, description, first_chapter_id, expected_payoff_chapter_id,
                    payoff_chapter_id, status, approval_status, updated_at
             FROM foreshadowing WHERE project_id = ? ORDER BY updated_at DESC",
        )
        .bind(project_id)
        .fetch_all(&pool)
        .await?;

        rows.into_iter()
            .map(|r| {
                Ok(ForeshadowingDto {
                    id: r.try_get("id")?,
                    title: r.try_get("title")?,
                    description: r.try_get("description")?,
                    first_chapter_id: r.try_get("first_chapter_id")?,
                    expected_payoff_chapter_id: r.try_get("expected_payoff_chapter_id")?,
                    payoff_chapter_id: r.try_get("payoff_chapter_id")?,
                    status: r.try_get("status")?,
                    approval_status: ApprovalStatus::parse(
                        &r.try_get::<String, _>("approval_status")?,
                    ),
                    updated_at: r.try_get("updated_at")?,
                })
            })
            .collect::<Result<Vec<_>, sqlx::Error>>()
            .map_err(Into::into)
    }

    pub async fn upsert_foreshadowing(
        &self,
        input: UpsertForeshadowingInput,
    ) -> ManjuResult<ForeshadowingDto> {
        let title = input.title.trim();
        if title.is_empty() {
            return Err(ManjuError::Validation("伏笔标题不能为空".to_string()));
        }
        let fs_status = match input.status.as_str() {
            "open" | "resolved" | "partial" | "uncertain" | "not_foreshadowing" => {
                input.status.as_str()
            }
            other => {
                return Err(ManjuError::Validation(format!("无效的伏笔状态: {other}")));
            }
        };
        let pool = self.get_project_pool_for_id(&input.project_id).await?;
        let now = now_utc_iso();
        let approval = input.approval_status.unwrap_or(ApprovalStatus::Modified);

        let id = if let Some(existing) = input.id.as_deref().filter(|s| !s.is_empty()) {
            sqlx::query(
                "UPDATE foreshadowing SET title = ?, description = ?, first_chapter_id = ?, payoff_chapter_id = ?, status = ?, approval_status = ?, updated_at = ? WHERE id = ?",
            )
            .bind(title)
            .bind(&input.description)
            .bind(&input.first_chapter_id)
            .bind(&input.payoff_chapter_id)
            .bind(fs_status)
            .bind(approval.as_str())
            .bind(&now)
            .bind(existing)
            .execute(&pool)
            .await?;
            existing.to_string()
        } else {
            let new_id = Uuid::new_v4().to_string();
            sqlx::query(
                "INSERT INTO foreshadowing (id, project_id, title, description, first_chapter_id, payoff_chapter_id, status, approval_status, created_at, updated_at)
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(&new_id)
            .bind(&input.project_id)
            .bind(title)
            .bind(&input.description)
            .bind(&input.first_chapter_id)
            .bind(&input.payoff_chapter_id)
            .bind(fs_status)
            .bind(approval.as_str())
            .bind(&now)
            .bind(&now)
            .execute(&pool)
            .await?;
            new_id
        };

        self.list_foreshadowing(&input.project_id)
            .await?
            .into_iter()
            .find(|f| f.id == id)
            .ok_or_else(|| ManjuError::NotFound("伏笔读取失败".to_string()))
    }

    pub async fn set_bible_entity_approval(
        &self,
        project_id: &str,
        entity_type: &str,
        entity_id: &str,
        status: ApprovalStatus,
    ) -> ManjuResult<()> {
        let table = match entity_type {
            "character" => "characters",
            "relationship" => "character_relationships",
            "world_rule" => "world_rules",
            "faction" => "factions",
            "timeline_event" => "timeline_events",
            "foreshadowing" => "foreshadowing",
            "book_analysis" => "book_analyses",
            other => {
                return Err(ManjuError::Validation(format!(
                    "不支持的圣经实体类型: {other}"
                )));
            }
        };
        let pool = self.get_project_pool_for_id(project_id).await?;
        let now = now_utc_iso();
        let sql = format!("UPDATE {table} SET approval_status = ?, updated_at = ? WHERE id = ?");
        let res = sqlx::query(&sql)
            .bind(status.as_str())
            .bind(&now)
            .bind(entity_id)
            .execute(&pool)
            .await?;
        if res.rows_affected() == 0 {
            return Err(ManjuError::NotFound(format!(
                "未找到实体 {entity_type}/{entity_id}"
            )));
        }
        Ok(())
    }

    /// 彻底删除单条无用或误提取的小说圣经条目，并同步清理其证据链接与历史修订。
    pub async fn delete_bible_entity(
        &self,
        project_id: &str,
        entity_type: &str,
        entity_id: &str,
    ) -> ManjuResult<()> {
        let table = match entity_type {
            "character" => "characters",
            "relationship" => "character_relationships",
            "world_rule" => "world_rules",
            "faction" => "factions",
            "timeline_event" => "timeline_events",
            "foreshadowing" => "foreshadowing",
            other => {
                return Err(ManjuError::Validation(format!(
                    "不支持删除的圣经实体类型: {other}"
                )));
            }
        };

        let pool = self.get_project_pool_for_id(project_id).await?;
        let mut tx = pool.begin().await?;

        if entity_type == "character" {
            // 若该人物存在已锁定的视觉档案，阻止误删
            let visual_locked: Option<i64> = sqlx::query_scalar(
                "SELECT is_locked FROM character_visual_profiles WHERE project_id = ? AND character_id = ?",
            )
            .bind(project_id)
            .bind(entity_id)
            .fetch_optional(&mut *tx)
            .await?;
            if visual_locked == Some(1) {
                return Err(ManjuError::Conflict(
                    "该人物在「人物视觉设定」中已锁定，请先解锁后再删除".to_string(),
                ));
            }
            sqlx::query(
                "DELETE FROM character_relationships WHERE project_id = ? AND (source_character_id = ? OR target_character_id = ?)",
            )
            .bind(project_id)
            .bind(entity_id)
            .bind(entity_id)
            .execute(&mut *tx)
            .await?;
            sqlx::query("DELETE FROM character_aliases WHERE character_id = ?")
                .bind(entity_id)
                .execute(&mut *tx)
                .await?;
        }

        if entity_type == "faction" {
            sqlx::query(
                "UPDATE characters SET faction_id = NULL WHERE project_id = ? AND faction_id = ?",
            )
            .bind(project_id)
            .bind(entity_id)
            .execute(&mut *tx)
            .await?;
        }

        sqlx::query("DELETE FROM evidence_links WHERE target_type = ? AND target_id = ?")
            .bind(entity_type)
            .bind(entity_id)
            .execute(&mut *tx)
            .await?;
        sqlx::query(
            "DELETE FROM entity_revisions WHERE project_id = ? AND entity_type = ? AND entity_id = ?",
        )
        .bind(project_id)
        .bind(entity_type)
        .bind(entity_id)
        .execute(&mut *tx)
        .await?;

        let sql = format!("DELETE FROM {table} WHERE project_id = ? AND id = ?");
        let res = sqlx::query(&sql)
            .bind(project_id)
            .bind(entity_id)
            .execute(&mut *tx)
            .await?;
        if res.rows_affected() == 0 {
            return Err(ManjuError::NotFound(format!(
                "未找到实体 {entity_type}/{entity_id}"
            )));
        }

        tx.commit().await?;
        Ok(())
    }

    /// 批量彻底清理所有已驳回（rejected）的小说圣经条目，返回删除总条数。
    pub async fn purge_rejected_bible_entities(
        &self,
        project_id: &str,
        entity_type: Option<&str>,
    ) -> ManjuResult<u64> {
        let targets: Vec<&str> = match entity_type {
            Some(t) => vec![t],
            None => vec![
                "relationship",
                "character",
                "world_rule",
                "faction",
                "timeline_event",
                "foreshadowing",
            ],
        };
        let pool = self.get_project_pool_for_id(project_id).await?;
        let mut deleted = 0_u64;

        for et in targets {
            let table = match et {
                "character" => "characters",
                "relationship" => "character_relationships",
                "world_rule" => "world_rules",
                "faction" => "factions",
                "timeline_event" => "timeline_events",
                "foreshadowing" => "foreshadowing",
                other => {
                    return Err(ManjuError::Validation(format!(
                        "不支持清理的圣经实体类型: {other}"
                    )));
                }
            };
            let sql = format!(
                "SELECT id FROM {table} WHERE project_id = ? AND approval_status = 'rejected'"
            );
            let ids: Vec<String> = sqlx::query_scalar(&sql)
                .bind(project_id)
                .fetch_all(&pool)
                .await?;
            for id in ids {
                if self.delete_bible_entity(project_id, et, &id).await.is_ok() {
                    deleted += 1;
                }
            }
        }
        Ok(deleted)
    }

    pub async fn list_entity_evidence(
        &self,
        project_id: &str,
        target_type: &str,
        target_id: &str,
    ) -> ManjuResult<Vec<EvidenceItemDto>> {
        let pool = self.get_project_pool_for_id(project_id).await?;
        let rows = sqlx::query(
            "SELECT e.id, e.target_type, e.target_id, e.evidence_type, e.quote,
                    e.chapter_id, c.chapter_number, c.title AS chapter_title,
                    e.segment_id, s.segment_index, e.is_verified, e.confidence
             FROM evidence_links e
             JOIN chapters c ON c.id = e.chapter_id
             JOIN source_segments s ON s.id = e.segment_id
             WHERE e.target_type = ? AND e.target_id = ?
             ORDER BY e.is_verified DESC, c.chapter_number ASC, s.segment_index ASC",
        )
        .bind(target_type)
        .bind(target_id)
        .fetch_all(&pool)
        .await?;

        rows.into_iter()
            .map(|r| {
                Ok(EvidenceItemDto {
                    id: r.try_get("id")?,
                    target_type: r.try_get("target_type")?,
                    target_id: r.try_get("target_id")?,
                    evidence_type: r.try_get("evidence_type")?,
                    quote: r.try_get("quote")?,
                    chapter_id: r.try_get("chapter_id")?,
                    chapter_number: r.try_get("chapter_number")?,
                    chapter_title: r.try_get("chapter_title")?,
                    segment_id: r.try_get("segment_id")?,
                    segment_index: r.try_get("segment_index")?,
                    is_verified: r.try_get::<i64, _>("is_verified")? != 0,
                    confidence: r.try_get("confidence")?,
                })
            })
            .collect::<Result<Vec<_>, sqlx::Error>>()
            .map_err(Into::into)
    }
}

async fn record_entity_revision(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    project_id: &str,
    entity_type: &str,
    entity_id: &str,
    status: ApprovalStatus,
    snapshot: serde_json::Value,
    now: &str,
) -> ManjuResult<()> {
    let next_rev: i64 = sqlx::query_scalar(
        "SELECT COALESCE(MAX(revision_no), 0) + 1 FROM entity_revisions WHERE entity_type = ? AND entity_id = ?",
    )
    .bind(entity_type)
    .bind(entity_id)
    .fetch_one(&mut **tx)
    .await?;

    sqlx::query(
        "INSERT INTO entity_revisions (id, project_id, entity_type, entity_id, revision_no, snapshot_json, approval_status, created_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(Uuid::new_v4().to_string())
    .bind(project_id)
    .bind(entity_type)
    .bind(entity_id)
    .bind(next_rev)
    .bind(snapshot.to_string())
    .bind(status.as_str())
    .bind(now)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

fn now_utc_iso() -> String {
    Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}
