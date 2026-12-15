use manju_core::{
    AiTaskType, AppErrorDto, ModelInfo, ModelProfileDetail, ProviderHealth, TaskRouteDto,
    UpsertModelProfileInput,
};
use tauri::State;

use crate::app_state::AppState;

#[tauri::command]
pub async fn model_profile_list_detail(
    state: State<'_, AppState>,
) -> Result<Vec<ModelProfileDetail>, AppErrorDto> {
    state
        .core
        .list_model_profiles_detail()
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn model_profile_upsert(
    state: State<'_, AppState>,
    input: UpsertModelProfileInput,
) -> Result<ModelProfileDetail, AppErrorDto> {
    state
        .core
        .upsert_model_profile(input)
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn model_profile_delete(
    state: State<'_, AppState>,
    id: String,
) -> Result<(), AppErrorDto> {
    state
        .core
        .delete_model_profile(&id)
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn model_profile_test(
    state: State<'_, AppState>,
    id: String,
) -> Result<ProviderHealth, AppErrorDto> {
    state
        .core
        .test_model_profile(&id)
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn model_profile_list_remote_models(
    state: State<'_, AppState>,
    id: String,
) -> Result<Vec<ModelInfo>, AppErrorDto> {
    state
        .core
        .list_remote_models(&id)
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn task_route_get_all(
    state: State<'_, AppState>,
) -> Result<Vec<TaskRouteDto>, AppErrorDto> {
    state
        .core
        .get_all_task_routes()
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn task_route_update(
    state: State<'_, AppState>,
    task_type: AiTaskType,
    model_profile_id: Option<String>,
) -> Result<Vec<TaskRouteDto>, AppErrorDto> {
    state
        .core
        .set_task_route(task_type, model_profile_id)
        .await
        .map_err(|e| e.to_dto())
}
