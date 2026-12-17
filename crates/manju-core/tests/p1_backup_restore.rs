use std::io::{Read, Write};

use manju_core::{
    ActionItem, ApprovalStatus, CreateProjectInput, DeleteProjectInput, DialogueItem, ExportFormat,
    ExportRequest, ExportScope, ImportCommitRequest, ImportPreviewRequest, ListProjectsQuery,
    ManjuCore, SaveScriptDraftInput, SceneItem, ScriptContentPayload, UpsertCharacterInput,
    UpsertEpisodeOutlineInput, UpsertSeasonInput,
};
use tempfile::TempDir;
use tokio_util::sync::CancellationToken;
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

#[tokio::test]
async fn test_backup_restore_tamper_detection_integrity_and_continued_editing() {
    let temp1 = TempDir::new().unwrap();
    let core1 = ManjuCore::initialize(temp1.path().to_path_buf())
        .await
        .expect("init core1");

    let proj = core1
        .create_project(CreateProjectInput {
            name: "完整备份恢复项目".to_string(),
            description: "P1-7 备份与迁机恢复验证".to_string(),
            source_title: "青云问道".to_string(),
            adaptation_type: None,
            target_episode_duration: Some(120),
            fidelity_level: None,
            narrative_style: None,
            pacing: None,
        })
        .await
        .unwrap();

    // Import novel with 10 chapters
    let mut novel = String::new();
    for ch in 1..=10 {
        novel.push_str(&format!(
            "第{ch}章 备份测试第{ch}章\n林渊手持玄铁断剑走过青云山门第{ch}重石阶。\n\n"
        ));
    }
    let txt_path = temp1.path().join("backup_novel.txt");
    std::fs::write(&txt_path, novel.as_bytes()).unwrap();

    let prev = core1
        .preview_novel_import(
            ImportPreviewRequest {
                project_id: proj.id.clone(),
                file_path: txt_path.to_string_lossy().to_string(),
                encoding_override: None,
                custom_chapter_regex: None,
            },
            CancellationToken::new(),
            |_| {},
        )
        .await
        .unwrap();
    core1
        .commit_novel_import(
            ImportCommitRequest {
                project_id: proj.id.clone(),
                preview_id: prev.preview_id,
                chapter_overrides: None,
            },
            CancellationToken::new(),
            |_| {},
        )
        .await
        .unwrap();

    // Populate character + adaptation + episode + script version
    core1
        .upsert_character(UpsertCharacterInput {
            project_id: proj.id.clone(),
            id: None,
            name: "林渊".to_string(),
            aliases: vec!["阿渊".to_string()],
            gender: Some("男".to_string()),
            age: Some("18".to_string()),
            identity: Some("青云宗外门弟子".to_string()),
            description: "已确认主角档案".to_string(),
            personality: "沉稳".to_string(),
            background: String::new(),
            abilities: String::new(),
            motivation: String::new(),
            goal: String::new(),
            growth_arc: String::new(),
            appearance: String::new(),
            current_status: "存活".to_string(),
            approval_status: Some(ApprovalStatus::Approved),
        })
        .await
        .unwrap();

    let ppool = core1.get_project_pool_for_id(&proj.id).await.unwrap();
    let plan_id = uuid::Uuid::new_v4().to_string();
    let now = chrono::Utc::now().to_rfc3339();
    sqlx::query(
        "INSERT INTO adaptation_plans (id, project_id, title, adaptation_mode, created_at, updated_at) VALUES (?, ?, '备份测试总纲', 'faithful', ?, ?)",
    )
    .bind(&plan_id)
    .bind(&proj.id)
    .bind(&now)
    .bind(&now)
    .execute(&ppool)
    .await
    .unwrap();

    let season = core1
        .upsert_season(UpsertSeasonInput {
            project_id: proj.id.clone(),
            adaptation_plan_id: plan_id,
            id: None,
            season_number: 1,
            title: "第一季".to_string(),
            synopsis: "备份恢复第一季".to_string(),
            core_conflict: "山门试炼".to_string(),
            episode_count: 1,
            climax: "剑鸣".to_string(),
            ending_hook: "石碑现世".to_string(),
            bridge_to_next: String::new(),
            approval_status: Some(ApprovalStatus::Approved),
        })
        .await
        .unwrap();

    let ep = core1
        .upsert_episode(UpsertEpisodeOutlineInput {
            project_id: proj.id.clone(),
            season_id: season.id.clone(),
            id: None,
            episode_number: 1,
            title: "第一集 寒山立雪".to_string(),
            synopsis: "林渊拜师".to_string(),
            core_conflict: "守山盘问".to_string(),
            climax: "断剑共鸣".to_string(),
            ending_hook: "长老现身".to_string(),
            next_episode_impact: String::new(),
            estimated_duration: 115,
            status: Some("approved".to_string()),
        })
        .await
        .unwrap();

    let v1 = core1
        .save_script_draft(SaveScriptDraftInput {
            project_id: proj.id.clone(),
            episode_id: ep.id.clone(),
            version_id: None,
            content: ScriptContentPayload {
                title: "第一集 寒山立雪".to_string(),
                synopsis: "林渊拜师".to_string(),
                ending_hook: "长老现身".to_string(),
                scenes: vec![SceneItem {
                    scene_number: 1,
                    location: "青云山门".to_string(),
                    time_description: "黄昏".to_string(),
                    characters: vec!["林渊".to_string()],
                    character_refs: vec![],
                    scene_description: "风雪交加，林渊立于山门前。".to_string(),
                    actions: vec![ActionItem {
                        text: "林渊抱拳行礼。".to_string(),
                        duration_secs: 10.0,
                    }],
                    expressions: vec!["坚定".to_string()],
                    dialogues: vec![DialogueItem {
                        character: "林渊".to_string(),
                        line: "弟子林渊，特来拜山。".to_string(),
                        emotion: "沉着".to_string(),
                    }],
                    narration: vec![],
                    inner_monologue: vec![],
                    emotion_cues: vec![],
                    sound_effects: vec!["风雪声".to_string()],
                    transition: "切至".to_string(),
                    transition_secs: 1.5,
                    pause_secs: 2.0,
                    estimated_duration_secs: 20,
                }],
            },
            revision_note: Some("初稿".to_string()),
            chars_per_minute: Some(240.0),
        })
        .await
        .unwrap();
    core1
        .approve_script_version(&proj.id, &ep.id, &v1.id)
        .await
        .unwrap();

    // A highly compressible database larger than the document-import ZIP cap must round-trip.
    sqlx::query("CREATE TABLE backup_size_test (payload BLOB NOT NULL)")
        .execute(&ppool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO backup_size_test VALUES (zeroblob(?))")
        .bind(33 * 1024 * 1024_i64)
        .execute(&ppool)
        .await
        .unwrap();

    // 1. Create valid WAL-consistent backup
    let backup = core1.create_project_backup(&proj.id, None).await.unwrap();
    assert!(backup.bytes_written > 0);
    assert!(backup.file_count >= 2);
    let backup_path = std::path::Path::new(&backup.backup_path);
    assert!(!backup_path.starts_with(&proj.root_path));
    let legacy = std::path::Path::new(&proj.root_path)
        .join("backups")
        .join("legacy.zip");
    std::fs::copy(backup_path, &legacy).unwrap();

    let source_dir = std::path::Path::new(&proj.root_path).join("source");
    let source = std::fs::read_dir(source_dir)
        .unwrap()
        .next()
        .unwrap()
        .unwrap();
    let source_file = std::fs::OpenOptions::new()
        .write(true)
        .open(source.path())
        .unwrap();
    let original_length = source_file.metadata().unwrap().len();
    let backup_bytes = std::fs::read(backup_path).unwrap();
    source_file.set_len(256 * 1024 * 1024 + 1).unwrap();
    let rejected = core1
        .create_project_backup(&proj.id, Some(backup.backup_path.clone()))
        .await;
    source_file.set_len(original_length).unwrap();
    drop(source_file);
    assert!(
        rejected
            .unwrap_err()
            .to_string()
            .contains("超过剩余大小上限")
    );
    assert_eq!(std::fs::read(backup_path).unwrap(), backup_bytes);

    // 2. Test restoring into a fresh workspace
    let temp2 = TempDir::new().unwrap();
    let core2 = ManjuCore::initialize(temp2.path().to_path_buf())
        .await
        .expect("init core2");

    // 2a. Corrupted ZIP must fail cleanly and leave 0 registered projects
    let corrupt_zip = temp2.path().join("corrupt_backup.zip");
    std::fs::write(&corrupt_zip, b"PK\x03\x04corrupted_truncated_bytes").unwrap();
    assert!(
        core2
            .restore_project_backup(&corrupt_zip.to_string_lossy(), None)
            .await
            .is_err()
    );
    assert!(
        core2
            .list_projects(ListProjectsQuery::default())
            .await
            .unwrap()
            .is_empty()
    );

    // 2b. Tampered SHA-256 manifest must be rejected!
    let tampered_zip = temp2.path().join("tampered_backup.zip");
    {
        let src = std::fs::File::open(&backup.backup_path).unwrap();
        let mut reader = ZipArchive::new(src).unwrap();
        let dst = std::fs::File::create(&tampered_zip).unwrap();
        let mut writer = ZipWriter::new(dst);
        let opts =
            SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        for i in 0..reader.len() {
            let mut entry = reader.by_index(i).unwrap();
            let name = entry.name().to_string();
            let mut bytes = Vec::new();
            entry.read_to_end(&mut bytes).unwrap();
            writer.start_file(&name, opts).unwrap();
            if name == "manifest.json" {
                let s = String::from_utf8(bytes).unwrap().replace('a', "b");
                writer.write_all(s.as_bytes()).unwrap();
            } else {
                writer.write_all(&bytes).unwrap();
            }
        }
        writer.finish().unwrap();
    }
    assert!(
        core2
            .restore_project_backup(&tampered_zip.to_string_lossy(), None)
            .await
            .is_err(),
        "SHA-256 mismatch in backup manifest MUST be rejected"
    );
    assert!(
        core2
            .list_projects(ListProjectsQuery::default())
            .await
            .unwrap()
            .is_empty()
    );

    // 2c. Valid restore succeeds, passes SQLite integrity_check & foreign_key_check, preserves source/ & allows continued editing!
    let restored = core2
        .restore_project_backup(&backup.backup_path, Some("新机恢复项目".to_string()))
        .await
        .expect("valid restore");
    assert_eq!(restored.name, "新机恢复项目");
    assert_eq!(restored.chapter_count, 10);

    let rpool = core2.get_project_pool_for_id(&restored.id).await.unwrap();
    let integrity: String = sqlx::query_scalar("PRAGMA integrity_check")
        .fetch_one(&rpool)
        .await
        .unwrap();
    assert_eq!(integrity, "ok");
    let restored_bytes: i64 = sqlx::query_scalar("SELECT length(payload) FROM backup_size_test")
        .fetch_one(&rpool)
        .await
        .unwrap();
    assert_eq!(restored_bytes, 33 * 1024 * 1024);

    let fk_errs: Vec<(String,)> = sqlx::query_as("SELECT \"table\" FROM pragma_foreign_key_check")
        .fetch_all(&rpool)
        .await
        .unwrap();
    assert!(fk_errs.is_empty());

    // Source novel file preserved in source/
    let source_dir = std::path::PathBuf::from(&restored.root_path).join("source");
    let source_files: Vec<_> = std::fs::read_dir(&source_dir)
        .unwrap()
        .filter_map(Result::ok)
        .collect();
    assert!(
        !source_files.is_empty(),
        "restored project must retain original novel file in source/"
    );

    // Continued usage: FTS5 search, add character, save new script version, export Markdown!
    let hits = core2
        .search_novel(&restored.id, "玄铁断剑", None, Some(5))
        .await
        .unwrap();
    assert_eq!(hits.len(), 5);

    let chars = core2.list_characters(&restored.id).await.unwrap();
    assert_eq!(chars.len(), 1);
    assert_eq!(chars[0].name, "林渊");

    let new_ver = core2
        .save_script_draft(SaveScriptDraftInput {
            project_id: restored.id.clone(),
            episode_id: ep.id.clone(),
            version_id: Some(v1.id.clone()),
            content: v1.content.clone(),
            revision_note: Some("恢复后继续编辑的新版本".to_string()),
            chars_per_minute: Some(240.0),
        })
        .await
        .expect("continue editing script after restore");
    assert_eq!(new_ver.version_number, 2);

    let exp = core2
        .export_project_content(ExportRequest {
            project_id: restored.id.clone(),
            scope: ExportScope::StoryBible,
            format: ExportFormat::Markdown,
            season_id: None,
            episode_ids: None,
            output_path: None,
        })
        .await
        .expect("export after restore");
    assert!(exp.bytes_written > 0);

    core1
        .delete_project(DeleteProjectInput {
            id: proj.id.clone(),
            confirm_name: proj.name,
        })
        .await
        .unwrap();
    assert!(backup_path.is_file());
    assert!(!legacy.exists());
    let preserved_legacy = std::fs::read_dir(backup_path.parent().unwrap())
        .unwrap()
        .filter_map(Result::ok)
        .map(|entry| entry.path().join("legacy.zip"))
        .find(|path| path.is_file())
        .expect("legacy backup preserved outside project root");
    assert!(std::fs::metadata(preserved_legacy).unwrap().len() > 0);
    let same_workspace = core1
        .restore_project_backup(&backup.backup_path, None)
        .await
        .unwrap();
    assert_eq!(same_workspace.id, proj.id);
    assert_eq!(same_workspace.chapter_count, 10);
    core1.shutdown().await;
    core2.shutdown().await;
}
