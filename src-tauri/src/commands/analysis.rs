use manju_core::{
    AiRunRawOutputDto, AnalysisDashboardDto, AnalysisDispatchPlan, AppErrorDto, BookAnalysisDto,
    ChapterAnalysisDetailDto, JobStepDto, JobSummary,
};
use tauri::{AppHandle, Emitter, State};

use crate::app_state::AppState;

#[tauri::command]
pub async fn analysis_dashboard_get(
    state: State<'_, AppState>,
    project_id: String,
) -> Result<AnalysisDashboardDto, AppErrorDto> {
    let _ = state.core.recover_stale_jobs(&project_id).await;
    state
        .core
        .get_analysis_dashboard(&project_id)
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn analysis_dispatch_preview(
    state: State<'_, AppState>,
    project_id: String,
    chapter_ids: Option<Vec<String>>,
    job_id: Option<String>,
) -> Result<AnalysisDispatchPlan, AppErrorDto> {
    state
        .core
        .preview_analysis_dispatch(&project_id, chapter_ids, job_id.as_deref())
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn analysis_start(
    app: AppHandle,
    state: State<'_, AppState>,
    project_id: String,
    chapter_ids: Option<Vec<String>>,
    force_rerun: Option<bool>,
    confirmation_key: Option<String>,
) -> Result<JobSummary, AppErrorDto> {
    let job = state
        .core
        .enqueue_confirmed_analysis_job(
            &project_id,
            chapter_ids,
            force_rerun.unwrap_or(false),
            confirmation_key.as_deref(),
        )
        .await
        .map_err(|e| e.to_dto())?;
    if job.status != "pending" || job.progress > 0.0 {
        return Ok(job);
    }
    launch_job(
        app,
        &state,
        &project_id,
        &job.id,
        false,
        confirmation_key.as_deref(),
    )
    .await
}

#[tauri::command]
pub async fn job_resume(
    app: AppHandle,
    state: State<'_, AppState>,
    project_id: String,
    job_id: String,
    confirmation_key: Option<String>,
) -> Result<JobSummary, AppErrorDto> {
    launch_job(
        app,
        &state,
        &project_id,
        &job_id,
        false,
        confirmation_key.as_deref(),
    )
    .await
}

async fn launch_job(
    app: AppHandle,
    state: &AppState,
    project_id: &str,
    job_id: &str,
    retry: bool,
    confirmation_key: Option<&str>,
) -> Result<JobSummary, AppErrorDto> {
    let mut job = state
        .core
        .get_job_summary(project_id, job_id)
        .await
        .map_err(|e| e.to_dto())?;
    let execution = state
        .core
        .start_analysis_execution(project_id, job_id, retry, confirmation_key)
        .await
        .map_err(|e| e.to_dto())?;
    let core = state.core.clone();
    let jid = job_id.to_string();
    let pid = project_id.to_string();
    let _ = app.emit("job:status_changed", &jid);
    let app_progress = app.clone();
    tauri::async_runtime::spawn(async move {
        let res = core
            .execute_analysis_job_with_progress(execution, move |changed_id| {
                let _ = app_progress.emit("job:status_changed", changed_id);
            })
            .await;
        if let Err(err) = res {
            tracing::warn!(job_id = %jid, error = %err, "Analysis execution failed");
            let _ = app.emit("job:execution_error", (&pid, err.to_dto()));
        }
        let _ = app.emit("job:status_changed", &jid);
    });
    job.status = "running".to_string();
    job.current_step = Some("等待执行章节".to_string());
    job.last_error = None;
    Ok(job)
}

#[tauri::command]
pub async fn job_pause(
    app: AppHandle,
    state: State<'_, AppState>,
    project_id: String,
    job_id: String,
) -> Result<JobSummary, AppErrorDto> {
    let res = state
        .core
        .pause_job(&project_id, &job_id)
        .await
        .map_err(|e| e.to_dto())?;
    let _ = app.emit("job:status_changed", &job_id);
    Ok(res)
}

#[tauri::command]
pub async fn job_resolve_unknown_step(
    app: AppHandle,
    state: State<'_, AppState>,
    project_id: String,
    job_id: String,
    step_id: String,
    action: String,
) -> Result<JobSummary, AppErrorDto> {
    let res = state
        .core
        .resolve_unknown_outcome_step(&project_id, &job_id, &step_id, &action)
        .await
        .map_err(|e| e.to_dto())?;
    let _ = app.emit("job:status_changed", &job_id);
    Ok(res)
}

#[tauri::command]
pub async fn job_resolve_all_unknown_steps(
    app: AppHandle,
    state: State<'_, AppState>,
    project_id: String,
    job_id: Option<String>,
    action: String,
) -> Result<i64, AppErrorDto> {
    let count = state
        .core
        .resolve_all_unknown_steps(&project_id, job_id.as_deref(), &action)
        .await
        .map_err(|e| e.to_dto())?;
    let _ = app.emit("job:status_changed", job_id.as_deref().unwrap_or(""));
    Ok(count)
}

#[tauri::command]
pub async fn job_delete_finished(
    app: AppHandle,
    state: State<'_, AppState>,
    project_id: String,
    job_id: Option<String>,
) -> Result<i64, AppErrorDto> {
    let count = state
        .core
        .delete_finished_jobs(&project_id, job_id.as_deref())
        .await
        .map_err(|e| e.to_dto())?;
    let _ = app.emit("job:status_changed", job_id.as_deref().unwrap_or(""));
    Ok(count)
}

#[tauri::command]
pub async fn job_cancel(
    app: AppHandle,
    state: State<'_, AppState>,
    project_id: String,
    job_id: String,
) -> Result<JobSummary, AppErrorDto> {
    let res = state
        .core
        .cancel_job(&project_id, &job_id)
        .await
        .map_err(|e| e.to_dto())?;
    let _ = app.emit("job:status_changed", &job_id);
    Ok(res)
}

#[tauri::command]
pub async fn job_retry(
    app: AppHandle,
    state: State<'_, AppState>,
    project_id: String,
    job_id: String,
    confirmation_key: Option<String>,
) -> Result<JobSummary, AppErrorDto> {
    launch_job(
        app,
        &state,
        &project_id,
        &job_id,
        true,
        confirmation_key.as_deref(),
    )
    .await
}

#[tauri::command]
pub async fn job_steps_list(
    state: State<'_, AppState>,
    project_id: String,
    job_id: String,
) -> Result<Vec<JobStepDto>, AppErrorDto> {
    state
        .core
        .list_job_steps(&project_id, &job_id)
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn analysis_chapter_detail(
    state: State<'_, AppState>,
    project_id: String,
    chapter_id: String,
) -> Result<Option<ChapterAnalysisDetailDto>, AppErrorDto> {
    state
        .core
        .get_chapter_analysis_detail(&project_id, &chapter_id)
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn analysis_cross_chapter_merge(
    state: State<'_, AppState>,
    project_id: String,
) -> Result<usize, AppErrorDto> {
    state
        .core
        .run_cross_chapter_merge(&project_id)
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn analysis_book_synthesize(
    state: State<'_, AppState>,
    project_id: String,
) -> Result<BookAnalysisDto, AppErrorDto> {
    state
        .core
        .run_book_synthesis(&project_id)
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn analysis_book_get(
    state: State<'_, AppState>,
    project_id: String,
) -> Result<Option<BookAnalysisDto>, AppErrorDto> {
    state
        .core
        .get_latest_book_analysis(&project_id)
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn ai_runs_list(
    state: State<'_, AppState>,
    project_id: String,
    limit: Option<i64>,
) -> Result<Vec<AiRunRawOutputDto>, AppErrorDto> {
    state
        .core
        .list_recent_ai_runs(&project_id, limit)
        .await
        .map_err(|e| e.to_dto())
}
