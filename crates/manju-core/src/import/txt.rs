use std::path::Path;

use chardetng::EncodingDetector;
use encoding_rs::{Encoding, GB18030, GBK, UTF_8, UTF_16BE, UTF_16LE};

use crate::error::{ManjuError, ManjuResult};
use crate::import::types::{ParsedBlock, ParsedDocument, SourceFileType};

pub fn parse_txt_file(path: &Path, encoding_override: Option<&str>) -> ManjuResult<ParsedDocument> {
    let bytes = std::fs::read(path)?;
    parse_txt_bytes(&bytes, encoding_override)
}

pub fn parse_txt_bytes(
    bytes: &[u8],
    encoding_override: Option<&str>,
) -> ManjuResult<ParsedDocument> {
    let mut warnings = Vec::new();
    let (decoded, enc_label, had_errors) = if let Some(override_name) = encoding_override
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("auto"))
    {
        let enc = resolve_encoding_label(override_name)?;
        let (cow, _, malformed) = enc.decode(bytes);
        if malformed {
            return Err(ManjuError::Import(format!(
                "使用指定编码 {} 解码时存在无法识别的字节序列，已阻止静默丢字，请更换编码重试",
                enc.name()
            )));
        }
        (cow.into_owned(), enc.name().to_string(), false)
    } else {
        decode_auto_detect(bytes)?
    };

    if had_errors {
        warnings.push(format!(
            "自动检测到编码 {}，但文本包含少量异常字节，建议核对预览或手动切换编码",
            enc_label
        ));
    }

    let cleaned = normalize_text(&decoded);
    let blocks = split_into_line_blocks(&cleaned);

    Ok(ParsedDocument {
        file_type: SourceFileType::Txt,
        encoding: enc_label,
        warnings,
        blocks,
    })
}

fn resolve_encoding_label(label: &str) -> ManjuResult<&'static Encoding> {
    match label.to_ascii_lowercase().as_str() {
        "utf-8" | "utf8" | "utf-8-bom" => Ok(UTF_8),
        "gbk" => Ok(GBK),
        "gb18030" | "gb2312" => Ok(GB18030),
        "utf-16le" | "utf16le" => Ok(UTF_16LE),
        "utf-16be" | "utf16be" => Ok(UTF_16BE),
        other => Encoding::for_label(other.as_bytes())
            .ok_or_else(|| ManjuError::Validation(format!("不支持的文本编码覆盖值: {label}"))),
    }
}

fn decode_auto_detect(bytes: &[u8]) -> ManjuResult<(String, String, bool)> {
    // 1. Check BOM first
    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        let (cow, had_errors) = UTF_8.decode_without_bom_handling(&bytes[3..]);
        if !had_errors {
            return Ok((cow.into_owned(), "UTF-8 BOM".to_string(), false));
        }
    }
    if bytes.starts_with(&[0xFF, 0xFE]) {
        let (cow, _, had_errors) = UTF_16LE.decode(bytes);
        return Ok((cow.into_owned(), "UTF-16LE".to_string(), had_errors));
    }
    if bytes.starts_with(&[0xFE, 0xFF]) {
        let (cow, _, had_errors) = UTF_16BE.decode(bytes);
        return Ok((cow.into_owned(), "UTF-16BE".to_string(), had_errors));
    }

    // 2. Strict UTF-8 check (fast path, zero loss)
    if let Ok(utf8_str) = std::str::from_utf8(bytes) {
        return Ok((utf8_str.to_string(), "UTF-8".to_string(), false));
    }

    // 3. chardetng heuristic (Chinese-friendly)
    let mut detector = EncodingDetector::new();
    let sample_len = bytes.len().min(64 * 1024);
    detector.feed(&bytes[..sample_len], sample_len == bytes.len());
    let guessed = detector.guess(None, true);

    // Prefer GB18030 over GBK when decoding Chinese legacy files cleanly
    let candidate = if guessed == GBK || guessed == GB18030 {
        GB18030
    } else {
        guessed
    };

    let (cow, _, had_errors) = candidate.decode(bytes);
    if !had_errors {
        return Ok((cow.into_owned(), candidate.name().to_string(), false));
    }

    // 4. Fallback try GB18030 strictly before failing
    let (gb_cow, _, gb_errors) = GB18030.decode(bytes);
    if !gb_errors {
        return Ok((gb_cow.into_owned(), "GB18030".to_string(), false));
    }

    // Never silently lose characters without warning
    Ok((cow.into_owned(), candidate.name().to_string(), true))
}

pub fn normalize_text(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let normalized = raw.replace("\r\n", "\n").replace('\r', "\n");
    for ch in normalized.chars() {
        // Strip NUL and non-printable control chars except newline and tab
        if ch == '\0' || (ch.is_control() && ch != '\n' && ch != '\t') {
            continue;
        }
        if ch == '\u{FEFF}' {
            continue;
        }
        out.push(ch);
    }
    out
}

fn split_into_line_blocks(text: &str) -> Vec<ParsedBlock> {
    text.split('\n')
        .map(|line| ParsedBlock {
            text: line.trim_end().to_string(),
            heading_level: None,
            from_spine_title: None,
        })
        .collect()
}
