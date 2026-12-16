use std::time::Instant;

use encoding_rs::{GB18030, GBK};
use manju_core::{CreateProjectInput, ImportCommitRequest, ImportPreviewRequest, ManjuCore};
use tempfile::TempDir;
use tokio_util::sync::CancellationToken;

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

#[tokio::test]
async fn test_encodings_utf8_bom_gbk_gb18030_and_special_chapters() {
    let temp = TempDir::new().unwrap();
    let (core, project_id) = setup_project(&temp, "编码与特殊章节测试").await;

    // 1. UTF-8 with BOM (0xEF 0xBB 0xBF) — BOM must not break first chapter detection
    let bom_text = "\u{FEFF}第一章 序幕开启\n林渊立于寒山之巅，风雪漫天。\n\n第二章 剑鸣青云\n玄清长老现身山门。\n";
    let bom_path = temp.path().join("utf8_bom.txt");
    std::fs::write(&bom_path, bom_text.as_bytes()).unwrap();

    let prev_bom = core
        .preview_novel_import(
            ImportPreviewRequest {
                project_id: project_id.clone(),
                file_path: bom_path.to_string_lossy().to_string(),
                encoding_override: None,
                custom_chapter_regex: None,
            },
            CancellationToken::new(),
            |_| {},
        )
        .await
        .expect("utf8 bom preview");
    assert_eq!(prev_bom.chapters.len(), 2);
    assert!(
        !prev_bom.chapters[0].title.starts_with('\u{FEFF}'),
        "UTF-8 BOM should be stripped from first chapter title"
    );

    // 2. GBK encoding
    let gbk_text =
        "第一章 寒山旧事\n少年背负残剑踏雪而来。\n\n第二章 试炼开启\n钟声回荡青云山谷。\n";
    let (gbk_bytes, _, _) = GBK.encode(gbk_text);
    let gbk_path = temp.path().join("gbk_novel.txt");
    std::fs::write(&gbk_path, gbk_bytes.as_ref()).unwrap();

    let prev_gbk = core
        .preview_novel_import(
            ImportPreviewRequest {
                project_id: project_id.clone(),
                file_path: gbk_path.to_string_lossy().to_string(),
                encoding_override: Some("GBK".to_string()),
                custom_chapter_regex: None,
            },
            CancellationToken::new(),
            |_| {},
        )
        .await
        .expect("gbk preview");
    assert_eq!(prev_gbk.chapters.len(), 2);
    assert!(prev_gbk.chapters[0].title.contains("寒山旧事"));

    // 3. GB18030 encoding
    let (gb18030_bytes, _, _) = GB18030.encode(gbk_text);
    let gb18030_path = temp.path().join("gb18030_novel.txt");
    std::fs::write(&gb18030_path, gb18030_bytes.as_ref()).unwrap();
    let prev_gb18030 = core
        .preview_novel_import(
            ImportPreviewRequest {
                project_id: project_id.clone(),
                file_path: gb18030_path.to_string_lossy().to_string(),
                encoding_override: None,
                custom_chapter_regex: None,
            },
            CancellationToken::new(),
            |_| {},
        )
        .await
        .expect("gb18030 preview");
    assert_eq!(prev_gb18030.chapters.len(), 2);

    // 4. Special & duplicate chapter titles (must NOT violate any unique constraint)
    let dup_text = "\
楔子 百年旧约\n\
百年前寒山封禁灵脉。\n\
\n\
番外 断剑微光\n\
第一段番外内容。\n\
\n\
番外 断剑微光\n\
第二段同名番外内容，验证重复标题不会导致入库冲突。\n\
\n\
Chapter 1: Awakening\n\
English chapter header test.\n";
    let dup_path = temp.path().join("special_dup.txt");
    std::fs::write(&dup_path, dup_text.as_bytes()).unwrap();

    let prev_dup = core
        .preview_novel_import(
            ImportPreviewRequest {
                project_id: project_id.clone(),
                file_path: dup_path.to_string_lossy().to_string(),
                encoding_override: None,
                custom_chapter_regex: None,
            },
            CancellationToken::new(),
            |_| {},
        )
        .await
        .expect("special/dup preview");
    assert!(
        prev_dup.chapters.len() >= 3,
        "special & duplicate chapter titles should be detected, got {}",
        prev_dup.chapters.len()
    );
    let committed_dup = core
        .commit_novel_import(
            ImportCommitRequest {
                project_id: project_id.clone(),
                preview_id: prev_dup.preview_id,
                chapter_overrides: None,
            },
            CancellationToken::new(),
            |_| {},
        )
        .await
        .expect("commit duplicate chapter titles");
    assert_eq!(
        committed_dup.chapter_count as usize,
        prev_dup.chapters.len()
    );

    // 5. Continuous text with NO chapter titles at all
    let no_title_text = "这是一段没有任何章节标题的连续长文本。林渊走过石阶，推开木门。\n\n院子里落满松针，古井旁放着一柄生锈的铁剑。\n\n远处传来钟声，惊起林间飞鸟。";
    let no_title_path = temp.path().join("no_headers.txt");
    std::fs::write(&no_title_path, no_title_text.as_bytes()).unwrap();

    let prev_no_title = core
        .preview_novel_import(
            ImportPreviewRequest {
                project_id: project_id.clone(),
                file_path: no_title_path.to_string_lossy().to_string(),
                encoding_override: None,
                custom_chapter_regex: None,
            },
            CancellationToken::new(),
            |_| {},
        )
        .await
        .expect("no-header continuous text preview");
    assert_eq!(
        prev_no_title.chapters.len(),
        1,
        "continuous text without headings must fall back to a single chapter"
    );
    assert!(prev_no_title.total_characters >= 60);

    // 6. Corrupted file failure must leave zero partial documents
    let temp_clean = TempDir::new().unwrap();
    let (clean_core, clean_pid) = setup_project(&temp_clean, "失败回滚检查").await;
    let corrupt_docx = temp_clean.path().join("corrupt.docx");
    std::fs::write(&corrupt_docx, b"not-a-valid-zip-archive").unwrap();

    let err = clean_core
        .preview_novel_import(
            ImportPreviewRequest {
                project_id: clean_pid.clone(),
                file_path: corrupt_docx.to_string_lossy().to_string(),
                encoding_override: None,
                custom_chapter_regex: None,
            },
            CancellationToken::new(),
            |_| {},
        )
        .await
        .unwrap_err();
    assert_eq!(err.code(), "IMPORT_PARSE_ERROR");

    let docs = clean_core.list_source_documents(&clean_pid).await.unwrap();
    let chaps = clean_core.list_chapters(&clean_pid, None).await.unwrap();
    assert!(
        docs.is_empty(),
        "failed import must leave 0 source_documents"
    );
    assert!(chaps.is_empty(), "failed import must leave 0 chapters");

    clean_core.shutdown().await;
    core.shutdown().await;
}

#[tokio::test]
async fn test_l1_to_l4_tiered_novel_import_stress_and_benchmark() {
    let tiers: &[(&str, usize, usize)] = &[
        ("L1_10k", 10, 22),   // ~10,000 CJK chars
        ("L2_100k", 50, 44),  // ~100,000 CJK chars
        ("L3_300k", 100, 65), // ~300,000 CJK chars
        ("L4_500k", 150, 72), // ~500,000 CJK chars
    ];
    let para = "青云山巅云雾缭绕，林渊手持玄铁断剑静立石阶之上，远处古钟回荡在幽深峡谷之间，灵脉阵纹悄然亮起微光。"; // 49 chars

    for &(label, num_chapters, paras_per_chapter) in tiers {
        let temp = TempDir::new().unwrap();
        let (core, project_id) = setup_project(&temp, label).await;

        let mut text = String::with_capacity(num_chapters * paras_per_chapter * 150);
        for ch in 1..=num_chapters {
            text.push_str(&format!("第{ch}章 试炼篇章{ch}\n"));
            for p in 0..paras_per_chapter {
                if ch == num_chapters && p == paras_per_chapter - 1 {
                    text.push_str("终章线索：玄清长老揭示天枢秘钥真相。\n");
                } else {
                    text.push_str(para);
                    text.push('\n');
                }
            }
        }
        let path = temp.path().join(format!("{label}.txt"));
        std::fs::write(&path, text.as_bytes()).unwrap();

        let mut preview_events = 0usize;
        let t0 = Instant::now();
        let preview = core
            .preview_novel_import(
                ImportPreviewRequest {
                    project_id: project_id.clone(),
                    file_path: path.to_string_lossy().to_string(),
                    encoding_override: None,
                    custom_chapter_regex: None,
                },
                CancellationToken::new(),
                |_| {
                    preview_events += 1;
                },
            )
            .await
            .unwrap_or_else(|e| panic!("{label} preview failed: {e}"));
        let preview_ms = t0.elapsed().as_millis();

        assert_eq!(preview.chapters.len(), num_chapters);
        assert!(preview_events > 0, "{label} should emit progress callbacks");

        let mut commit_events = 0usize;
        let t1 = Instant::now();
        let doc = core
            .commit_novel_import(
                ImportCommitRequest {
                    project_id: project_id.clone(),
                    preview_id: preview.preview_id,
                    chapter_overrides: None,
                },
                CancellationToken::new(),
                |_| {
                    commit_events += 1;
                },
            )
            .await
            .unwrap_or_else(|e| panic!("{label} commit failed: {e}"));
        let commit_ms = t1.elapsed().as_millis();

        assert_eq!(doc.chapter_count as usize, num_chapters);
        assert!(
            commit_events > 0,
            "{label} commit should emit progress callbacks"
        );

        // FTS5 trigram search (>= 3 chars)
        let t2 = Instant::now();
        let fts_hits = core
            .search_novel(&project_id, "天枢秘钥", None, Some(20))
            .await
            .expect("fts5 search");
        let fts_ms = t2.elapsed().as_millis();
        assert_eq!(fts_hits.len(), 1);
        assert_eq!(fts_hits[0].search_mode, "fts5_trigram");

        // Short-term LIKE fallback (< 3 chars)
        let t3 = Instant::now();
        let like_hits = core
            .search_novel(&project_id, "林渊", None, Some(20))
            .await
            .expect("short like search");
        let like_ms = t3.elapsed().as_millis();
        assert_eq!(like_hits.len(), 20);
        assert_eq!(like_hits[0].search_mode, "like_short_fallback");

        println!(
            "BENCHMARK | {label} | chars={} | chapters={} | preview_ms={} | commit_ms={} | fts5_ms={} | like_ms={}",
            preview.total_characters, num_chapters, preview_ms, commit_ms, fts_ms, like_ms
        );

        core.shutdown().await;
    }
}
