use sqlx::{Row, SqlitePool};

use crate::error::{ManjuError, ManjuResult};
use crate::import::types::SearchHitDto;

pub async fn search_segments(
    pool: &SqlitePool,
    raw_query: &str,
    chapter_id: Option<&str>,
    limit: i64,
) -> ManjuResult<Vec<SearchHitDto>> {
    let query = raw_query.trim();
    if query.is_empty() {
        return Err(ManjuError::Validation("搜索关键词不能为空".to_string()));
    }
    let capped_limit = limit.clamp(1, 200);
    let char_count = query.chars().count();

    if char_count >= 3 {
        let fts_expr = format!("\"{}\"", query.replace('"', "\"\""));
        let rows = sqlx::query(
            "SELECT s.id AS segment_id, s.chapter_id, c.chapter_number, c.title AS chapter_title,
                    s.segment_index, s.content
             FROM source_segments_fts f
             JOIN source_segments s ON s.id = f.segment_id
             JOIN chapters c ON c.id = s.chapter_id
             WHERE source_segments_fts MATCH ?1
               AND (?2 IS NULL OR s.chapter_id = ?2)
               AND (?2 IS NOT NULL OR c.document_id = (SELECT id FROM source_documents ORDER BY doc_version DESC LIMIT 1))
             ORDER BY bm25(source_segments_fts), c.chapter_number ASC, s.segment_index ASC
             LIMIT ?3",
        )
        .bind(&fts_expr)
        .bind(chapter_id)
        .bind(capped_limit)
        .fetch_all(pool)
        .await?;

        let mut hits = Vec::with_capacity(rows.len());
        for row in rows {
            let content: String = row.try_get("content")?;
            let (utf16_start, utf16_end) = find_utf16_range(&content, query);
            hits.push(SearchHitDto {
                segment_id: row.try_get("segment_id")?,
                chapter_id: row.try_get("chapter_id")?,
                chapter_number: row.try_get("chapter_number")?,
                chapter_title: row.try_get("chapter_title")?,
                segment_index: row.try_get("segment_index")?,
                content,
                match_utf16_start: utf16_start,
                match_utf16_end: utf16_end,
                search_mode: "fts5_trigram".to_string(),
            });
        }
        Ok(hits)
    } else {
        // Short Chinese query (< 3 Unicode chars): parameterized LIKE fallback
        let escaped = escape_like(query);
        let pattern = format!("%{escaped}%");
        let rows = sqlx::query(
            "SELECT s.id AS segment_id, s.chapter_id, c.chapter_number, c.title AS chapter_title,
                    s.segment_index, s.content
             FROM source_segments s
             JOIN chapters c ON c.id = s.chapter_id
             WHERE s.content LIKE ?1 ESCAPE '\\'
               AND (?2 IS NULL OR s.chapter_id = ?2)
               AND (?2 IS NOT NULL OR c.document_id = (SELECT id FROM source_documents ORDER BY doc_version DESC LIMIT 1))
             ORDER BY c.chapter_number ASC, s.segment_index ASC
             LIMIT ?3",
        )
        .bind(&pattern)
        .bind(chapter_id)
        .bind(capped_limit)
        .fetch_all(pool)
        .await?;

        let mut hits = Vec::with_capacity(rows.len());
        for row in rows {
            let content: String = row.try_get("content")?;
            let (utf16_start, utf16_end) = find_utf16_range(&content, query);
            hits.push(SearchHitDto {
                segment_id: row.try_get("segment_id")?,
                chapter_id: row.try_get("chapter_id")?,
                chapter_number: row.try_get("chapter_number")?,
                chapter_title: row.try_get("chapter_title")?,
                segment_index: row.try_get("segment_index")?,
                content,
                match_utf16_start: utf16_start,
                match_utf16_end: utf16_end,
                search_mode: "like_short_fallback".to_string(),
            });
        }
        Ok(hits)
    }
}

pub async fn rebuild_fts_index(pool: &SqlitePool) -> ManjuResult<i64> {
    let mut tx = pool.begin().await?;
    sqlx::query("DELETE FROM source_segments_fts")
        .execute(&mut *tx)
        .await?;
    let res = sqlx::query(
        "INSERT INTO source_segments_fts (segment_id, chapter_id, content)
         SELECT id, chapter_id, content FROM source_segments",
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(res.rows_affected() as i64)
}

fn escape_like(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        if matches!(ch, '\\' | '%' | '_') {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

fn find_utf16_range(content: &str, needle: &str) -> (usize, usize) {
    if let Some(byte_start) = content.find(needle) {
        let utf16_start = content[..byte_start].encode_utf16().count();
        let utf16_len = needle.encode_utf16().count();
        (utf16_start, utf16_start + utf16_len)
    } else {
        (0, 0)
    }
}
