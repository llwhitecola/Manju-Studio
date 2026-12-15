use regex::{Regex, RegexBuilder};

use crate::error::{ManjuError, ManjuResult};
use crate::import::types::{DetectedChapter, ParsedBlock};

struct DetectorPatterns {
    volume_zh: Regex,
    chapter_zh: Regex,
    chapter_en: Regex,
    special_section: Regex,
    front_matter: Regex,
    custom: Option<Regex>,
}

impl DetectorPatterns {
    fn new(custom_regex: Option<&str>) -> ManjuResult<Self> {
        let custom = match custom_regex.map(str::trim).filter(|s| !s.is_empty()) {
            Some(pattern) => {
                let re = RegexBuilder::new(pattern)
                    .size_limit(2 * 1024 * 1024)
                    .build()
                    .map_err(|e| {
                        ManjuError::Validation(format!("自定义章节正则表达式无效: {e}"))
                    })?;
                Some(re)
            }
            None => None,
        };

        Ok(Self {
            volume_zh: Regex::new(
                r"^(?:第[零一二三四五六七八九十百千万两0-9]{1,8}[卷部篇]|卷[零一二三四五六七八九十百千万两0-9]{1,8})(?:[\s　:：\-—·].*)?$",
            )
            .expect("valid volume regex"),
            chapter_zh: Regex::new(
                r"^第[零一二三四五六七八九十百千万两0-9]{1,8}[章节回集幕](?:[\s　:：\-—·].*)?$",
            )
            .expect("valid zh chapter regex"),
            chapter_en: Regex::new(
                r"(?i)^(?:chapter|part|prologue|epilogue)\s*(?:[0-9]{1,5}|[ivxlcdm]{1,8})?(?:[\s:.\-—].*)?$",
            )
            .expect("valid en chapter regex"),
            special_section: Regex::new(
                r"^(?:楔子|序章|序幕|引子|前言|尾声|终章|番外(?:篇)?)(?:[\s　:：\-—·].*)?$",
            )
            .expect("valid special regex"),
            front_matter: Regex::new(
                r"^(?:目录|目\s*录|版权声明|版权信息|出版信息|内容简介|作品简介|作者简介|书籍信息)$",
            )
            .expect("valid front matter regex"),
            custom,
        })
    }
}

pub fn detect_chapters(
    blocks: &[ParsedBlock],
    custom_chapter_regex: Option<&str>,
) -> ManjuResult<Vec<DetectedChapter>> {
    let patterns = DetectorPatterns::new(custom_chapter_regex)?;

    let mut chapters: Vec<DetectedChapter> = Vec::new();
    let mut current_volume_num: Option<i64> = None;
    let mut current_volume_title: Option<String> = None;
    let mut current_title: Option<String> = None;
    let mut current_confidence: f64 = 0.8;
    let mut current_ignored = false;
    let mut current_lines: Vec<String> = Vec::new();
    let mut current_start_offset: usize = 0;
    let mut cursor_offset: usize = 0;

    let flush_current = |chapters: &mut Vec<DetectedChapter>,
                         title: Option<String>,
                         vol_num: Option<i64>,
                         vol_title: Option<String>,
                         confidence: f64,
                         is_ignored: bool,
                         lines: &mut Vec<String>,
                         start_offset: usize,
                         end_offset: usize| {
        let body = lines.join("\n").trim().to_string();
        lines.clear();
        let Some(t) = title else {
            if !body.is_empty() {
                let wc = count_words(&body);
                let front = is_front_matter_text(&body);
                chapters.push(DetectedChapter {
                    chapter_number: (chapters.len() + 1) as i64,
                    volume_number: vol_num,
                    volume_title: vol_title,
                    title: if front {
                        "前言/版权信息".to_string()
                    } else {
                        "序言/未分章正文".to_string()
                    },
                    content: body,
                    word_count: wc,
                    start_offset: start_offset as i64,
                    end_offset: end_offset as i64,
                    confidence: if front { 0.75 } else { 0.55 },
                    is_ignored: front,
                });
            }
            return;
        };

        if body.is_empty() && !is_ignored {
            return;
        }
        let wc = count_words(&body);
        chapters.push(DetectedChapter {
            chapter_number: (chapters.len() + 1) as i64,
            volume_number: vol_num,
            volume_title: vol_title,
            title: t,
            content: body,
            word_count: wc,
            start_offset: start_offset as i64,
            end_offset: end_offset as i64,
            confidence,
            is_ignored,
        });
    };

    for (idx, block) in blocks.iter().enumerate() {
        let line = block.text.trim();
        let line_byte_len = block.text.len() + 1;

        // If EPUB spine item carries a TOC title and no explicit heading yet
        if let Some(spine_title) = &block.from_spine_title
            && block.heading_level.is_none()
            && !is_heading_candidate(line, None, &patterns).0
        {
            flush_current(
                &mut chapters,
                current_title.take(),
                current_volume_num,
                current_volume_title.clone(),
                current_confidence,
                current_ignored,
                &mut current_lines,
                current_start_offset,
                cursor_offset,
            );
            current_title = Some(spine_title.clone());
            current_confidence = 0.88;
            current_ignored = patterns.front_matter.is_match(spine_title.trim());
            current_start_offset = cursor_offset;
        }

        if !line.is_empty() {
            // Check volume header first (unless custom regex matches it as a chapter)
            let custom_matched = patterns.custom.as_ref().is_some_and(|re| re.is_match(line));

            if !custom_matched
                && line.chars().count() <= 45
                && patterns.volume_zh.is_match(line)
                && !patterns.chapter_zh.is_match(line)
            {
                current_volume_num = Some(current_volume_num.unwrap_or(0) + 1);
                current_volume_title = Some(line.to_string());
                cursor_offset += line_byte_len;
                continue;
            }

            let prev_blank = idx == 0 || blocks[idx - 1].text.trim().is_empty();
            let (is_chapter, mut conf, is_front) =
                is_heading_candidate(line, block.heading_level, &patterns);

            if is_chapter {
                if prev_blank {
                    conf = (conf + 0.05).min(0.99);
                }
                flush_current(
                    &mut chapters,
                    current_title.take(),
                    current_volume_num,
                    current_volume_title.clone(),
                    current_confidence,
                    current_ignored,
                    &mut current_lines,
                    current_start_offset,
                    cursor_offset,
                );
                current_title = Some(line.to_string());
                current_confidence = conf;
                current_ignored = is_front;
                current_start_offset = cursor_offset;
                cursor_offset += line_byte_len;
                continue;
            }
        }

        current_lines.push(block.text.clone());
        cursor_offset += line_byte_len;
    }

    flush_current(
        &mut chapters,
        current_title.take(),
        current_volume_num,
        current_volume_title.clone(),
        current_confidence,
        current_ignored,
        &mut current_lines,
        current_start_offset,
        cursor_offset,
    );

    // Fallback: if entire document had no recognized headings and produced no chapters
    if chapters.is_empty() {
        let joined = blocks
            .iter()
            .map(|b| b.text.as_str())
            .collect::<Vec<_>>()
            .join("\n")
            .trim()
            .to_string();
        if !joined.is_empty() {
            let wc = count_words(&joined);
            chapters.push(DetectedChapter {
                chapter_number: 1,
                volume_number: None,
                volume_title: None,
                title: "全文（未识别到章节标题，可手动拆分）".to_string(),
                content: joined,
                word_count: wc,
                start_offset: 0,
                end_offset: cursor_offset as i64,
                confidence: 0.4,
                is_ignored: false,
            });
        }
    }

    Ok(chapters)
}

fn is_heading_candidate(
    line: &str,
    heading_level: Option<u8>,
    patterns: &DetectorPatterns,
) -> (bool, f64, bool) {
    let char_len = line.chars().count();
    if char_len == 0 || char_len > 80 {
        return (false, 0.0, false);
    }

    if let Some(re) = &patterns.custom
        && re.is_match(line)
    {
        return (true, 0.96, false);
    }

    if patterns.front_matter.is_match(line) {
        return (true, 0.90, true);
    }

    if patterns.chapter_zh.is_match(line) {
        let base = if heading_level.is_some() { 0.98 } else { 0.93 };
        return (true, base, false);
    }

    if patterns.chapter_en.is_match(line) {
        let base = if heading_level.is_some() { 0.97 } else { 0.90 };
        return (true, base, false);
    }

    if patterns.special_section.is_match(line) {
        let base = if heading_level.is_some() { 0.95 } else { 0.86 };
        return (true, base, false);
    }

    // Structural heading from DOCX/EPUB (h1..h3) that didn't match standard regex
    if let Some(lvl) = heading_level
        && lvl <= 3
        && char_len <= 50
    {
        return (true, 0.82, false);
    }

    (false, 0.0, false)
}

fn is_front_matter_text(body: &str) -> bool {
    let sample: String = body.chars().take(200).collect();
    sample.contains("版权所有")
        || sample.contains("版权声明")
        || sample.contains("ISBN")
        || sample.contains("内容简介")
}

pub fn count_words(text: &str) -> i64 {
    text.chars().filter(|c| !c.is_whitespace()).count() as i64
}

/// 将章节正文按自然段落切分为带精确 UTF-8 字节偏移的段落数组
pub fn split_chapter_into_segments(content: &str) -> Vec<(String, i64, i64)> {
    let mut segments = Vec::new();
    let mut byte_pos: usize = 0;

    for raw_line in content.split('\n') {
        let line_len = raw_line.len();
        let trimmed = raw_line.trim();
        if !trimmed.is_empty() {
            let leading = raw_line.len() - raw_line.trim_start().len();
            let start = byte_pos + leading;
            let end = start + trimmed.len();
            debug_assert!(content.is_char_boundary(start));
            debug_assert!(content.is_char_boundary(end));
            segments.push((trimmed.to_string(), start as i64, end as i64));
        }
        byte_pos = (byte_pos + line_len + 1).min(content.len());
    }

    segments
}
