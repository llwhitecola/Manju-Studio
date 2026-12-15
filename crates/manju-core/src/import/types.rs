use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SourceFileType {
    Txt,
    Epub,
    Docx,
}

impl SourceFileType {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Txt => "txt",
            Self::Epub => "epub",
            Self::Docx => "docx",
        }
    }

    pub fn from_extension(ext: &str) -> Option<Self> {
        match ext.to_ascii_lowercase().as_str() {
            "txt" => Some(Self::Txt),
            "epub" => Some(Self::Epub),
            "docx" => Some(Self::Docx),
            _ => None,
        }
    }
}

/// 解析阶段产生的结构化文本块（保留标题层级信号供章节检测评分）
#[derive(Debug, Clone)]
pub struct ParsedBlock {
    pub text: String,
    pub heading_level: Option<u8>,
    pub from_spine_title: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ParsedDocument {
    pub file_type: SourceFileType,
    pub encoding: String,
    pub warnings: Vec<String>,
    pub blocks: Vec<ParsedBlock>,
}

#[derive(Debug, Clone)]
pub struct DetectedChapter {
    pub chapter_number: i64,
    pub volume_number: Option<i64>,
    pub volume_title: Option<String>,
    pub title: String,
    pub content: String,
    pub word_count: i64,
    pub start_offset: i64,
    pub end_offset: i64,
    pub confidence: f64,
    pub is_ignored: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportPreviewRequest {
    pub project_id: String,
    pub file_path: String,
    pub encoding_override: Option<String>,
    pub custom_chapter_regex: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewChapterDto {
    pub chapter_number: i64,
    pub volume_number: Option<i64>,
    pub volume_title: Option<String>,
    pub title: String,
    pub word_count: i64,
    pub start_offset: i64,
    pub end_offset: i64,
    pub confidence: f64,
    pub is_ignored: bool,
    pub excerpt: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportPreviewResult {
    pub preview_id: String,
    pub file_name: String,
    pub file_type: SourceFileType,
    pub detected_encoding: String,
    pub total_characters: i64,
    pub warnings: Vec<String>,
    pub chapters: Vec<PreviewChapterDto>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportCommitChapterOverride {
    pub chapter_number: i64,
    pub title: String,
    pub volume_title: Option<String>,
    pub is_ignored: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportCommitRequest {
    pub project_id: String,
    pub preview_id: String,
    pub chapter_overrides: Option<Vec<ImportCommitChapterOverride>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportProgressEvent {
    pub stage: String,
    pub progress: f64,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceDocumentSummary {
    pub id: String,
    pub project_id: String,
    pub file_name: String,
    pub file_type: String,
    pub content_hash: String,
    pub encoding: String,
    pub character_count: i64,
    pub doc_version: i64,
    pub import_status: String,
    pub chapter_count: i64,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChapterSummaryDto {
    pub id: String,
    pub document_id: String,
    pub chapter_number: i64,
    pub volume_number: Option<i64>,
    pub volume_title: Option<String>,
    pub title: String,
    pub word_count: i64,
    pub start_offset: i64,
    pub end_offset: i64,
    pub confidence: f64,
    pub is_ignored: bool,
    pub analysis_status: String,
    pub segment_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SegmentDto {
    pub id: String,
    pub chapter_id: String,
    pub segment_index: i64,
    pub content: String,
    pub start_offset: i64,
    pub end_offset: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChapterSegmentsPage {
    pub chapter: ChapterSummaryDto,
    pub total_segments: i64,
    pub offset: i64,
    pub limit: i64,
    pub segments: Vec<SegmentDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchHitDto {
    pub segment_id: String,
    pub chapter_id: String,
    pub chapter_number: i64,
    pub chapter_title: String,
    pub segment_index: i64,
    pub content: String,
    pub match_utf16_start: usize,
    pub match_utf16_end: usize,
    pub search_mode: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateChapterInput {
    pub project_id: String,
    pub document_id: String,
    pub after_chapter_number: Option<i64>,
    pub title: String,
    pub volume_title: Option<String>,
    pub content: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SplitChapterInput {
    pub project_id: String,
    pub chapter_id: String,
    pub split_segment_index: i64,
    pub new_title: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MergeChaptersInput {
    pub project_id: String,
    pub first_chapter_id: String,
    pub second_chapter_id: String,
    pub merged_title: Option<String>,
}
