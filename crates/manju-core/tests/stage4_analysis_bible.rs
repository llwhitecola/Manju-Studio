use manju_core::{
    ApprovalStatus, CreateProjectInput, ImportCommitRequest, ImportPreviewRequest, ManjuCore,
    ProviderType, UpsertCharacterInput, UpsertModelProfileInput,
};
use serde_json::json;
use tempfile::TempDir;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio_util::sync::CancellationToken;

async fn spawn_analysis_mock_ollama(
    book_requests: tokio::sync::mpsc::UnboundedSender<String>,
) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().unwrap();

    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let book_requests = book_requests.clone();
            tokio::spawn(async move {
                let mut buf = vec![0_u8; 65536];
                let n = socket.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]).to_string();

                let body = if req.contains("全书分析报告") {
                    let _ = book_requests.send(req);
                    json!({
                        "message": {
                            "content": json!({
                                "synopsis": "少年林渊踏入青云山，揭开古老剑阵之谜。",
                                "core_theme": "逆境求道与守护信念",
                                "main_storyline": "林渊从外门弟子成长为破阵关键人物。",
                                "subplots": ["青云山门裂痕之谜"],
                                "character_arcs": ["林渊：从路人少年到剑道传人"],
                                "world_overview": "以青云宗为首的修真世界。",
                                "faction_dynamics": "青云宗与暗影教暗中对峙。",
                                "turning_points": ["山门裂痕爆发"],
                                "climax_analysis": "山顶诡异光芒现世。",
                                "ending_analysis": "留下跨季悬念。",
                                "foreshadowing_overview": ["断剑来历"]
                            }).to_string()
                        },
                        "done": true,
                        "prompt_eval_count": 300,
                        "eval_count": 150
                    })
                    .to_string()
                } else {
                    json!({
                        "message": {
                            "content": json!({
                                "summary": "林渊抵达青云山山门，发现石阶裂痕并与守山弟子相遇。",
                                "characters": [
                                    {
                                        "name": "林渊",
                                        "aliases": ["阿渊"],
                                        "identity": "流浪少年",
                                        "personality": "冷静沉着",
                                        "quote": "林渊停下脚步，低头观察裂痕。"
                                    },
                                    {
                                        "name": "守山弟子",
                                        "identity": "青云宗弟子",
                                        "personality": "警惕",
                                        "quote": "不存在的编造台词用于测试未核实标记"
                                    }
                                ],
                                "relationships": [
                                    {
                                        "source": "林渊",
                                        "target": "守山弟子",
                                        "relationship_type": "敌对",
                                        "description": "初次见面互相戒备",
                                        "quote": "守山弟子警惕地盯着林渊。"
                                    }
                                ],
                                "locations": [{"name": "青云山山门", "description": "宗门入口"}],
                                "factions": [{"name": "青云宗", "description": "名门正派"}],
                                "world_rules": [
                                    {
                                        "category": "阵法",
                                        "title": "护山大阵",
                                        "description": "裂痕蔓延会触发山门警钟",
                                        "limitations": "需灵气维持",
                                        "quote": "山门前的石阶上出现一道裂痕。"
                                    }
                                ],
                                "events": [
                                    {
                                        "title": "山门石阶裂痕异变",
                                        "description": "石阶突然出现裂痕并引起震动",
                                        "story_time": "初秋黄昏",
                                        "is_time_uncertain": false,
                                        "quote": "山门前的石阶上出现一道裂痕。"
                                    }
                                ],
                                "foreshadowing": [
                                    {
                                        "title": "山顶诡异光芒",
                                        "description": "远处山顶出现神秘光芒",
                                        "status": "open",
                                        "quote": "远处山顶出现一道诡异光芒。"
                                    }
                                ]
                            }).to_string()
                        },
                        "done": true,
                        "prompt_eval_count": 200,
                        "eval_count": 180
                    })
                    .to_string()
                };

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
async fn test_four_layer_analysis_evidence_verification_and_approved_protection() {
    let (book_requests, mut book_inbox) = tokio::sync::mpsc::unbounded_channel();
    let base_url = spawn_analysis_mock_ollama(book_requests).await;
    let temp = TempDir::new().unwrap();
    let core = ManjuCore::initialize(temp.path().to_path_buf())
        .await
        .expect("init core");

    // Configure local mock Ollama
    core.upsert_model_profile(UpsertModelProfileInput {
        id: None,
        name: "Mock Ollama".to_string(),
        provider_type: ProviderType::Ollama,
        base_url,
        api_path: None,
        model_name: "qwen2.5:14b".to_string(),
        api_key: None,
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
            name: "青云问道分析测试".to_string(),
            description: "Stage 4 验证".to_string(),
            source_title: "青云问道".to_string(),
            adaptation_type: None,
            target_episode_duration: Some(120),
            fidelity_level: None,
            narrative_style: None,
            pacing: None,
        })
        .await
        .unwrap();

    // Generate a 300k+ char novel across 6 chapters (50k chars per chapter -> tests chunking too!)
    let filler = "青云山巅云雾缭绕，山门前的石阶上出现一道裂痕。林渊停下脚步，低头观察裂痕。守山弟子警惕地盯着林渊。远处山顶出现一道诡异光芒。";
    let mut big_txt = String::with_capacity(950_000);
    for ch in 1..=6 {
        big_txt.push_str(&format!("第{ch}章 异变起\n"));
        for _ in 0..860 {
            big_txt.push_str(filler);
            big_txt.push('\n');
        }
    }
    let txt_path = temp.path().join("novel_300k_analysis.txt");
    std::fs::write(&txt_path, big_txt.as_bytes()).unwrap();

    let preview = core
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
    assert!(preview.total_characters >= 300_000);

    core.commit_novel_import(
        ImportCommitRequest {
            project_id: proj.id.clone(),
            preview_id: preview.preview_id,
            chapter_overrides: None,
        },
        CancellationToken::new(),
        |_| {},
    )
    .await
    .unwrap();

    // Enqueue persistent analysis job and run
    let job = core
        .enqueue_novel_analysis_job(&proj.id, None, false)
        .await
        .expect("enqueue");
    let finished = core.run_analysis_job(&proj.id, &job.id).await.expect("run");
    assert_eq!(finished.status, "completed");
    assert!((finished.progress - 1.0).abs() < 0.001);

    // Check Story Bible populated + evidence verification
    let chars = core.list_characters(&proj.id).await.unwrap();
    let linyuan = chars.iter().find(|c| c.name == "林渊").expect("林渊");
    assert!(linyuan.aliases.contains(&"阿渊".to_string()));

    let linyuan_ev = core
        .list_entity_evidence(&proj.id, "character", &linyuan.id)
        .await
        .unwrap();
    assert!(!linyuan_ev.is_empty());
    assert!(
        linyuan_ev.iter().any(|e| e.is_verified),
        "verbatim quote must be marked verified"
    );

    let guard = chars
        .iter()
        .find(|c| c.name == "守山弟子")
        .expect("守山弟子");
    let guard_ev = core
        .list_entity_evidence(&proj.id, "character", &guard.id)
        .await
        .unwrap();
    assert!(!guard_ev.is_empty());
    assert!(
        guard_ev.iter().all(|e| !e.is_verified),
        "fabricated quote must remain unverified (is_verified=false)"
    );

    // Approved protection test: approve & customize 林渊, then rerun chapter 1
    core.upsert_character(UpsertCharacterInput {
        project_id: proj.id.clone(),
        id: Some(linyuan.id.clone()),
        name: "林渊".to_string(),
        aliases: vec!["阿渊".to_string()],
        gender: Some("男".to_string()),
        age: Some("18".to_string()),
        identity: Some("人工确认：隐世剑尊传人".to_string()),
        description: "人工审定档案".to_string(),
        personality: "外冷内热".to_string(),
        background: String::new(),
        abilities: String::new(),
        motivation: String::new(),
        goal: String::new(),
        growth_arc: String::new(),
        appearance: String::new(),
        current_status: String::new(),
        approval_status: Some(ApprovalStatus::Approved),
    })
    .await
    .unwrap();

    let chapters = core.list_chapters(&proj.id, None).await.unwrap();
    let rerun_job = core
        .enqueue_novel_analysis_job(&proj.id, Some(vec![chapters[0].id.clone()]), true)
        .await
        .unwrap();
    core.run_analysis_job(&proj.id, &rerun_job.id)
        .await
        .unwrap();

    let chars_after = core.list_characters(&proj.id).await.unwrap();
    let linyuan_after = chars_after.iter().find(|c| c.id == linyuan.id).unwrap();
    assert_eq!(
        linyuan_after.identity.as_deref(),
        Some("人工确认：隐世剑尊传人"),
        "approved character must NOT be overwritten by AI rerun"
    );

    // Layer 3 cross-chapter merge & Layer 4 whole-book synthesis
    let _ = core.run_cross_chapter_merge(&proj.id).await.unwrap();
    let book = core
        .run_book_synthesis(&proj.id)
        .await
        .expect("book synthesis");
    assert!(!book.synopsis.is_empty());
    assert_eq!(book.analysis_version, 1);

    // Simulate stale running job recovery
    let ppool = core.get_project_pool_for_id(&proj.id).await.unwrap();
    sqlx::query(
        "UPDATE jobs SET status = 'running', lease_until = '2020-01-01T00:00:00.000Z' WHERE id = ?",
    )
    .bind(&rerun_job.id)
    .execute(&ppool)
    .await
    .unwrap();
    let recovered = core.recover_stale_jobs(&proj.id).await.unwrap();
    assert_eq!(recovered, 1);

    book_inbox.try_recv().expect("original book request");
    let pool = core.get_project_pool_for_id(&proj.id).await.unwrap();
    sqlx::query("UPDATE chapter_summaries SET summary = 'OLD_DOCUMENT_MARKER'")
        .execute(&pool)
        .await
        .unwrap();
    let v2 = temp.path().join("revised.txt");
    std::fs::write(&v2, "第一章 新版开场\n新版的唯一章节内容。").unwrap();
    let preview = core
        .preview_novel_import(
            ImportPreviewRequest {
                project_id: proj.id.clone(),
                file_path: v2.to_string_lossy().into_owned(),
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
            preview_id: preview.preview_id,
            chapter_overrides: None,
        },
        CancellationToken::new(),
        |_| {},
    )
    .await
    .unwrap();
    assert!(
        core.get_latest_book_analysis(&proj.id)
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        core.run_book_synthesis(&proj.id)
            .await
            .unwrap_err()
            .to_string()
            .contains("当前原著版本")
    );
    assert!(book_inbox.try_recv().is_err());
    let new_job = core
        .enqueue_novel_analysis_job(&proj.id, None, false)
        .await
        .unwrap();
    core.run_analysis_job(&proj.id, &new_job.id).await.unwrap();
    core.run_book_synthesis(&proj.id).await.unwrap();
    let new_request = book_inbox.try_recv().unwrap();
    assert!(new_request.contains("新版开场"));
    assert!(!new_request.contains("OLD_DOCUMENT_MARKER"));

    core.shutdown().await;
}
