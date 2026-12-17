use manju_core::{
    AppErrorDto, CharacterVisualAssetDto, CharacterVisualLookDto, CharacterVisualOverviewItem,
    CharacterVisualProfileDto, CharacterVisualRevisionDto, ImportCharacterVisualAssetInput,
    UpdateCharacterVisualAssetInput, UpsertCharacterVisualLookInput,
    UpsertCharacterVisualProfileInput, VisualExportRequest, VisualExportResultDto,
    VisualLockedSections,
};
use tauri::State;

use crate::app_state::AppState;

#[tauri::command]
pub async fn visual_profile_list(
    state: State<'_, AppState>,
    project_id: String,
) -> Result<Vec<CharacterVisualOverviewItem>, AppErrorDto> {
    state
        .core
        .list_character_visual_profiles(&project_id)
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn visual_profile_get(
    state: State<'_, AppState>,
    project_id: String,
    character_id: String,
) -> Result<Option<CharacterVisualProfileDto>, AppErrorDto> {
    state
        .core
        .get_character_visual_profile(&project_id, &character_id)
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn visual_profile_upsert(
    state: State<'_, AppState>,
    input: UpsertCharacterVisualProfileInput,
) -> Result<CharacterVisualProfileDto, AppErrorDto> {
    state
        .core
        .upsert_character_visual_profile(input)
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn visual_profile_delete(
    state: State<'_, AppState>,
    project_id: String,
    character_id: String,
) -> Result<(), AppErrorDto> {
    state
        .core
        .delete_character_visual_profile(&project_id, &character_id)
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn visual_profile_approve(
    state: State<'_, AppState>,
    project_id: String,
    character_id: String,
    status: String,
) -> Result<CharacterVisualProfileDto, AppErrorDto> {
    state
        .core
        .approve_character_visual_profile(&project_id, &character_id, &status)
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn visual_profile_set_lock(
    state: State<'_, AppState>,
    project_id: String,
    character_id: String,
    locked: bool,
    sections: Option<VisualLockedSections>,
) -> Result<CharacterVisualProfileDto, AppErrorDto> {
    state
        .core
        .set_character_visual_profile_lock(&project_id, &character_id, locked, sections)
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn visual_look_list(
    state: State<'_, AppState>,
    project_id: String,
    character_id: String,
) -> Result<Vec<CharacterVisualLookDto>, AppErrorDto> {
    state
        .core
        .list_character_visual_looks(&project_id, &character_id)
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn visual_look_get(
    state: State<'_, AppState>,
    project_id: String,
    look_id: String,
) -> Result<Option<CharacterVisualLookDto>, AppErrorDto> {
    state
        .core
        .get_character_visual_look(&project_id, &look_id)
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn visual_look_upsert(
    state: State<'_, AppState>,
    input: UpsertCharacterVisualLookInput,
) -> Result<CharacterVisualLookDto, AppErrorDto> {
    state
        .core
        .upsert_character_visual_look(input)
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn visual_look_delete(
    state: State<'_, AppState>,
    project_id: String,
    look_id: String,
) -> Result<(), AppErrorDto> {
    state
        .core
        .delete_character_visual_look(&project_id, &look_id)
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn visual_look_approve(
    state: State<'_, AppState>,
    project_id: String,
    look_id: String,
    status: String,
) -> Result<CharacterVisualLookDto, AppErrorDto> {
    state
        .core
        .approve_character_visual_look(&project_id, &look_id, &status)
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn visual_look_set_lock(
    state: State<'_, AppState>,
    project_id: String,
    look_id: String,
    locked: bool,
) -> Result<CharacterVisualLookDto, AppErrorDto> {
    state
        .core
        .set_character_visual_look_lock(&project_id, &look_id, locked)
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn visual_asset_import(
    state: State<'_, AppState>,
    input: ImportCharacterVisualAssetInput,
) -> Result<CharacterVisualAssetDto, AppErrorDto> {
    state
        .core
        .import_character_visual_asset(input)
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn visual_asset_list(
    state: State<'_, AppState>,
    project_id: String,
    character_id: String,
    look_id: Option<String>,
) -> Result<Vec<CharacterVisualAssetDto>, AppErrorDto> {
    state
        .core
        .list_character_visual_assets(&project_id, &character_id, look_id.as_deref())
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn visual_asset_update(
    state: State<'_, AppState>,
    input: UpdateCharacterVisualAssetInput,
) -> Result<CharacterVisualAssetDto, AppErrorDto> {
    state
        .core
        .update_character_visual_asset(input)
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn visual_asset_delete(
    state: State<'_, AppState>,
    project_id: String,
    asset_id: String,
) -> Result<(), AppErrorDto> {
    state
        .core
        .delete_character_visual_asset(&project_id, &asset_id)
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn visual_asset_read_data_url(
    state: State<'_, AppState>,
    project_id: String,
    asset_id: String,
) -> Result<String, AppErrorDto> {
    state
        .core
        .read_character_visual_asset_data_url(&project_id, &asset_id)
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn visual_revision_list(
    state: State<'_, AppState>,
    project_id: String,
    character_id: String,
) -> Result<Vec<CharacterVisualRevisionDto>, AppErrorDto> {
    state
        .core
        .list_character_visual_revisions(&project_id, &character_id)
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn visual_revision_restore(
    state: State<'_, AppState>,
    project_id: String,
    revision_id: String,
) -> Result<CharacterVisualProfileDto, AppErrorDto> {
    state
        .core
        .restore_character_visual_revision(&project_id, &revision_id)
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn visual_prompt_compose(
    state: State<'_, AppState>,
    project_id: String,
    character_id: String,
    look_id: Option<String>,
) -> Result<String, AppErrorDto> {
    state
        .core
        .compose_character_visual_prompt(&project_id, &character_id, look_id.as_deref())
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn visual_pack_export(
    state: State<'_, AppState>,
    request: VisualExportRequest,
) -> Result<VisualExportResultDto, AppErrorDto> {
    state
        .core
        .export_character_visual_pack(request)
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn visual_profile_ai_extract(
    state: State<'_, AppState>,
    project_id: String,
    character_id: String,
) -> Result<CharacterVisualProfileDto, AppErrorDto> {
    state
        .core
        .extract_character_visual_with_ai(&project_id, &character_id)
        .await
        .map_err(|e| e.to_dto())
}
