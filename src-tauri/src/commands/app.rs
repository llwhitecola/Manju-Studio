use manju_core::{AppBootstrapInfo, AppErrorDto, ModelProfileSummary, PrivacyMode};
use tauri::State;

use crate::app_state::AppState;

#[tauri::command]
pub async fn app_bootstrap(state: State<'_, AppState>) -> Result<AppBootstrapInfo, AppErrorDto> {
    state.core.bootstrap_info().await.map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn privacy_policy_get(state: State<'_, AppState>) -> Result<PrivacyMode, AppErrorDto> {
    state.core.get_privacy_mode().await.map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn privacy_policy_update(
    state: State<'_, AppState>,
    mode: PrivacyMode,
) -> Result<PrivacyMode, AppErrorDto> {
    state
        .core
        .set_privacy_mode(mode)
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn model_profile_list(
    state: State<'_, AppState>,
) -> Result<Vec<ModelProfileSummary>, AppErrorDto> {
    state
        .core
        .list_model_profiles()
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn app_set_onboarding_completed(
    state: State<'_, AppState>,
    completed: bool,
) -> Result<bool, AppErrorDto> {
    state
        .core
        .set_onboarding_completed(completed)
        .await
        .map_err(|e| e.to_dto())
}
