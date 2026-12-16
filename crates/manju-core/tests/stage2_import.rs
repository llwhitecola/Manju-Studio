use std::io::Write;
use std::path::Path;

use encoding_rs::GB18030;
use manju_core::{
    CreateChapterInput, CreateProjectInput, ImportCommitRequest, ImportPreviewRequest, ManjuCore,
    MergeChaptersInput, SplitChapterInput,
};
use tempfile::TempDir;
use tokio_util::sync::CancellationToken;
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

async fn setup_project(temp: &TempDir, name: &str) -> (ManjuCore, String) {
    let core = ManjuCore::initialize(temp.path().to_path_buf())
        .await
        .expect("init core");
    let proj = core
        .create_project(CreateProjectInput {
            name: name.to_string(),
            description: String::new(),
            source_title: String::new(),
            adaptation_type: None,
            target_episode_duration: Some(120),
            fidelity_level: None,
            narrative_style: None,
            pacing: None,
        })
        .await
        .expect("create project");
    (core, proj.id)
}

fn write_minimal_docx(path: &Path, chapters: &[(String, Vec<String>)]) {
    let file = std::fs::File::create(path).expect("create docx");
    let mut zip = ZipWriter::new(file);
    let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);

    zip.start_file("word/styles.xml", opts).unwrap();
    zip.write_all(
        br#"<?xml version="1.0" encoding="UTF-8"?>
<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
  <w:style w:type="paragraph" w:styleId="Heading1"><w:name w:val="heading 1"/></w:style>
</w:styles>"#,
    )
    .unwrap();

    zip.start_file("word/document.xml", opts).unwrap();
    let mut xml = String::from(
        r#"<?xml version="1.0" encoding="UTF-8"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>"#,
    );
    for (title, paras) in chapters {
        xml.push_str(&format!(
            r#"<w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:r><w:t>{title}</w:t></w:r></w:p>"#
        ));
        for p in paras {
            xml.push_str(&format!(r#"<w:p><w:r><w:t>{p}</w:t></w:r></w:p>"#));
        }
    }
    xml.push_str("</w:body></w:document>");
    zip.write_all(xml.as_bytes()).unwrap();
    zip.finish().unwrap();
}

fn write_minimal_epub(path: &Path, chapters: &[(String, Vec<String>)], with_drm: bool) {
    let file = std::fs::File::create(path).expect("create epub");
    let mut zip = ZipWriter::new(file);
    let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);

    zip.start_file(
        "mimetype",
        SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored),
    )
    .unwrap();
    zip.write_all(b"application/epub+zip").unwrap();

    zip.start_file("META-INF/container.xml", opts).unwrap();
    zip.write_all(
        br#"<?xml version="1.0" encoding="UTF-8"?>
<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
  <rootfiles>
    <rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/>
  </rootfiles>
</container>"#,
    )
    .unwrap();

    if with_drm {
        zip.start_file("META-INF/encryption.xml", opts).unwrap();
        zip.write_all(
            br#"<encryption xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
  <EncryptedData xmlns="http://www.w3.org/2001/04/xmlenc#">
    <EncryptionMethod Algorithm="http://www.w3.org/2001/04/xmlenc#aes128-cbc"/>
  </EncryptedData>
</encryption>"#,
        )
        .unwrap();
    }

    let mut manifest = String::new();
    let mut spine = String::new();
    for (idx, (title, paras)) in chapters.iter().enumerate() {
        let id = format!("ch{}", idx + 1);
        let href = format!("ch{}.xhtml", idx + 1);
        manifest.push_str(&format!(
            r#"<item id="{id}" href="{href}" media-type="application/xhtml+xml"/>"#
        ));
        spine.push_str(&format!(r#"<itemref idref="{id}"/>"#));

        zip.start_file(format!("OEBPS/{href}"), opts).unwrap();
        let mut xhtml = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?><html xmlns="http://www.w3.org/1999/xhtml"><head><title>{title}</title></head><body><h1>{title}</h1>"#
        );
        for p in paras {
            xhtml.push_str(&format!("<p>{p}</p>"));
        }
        xhtml.push_str("</body></html>");
        zip.write_all(xhtml.as_bytes()).unwrap();
    }

    zip.start_file("OEBPS/content.opf", opts).unwrap();
    let opf = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<package xmlns="http://www.idpf.org/2007/opf" version="3.0">
  <manifest>{manifest}</manifest>
  <spine>{spine}</spine>
</package>"#
    );
    zip.write_all(opf.as_bytes()).unwrap();
    zip.finish().unwrap();
}

#[tokio::test]
async fn test_txt_encodings_and_chapter_edit_and_fts5_search() {
    let temp = TempDir::new().unwrap();
    let (core, project_id) = setup_project(&temp, "青云问道").await;

    // Write GB18030 encoded TXT novel
    let novel_text = "\
第一卷 初入山门\n\
\n\
第一章 山门异变\n\
夕阳下，林渊停下脚步，低头观察青云山山门前的裂痕。\n\
守山弟子大喝一声：站住！来者何人？\n\
\n\
第二章 剑鸣青云\n\
林渊拔出古剑，一道剑光划破长空，惊动了青云宗长老。\n\
长老缓缓走出大殿，凝视着少年手中的断剑。\n";

    let (gb_bytes, _, _) = GB18030.encode(novel_text);
    let txt_path = temp.path().join("gb18030_novel.txt");
    std::fs::write(&txt_path, gb_bytes.as_ref()).unwrap();

    // Wrong forced encoding (UTF-8) must fail instead of silently losing chars
    let forced_err = core
        .preview_novel_import(
            ImportPreviewRequest {
                project_id: project_id.clone(),
                file_path: txt_path.to_string_lossy().to_string(),
                encoding_override: Some("UTF-8".to_string()),
                custom_chapter_regex: None,
            },
            CancellationToken::new(),
            |_| {},
        )
        .await
        .unwrap_err();
    assert_eq!(forced_err.code(), "IMPORT_PARSE_ERROR");

    // Auto-detect GB18030
    let preview = core
        .preview_novel_import(
            ImportPreviewRequest {
                project_id: project_id.clone(),
                file_path: txt_path.to_string_lossy().to_string(),
                encoding_override: None,
                custom_chapter_regex: None,
            },
            CancellationToken::new(),
            |_| {},
        )
        .await
        .expect("preview gb18030");

    assert_eq!(preview.detected_encoding, "gb18030");
    assert_eq!(preview.chapters.len(), 2);
    assert_eq!(
        preview.chapters[0].volume_title.as_deref(),
        Some("第一卷 初入山门")
    );
    assert!(preview.chapters[0].confidence >= 0.9);

    // Commit import
    let doc = core
        .commit_novel_import(
            ImportCommitRequest {
                project_id: project_id.clone(),
                preview_id: preview.preview_id,
                chapter_overrides: None,
            },
            CancellationToken::new(),
            |_| {},
        )
        .await
        .expect("commit");
    assert_eq!(doc.chapter_count, 2);

    // Verify FTS5 trigram search (>= 3 chars)
    let long_hits = core
        .search_novel(&project_id, "青云山", None, Some(20))
        .await
        .expect("fts5 search");
    assert_eq!(long_hits.len(), 1);
    assert_eq!(long_hits[0].search_mode, "fts5_trigram");

    // Verify short 2-char Chinese fallback LIKE search (< 3 chars)
    let short_hits = core
        .search_novel(&project_id, "林渊", None, Some(20))
        .await
        .expect("short search");
    assert_eq!(short_hits.len(), 2);
    assert_eq!(short_hits[0].search_mode, "like_short_fallback");

    // Chapter editing: split, rename, create, merge, reorder
    let chapters = core
        .list_chapters(&project_id, Some(&doc.id))
        .await
        .unwrap();
    let split_new = core
        .split_chapter(SplitChapterInput {
            project_id: project_id.clone(),
            chapter_id: chapters[0].id.clone(),
            split_segment_index: 1,
            new_title: "第一章（下）守山问话".to_string(),
        })
        .await
        .expect("split chapter");
    assert_eq!(split_new.chapter_number, 2);

    let after_split = core
        .list_chapters(&project_id, Some(&doc.id))
        .await
        .unwrap();
    assert_eq!(after_split.len(), 3);

    // Merge back chapter 1 and 2
    let merged = core
        .merge_chapters(MergeChaptersInput {
            project_id: project_id.clone(),
            first_chapter_id: after_split[0].id.clone(),
            second_chapter_id: after_split[1].id.clone(),
            merged_title: Some("第一章 山门异变（合并）".to_string()),
        })
        .await
        .expect("merge");
    assert_eq!(merged.title, "第一章 山门异变（合并）");

    // Create manual chapter
    let manual = core
        .create_chapter(CreateChapterInput {
            project_id: project_id.clone(),
            document_id: doc.id.clone(),
            after_chapter_number: None,
            title: "番外 剑冢秘闻".to_string(),
            volume_title: None,
            content: "百年前青云山顶曾坠落天外陨铁。".to_string(),
        })
        .await
        .expect("create chapter");
    assert_eq!(manual.chapter_number, 3);

    // Reorder: move manual chapter to first
    let current = core
        .list_chapters(&project_id, Some(&doc.id))
        .await
        .unwrap();
    let reordered = core
        .reorder_chapters(
            &project_id,
            &doc.id,
            &[
                current[2].id.clone(),
                current[0].id.clone(),
                current[1].id.clone(),
            ],
        )
        .await
        .expect("reorder");
    assert_eq!(reordered[0].title, "番外 剑冢秘闻");
    assert_eq!(reordered[0].chapter_number, 1);

    core.shutdown().await;
}

#[tokio::test]
async fn test_epub_drm_rejection_and_zip_path_traversal_guard() {
    let temp = TempDir::new().unwrap();
    let (core, project_id) = setup_project(&temp, "安全校验项目").await;

    // 1. DRM-protected EPUB must be rejected with IMPORT_DRM_PROTECTED
    let drm_path = temp.path().join("drm_book.epub");
    write_minimal_epub(
        &drm_path,
        &[("第一章 加密章节".to_string(), vec!["正文内容".to_string()])],
        true,
    );
    let err = core
        .preview_novel_import(
            ImportPreviewRequest {
                project_id: project_id.clone(),
                file_path: drm_path.to_string_lossy().to_string(),
                encoding_override: None,
                custom_chapter_regex: None,
            },
            CancellationToken::new(),
            |_| {},
        )
        .await
        .unwrap_err();
    assert_eq!(err.code(), "IMPORT_DRM_PROTECTED");

    // 2. ZIP path traversal in DOCX must be rejected with SECURITY_POLICY_VIOLATION
    let evil_docx = temp.path().join("evil.docx");
    {
        let f = std::fs::File::create(&evil_docx).unwrap();
        let mut z = ZipWriter::new(f);
        z.start_file("../escape.txt", SimpleFileOptions::default())
            .unwrap();
        z.write_all(b"evil").unwrap();
        z.finish().unwrap();
    }
    let err = core
        .preview_novel_import(
            ImportPreviewRequest {
                project_id: project_id.clone(),
                file_path: evil_docx.to_string_lossy().to_string(),
                encoding_override: None,
                custom_chapter_regex: None,
            },
            CancellationToken::new(),
            |_| {},
        )
        .await
        .unwrap_err();
    assert_eq!(err.code(), "SECURITY_POLICY_VIOLATION");

    core.shutdown().await;
}

#[tokio::test]
async fn test_import_cancellation_leaves_no_partial_data() {
    let temp = TempDir::new().unwrap();
    let (core, project_id) = setup_project(&temp, "取消测试").await;

    let txt_path = temp.path().join("cancel_test.txt");
    std::fs::write(&txt_path, "第一章 起点\n林渊踏入山谷。\n").unwrap();

    let preview = core
        .preview_novel_import(
            ImportPreviewRequest {
                project_id: project_id.clone(),
                file_path: txt_path.to_string_lossy().to_string(),
                encoding_override: None,
                custom_chapter_regex: None,
            },
            CancellationToken::new(),
            |_| {},
        )
        .await
        .unwrap();

    let cancel = CancellationToken::new();
    cancel.cancel();

    let err = core
        .commit_novel_import(
            ImportCommitRequest {
                project_id: project_id.clone(),
                preview_id: preview.preview_id,
                chapter_overrides: None,
            },
            cancel,
            |_| {},
        )
        .await
        .unwrap_err();
    assert_eq!(err.code(), "JOB_CANCELLED");

    let docs = core.list_source_documents(&project_id).await.unwrap();
    assert!(docs.is_empty(), "cancelled commit must not leave documents");

    core.shutdown().await;
}

#[tokio::test]
async fn test_large_novels_100k_txt_300k_docx_500k_epub() {
    let temp = TempDir::new().unwrap();
    let (core, project_id) = setup_project(&temp, "大规模样本压测").await;

    let base_para = "青云山巅云雾缭绕，林渊手持古剑静立石阶之上，远处钟声回荡在幽深峡谷之间，古老阵纹悄然亮起微光。"; // 48 CJK chars

    // 1. 10万字 TXT (~100,000 chars across 50 chapters)
    let txt_path = temp.path().join("novel_100k.txt");
    {
        let mut s = String::with_capacity(350_000);
        for ch in 1..=50 {
            s.push_str(&format!("第{ch}章 试炼之路\n"));
            for _ in 0..48 {
                s.push_str(base_para);
                s.push('\n');
            }
        }
        std::fs::write(&txt_path, s.as_bytes()).unwrap();
    }
    let p_txt = core
        .preview_novel_import(
            ImportPreviewRequest {
                project_id: project_id.clone(),
                file_path: txt_path.to_string_lossy().to_string(),
                encoding_override: None,
                custom_chapter_regex: None,
            },
            CancellationToken::new(),
            |_| {},
        )
        .await
        .expect("100k txt preview");
    assert_eq!(p_txt.chapters.len(), 50);
    assert!(p_txt.total_characters >= 100_000);
    let d_txt = core
        .commit_novel_import(
            ImportCommitRequest {
                project_id: project_id.clone(),
                preview_id: p_txt.preview_id,
                chapter_overrides: None,
            },
            CancellationToken::new(),
            |_| {},
        )
        .await
        .expect("100k txt commit");
    assert_eq!(d_txt.chapter_count, 50);

    // 2. 30万字 DOCX (~300,000 chars across 100 chapters)
    let docx_path = temp.path().join("novel_300k.docx");
    {
        let mut chaps = Vec::with_capacity(100);
        for ch in 1..=100 {
            let paras = vec![base_para.repeat(4); 18]; // > 320k chars
            chaps.push((format!("第{ch}章 沧海浮沉"), paras));
        }
        write_minimal_docx(&docx_path, &chaps);
    }
    let p_docx = core
        .preview_novel_import(
            ImportPreviewRequest {
                project_id: project_id.clone(),
                file_path: docx_path.to_string_lossy().to_string(),
                encoding_override: None,
                custom_chapter_regex: None,
            },
            CancellationToken::new(),
            |_| {},
        )
        .await
        .expect("300k docx preview");
    assert_eq!(p_docx.chapters.len(), 100);
    assert!(p_docx.total_characters >= 300_000);
    let d_docx = core
        .commit_novel_import(
            ImportCommitRequest {
                project_id: project_id.clone(),
                preview_id: p_docx.preview_id,
                chapter_overrides: None,
            },
            CancellationToken::new(),
            |_| {},
        )
        .await
        .expect("300k docx commit");
    assert_eq!(d_docx.doc_version, 2);

    // 3. 50万字 EPUB (~500,000 chars across 125 chapters)
    let epub_path = temp.path().join("novel_500k.epub");
    {
        let mut chaps = Vec::with_capacity(125);
        for ch in 1..=125 {
            let paras = vec![base_para.repeat(5); 20]; // > 550k chars
            chaps.push((format!("Chapter {ch}: Skyfall"), paras));
        }
        write_minimal_epub(&epub_path, &chaps, false);
    }
    let p_epub = core
        .preview_novel_import(
            ImportPreviewRequest {
                project_id: project_id.clone(),
                file_path: epub_path.to_string_lossy().to_string(),
                encoding_override: None,
                custom_chapter_regex: None,
            },
            CancellationToken::new(),
            |_| {},
        )
        .await
        .expect("500k epub preview");
    assert_eq!(p_epub.chapters.len(), 125);
    assert!(p_epub.total_characters >= 500_000);
    let d_epub = core
        .commit_novel_import(
            ImportCommitRequest {
                project_id: project_id.clone(),
                preview_id: p_epub.preview_id,
                chapter_overrides: None,
            },
            CancellationToken::new(),
            |_| {},
        )
        .await
        .expect("500k epub commit");
    assert_eq!(d_epub.doc_version, 3);

    // Verify search works across large dataset quickly
    let hits = core
        .search_novel(&project_id, "古老阵纹", None, Some(10))
        .await
        .expect("search 500k");
    assert_eq!(hits.len(), 10);

    core.shutdown().await;
}

#[tokio::test]
async fn changed_input_after_preview_is_not_archived() {
    let temp = TempDir::new().unwrap();
    let (core, project_id) = setup_project(&temp, "预览快照").await;
    let path = temp.path().join("changing.txt");
    std::fs::write(&path, "第一章 原始\n预览版本的内容。").unwrap();
    let preview = core
        .preview_novel_import(
            ImportPreviewRequest {
                project_id: project_id.clone(),
                file_path: path.to_string_lossy().into_owned(),
                encoding_override: None,
                custom_chapter_regex: None,
            },
            CancellationToken::new(),
            |_| {},
        )
        .await
        .unwrap();
    std::fs::write(&path, "第一章 已更改\n与预览不同的内容。").unwrap();
    let result = core
        .commit_novel_import(
            ImportCommitRequest {
                project_id: project_id.clone(),
                preview_id: preview.preview_id,
                chapter_overrides: None,
            },
            CancellationToken::new(),
            |_| {},
        )
        .await;
    assert!(matches!(result, Err(manju_core::ManjuError::Conflict(_))));
    let pool = core.get_project_pool_for_id(&project_id).await.unwrap();
    let documents: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM source_documents")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(documents, 0);
    let project = core.get_project(&project_id).await.unwrap();
    assert!(
        std::fs::read_dir(std::path::Path::new(&project.root_path).join("source"))
            .unwrap()
            .next()
            .is_none()
    );
    core.shutdown().await;
}
