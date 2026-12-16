use manju_core::{
    AdaptationPlanDto, AppErrorDto, EpisodeOutlineDto, GenerateAdaptationPlanInput,
    GenerateEpisodesInput, SeasonDto, UpdateAdaptationPlanInput, UpsertEpisodeOutlineInput,
    UpsertSeasonInput,
};
use tauri::State;

use crate::app_state::AppState;

#[tauri::command]
pub async fn adaptation_plan_generate(
    state: State<'_, AppState>,
    input: GenerateAdaptationPlanInput,
) -> Result<AdaptationPlanDto, AppErrorDto> {
    state
        .core
        .generate_adaptation_plan(input)
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn adaptation_plan_list(
    state: State<'_, AppState>,
    project_id: String,
) -> Result<Vec<AdaptationPlanDto>, AppErrorDto> {
    state
        .core
        .list_adaptation_plans(&project_id)
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn adaptation_plan_update(
    state: State<'_, AppState>,
    input: UpdateAdaptationPlanInput,
) -> Result<AdaptationPlanDto, AppErrorDto> {
    state
        .core
        .update_adaptation_plan(input)
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn season_list(
    state: State<'_, AppState>,
    project_id: String,
    plan_id: Option<String>,
) -> Result<Vec<SeasonDto>, AppErrorDto> {
    state
        .core
        .list_seasons(&project_id, plan_id.as_deref())
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn season_upsert(
    state: State<'_, AppState>,
    input: UpsertSeasonInput,
) -> Result<SeasonDto, AppErrorDto> {
    state
        .core
        .upsert_season(input)
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn episode_outlines_generate(
    state: State<'_, AppState>,
    input: GenerateEpisodesInput,
) -> Result<Vec<EpisodeOutlineDto>, AppErrorDto> {
    state
        .core
        .generate_episode_outlines(input)
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn episode_list(
    state: State<'_, AppState>,
    project_id: String,
    season_id: String,
) -> Result<Vec<EpisodeOutlineDto>, AppErrorDto> {
    state
        .core
        .list_episodes(&project_id, &season_id)
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn episode_upsert(
    state: State<'_, AppState>,
    input: UpsertEpisodeOutlineInput,
) -> Result<EpisodeOutlineDto, AppErrorDto> {
    state
        .core
        .upsert_episode(input)
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn episode_reorder(
    state: State<'_, AppState>,
    project_id: String,
    season_id: String,
    ordered_episode_ids: Vec<String>,
) -> Result<Vec<EpisodeOutlineDto>, AppErrorDto> {
    state
        .core
        .reorder_episodes(&project_id, &season_id, &ordered_episode_ids)
        .await
        .map_err(|e| e.to_dto())
}
