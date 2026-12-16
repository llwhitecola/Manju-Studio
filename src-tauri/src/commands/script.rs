use manju_core::script::estimate_script_duration;
use manju_core::{
    AppErrorDto, DurationReport, GenerateScriptInput, RegenerateSceneInput, SaveScriptDraftInput,
    SceneItem, ScriptDiffDto, ScriptVersionDto,
};
use tauri::State;

use crate::app_state::AppState;

#[tauri::command]
pub async fn script_generate_episode(
    state: State<'_, AppState>,
    input: GenerateScriptInput,
) -> Result<ScriptVersionDto, AppErrorDto> {
    state
        .core
        .generate_episode_script(input)
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn script_regenerate_scene(
    state: State<'_, AppState>,
    input: RegenerateSceneInput,
) -> Result<ScriptVersionDto, AppErrorDto> {
    state
        .core
        .regenerate_single_scene(input)
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn script_save_draft(
    state: State<'_, AppState>,
    input: SaveScriptDraftInput,
) -> Result<ScriptVersionDto, AppErrorDto> {
    state
        .core
        .save_script_draft(input)
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn script_approve_version(
    state: State<'_, AppState>,
    project_id: String,
    episode_id: String,
    version_id: String,
) -> Result<ScriptVersionDto, AppErrorDto> {
    state
        .core
        .approve_script_version(&project_id, &episode_id, &version_id)
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn script_versions_list(
    state: State<'_, AppState>,
    project_id: String,
    episode_id: String,
) -> Result<Vec<ScriptVersionDto>, AppErrorDto> {
    state
        .core
        .list_script_versions(&project_id, &episode_id)
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn script_diff_versions(
    state: State<'_, AppState>,
    project_id: String,
    version_a_id: String,
    version_b_id: String,
) -> Result<ScriptDiffDto, AppErrorDto> {
    state
        .core
        .diff_script_versions(&project_id, &version_a_id, &version_b_id)
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub fn script_estimate_duration(
    mut scenes: Vec<SceneItem>,
    chars_per_minute: Option<f64>,
) -> DurationReport {
    estimate_script_duration(&mut scenes, chars_per_minute)
}
