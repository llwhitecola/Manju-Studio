pub mod chapter_detector;
pub mod docx;
pub mod epub;
pub mod txt;
pub mod types;
pub mod zip_guard;

use std::path::Path;

use crate::error::{ManjuError, ManjuResult};
use crate::import::types::{ParsedDocument, SourceFileType};

pub fn parse_source_file(
    path: &Path,
    encoding_override: Option<&str>,
) -> ManjuResult<ParsedDocument> {
    let ext = path.extension().and_then(|s| s.to_str()).ok_or_else(|| {
        ManjuError::Validation("无法识别文件扩展名，仅支持 TXT / EPUB / DOCX".to_string())
    })?;

    let file_type = SourceFileType::from_extension(ext).ok_or_else(|| {
        ManjuError::Validation(format!("不支持的文件格式 .{ext}，仅支持 TXT / EPUB / DOCX"))
    })?;

    match file_type {
        SourceFileType::Txt => txt::parse_txt_file(path, encoding_override),
        SourceFileType::Docx => docx::parse_docx_file(path),
        SourceFileType::Epub => epub::parse_epub_file(path),
    }
}
