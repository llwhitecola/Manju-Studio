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

pub fn parse_epub_file(path: &Path) -> ManjuResult<ParsedDocument> {
    let file = File::open(path)?;
    parse_epub_reader(file)
}

pub fn parse_epub_reader<R: Read + Seek>(reader: R) -> ManjuResult<ParsedDocument> {
    let mut archive = ZipArchive::new(reader)
        .map_err(|e| ManjuError::Import(format!("无效的 EPUB 压缩包: {e}")))?;

    validate_zip_archive(&mut archive)?;
    check_epub_drm(&mut archive)?;

    let container_xml = read_zip_entry_to_string(&mut archive, "META-INF/container.xml")?;
    let opf_path = parse_container_opf_path(&container_xml)?;
    let opf_dir = parent_zip_dir(&opf_path);

    let opf_xml = read_zip_entry_to_string(&mut archive, &opf_path)?;
    let (manifest, spine_ids, ncx_href, nav_href) = parse_opf(&opf_xml)?;

    // Parse TOC titles (NCX or EPUB3 nav) if available
    let mut toc_titles: HashMap<String, String> = HashMap::new();
    if let Some(nav) = nav_href {
        let nav_full = join_zip_path(&opf_dir, &nav);
        if let Ok(nav_xml) = read_zip_entry_to_string(&mut archive, &nav_full) {
            let nav_dir = parent_zip_dir(&nav_full);
            parse_nav_toc(&nav_xml, &nav_dir, &mut toc_titles);
        }
    }
    if toc_titles.is_empty()
        && let Some(ncx) = ncx_href
    {
        let ncx_full = join_zip_path(&opf_dir, &ncx);
        if let Ok(ncx_xml) = read_zip_entry_to_string(&mut archive, &ncx_full) {
            let ncx_dir = parent_zip_dir(&ncx_full);
            parse_ncx_toc(&ncx_xml, &ncx_dir, &mut toc_titles);
        }
    }

    let mut blocks = Vec::new();
    let mut warnings = Vec::new();

    for idref in spine_ids {
        let Some(href) = manifest.get(&idref) else {
            warnings.push(format!("EPUB spine 引用了不存在的 manifest 条目: {idref}"));
            continue;
        };
        let full_path = join_zip_path(&opf_dir, href);
        let Ok(xhtml) = read_zip_entry_to_string(&mut archive, &full_path) else {
            warnings.push(format!("无法读取 EPUB 章节文件: {full_path}"));
            continue;
        };

        let toc_title = toc_titles.get(&full_path).cloned();
        let spine_blocks = parse_xhtml_blocks(&xhtml, toc_title);
        blocks.extend(spine_blocks);
    }

    if blocks.is_empty() {
        return Err(ManjuError::Import(
            "未能从 EPUB 中提取到任何正文内容".to_string(),
        ));
    }

    Ok(ParsedDocument {
        file_type: SourceFileType::Epub,
        encoding: "UTF-8 (EPUB)".to_string(),
        warnings,
        blocks,
    })
}

fn check_epub_drm<R: Read + Seek>(archive: &mut ZipArchive<R>) -> ManjuResult<()> {
    if archive.by_name("META-INF/rights.xml").is_ok() {
        return Err(ManjuError::ImportDrmProtected(
            "检测到 META-INF/rights.xml，该 EPUB 受 DRM 数字版权保护，无法导入".to_string(),
        ));
    }

    if let Ok(enc_xml) = read_zip_entry_to_string(archive, "META-INF/encryption.xml") {
        let lower = enc_xml.to_ascii_lowercase();
        if lower.contains("encrypteddata") {
            let is_font_obfuscation_only = (lower.contains("http://www.idpf.org/2008/embedding")
                || lower.contains("http://ns.adobe.com/pdf/enc#rc"))
                && !lower.contains("xmlenc#aes")
                && !lower.contains("xmlenc#rsa");
            if !is_font_obfuscation_only {
                return Err(ManjuError::ImportDrmProtected(
                    "检测到加密正文内容（META-INF/encryption.xml），该 EPUB 受 DRM 保护，已拒绝导入"
                        .to_string(),
                ));
            }
        }
    }

    Ok(())
}

fn parse_container_opf_path(xml: &str) -> ManjuResult<String> {
    let mut reader = Reader::from_str(xml);
    let mut buf = Vec::new();
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) | Ok(Event::Empty(e)) => {
                if local_name(e.name().as_ref()) == b"rootfile"
                    && let Some(path) = attr_val(&e, b"full-path")
                {
                    return Ok(path);
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => return Err(ManjuError::Import(format!("解析 container.xml 失败: {e}"))),
            _ => {}
        }
        buf.clear();
    }
    Err(ManjuError::Import(
        "EPUB 缺少 META-INF/container.xml 中的 rootfile 声明".to_string(),
    ))
}

#[allow(clippy::type_complexity)]
fn parse_opf(
    xml: &str,
) -> ManjuResult<(
    HashMap<String, String>,
    Vec<String>,
    Option<String>,
    Option<String>,
)> {
    let mut manifest = HashMap::new();
    let mut spine_ids = Vec::new();
    let mut ncx_href = None;
    let mut nav_href = None;
    let mut reader = Reader::from_str(xml);
    let mut buf = Vec::new();

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) | Ok(Event::Empty(e)) => {
                let qname = e.name();
                let local = local_name(qname.as_ref());
                if local == b"item" {
                    if let (Some(id), Some(href)) = (attr_val(&e, b"id"), attr_val(&e, b"href")) {
                        let media_type = attr_val(&e, b"media-type").unwrap_or_default();
                        let props = attr_val(&e, b"properties").unwrap_or_default();
                        if props.split_whitespace().any(|p| p == "nav") {
                            nav_href = Some(href.clone());
                        }
                        if media_type == "application/x-dtbncx+xml" {
                            ncx_href = Some(href.clone());
                        }
                        manifest.insert(id, href);
                    }
                } else if local == b"itemref" {
                    let linear = attr_val(&e, b"linear").unwrap_or_else(|| "yes".to_string());
                    if linear != "no"
                        && let Some(idref) = attr_val(&e, b"idref")
                    {
                        spine_ids.push(idref);
                    }
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => return Err(ManjuError::Import(format!("解析 OPF 文件失败: {e}"))),
            _ => {}
        }
        buf.clear();
    }

    Ok((manifest, spine_ids, ncx_href, nav_href))
}

fn parse_ncx_toc(xml: &str, base_dir: &str, out: &mut HashMap<String, String>) {
    let mut reader = Reader::from_str(xml);
    let mut buf = Vec::new();
    let mut in_text = false;
    let mut current_label = String::new();

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                if local_name(e.name().as_ref()) == b"text" {
                    in_text = true;
                    current_label.clear();
                }
            }
            Ok(Event::Empty(e)) => {
                if local_name(e.name().as_ref()) == b"content"
                    && let Some(src) = attr_val(&e, b"src")
                {
                    let clean_src = src.split('#').next().unwrap_or(&src);
                    let full = join_zip_path(base_dir, clean_src);
                    let label = current_label.trim();
                    if !label.is_empty() {
                        out.entry(full).or_insert_with(|| label.to_string());
                    }
                }
            }
            Ok(Event::Text(e)) if in_text => {
                if let Ok(t) = e.unescape() {
                    current_label.push_str(&t);
                }
            }
            Ok(Event::End(e)) => {
                if local_name(e.name().as_ref()) == b"text" {
                    in_text = false;
                }
            }
            Ok(Event::Eof) => break,
            Err(_) => break,
            _ => {}
        }
        buf.clear();
    }
}

fn parse_nav_toc(xml: &str, base_dir: &str, out: &mut HashMap<String, String>) {
    let mut reader = Reader::from_str(xml);
    let mut buf = Vec::new();
    let mut current_href: Option<String> = None;
    let mut current_text = String::new();

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                if local_name(e.name().as_ref()) == b"a" {
                    current_href = attr_val(&e, b"href");
                    current_text.clear();
                }
            }
            Ok(Event::Text(e)) if current_href.is_some() => {
                if let Ok(t) = e.unescape() {
                    current_text.push_str(&t);
                }
            }
            Ok(Event::End(e)) => {
                if local_name(e.name().as_ref()) == b"a"
                    && let Some(href) = current_href.take()
                {
                    let clean = href.split('#').next().unwrap_or(&href);
                    let full = join_zip_path(base_dir, clean);
                    let label = current_text.trim();
                    if !label.is_empty() {
                        out.entry(full).or_insert_with(|| label.to_string());
                    }
                }
            }
            Ok(Event::Eof) => break,
            Err(_) => break,
            _ => {}
        }
        buf.clear();
    }
}

fn parse_xhtml_blocks(xhtml: &str, toc_title: Option<String>) -> Vec<ParsedBlock> {
    let mut reader = Reader::from_str(xhtml);
    reader.config_mut().trim_text(false);
    reader.config_mut().check_end_names = false;

    let mut buf = Vec::new();
    let mut blocks = Vec::new();
    let mut skip_depth: usize = 0;
    let mut current_heading: Option<u8> = None;
    let mut current_buf = String::new();
    let mut attached_spine_title = false;

    let flush_block = |blocks: &mut Vec<ParsedBlock>,
                       buf_str: &mut String,
                       heading: Option<u8>,
                       attached: &mut bool,
                       toc_title: &Option<String>| {
        let cleaned = normalize_text(buf_str);
        let trimmed = cleaned.trim();
        if !trimmed.is_empty() {
            let spine_hint = if !*attached {
                *attached = true;
                toc_title.clone()
            } else {
                None
            };
            blocks.push(ParsedBlock {
                text: trimmed.to_string(),
                heading_level: heading,
                from_spine_title: spine_hint,
            });
        }
        buf_str.clear();
    };

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                let tag = local_name(e.name().as_ref()).to_ascii_lowercase();
                if matches!(tag.as_slice(), b"script" | b"style" | b"head") {
                    skip_depth += 1;
                    buf.clear();
                    continue;
                }
                if skip_depth > 0 {
                    buf.clear();
                    continue;
                }
                if let Some(lvl) = heading_tag_level(&tag) {
                    flush_block(
                        &mut blocks,
                        &mut current_buf,
                        current_heading,
                        &mut attached_spine_title,
                        &toc_title,
                    );
                    current_heading = Some(lvl);
                } else if matches!(
                    tag.as_slice(),
                    b"p" | b"div" | b"li" | b"blockquote" | b"section"
                ) {
                    flush_block(
                        &mut blocks,
                        &mut current_buf,
                        current_heading,
                        &mut attached_spine_title,
                        &toc_title,
                    );
                    current_heading = None;
                }
            }
            Ok(Event::Empty(e)) => {
                if skip_depth == 0 {
                    let tag = local_name(e.name().as_ref()).to_ascii_lowercase();
                    if tag.as_slice() == b"br" {
                        flush_block(
                            &mut blocks,
                            &mut current_buf,
                            current_heading,
                            &mut attached_spine_title,
                            &toc_title,
                        );
                    }
                }
            }
            Ok(Event::Text(e)) if skip_depth == 0 => {
                if let Ok(t) = e.unescape() {
                    current_buf.push_str(&t);
                }
            }
            Ok(Event::End(e)) => {
                let tag = local_name(e.name().as_ref()).to_ascii_lowercase();
                if matches!(tag.as_slice(), b"script" | b"style" | b"head") {
                    skip_depth = skip_depth.saturating_sub(1);
                    buf.clear();
                    continue;
                }
                if skip_depth > 0 {
                    buf.clear();
                    continue;
                }
                if heading_tag_level(&tag).is_some()
                    || matches!(
                        tag.as_slice(),
                        b"p" | b"div" | b"li" | b"blockquote" | b"section"
                    )
                {
                    flush_block(
                        &mut blocks,
                        &mut current_buf,
                        current_heading,
                        &mut attached_spine_title,
                        &toc_title,
                    );
                    current_heading = None;
                }
            }
            Ok(Event::Eof) => {
                flush_block(
                    &mut blocks,
                    &mut current_buf,
                    current_heading,
                    &mut attached_spine_title,
                    &toc_title,
                );
                break;
            }
            Err(_) => break,
            _ => {}
        }
        buf.clear();
    }

    blocks
}

fn heading_tag_level(tag: &[u8]) -> Option<u8> {
    match tag {
        b"h1" => Some(1),
        b"h2" => Some(2),
        b"h3" => Some(3),
        b"h4" => Some(4),
        _ => None,
    }
}

fn parent_zip_dir(path: &str) -> String {
    match path.rsplit_once('/') {
        Some((dir, _)) => dir.to_string(),
        None => String::new(),
    }
}

fn percent_decode_utf8(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(h), Some(l)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2]))
        {
            out.push((h << 4) | l);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn join_zip_path(dir: &str, rel: &str) -> String {
    let no_frag = rel.split('#').next().unwrap_or(rel);
    let decoded = percent_decode_utf8(no_frag);
    let raw = if dir.is_empty() {
        decoded
    } else {
        format!("{dir}/{decoded}")
    };
    let mut stack: Vec<&str> = Vec::new();
    for seg in raw.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                stack.pop();
            }
            other => stack.push(other),
        }
    }
    stack.join("/")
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
