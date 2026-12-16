use manju_core::{
    AppErrorDto, BackupResultDto, ExportRequest, ExportResultDto, ProjectDetail, ReviewIssueDto,
    ReviewResultDto, ReviewTargetDto, RunReviewInput,
};
use tauri::State;

use crate::app_state::AppState;

#[tauri::command]
pub async fn review_run_episode(
    state: State<'_, AppState>,
    input: RunReviewInput,
) -> Result<ReviewResultDto, AppErrorDto> {
    state
        .core
        .run_episode_review(input)
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn review_target_get(
    state: State<'_, AppState>,
    project_id: String,
    episode_id: String,
) -> Result<Option<ReviewTargetDto>, AppErrorDto> {
    state
        .core
        .review_target(&project_id, &episode_id)
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn review_issues_list(
    state: State<'_, AppState>,
    project_id: String,
    episode_id: Option<String>,
    script_version_id: Option<String>,
) -> Result<Vec<ReviewIssueDto>, AppErrorDto> {
    state
        .core
        .list_review_issues_for_version(
            &project_id,
            episode_id.as_deref(),
            script_version_id.as_deref(),
        )
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn review_issue_update_status(
    state: State<'_, AppState>,
    project_id: String,
    issue_id: String,
    status: String,
) -> Result<(), AppErrorDto> {
    state
        .core
        .update_review_issue_status(&project_id, &issue_id, &status)
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn export_generate(
    state: State<'_, AppState>,
    request: ExportRequest,
) -> Result<ExportResultDto, AppErrorDto> {
    state
        .core
        .export_project_content(request)
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn project_backup(
    state: State<'_, AppState>,
    project_id: String,
    output_path: Option<String>,
) -> Result<BackupResultDto, AppErrorDto> {
    state
        .core
        .create_project_backup(&project_id, output_path)
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn project_restore(
    state: State<'_, AppState>,
    backup_zip_path: String,
    override_name: Option<String>,
) -> Result<ProjectDetail, AppErrorDto> {
    state
        .core
        .restore_project_backup(&backup_zip_path, override_name)
        .await
        .map_err(|e| e.to_dto())
}
