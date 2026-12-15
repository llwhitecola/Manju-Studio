use manju_core::{
    AppErrorDto, CreateProjectInput, DeleteProjectInput, JobSummary, ListProjectsQuery,
    ProjectDetail, ProjectStatus, ProjectSummary, UpdateProjectInput,
};
use serde::Serialize;
use tauri::{AppHandle, Emitter, State};

use crate::app_state::AppState;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ProjectChangedEvent {
    action: &'static str,
    project_id: String,
}

fn emit_project_changed(app: &AppHandle, action: &'static str, project_id: &str) {
    let _ = app.emit(
        "project:changed",
        ProjectChangedEvent {
            action,
            project_id: project_id.to_string(),
        },
    );
}

#[tauri::command]
pub async fn project_list(
    state: State<'_, AppState>,
    query: Option<ListProjectsQuery>,
) -> Result<Vec<ProjectSummary>, AppErrorDto> {
    state
        .core
        .list_projects(query.unwrap_or_default())
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn project_create(
    app: AppHandle,
    state: State<'_, AppState>,
    input: CreateProjectInput,
) -> Result<ProjectDetail, AppErrorDto> {
    let created = state
        .core
        .create_project(input)
        .await
        .map_err(|e| e.to_dto())?;
    emit_project_changed(&app, "created", &created.id);
    Ok(created)
}

#[tauri::command]
pub async fn project_get(
    state: State<'_, AppState>,
    id: String,
) -> Result<ProjectDetail, AppErrorDto> {
    state.core.get_project(&id).await.map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn project_update(
    app: AppHandle,
    state: State<'_, AppState>,
    input: UpdateProjectInput,
) -> Result<ProjectDetail, AppErrorDto> {
    let updated = state
        .core
        .update_project(input)
        .await
        .map_err(|e| e.to_dto())?;
    emit_project_changed(&app, "updated", &updated.id);
    Ok(updated)
}

#[tauri::command]
pub async fn project_archive(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    archived: bool,
) -> Result<ProjectDetail, AppErrorDto> {
    let status = if archived {
        ProjectStatus::Archived
    } else {
        ProjectStatus::Active
    };
    let updated = state
        .core
        .set_project_status(&id, status)
        .await
        .map_err(|e| e.to_dto())?;
    emit_project_changed(
        &app,
        if archived { "archived" } else { "unarchived" },
        &updated.id,
    );
    Ok(updated)
}

#[tauri::command]
pub async fn project_duplicate(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    new_name: Option<String>,
) -> Result<ProjectDetail, AppErrorDto> {
    let duplicated = state
        .core
        .duplicate_project(&id, new_name)
        .await
        .map_err(|e| e.to_dto())?;
    emit_project_changed(&app, "duplicated", &duplicated.id);
    Ok(duplicated)
}

#[tauri::command]
pub async fn project_delete(
    app: AppHandle,
    state: State<'_, AppState>,
    input: DeleteProjectInput,
) -> Result<(), AppErrorDto> {
    let id = input.id.clone();
    state
        .core
        .delete_project(input)
        .await
        .map_err(|e| e.to_dto())?;
    emit_project_changed(&app, "deleted", &id);
    Ok(())
}

#[tauri::command]
pub async fn job_list(
    state: State<'_, AppState>,
    project_id: String,
) -> Result<Vec<JobSummary>, AppErrorDto> {
    state
        .core
        .list_project_jobs(&project_id)
        .await
        .map_err(|e| e.to_dto())
}
