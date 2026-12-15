use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek};
use std::path::Path;

use quick_xml::Reader;
use quick_xml::events::Event;
use zip::ZipArchive;

use crate::error::{ManjuError, ManjuResult};
use crate::import::txt::normalize_text;
use crate::import::types::{ParsedBlock, ParsedDocument, SourceFileType};
use crate::import::zip_guard::{read_zip_entry_to_string, validate_zip_archive};

pub fn parse_docx_file(path: &Path) -> ManjuResult<ParsedDocument> {
    let file = File::open(path)?;
    parse_docx_reader(file)
}

pub fn parse_docx_reader<R: Read + Seek>(reader: R) -> ManjuResult<ParsedDocument> {
    let mut archive = ZipArchive::new(reader)
        .map_err(|e| ManjuError::Import(format!("无效的 DOCX 压缩包: {e}")))?;

    validate_zip_archive(&mut archive)?;

    let heading_styles = match read_zip_entry_to_string(&mut archive, "word/styles.xml") {
        Ok(xml) => parse_heading_styles(&xml),
        Err(_) => HashMap::new(),
    };

    let document_xml = read_zip_entry_to_string(&mut archive, "word/document.xml")?;
    let blocks = parse_document_xml(&document_xml, &heading_styles)?;

    Ok(ParsedDocument {
        file_type: SourceFileType::Docx,
        encoding: "UTF-8 (OOXML)".to_string(),
        warnings: Vec::new(),
        blocks,
    })
}

fn parse_heading_styles(xml: &str) -> HashMap<String, u8> {
    let mut map = HashMap::new();
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);

    let mut buf = Vec::new();
    let mut current_style_id: Option<String> = None;
    let mut current_level: Option<u8> = None;

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) | Ok(Event::Empty(e)) => {
                let qname = e.name();
                let local = local_name(qname.as_ref());
                if local == b"style" {
                    current_style_id = attr_val(&e, b"styleId");
                    current_level = current_style_id
                        .as_deref()
                        .and_then(infer_heading_level_from_name);
                } else if local == b"name" {
                    if let Some(name_val) = attr_val(&e, b"val")
                        && let Some(lvl) = infer_heading_level_from_name(&name_val)
                    {
                        current_level = Some(lvl);
                    }
                } else if local == b"outlineLvl"
                    && let Some(val) = attr_val(&e, b"val")
                    && let Ok(n) = val.parse::<u8>()
                    && n < 6
                {
                    current_level = Some(n + 1);
                }
            }
            Ok(Event::End(e)) => {
                if local_name(e.name().as_ref()) == b"style" {
                    if let (Some(id), Some(lvl)) = (current_style_id.take(), current_level.take()) {
                        map.insert(id, lvl);
                    }
                    current_style_id = None;
                    current_level = None;
                }
            }
            Ok(Event::Eof) => break,
            Err(_) => break,
            _ => {}
        }
        buf.clear();
    }

    map
}

fn parse_document_xml(
    xml: &str,
    heading_styles: &HashMap<String, u8>,
) -> ManjuResult<Vec<ParsedBlock>> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(false);

    let mut buf = Vec::new();
    let mut blocks = Vec::new();
    let mut in_paragraph = false;
    let mut in_text = false;
    let mut para_text = String::new();
    let mut para_heading: Option<u8> = None;

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                let qname = e.name();
                let local = local_name(qname.as_ref());
                match local {
                    b"p" => {
                        in_paragraph = true;
                        para_text.clear();
                        para_heading = None;
                    }
                    b"pStyle" if in_paragraph => {
                        if let Some(val) = attr_val(&e, b"val") {
                            para_heading = heading_styles
                                .get(&val)
                                .copied()
                                .or_else(|| infer_heading_level_from_name(&val));
                        }
                    }
                    b"outlineLvl" if in_paragraph => {
                        if let Some(val) = attr_val(&e, b"val")
                            && let Ok(n) = val.parse::<u8>()
                            && n < 6
                        {
                            para_heading = Some(n + 1);
                        }
                    }
                    b"t" if in_paragraph => {
                        in_text = true;
                    }
                    _ => {}
                }
            }
            Ok(Event::Empty(e)) => {
                let qname = e.name();
                let local = local_name(qname.as_ref());
                match local {
                    b"pStyle" if in_paragraph => {
                        if let Some(val) = attr_val(&e, b"val") {
                            para_heading = heading_styles
                                .get(&val)
                                .copied()
                                .or_else(|| infer_heading_level_from_name(&val));
                        }
                    }
                    b"outlineLvl" if in_paragraph => {
                        if let Some(val) = attr_val(&e, b"val")
                            && let Ok(n) = val.parse::<u8>()
                            && n < 6
                        {
                            para_heading = Some(n + 1);
                        }
                    }
                    b"br" | b"cr" if in_paragraph => para_text.push('\n'),
                    b"tab" if in_paragraph => para_text.push('\t'),
                    _ => {}
                }
            }
            Ok(Event::Text(e)) if in_paragraph && in_text => {
                let decoded = e
                    .unescape()
                    .map_err(|err| ManjuError::Import(format!("DOCX 文本解码错误: {err}")))?;
                para_text.push_str(&decoded);
            }
            Ok(Event::End(e)) => {
                let qname = e.name();
                let local = local_name(qname.as_ref());
                if local == b"t" {
                    in_text = false;
                } else if local == b"p" && in_paragraph {
                    in_paragraph = false;
                    in_text = false;
                    let cleaned = normalize_text(&para_text);
                    for subline in cleaned.split('\n') {
                        blocks.push(ParsedBlock {
                            text: subline.trim_end().to_string(),
                            heading_level: para_heading,
                            from_spine_title: None,
                        });
                    }
                }
            }
            Ok(Event::Eof) => break,
            Err(err) => {
                return Err(ManjuError::Import(format!(
                    "DOCX document.xml 解析失败: {err}"
                )));
            }
            _ => {}
        }
        buf.clear();
    }

    Ok(blocks)
}

fn infer_heading_level_from_name(name: &str) -> Option<u8> {
    let lower = name.trim().to_ascii_lowercase();
    if let Some(rest) = lower.strip_prefix("heading") {
        let digits = rest.trim().trim_start_matches([' ', '-', '_']);
        if let Ok(lvl) = digits.parse::<u8>()
            && (1..=6).contains(&lvl)
        {
            return Some(lvl);
        }
    }
    if lower == "title" {
        return Some(1);
    }
    if let Some(rest) = name.trim().strip_prefix("标题") {
        let digits = rest.trim();
        if let Ok(lvl) = digits.parse::<u8>()
            && (1..=6).contains(&lvl)
        {
            return Some(lvl);
        }
    }
    None
}

fn local_name(raw: &[u8]) -> &[u8] {
    match raw.iter().rposition(|&b| b == b':') {
        Some(pos) => &raw[pos + 1..],
        None => raw,
    }
}

fn attr_val(e: &quick_xml::events::BytesStart<'_>, target_local: &[u8]) -> Option<String> {
    for attr in e.attributes().flatten() {
        if local_name(attr.key.as_ref()) == target_local
            && let Ok(v) = attr.unescape_value()
        {
            return Some(v.into_owned());
        }
    }
    None
}
