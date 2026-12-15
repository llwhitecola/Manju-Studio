use manju_core::{
    AppErrorDto, ChapterSegmentsPage, ChapterSummaryDto, CreateChapterInput, ImportCommitRequest,
    ImportPreviewRequest, ImportPreviewResult, ImportProgressEvent, MergeChaptersInput,
    SearchHitDto, SourceDocumentSummary, SplitChapterInput,
};
use tauri::State;
use tauri::ipc::Channel;

use crate::app_state::AppState;

#[tauri::command]
pub async fn novel_import_preview(
    state: State<'_, AppState>,
    request: ImportPreviewRequest,
    on_progress: Channel<ImportProgressEvent>,
) -> Result<ImportPreviewResult, AppErrorDto> {
    let project_id = request.project_id.clone();
    let cancel = state.register_import_cancel(&project_id).await;
    let res = state
        .core
        .preview_novel_import(request, cancel, |evt| {
            let _ = on_progress.send(evt);
        })
        .await
        .map_err(|e| e.to_dto());
    state.clear_import_cancel(&project_id).await;
    res
}

#[tauri::command]
pub async fn novel_import_commit(
    state: State<'_, AppState>,
    request: ImportCommitRequest,
    on_progress: Channel<ImportProgressEvent>,
) -> Result<SourceDocumentSummary, AppErrorDto> {
    let project_id = request.project_id.clone();
    let cancel = state.register_import_cancel(&project_id).await;
    let res = state
        .core
        .commit_novel_import(request, cancel, |evt| {
            let _ = on_progress.send(evt);
        })
        .await
        .map_err(|e| e.to_dto());
    state.clear_import_cancel(&project_id).await;
    res
}

#[tauri::command]
pub async fn novel_import_cancel(
    state: State<'_, AppState>,
    project_id: String,
) -> Result<bool, AppErrorDto> {
    Ok(state.cancel_import(&project_id).await)
}

#[tauri::command]
pub async fn source_document_list(
    state: State<'_, AppState>,
    project_id: String,
) -> Result<Vec<SourceDocumentSummary>, AppErrorDto> {
    state
        .core
        .list_source_documents(&project_id)
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn chapter_list(
    state: State<'_, AppState>,
    project_id: String,
    document_id: Option<String>,
) -> Result<Vec<ChapterSummaryDto>, AppErrorDto> {
    state
        .core
        .list_chapters(&project_id, document_id.as_deref())
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn chapter_get_segments(
    state: State<'_, AppState>,
    project_id: String,
    chapter_id: String,
    offset: Option<i64>,
    limit: Option<i64>,
) -> Result<ChapterSegmentsPage, AppErrorDto> {
    state
        .core
        .get_chapter_segments(
            &project_id,
            &chapter_id,
            offset.unwrap_or(0),
            limit.unwrap_or(100),
        )
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn chapter_rename(
    state: State<'_, AppState>,
    project_id: String,
    chapter_id: String,
    title: String,
    volume_title: Option<String>,
) -> Result<ChapterSummaryDto, AppErrorDto> {
    state
        .core
        .rename_chapter(&project_id, &chapter_id, &title, volume_title)
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn chapter_toggle_ignore(
    state: State<'_, AppState>,
    project_id: String,
    chapter_id: String,
    is_ignored: bool,
) -> Result<ChapterSummaryDto, AppErrorDto> {
    state
        .core
        .toggle_chapter_ignore(&project_id, &chapter_id, is_ignored)
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn chapter_create(
    state: State<'_, AppState>,
    input: CreateChapterInput,
) -> Result<ChapterSummaryDto, AppErrorDto> {
    state
        .core
        .create_chapter(input)
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn chapter_split(
    state: State<'_, AppState>,
    input: SplitChapterInput,
) -> Result<ChapterSummaryDto, AppErrorDto> {
    state
        .core
        .split_chapter(input)
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn chapter_merge(
    state: State<'_, AppState>,
    input: MergeChaptersInput,
) -> Result<ChapterSummaryDto, AppErrorDto> {
    state
        .core
        .merge_chapters(input)
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn chapter_reorder(
    state: State<'_, AppState>,
    project_id: String,
    document_id: String,
    ordered_chapter_ids: Vec<String>,
) -> Result<Vec<ChapterSummaryDto>, AppErrorDto> {
    state
        .core
        .reorder_chapters(&project_id, &document_id, &ordered_chapter_ids)
        .await
        .map_err(|e| e.to_dto())
}

#[tauri::command]
pub async fn novel_search(
    state: State<'_, AppState>,
    project_id: String,
    query: String,
    chapter_id: Option<String>,
    limit: Option<i64>,
) -> Result<Vec<SearchHitDto>, AppErrorDto> {
    state
        .core
        .search_novel(&project_id, &query, chapter_id.as_deref(), limit)
        .await
        .map_err(|e| e.to_dto())
}
