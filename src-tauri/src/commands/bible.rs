use manju_core::{
    AppErrorDto, ApprovalStatus, CharacterDto, EvidenceItemDto, FactionDto, ForeshadowingDto,
    RelationshipDto, TimelineEventDto, UpsertCharacterInput, UpsertFactionInput,
    UpsertForeshadowingInput, UpsertRelationshipInput, UpsertTimelineEventInput,
    UpsertWorldRuleInput, WorldRuleDto,
};
use tauri::State;

use crate::app_state::AppState;

#[tauri::command]
pub async fn bible_characters_list(
    state: State<'_, AppState>,
    project_id: String,
) -> Result<Vec<CharacterDto>, AppErrorDto> {
    state
        .core
        .list_characters(&project_id)
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn bible_character_upsert(
    state: State<'_, AppState>,
    input: UpsertCharacterInput,
) -> Result<CharacterDto, AppErrorDto> {
    state
        .core
        .upsert_character(input)
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn bible_relationships_list(
    state: State<'_, AppState>,
    project_id: String,
) -> Result<Vec<RelationshipDto>, AppErrorDto> {
    state
        .core
        .list_relationships(&project_id)
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn bible_relationship_upsert(
    state: State<'_, AppState>,
    input: UpsertRelationshipInput,
) -> Result<RelationshipDto, AppErrorDto> {
    state
        .core
        .upsert_relationship(input)
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn bible_world_rules_list(
    state: State<'_, AppState>,
    project_id: String,
) -> Result<Vec<WorldRuleDto>, AppErrorDto> {
    state
        .core
        .list_world_rules(&project_id)
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn bible_world_rule_upsert(
    state: State<'_, AppState>,
    input: UpsertWorldRuleInput,
) -> Result<WorldRuleDto, AppErrorDto> {
    state
        .core
        .upsert_world_rule(input)
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn bible_factions_list(
    state: State<'_, AppState>,
    project_id: String,
) -> Result<Vec<FactionDto>, AppErrorDto> {
    state
        .core
        .list_factions(&project_id)
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn bible_faction_upsert(
    state: State<'_, AppState>,
    input: UpsertFactionInput,
) -> Result<FactionDto, AppErrorDto> {
    state
        .core
        .upsert_faction(input)
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn bible_timeline_list(
    state: State<'_, AppState>,
    project_id: String,
) -> Result<Vec<TimelineEventDto>, AppErrorDto> {
    state
        .core
        .list_timeline_events(&project_id)
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn bible_timeline_upsert(
    state: State<'_, AppState>,
    input: UpsertTimelineEventInput,
) -> Result<TimelineEventDto, AppErrorDto> {
    state
        .core
        .upsert_timeline_event(input)
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn bible_foreshadowing_list(
    state: State<'_, AppState>,
    project_id: String,
) -> Result<Vec<ForeshadowingDto>, AppErrorDto> {
    state
        .core
        .list_foreshadowing(&project_id)
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn bible_foreshadowing_upsert(
    state: State<'_, AppState>,
    input: UpsertForeshadowingInput,
) -> Result<ForeshadowingDto, AppErrorDto> {
    state
        .core
        .upsert_foreshadowing(input)
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn bible_entity_set_approval(
    state: State<'_, AppState>,
    project_id: String,
    entity_type: String,
    entity_id: String,
    status: ApprovalStatus,
) -> Result<(), AppErrorDto> {
    state
        .core
        .set_bible_entity_approval(&project_id, &entity_type, &entity_id, status)
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn bible_entity_delete(
    state: State<'_, AppState>,
    project_id: String,
    entity_type: String,
    entity_id: String,
) -> Result<(), AppErrorDto> {
    state
        .core
        .delete_bible_entity(&project_id, &entity_type, &entity_id)
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn bible_purge_rejected(
    state: State<'_, AppState>,
    project_id: String,
    entity_type: Option<String>,
) -> Result<u64, AppErrorDto> {
    state
        .core
        .purge_rejected_bible_entities(&project_id, entity_type.as_deref())
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn bible_evidence_list(
    state: State<'_, AppState>,
    project_id: String,
    target_type: String,
    target_id: String,
) -> Result<Vec<EvidenceItemDto>, AppErrorDto> {
    state
        .core
        .list_entity_evidence(&project_id, &target_type, &target_id)
        .await
        .map_err(|e| e.to_dto())
}
