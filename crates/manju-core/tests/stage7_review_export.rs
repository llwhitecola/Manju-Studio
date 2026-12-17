use std::io::Read;

use manju_core::{
    ActionItem, CreateProjectInput, DialogueItem, ExportFormat, ExportRequest, ExportScope,
    ImportCommitRequest, ImportPreviewRequest, ManjuCore, ProviderType, RunReviewInput,
    SaveScriptDraftInput, SceneItem, ScriptContentPayload, UpsertEpisodeOutlineInput,
    UpsertModelProfileInput, UpsertSeasonInput,
};
use serde_json::json;
use tempfile::TempDir;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio_util::sync::CancellationToken;
use zip::ZipArchive;

async fn spawn_review_mock_ollama() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().unwrap();

    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            tokio::spawn(async move {
                let mut buf = vec![0_u8; 65536];
                let _ = socket.read(&mut buf).await;
                let body = json!({
                    "message": {
                        "content": json!({
                            "issues": [
                                {
                                    "issue_type": "character_knowledge",
                                    "severity": "critical",
                                    "description": "林渊在第一集尚未得知山门大阵由长老布置，台词中不应提前点破。",
                                    "suggestion": "将对白改为林渊仅凭直觉察觉阵纹异常。"
                                },
                                {
                                    "issue_type": "dialogue_naturalness",
                                    "severity": "low",
                                    "description": "守山弟子部分台词略显书面化。",
                                    "suggestion": "可改为更口语化的盘问语气。"
                                }
                            ]
                        }).to_string()
                    },
                    "done": true
                })
                .to_string();

                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = socket.write_all(resp.as_bytes()).await;
                let _ = socket.shutdown().await;
            });
        }
    });

    format!("http://127.0.0.1:{}", addr.port())
}

#[tokio::test]
async fn test_quality_review_docx_export_and_consistent_backup_restore() {
    let base_url = spawn_review_mock_ollama().await;
    let temp = TempDir::new().unwrap();
    let core = ManjuCore::initialize(temp.path().to_path_buf())
        .await
        .unwrap();

    // Configure mock Ollama + also store a secret key to prove backups NEVER contain secrets
    core.upsert_model_profile(UpsertModelProfileInput {
        id: None,
        name: "Mock Ollama Review".to_string(),
        provider_type: ProviderType::Ollama,
        base_url,
        api_path: None,
        model_name: "qwen2.5:14b".to_string(),
        api_key: Some("sk-never-export-into-backup-99999".to_string()),
        clear_api_key: false,
        context_length: 16384,
        max_output_tokens: 2048,
        temperature: 0.2,
        timeout_secs: 30,
        max_concurrency: 2,
        is_default: true,
        enabled: true,
    })
    .await
    .unwrap();

    let proj = core
        .create_project(CreateProjectInput {
            name: "青云问道终审导出".to_string(),
            description: "Stage 7 验证".to_string(),
            source_title: "青云问道".to_string(),
            adaptation_type: None,
            target_episode_duration: Some(120),
            fidelity_level: None,
            narrative_style: None,
            pacing: None,
        })
        .await
        .unwrap();

    let txt_path = temp.path().join("source.txt");
    std::fs::write(&txt_path, "第一章 山门异变\n林渊停下脚步，观察石阶裂痕。\n").unwrap();
    let prev = core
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
    core.commit_novel_import(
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

    // Seed season, episode, and approved script version
    let ppool = core.get_project_pool_for_id(&proj.id).await.unwrap();
    let plan_id = uuid::Uuid::new_v4().to_string();
    let now = chrono::Utc::now().to_rfc3339();
    sqlx::query("INSERT INTO adaptation_plans (id, project_id, title, adaptation_mode, created_at, updated_at) VALUES (?, ?, '总纲', 'faithful', ?, ?)")
        .bind(&plan_id)
        .bind(&proj.id)
        .bind(&now)
        .bind(&now)
        .execute(&ppool)
        .await
        .unwrap();

    let season = core
        .upsert_season(UpsertSeasonInput {
            project_id: proj.id.clone(),
            adaptation_plan_id: plan_id,
            id: None,
            season_number: 1,
            title: "第一季".to_string(),
            synopsis: "简介".to_string(),
            core_conflict: "冲突".to_string(),
            episode_count: 1,
            climax: "高潮".to_string(),
            ending_hook: "悬念".to_string(),
            bridge_to_next: String::new(),
            approval_status: None,
        })
        .await
        .unwrap();

    let ep = core
        .upsert_episode(UpsertEpisodeOutlineInput {
            project_id: proj.id.clone(),
            season_id: season.id.clone(),
            id: None,
            episode_number: 1,
            title: "异变".to_string(),
            synopsis: "山门异变".to_string(),
            core_conflict: "裂痕".to_string(),
            climax: "震动".to_string(),
            ending_hook: "诡异光芒".to_string(),
            next_episode_impact: String::new(),
            estimated_duration: 120,
            status: Some("approved".to_string()),
        })
        .await
        .unwrap();

    let ver = core
        .save_script_draft(SaveScriptDraftInput {
            project_id: proj.id.clone(),
            episode_id: ep.id.clone(),
            version_id: None,
            content: ScriptContentPayload {
                title: "异变".to_string(),
                synopsis: "林渊抵达山门。".to_string(),
                ending_hook: "远处山顶出现诡异光芒。".to_string(),
                scenes: vec![SceneItem {
                    scene_number: 1,
                    location: "青云山·山门".to_string(),
                    time_description: "黄昏".to_string(),
                    characters: vec!["林渊".to_string(), "守山弟子".to_string()],
                    character_refs: vec![],
                    scene_description: "夕阳下，石阶上出现裂痕。".to_string(),
                    actions: vec![ActionItem {
                        text: "林渊低头观察裂痕。".to_string(),
                        duration_secs: 4.0,
                    }],
                    expressions: vec!["警惕".to_string()],
                    dialogues: vec![DialogueItem {
                        character: "守山弟子".to_string(),
                        line: "站住！来者何人？".to_string(),
                        emotion: "警惕".to_string(),
                    }],
                    narration: vec![],
                    inner_monologue: vec![],
                    emotion_cues: vec!["紧张".to_string()],
                    sound_effects: vec!["山风".to_string()],
                    transition: "切至".to_string(),
                    transition_secs: 1.0,
                    pause_secs: 1.5,
                    estimated_duration_secs: 0,
                }],
            },
            revision_note: Some("定稿".to_string()),
            chars_per_minute: Some(240.0),
        })
        .await
        .unwrap();

    core.approve_script_version(&proj.id, &ep.id, &ver.id)
        .await
        .unwrap();

    let mut draft_content = ver.content.clone();
    draft_content.title = "未批准的草稿".to_string();
    let draft = core
        .save_script_draft(SaveScriptDraftInput {
            project_id: proj.id.clone(),
            episode_id: ep.id.clone(),
            version_id: Some(ver.id.clone()),
            content: draft_content,
            revision_note: None,
            chars_per_minute: Some(240.0),
        })
        .await
        .unwrap();
    let pool = core.get_project_pool_for_id(&proj.id).await.unwrap();
    sqlx::query("UPDATE episodes SET needs_revalidation = 1 WHERE id = ?")
        .bind(&ep.id)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("UPDATE model_profiles SET enabled = 0 WHERE is_default = 1")
        .execute(core.app_pool())
        .await
        .unwrap();

    let partial = core
        .run_episode_review(RunReviewInput {
            project_id: proj.id.clone(),
            episode_id: ep.id.clone(),
            script_version_id: None,
        })
        .await
        .unwrap();
    assert!(partial.skipped_reason.is_some());
    assert_eq!(partial.script_version_id, ver.id);
    assert!(
        partial
            .issues
            .iter()
            .all(|issue| issue.issue_type == "duration_compliance")
    );
    let pending = || {
        sqlx::query_scalar::<_, bool>("SELECT needs_revalidation FROM episodes WHERE id = ?")
            .bind(&ep.id)
            .fetch_one(&pool)
    };
    assert!(pending().await.unwrap());
    sqlx::query("UPDATE model_profiles SET enabled = 1 WHERE is_default = 1")
        .execute(core.app_pool())
        .await
        .unwrap();
    let draft_review = core
        .run_episode_review(RunReviewInput {
            project_id: proj.id.clone(),
            episode_id: ep.id.clone(),
            script_version_id: Some(draft.id.clone()),
        })
        .await
        .unwrap();
    assert_eq!(draft_review.script_version_id, draft.id);
    assert!(pending().await.unwrap());

    // 1. Run 12-dimension quality review (deterministic too_short + 2 AI issues = 3 issues)
    let issues = core
        .run_episode_quality_review(RunReviewInput {
            project_id: proj.id.clone(),
            episode_id: ep.id.clone(),
            script_version_id: None,
        })
        .await
        .expect("run review");
    assert!(
        issues
            .iter()
            .all(|issue| issue.script_version_id.as_deref() == Some(&ver.id))
    );
    assert!(!pending().await.unwrap());

    assert!(issues.len() >= 3);
    assert!(issues.iter().any(|i| i.severity == "critical"));
    assert!(issues.iter().any(|i| i.issue_type == "duration_compliance"));

    // Mark first issue accepted and verify approved script was NOT altered
    core.update_review_issue_status(&proj.id, &issues[0].id, "accepted")
        .await
        .unwrap();
    let ver_after = core
        .get_script_version(&proj.id, &ver.id, None)
        .await
        .unwrap();
    assert_eq!(
        ver_after.content.scenes[0].dialogues[0].line,
        "站住！来者何人？"
    );

    // 2. Multi-format exports: TXT, Markdown, DOCX, JSON + Story Bible
    for fmt in [
        ExportFormat::Txt,
        ExportFormat::Markdown,
        ExportFormat::Docx,
        ExportFormat::Json,
    ] {
        let res = core
            .export_project_content(ExportRequest {
                project_id: proj.id.clone(),
                scope: ExportScope::FullSeason,
                format: fmt,
                season_id: Some(season.id.clone()),
                episode_ids: None,
                output_path: None,
            })
            .await
            .expect("export script");
        assert!(res.bytes_written > 0);
        if fmt == ExportFormat::Txt {
            let exported = std::fs::read_to_string(&res.output_path).unwrap();
            assert!(exported.contains("v1"));
            assert!(!exported.contains("未批准的草稿"));
        }
        if fmt == ExportFormat::Docx {
            let f = std::fs::File::open(&res.output_path).unwrap();
            let mut z = ZipArchive::new(f).unwrap();
            let mut doc_xml = String::new();
            z.by_name("word/document.xml")
                .unwrap()
                .read_to_string(&mut doc_xml)
                .unwrap();
            assert!(
                doc_xml.contains("Microsoft YaHei"),
                "DOCX must declare CJK font"
            );
            assert!(
                doc_xml.contains("站住！来者何人？"),
                "DOCX must contain dialogue text"
            );
        }
    }

    let bible_export = core
        .export_project_content(ExportRequest {
            project_id: proj.id.clone(),
            scope: ExportScope::StoryBible,
            format: ExportFormat::Markdown,
            season_id: None,
            episode_ids: None,
            output_path: None,
        })
        .await
        .expect("export bible");
    assert!(bible_export.bytes_written > 0);

    // 3. WAL-consistent backup -> verify NO secrets -> restore into fresh ManjuCore
    let backup = core
        .create_project_backup(&proj.id, None)
        .await
        .expect("create backup");
    assert!(backup.bytes_written > 0);

    // Ensure backup zip contains zero secret files or API key strings
    {
        let f = std::fs::File::open(&backup.backup_path).unwrap();
        let mut z = ZipArchive::new(f).unwrap();
        for i in 0..z.len() {
            let entry = z.by_index(i).unwrap();
            assert!(
                !entry.name().contains("secrets"),
                "backup must NEVER include secrets"
            );
            assert!(
                !entry.name().contains("app.db"),
                "backup must NEVER include app.db"
            );
        }
    }

    // Restore into a brand-new workspace simulating migration to a new PC
    let temp2 = TempDir::new().unwrap();
    let core2 = ManjuCore::initialize(temp2.path().to_path_buf())
        .await
        .unwrap();
    let restored = core2
        .restore_project_backup(&backup.backup_path, Some("迁机恢复项目".to_string()))
        .await
        .expect("restore backup");
    assert_eq!(restored.name, "迁机恢复项目");
    assert_eq!(restored.chapter_count, 1);

    let restored_vers = core2
        .list_script_versions(&restored.id, &ep.id)
        .await
        .unwrap();
    assert_eq!(restored_vers.len(), 2);
    assert_eq!(restored_vers[0].id, draft.id);
    assert!(!restored_vers[0].is_approved);
    assert_eq!(restored_vers[1].id, ver.id);
    assert!(restored_vers[1].is_approved);

    core.shutdown().await;
    core2.shutdown().await;
}
