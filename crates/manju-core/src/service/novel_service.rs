use std::collections::HashMap;
use std::path::{Path, PathBuf};

use chrono::Utc;
use sha2::{Digest, Sha256};
use sqlx::{Row, Sqlite, SqlitePool, Transaction};
use tokio_util::sync::CancellationToken;
use tracing::info;
use uuid::Uuid;

use crate::error::{ManjuError, ManjuResult};
use crate::import::chapter_detector::{count_words, detect_chapters, split_chapter_into_segments};
use crate::import::parse_source_file;
use crate::import::types::{
    ChapterSegmentsPage, ChapterSummaryDto, CreateChapterInput, DetectedChapter,
    ImportCommitRequest, ImportPreviewRequest, ImportPreviewResult, ImportProgressEvent,
    MergeChaptersInput, PreviewChapterDto, SearchHitDto, SegmentDto, SourceDocumentSummary,
    SourceFileType, SplitChapterInput,
};
use crate::retrieval::search_segments;
use crate::service::ManjuCore;

#[derive(Debug, Clone)]
pub(crate) struct StagedImportPreview {
    pub project_id: String,
    pub original_path: PathBuf,
    pub file_name: String,
    pub file_type: SourceFileType,
    pub encoding: String,
    pub content_hash: String,
    pub total_characters: i64,
    pub chapters: Vec<DetectedChapter>,
}

impl ManjuCore {
    pub async fn preview_novel_import<F>(
        &self,
        request: ImportPreviewRequest,
        cancel: CancellationToken,
        mut on_progress: F,
    ) -> ManjuResult<ImportPreviewResult>
    where
        F: FnMut(ImportProgressEvent) + Send,
    {
        // Validate project exists first
        let _ = self.get_project(&request.project_id).await?;

        let source_path = crate::security::validate_safe_input_path(
            &request.file_path,
            &["txt", "epub", "docx"],
        )?;

        let file_name = source_path
            .file_name()
            .and_then(|s| s.to_str())
            .ok_or_else(|| ManjuError::Validation("无法读取文件名".to_string()))?
            .to_string();

        on_progress(ImportProgressEvent {
            stage: "reading".to_string(),
            progress: 0.1,
            message: format!("正在读取文件 {file_name}..."),
        });

        if cancel.is_cancelled() {
            return Err(ManjuError::Cancelled("用户取消了小说解析".to_string()));
        }

        let path_for_blocking = source_path.clone();
        let encoding_override = request.encoding_override.clone();
        let custom_regex = request.custom_chapter_regex.clone();
        let cancel_blocking = cancel.clone();

        let (content_hash, parsed, chapters) = tokio::task::spawn_blocking(move || {
            if cancel_blocking.is_cancelled() {
                return Err(ManjuError::Cancelled("用户取消了小说解析".to_string()));
            }
            let extension = path_for_blocking
                .extension()
                .unwrap_or_default()
                .to_string_lossy();
            let snapshot = tempfile::Builder::new()
                .suffix(&format!(".{extension}"))
                .tempfile()?
                .into_temp_path();
            std::fs::copy(&path_for_blocking, &snapshot)?;
            let hash = compute_file_sha256(&snapshot)?;
            if cancel_blocking.is_cancelled() {
                return Err(ManjuError::Cancelled("用户取消了小说解析".to_string()));
            }
            let parsed = parse_source_file(&snapshot, encoding_override.as_deref())?;
            if cancel_blocking.is_cancelled() {
                return Err(ManjuError::Cancelled("用户取消了小说解析".to_string()));
            }
            let chapters = detect_chapters(&parsed.blocks, custom_regex.as_deref())?;
            Ok((hash, parsed, chapters))
        })
        .await
        .map_err(|e| ManjuError::Internal(format!("后台解析任务异常: {e}")))??;

        on_progress(ImportProgressEvent {
            stage: "detected".to_string(),
            progress: 0.9,
            message: format!("识别到 {} 个章节，正在生成预览...", chapters.len()),
        });

        let total_characters: i64 = chapters.iter().map(|c| c.word_count).sum();
        let preview_chapters: Vec<PreviewChapterDto> = chapters
            .iter()
            .map(|c| PreviewChapterDto {
                chapter_number: c.chapter_number,
                volume_number: c.volume_number,
                volume_title: c.volume_title.clone(),
                title: c.title.clone(),
                word_count: c.word_count,
                start_offset: c.start_offset,
                end_offset: c.end_offset,
                confidence: c.confidence,
                is_ignored: c.is_ignored,
                excerpt: make_excerpt(&c.content, 120),
            })
            .collect();

        let preview_id = Uuid::new_v4().to_string();
        let staged = StagedImportPreview {
            project_id: request.project_id,
            original_path: source_path,
            file_name: file_name.clone(),
            file_type: parsed.file_type,
            encoding: parsed.encoding.clone(),
            content_hash,
            total_characters,
            chapters,
        };

        self.store_staged_preview(preview_id.clone(), staged).await;

        on_progress(ImportProgressEvent {
            stage: "ready".to_string(),
            progress: 1.0,
            message: "章节预览已就绪，请核对目录后确认入库".to_string(),
        });

        Ok(ImportPreviewResult {
            preview_id,
            file_name,
            file_type: parsed.file_type,
            detected_encoding: parsed.encoding,
            total_characters,
            warnings: parsed.warnings,
            chapters: preview_chapters,
        })
    }

    pub async fn commit_novel_import<F>(
        &self,
        request: ImportCommitRequest,
        cancel: CancellationToken,
        mut on_progress: F,
    ) -> ManjuResult<SourceDocumentSummary>
    where
        F: FnMut(ImportProgressEvent) + Send,
    {
        let project = self.get_project(&request.project_id).await?;
        let staged = self
            .get_staged_preview(&request.preview_id)
            .await
            .ok_or_else(|| {
                ManjuError::NotFound("导入预览已过期或不存在，请重新解析文件".to_string())
            })?;

        if staged.project_id != request.project_id {
            return Err(ManjuError::Security("预览 ID 与目标项目不匹配".to_string()));
        }

        if cancel.is_cancelled() {
            return Err(ManjuError::Cancelled("导入入库已取消".to_string()));
        }

        let overrides: HashMap<i64, _> = request
            .chapter_overrides
            .unwrap_or_default()
            .into_iter()
            .map(|o| (o.chapter_number, o))
            .collect();

        let doc_id = Uuid::new_v4().to_string();
        let safe_name = sanitize_filename(&staged.file_name);
        let rel_path = format!("source/{doc_id}_{safe_name}");
        let dest_path = Path::new(&project.root_path).join(&rel_path);

        on_progress(ImportProgressEvent {
            stage: "archiving_source".to_string(),
            progress: 0.1,
            message: "正在留存原著原始文件...".to_string(),
        });

        let original_path = staged.original_path.clone();
        let expected_hash = staged.content_hash.clone();
        let archived = tokio::task::spawn_blocking(move || -> ManjuResult<tempfile::TempPath> {
            let dest_parent = dest_path.parent().expect("archive path has a parent");
            let temp = tempfile::NamedTempFile::new_in(dest_parent)?.into_temp_path();
            let source = crate::security::validate_safe_input_path(
                &original_path.to_string_lossy(),
                &["txt", "epub", "docx"],
            )?;
            std::fs::copy(source, &temp)?;
            if compute_file_sha256(&temp)? != expected_hash {
                return Err(ManjuError::Conflict(
                    "原文件在预览后发生变化，请重新解析并预览后再导入".to_string(),
                ));
            }
            temp.persist_noclobber(&dest_path).map_err(|e| e.error)?;
            Ok(tempfile::TempPath::try_from_path(dest_path)?)
        })
        .await
        .map_err(|e| ManjuError::Internal(format!("归档任务异常: {e}")))??;

        let pool = self.get_project_pool_for_id(&request.project_id).await?;
        let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
        let next_version: i64 = sqlx::query_scalar(
            "SELECT COALESCE(MAX(doc_version), 0) + 1 FROM source_documents WHERE project_id = ?",
        )
        .bind(&request.project_id)
        .fetch_one(&mut *tx)
        .await?;

        let now = now_utc_iso();

        let commit_result: ManjuResult<()> = async {
            sqlx::query(
                "INSERT INTO source_documents (
                    id, project_id, file_name, file_type, original_path, stored_rel_path,
                    content_hash, encoding, character_count, doc_version, import_status,
                    created_at, updated_at
                 ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 'imported', ?, ?)",
            )
            .bind(&doc_id)
            .bind(&request.project_id)
            .bind(&staged.file_name)
            .bind(staged.file_type.as_str())
            .bind(staged.original_path.to_string_lossy().to_string())
            .bind(&rel_path)
            .bind(&staged.content_hash)
            .bind(&staged.encoding)
            .bind(staged.total_characters)
            .bind(next_version)
            .bind(&now)
            .bind(&now)
            .execute(&mut *tx)
            .await?;

            let total = staged.chapters.len().max(1);
            for (idx, chap) in staged.chapters.iter().enumerate() {
                if cancel.is_cancelled() {
                    return Err(ManjuError::Cancelled("用户取消了数据库入库".to_string()));
                }

                let (title, volume_title, is_ignored) =
                    if let Some(ov) = overrides.get(&chap.chapter_number) {
                        let t = ov.title.trim();
                        (
                            if t.is_empty() {
                                chap.title.clone()
                            } else {
                                t.to_string()
                            },
                            ov.volume_title.clone(),
                            ov.is_ignored,
                        )
                    } else {
                        (
                            chap.title.clone(),
                            chap.volume_title.clone(),
                            chap.is_ignored,
                        )
                    };

                let chapter_id = Uuid::new_v4().to_string();
                sqlx::query(
                    "INSERT INTO chapters (
                        id, project_id, document_id, chapter_number, volume_number, volume_title,
                        title, content, word_count, start_offset, end_offset, confidence,
                        is_ignored, analysis_status, created_at, updated_at
                     ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 'pending', ?, ?)",
                )
                .bind(&chapter_id)
                .bind(&request.project_id)
                .bind(&doc_id)
                .bind(chap.chapter_number)
                .bind(chap.volume_number)
                .bind(&volume_title)
                .bind(&title)
                .bind(&chap.content)
                .bind(chap.word_count)
                .bind(chap.start_offset)
                .bind(chap.end_offset)
                .bind(chap.confidence)
                .bind(if is_ignored { 1_i64 } else { 0_i64 })
                .bind(&now)
                .bind(&now)
                .execute(&mut *tx)
                .await?;

                insert_chapter_segments(&mut tx, &chapter_id, &chap.content, &now).await?;

                if idx % 20 == 0 || idx + 1 == total {
                    let frac = 0.15 + 0.8 * ((idx + 1) as f64 / total as f64);
                    on_progress(ImportProgressEvent {
                        stage: "committing".to_string(),
                        progress: frac,
                        message: format!("正在写入章节与全文索引 ({}/{})...", idx + 1, total),
                    });
                }
            }

            // Fill project source_title automatically if currently blank
            if project.source_title.trim().is_empty() {
                let stem = Path::new(&staged.file_name)
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or(&staged.file_name);
                sqlx::query("UPDATE projects SET source_title = ?, updated_at = ? WHERE id = ?")
                    .bind(stem)
                    .bind(&now)
                    .bind(&request.project_id)
                    .execute(&mut *tx)
                    .await?;
            }

            Ok(())
        }
        .await;

        if let Err(err) = commit_result {
            let _ = tx.rollback().await;
            return Err(err);
        }

        tx.commit().await?;
        archived.keep().map_err(|e| e.error)?;
        self.remove_staged_preview(&request.preview_id).await;

        on_progress(ImportProgressEvent {
            stage: "done".to_string(),
            progress: 1.0,
            message: format!("导入完成：共写入 {} 章", staged.chapters.len()),
        });

        info!(
            project_id = %request.project_id,
            document_id = %doc_id,
            chapters = staged.chapters.len(),
            "Committed novel import"
        );

        Ok(SourceDocumentSummary {
            id: doc_id,
            project_id: request.project_id,
            file_name: staged.file_name,
            file_type: staged.file_type.as_str().to_string(),
            content_hash: staged.content_hash,
            encoding: staged.encoding,
            character_count: staged.total_characters,
            doc_version: next_version,
            import_status: "imported".to_string(),
            chapter_count: staged.chapters.len() as i64,
            created_at: now,
        })
    }

    pub async fn list_source_documents(
        &self,
        project_id: &str,
    ) -> ManjuResult<Vec<SourceDocumentSummary>> {
        let pool = self.get_project_pool_for_id(project_id).await?;
        let rows = sqlx::query(
            "SELECT d.id, d.project_id, d.file_name, d.file_type, d.content_hash, d.encoding,
                    d.character_count, d.doc_version, d.import_status, d.created_at,
                    (SELECT COUNT(*) FROM chapters c WHERE c.document_id = d.id) AS chapter_count
             FROM source_documents d
             ORDER BY d.doc_version DESC, d.created_at DESC",
        )
        .fetch_all(&pool)
        .await?;

        let mut list = Vec::with_capacity(rows.len());
        for row in rows {
            list.push(SourceDocumentSummary {
                id: row.try_get("id")?,
                project_id: row.try_get("project_id")?,
                file_name: row.try_get("file_name")?,
                file_type: row.try_get("file_type")?,
                content_hash: row.try_get("content_hash")?,
                encoding: row.try_get("encoding")?,
                character_count: row.try_get("character_count")?,
                doc_version: row.try_get("doc_version")?,
                import_status: row.try_get("import_status")?,
                chapter_count: row.try_get("chapter_count")?,
                created_at: row.try_get("created_at")?,
            });
        }
        Ok(list)
    }

    pub async fn list_chapters(
        &self,
        project_id: &str,
        document_id: Option<&str>,
    ) -> ManjuResult<Vec<ChapterSummaryDto>> {
        let pool = self.get_project_pool_for_id(project_id).await?;
        let target_doc_id = match document_id {
            Some(id) => Some(id.to_string()),
            None => {
                sqlx::query_scalar(
                    "SELECT id FROM source_documents ORDER BY doc_version DESC LIMIT 1",
                )
                .fetch_optional(&pool)
                .await?
            }
        };

        let Some(doc_id) = target_doc_id else {
            return Ok(Vec::new());
        };

        let rows = sqlx::query(
            "SELECT c.id, c.document_id, c.chapter_number, c.volume_number, c.volume_title,
                    c.title, c.word_count, c.start_offset, c.end_offset, c.confidence,
                    c.is_ignored, c.analysis_status,
                    (SELECT COUNT(*) FROM source_segments s WHERE s.chapter_id = c.id) AS segment_count
             FROM chapters c
             WHERE c.document_id = ?
             ORDER BY c.chapter_number ASC",
        )
        .bind(&doc_id)
        .fetch_all(&pool)
        .await?;

        let mut list = Vec::with_capacity(rows.len());
        for row in rows {
            list.push(row_to_chapter_summary(&row)?);
        }
        Ok(list)
    }

    pub async fn get_chapter_segments(
        &self,
        project_id: &str,
        chapter_id: &str,
        offset: i64,
        limit: i64,
    ) -> ManjuResult<ChapterSegmentsPage> {
        let pool = self.get_project_pool_for_id(project_id).await?;
        let chap_row = sqlx::query(
            "SELECT c.id, c.document_id, c.chapter_number, c.volume_number, c.volume_title,
                    c.title, c.word_count, c.start_offset, c.end_offset, c.confidence,
                    c.is_ignored, c.analysis_status,
                    (SELECT COUNT(*) FROM source_segments s WHERE s.chapter_id = c.id) AS segment_count
             FROM chapters c
             WHERE c.id = ?",
        )
        .bind(chapter_id)
        .fetch_optional(&pool)
        .await?
        .ok_or_else(|| ManjuError::NotFound(format!("章节 {chapter_id} 不存在")))?;

        let chapter = row_to_chapter_summary(&chap_row)?;
        let safe_offset = offset.max(0);
        let safe_limit = limit.clamp(1, 500);

        let seg_rows = sqlx::query(
            "SELECT id, chapter_id, segment_index, content, start_offset, end_offset
             FROM source_segments
             WHERE chapter_id = ?
             ORDER BY segment_index ASC
             LIMIT ? OFFSET ?",
        )
        .bind(chapter_id)
        .bind(safe_limit)
        .bind(safe_offset)
        .fetch_all(&pool)
        .await?;

        let mut segments = Vec::with_capacity(seg_rows.len());
        for r in seg_rows {
            segments.push(SegmentDto {
                id: r.try_get("id")?,
                chapter_id: r.try_get("chapter_id")?,
                segment_index: r.try_get("segment_index")?,
                content: r.try_get("content")?,
                start_offset: r.try_get("start_offset")?,
                end_offset: r.try_get("end_offset")?,
            });
        }

        let total_segments = chapter.segment_count;
        Ok(ChapterSegmentsPage {
            chapter,
            total_segments,
            offset: safe_offset,
            limit: safe_limit,
            segments,
        })
    }

    pub async fn rename_chapter(
        &self,
        project_id: &str,
        chapter_id: &str,
        title: &str,
        volume_title: Option<String>,
    ) -> ManjuResult<ChapterSummaryDto> {
        let trimmed = title.trim();
        if trimmed.is_empty() || trimmed.chars().count() > 200 {
            return Err(ManjuError::Validation(
                "章节名称不能为空且不能超过 200 字符".to_string(),
            ));
        }
        let pool = self.get_project_pool_for_id(project_id).await?;
        let now = now_utc_iso();
        let res = sqlx::query(
            "UPDATE chapters SET title = ?, volume_title = ?, updated_at = ? WHERE id = ?",
        )
        .bind(trimmed)
        .bind(
            volume_title
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty()),
        )
        .bind(&now)
        .bind(chapter_id)
        .execute(&pool)
        .await?;

        if res.rows_affected() == 0 {
            return Err(ManjuError::NotFound(format!("章节 {chapter_id} 不存在")));
        }
        fetch_chapter_summary(&pool, chapter_id).await
    }

    pub async fn toggle_chapter_ignore(
        &self,
        project_id: &str,
        chapter_id: &str,
        is_ignored: bool,
    ) -> ManjuResult<ChapterSummaryDto> {
        let pool = self.get_project_pool_for_id(project_id).await?;
        let now = now_utc_iso();
        let res = sqlx::query("UPDATE chapters SET is_ignored = ?, updated_at = ? WHERE id = ?")
            .bind(if is_ignored { 1_i64 } else { 0_i64 })
            .bind(&now)
            .bind(chapter_id)
            .execute(&pool)
            .await?;
        if res.rows_affected() == 0 {
            return Err(ManjuError::NotFound(format!("章节 {chapter_id} 不存在")));
        }
        fetch_chapter_summary(&pool, chapter_id).await
    }

    pub async fn create_chapter(
        &self,
        input: CreateChapterInput,
    ) -> ManjuResult<ChapterSummaryDto> {
        let title = input.title.trim();
        if title.is_empty() || title.chars().count() > 200 {
            return Err(ManjuError::Validation("章节标题不合法".to_string()));
        }
        let content = input.content.replace("\r\n", "\n").trim().to_string();
        if content.is_empty() {
            return Err(ManjuError::Validation("章节正文不能为空".to_string()));
        }

        let pool = self.get_project_pool_for_id(&input.project_id).await?;
        let now = now_utc_iso();
        let mut tx = pool.begin().await?;

        let max_num: i64 = sqlx::query_scalar(
            "SELECT COALESCE(MAX(chapter_number), 0) FROM chapters WHERE document_id = ?",
        )
        .bind(&input.document_id)
        .fetch_one(&mut *tx)
        .await?;

        let insert_num = match input.after_chapter_number {
            Some(after) if after >= 0 && after < max_num => {
                sqlx::query(
                    "UPDATE chapters SET chapter_number = chapter_number + 1, updated_at = ?
                     WHERE document_id = ? AND chapter_number > ?",
                )
                .bind(&now)
                .bind(&input.document_id)
                .bind(after)
                .execute(&mut *tx)
                .await?;
                after + 1
            }
            _ => max_num + 1,
        };

        let chapter_id = Uuid::new_v4().to_string();
        let wc = count_words(&content);
        sqlx::query(
            "INSERT INTO chapters (
                id, project_id, document_id, chapter_number, volume_number, volume_title,
                title, content, word_count, start_offset, end_offset, confidence,
                is_ignored, analysis_status, created_at, updated_at
             ) VALUES (?, ?, ?, ?, NULL, ?, ?, ?, ?, 0, ?, 1.0, 0, 'pending', ?, ?)",
        )
        .bind(&chapter_id)
        .bind(&input.project_id)
        .bind(&input.document_id)
        .bind(insert_num)
        .bind(
            input
                .volume_title
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty()),
        )
        .bind(title)
        .bind(&content)
        .bind(wc)
        .bind(content.len() as i64)
        .bind(&now)
        .bind(&now)
        .execute(&mut *tx)
        .await?;

        insert_chapter_segments(&mut tx, &chapter_id, &content, &now).await?;
        tx.commit().await?;

        fetch_chapter_summary(&pool, &chapter_id).await
    }

    pub async fn split_chapter(&self, input: SplitChapterInput) -> ManjuResult<ChapterSummaryDto> {
        let new_title = input.new_title.trim();
        if new_title.is_empty() || new_title.chars().count() > 200 {
            return Err(ManjuError::Validation("新章节标题不能为空".to_string()));
        }

        let pool = self.get_project_pool_for_id(&input.project_id).await?;
        let now = now_utc_iso();
        let mut tx = pool.begin().await?;

        let chap = sqlx::query(
            "SELECT document_id, chapter_number, volume_number, volume_title, start_offset
             FROM chapters WHERE id = ?",
        )
        .bind(&input.chapter_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| ManjuError::NotFound("原章节不存在".to_string()))?;

        let document_id: String = chap.try_get("document_id")?;
        let chapter_number: i64 = chap.try_get("chapter_number")?;
        let volume_number: Option<i64> = chap.try_get("volume_number")?;
        let volume_title: Option<String> = chap.try_get("volume_title")?;
        let orig_start: i64 = chap.try_get("start_offset")?;

        let seg_contents: Vec<String> = sqlx::query_scalar(
            "SELECT content FROM source_segments WHERE chapter_id = ? ORDER BY segment_index ASC",
        )
        .bind(&input.chapter_id)
        .fetch_all(&mut *tx)
        .await?;

        let split_at = input.split_segment_index as usize;
        if split_at == 0 || split_at >= seg_contents.len() {
            return Err(ManjuError::Validation(format!(
                "拆分段落索引越界：需位于 1～{} 之间",
                seg_contents.len().saturating_sub(1)
            )));
        }

        let dep_count: i64 = sqlx::query_scalar(
            "SELECT
                (SELECT COUNT(*) FROM evidence_links WHERE chapter_id = ?1) +
                (SELECT COUNT(*) FROM chapter_summaries WHERE chapter_id = ?1)",
        )
        .bind(&input.chapter_id)
        .fetch_one(&mut *tx)
        .await?;
        if dep_count > 0 {
            return Err(ManjuError::Conflict(
                "该章节已存在 AI 分析摘要或原著证据引用，为保护证据链完整不允许直接拆分"
                    .to_string(),
            ));
        }

        let first_content = seg_contents[..split_at].join("\n");
        let second_content = seg_contents[split_at..].join("\n");

        // Shift subsequent chapters down by 1
        sqlx::query(
            "UPDATE chapters SET chapter_number = chapter_number + 1, updated_at = ?
             WHERE document_id = ? AND chapter_number > ?",
        )
        .bind(&now)
        .bind(&document_id)
        .bind(chapter_number)
        .execute(&mut *tx)
        .await?;

        // Update first chapter
        let first_end = orig_start + first_content.len() as i64;
        sqlx::query(
            "UPDATE chapters SET content = ?, word_count = ?, end_offset = ?, updated_at = ? WHERE id = ?",
        )
        .bind(&first_content)
        .bind(count_words(&first_content))
        .bind(first_end)
        .bind(&now)
        .bind(&input.chapter_id)
        .execute(&mut *tx)
        .await?;

        replace_chapter_segments(&mut tx, &input.chapter_id, &first_content, &now).await?;

        // Create second chapter
        let second_id = Uuid::new_v4().to_string();
        sqlx::query(
            "INSERT INTO chapters (
                id, project_id, document_id, chapter_number, volume_number, volume_title,
                title, content, word_count, start_offset, end_offset, confidence,
                is_ignored, analysis_status, created_at, updated_at
             ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 1.0, 0, 'pending', ?, ?)",
        )
        .bind(&second_id)
        .bind(&input.project_id)
        .bind(&document_id)
        .bind(chapter_number + 1)
        .bind(volume_number)
        .bind(&volume_title)
        .bind(new_title)
        .bind(&second_content)
        .bind(count_words(&second_content))
        .bind(first_end)
        .bind(first_end + second_content.len() as i64)
        .bind(&now)
        .bind(&now)
        .execute(&mut *tx)
        .await?;

        insert_chapter_segments(&mut tx, &second_id, &second_content, &now).await?;
        tx.commit().await?;

        fetch_chapter_summary(&pool, &second_id).await
    }

    pub async fn merge_chapters(
        &self,
        input: MergeChaptersInput,
    ) -> ManjuResult<ChapterSummaryDto> {
        if input.first_chapter_id == input.second_chapter_id {
            return Err(ManjuError::Validation("不能将章节与自身合并".to_string()));
        }

        let pool = self.get_project_pool_for_id(&input.project_id).await?;
        let now = now_utc_iso();
        let mut tx = pool.begin().await?;

        let first = sqlx::query(
            "SELECT document_id, chapter_number, title, content, start_offset FROM chapters WHERE id = ?",
        )
        .bind(&input.first_chapter_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| ManjuError::NotFound("首个目标章节不存在".to_string()))?;

        let second = sqlx::query(
            "SELECT document_id, chapter_number, content, end_offset FROM chapters WHERE id = ?",
        )
        .bind(&input.second_chapter_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| ManjuError::NotFound("第二个目标章节不存在".to_string()))?;

        let doc_a: String = first.try_get("document_id")?;
        let doc_b: String = second.try_get("document_id")?;
        if doc_a != doc_b {
            return Err(ManjuError::Validation(
                "只能合并同一原著文档内的章节".to_string(),
            ));
        }

        let num_a: i64 = first.try_get("chapter_number")?;
        let num_b: i64 = second.try_get("chapter_number")?;
        if num_b != num_a + 1 {
            return Err(ManjuError::Validation("只能合并相邻的下一章".to_string()));
        }

        // Guard against FK RESTRICT failure if either chapter already has evidence_links or chapter_summaries
        let dep_count: i64 = sqlx::query_scalar(
            "SELECT
                (SELECT COUNT(*) FROM evidence_links WHERE chapter_id IN (?1, ?2)) +
                (SELECT COUNT(*) FROM chapter_summaries WHERE chapter_id IN (?1, ?2))",
        )
        .bind(&input.first_chapter_id)
        .bind(&input.second_chapter_id)
        .fetch_one(&mut *tx)
        .await?;
        if dep_count > 0 {
            return Err(ManjuError::Conflict(
                "目标章节已存在 AI 分析摘要或原著证据引用，为保护证据链完整不允许直接合并"
                    .to_string(),
            ));
        }

        let merged_title = input
            .merged_title
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
            .unwrap_or_else(|| first.try_get::<String, _>("title").unwrap_or_default());

        let content_a: String = first.try_get("content")?;
        let content_b: String = second.try_get("content")?;
        let merged_content = format!("{}\n{}", content_a.trim_end(), content_b.trim_start());
        let end_b: i64 = second.try_get("end_offset")?;

        sqlx::query(
            "UPDATE chapters SET title = ?, content = ?, word_count = ?, end_offset = ?, updated_at = ? WHERE id = ?",
        )
        .bind(&merged_title)
        .bind(&merged_content)
        .bind(count_words(&merged_content))
        .bind(end_b)
        .bind(&now)
        .bind(&input.first_chapter_id)
        .execute(&mut *tx)
        .await?;

        replace_chapter_segments(&mut tx, &input.first_chapter_id, &merged_content, &now).await?;

        // Remove second chapter's FTS + segments + chapter row
        sqlx::query("DELETE FROM source_segments_fts WHERE chapter_id = ?")
            .bind(&input.second_chapter_id)
            .execute(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM source_segments WHERE chapter_id = ?")
            .bind(&input.second_chapter_id)
            .execute(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM chapters WHERE id = ?")
            .bind(&input.second_chapter_id)
            .execute(&mut *tx)
            .await?;

        // Renumber remaining chapters after num_b
        sqlx::query(
            "UPDATE chapters SET chapter_number = chapter_number - 1, updated_at = ?
             WHERE document_id = ? AND chapter_number > ?",
        )
        .bind(&now)
        .bind(&doc_a)
        .bind(num_b)
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;
        fetch_chapter_summary(&pool, &input.first_chapter_id).await
    }

    pub async fn reorder_chapters(
        &self,
        project_id: &str,
        document_id: &str,
        ordered_chapter_ids: &[String],
    ) -> ManjuResult<Vec<ChapterSummaryDto>> {
        if ordered_chapter_ids.is_empty() {
            return Err(ManjuError::Validation("排序章节列表不能为空".to_string()));
        }

        let pool = self.get_project_pool_for_id(project_id).await?;
        let now = now_utc_iso();
        let mut tx = pool.begin().await?;

        for (idx, chap_id) in ordered_chapter_ids.iter().enumerate() {
            let res = sqlx::query(
                "UPDATE chapters SET chapter_number = ?, updated_at = ? WHERE id = ? AND document_id = ?",
            )
            .bind((idx + 1) as i64)
            .bind(&now)
            .bind(chap_id)
            .bind(document_id)
            .execute(&mut *tx)
            .await?;

            if res.rows_affected() == 0 {
                return Err(ManjuError::NotFound(format!("章节 {chap_id} 不属于该文档")));
            }
        }

        tx.commit().await?;
        self.list_chapters(project_id, Some(document_id)).await
    }

    pub async fn search_novel(
        &self,
        project_id: &str,
        query: &str,
        chapter_id: Option<&str>,
        limit: Option<i64>,
    ) -> ManjuResult<Vec<SearchHitDto>> {
        let pool = self.get_project_pool_for_id(project_id).await?;
        search_segments(&pool, query, chapter_id, limit.unwrap_or(50)).await
    }
}

async fn insert_chapter_segments(
    tx: &mut Transaction<'_, Sqlite>,
    chapter_id: &str,
    content: &str,
    now: &str,
) -> ManjuResult<()> {
    let segments = split_chapter_into_segments(content);
    for (idx, (text, start, end)) in segments.into_iter().enumerate() {
        let seg_id = Uuid::new_v4().to_string();
        sqlx::query(
            "INSERT INTO source_segments (id, chapter_id, segment_index, content, start_offset, end_offset, created_at, updated_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&seg_id)
        .bind(chapter_id)
        .bind(idx as i64)
        .bind(&text)
        .bind(start)
        .bind(end)
        .bind(now)
        .bind(now)
        .execute(&mut **tx)
        .await?;

        sqlx::query(
            "INSERT INTO source_segments_fts (segment_id, chapter_id, content) VALUES (?, ?, ?)",
        )
        .bind(&seg_id)
        .bind(chapter_id)
        .bind(&text)
        .execute(&mut **tx)
        .await?;
    }
    Ok(())
}

async fn replace_chapter_segments(
    tx: &mut Transaction<'_, Sqlite>,
    chapter_id: &str,
    content: &str,
    now: &str,
) -> ManjuResult<()> {
    sqlx::query("DELETE FROM source_segments_fts WHERE chapter_id = ?")
        .bind(chapter_id)
        .execute(&mut **tx)
        .await?;
    sqlx::query("DELETE FROM source_segments WHERE chapter_id = ?")
        .bind(chapter_id)
        .execute(&mut **tx)
        .await?;
    insert_chapter_segments(tx, chapter_id, content, now).await
}

async fn fetch_chapter_summary(
    pool: &SqlitePool,
    chapter_id: &str,
) -> ManjuResult<ChapterSummaryDto> {
    let row = sqlx::query(
        "SELECT c.id, c.document_id, c.chapter_number, c.volume_number, c.volume_title,
                c.title, c.word_count, c.start_offset, c.end_offset, c.confidence,
                c.is_ignored, c.analysis_status,
                (SELECT COUNT(*) FROM source_segments s WHERE s.chapter_id = c.id) AS segment_count
         FROM chapters c
         WHERE c.id = ?",
    )
    .bind(chapter_id)
    .fetch_one(pool)
    .await?;
    row_to_chapter_summary(&row)
}

fn row_to_chapter_summary(row: &sqlx::sqlite::SqliteRow) -> ManjuResult<ChapterSummaryDto> {
    Ok(ChapterSummaryDto {
        id: row.try_get("id")?,
        document_id: row.try_get("document_id")?,
        chapter_number: row.try_get("chapter_number")?,
        volume_number: row.try_get("volume_number")?,
        volume_title: row.try_get("volume_title")?,
        title: row.try_get("title")?,
        word_count: row.try_get("word_count")?,
        start_offset: row.try_get("start_offset")?,
        end_offset: row.try_get("end_offset")?,
        confidence: row.try_get("confidence")?,
        is_ignored: row.try_get::<i64, _>("is_ignored")? != 0,
        analysis_status: row.try_get("analysis_status")?,
        segment_count: row.try_get("segment_count")?,
    })
}

fn compute_file_sha256(path: &Path) -> ManjuResult<String> {
    use std::io::Read;
    let mut file = std::fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = [0_u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

fn sanitize_filename(name: &str) -> String {
    name.chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            other => other,
        })
        .collect()
}

fn make_excerpt(content: &str, max_chars: usize) -> String {
    let compact: String = content
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    let mut out: String = compact.chars().take(max_chars).collect();
    if compact.chars().count() > max_chars {
        out.push('…');
    }
    out
}

fn now_utc_iso() -> String {
    Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}
