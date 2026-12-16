use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use manju_core::{
    ApprovalStatus, CreateProjectInput, ImportCommitRequest, ImportPreviewRequest, ManjuCore,
    ProviderType, UpsertModelProfileInput,
};
use serde_json::json;
use tempfile::TempDir;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio_util::sync::CancellationToken;

/// First call returns initial extraction; second call returns conflicting descriptions
/// to verify approved Story Bible entities are NEVER overwritten by AI rerun.
async fn spawn_conflicting_rerun_ollama() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().unwrap();
    let counter = Arc::new(AtomicUsize::new(0));

    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let cnt = counter.clone();
            tokio::spawn(async move {
                let mut buf = vec![0_u8; 65536];
                let _ = socket.read(&mut buf).await.unwrap_or(0);
                let call_idx = cnt.fetch_add(1, Ordering::SeqCst);

                let content_json = if call_idx == 0 {
                    json!({
                        "summary": "首轮分析摘要",
                        "characters": [
                            { "name": "林渊", "identity": "青云宗弟子", "current_status": "存活", "quote": "林渊步入青云山门。" },
                            { "name": "玄清长老", "identity": "执法长老", "current_status": "存活", "quote": "玄清长老负手而立。" }
                        ],
                        "relationships": [
                            { "source": "玄清长老", "target": "林渊", "relationship_type": "师徒", "description": "收为关门弟子", "quote": "玄清长老负手而立。" }
                        ],
                        "factions": [
                            { "name": "青云宗", "description": "百年剑宗" }
                        ],
                        "world_rules": [
                            { "category": "修炼", "title": "剑心规则", "description": "须以剑心引灵", "limitations": "不可逆脉", "quote": "林渊步入青云山门。" }
                        ],
                        "events": [
                            { "title": "寒山拜师", "description": "雪夜拜师", "story_time": "天元三年冬", "is_time_uncertain": false, "quote": "林渊步入青云山门。" }
                        ],
                        "foreshadowing": [
                            { "title": "断剑之谜", "description": "残剑暗藏剑灵", "status": "open", "quote": "玄清长老负手而立。" }
                        ]
                    })
                } else {
                    json!({
                        "summary": "重跑冲突分析摘要",
                        "characters": [
                            { "name": "林渊", "identity": "AI企图覆盖的身份", "current_status": "AI企图覆盖的状态", "quote": "林渊步入青云山门。" },
                            { "name": "玄清长老", "identity": "执法长老", "current_status": "存活", "quote": "玄清长老负手而立。" }
                        ],
                        "relationships": [
                            { "source": "玄清长老", "target": "林渊", "relationship_type": "敌对", "description": "AI企图覆盖关系", "quote": "玄清长老负手而立。" }
                        ],
                        "factions": [
                            { "name": "青云宗", "description": "AI企图覆盖势力描述" }
                        ],
                        "world_rules": [
                            { "category": "修炼", "title": "剑心规则", "description": "AI企图覆盖世界观", "limitations": "无限制", "quote": "林渊步入青云山门。" }
                        ],
                        "events": [
                            { "title": "寒山拜师", "description": "AI企图覆盖时间线", "story_time": "天元十年夏", "is_time_uncertain": false, "quote": "林渊步入青云山门。" }
                        ],
                        "foreshadowing": [
                            { "title": "断剑之谜", "description": "AI企图覆盖伏笔", "status": "resolved", "quote": "玄清长老负手而立。" }
                        ]
                    })
                };

                let body = json!({
                    "message": { "content": content_json.to_string() },
                    "done": true,
                    "prompt_eval_count": 100,
                    "eval_count": 100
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
async fn test_approved_story_bible_protection_conflict_tracking_and_restrict_fk() {
    let base_url = spawn_conflicting_rerun_ollama().await;
    let temp = TempDir::new().unwrap();
    let core = ManjuCore::initialize(temp.path().to_path_buf())
        .await
        .expect("init");

    core.upsert_model_profile(UpsertModelProfileInput {
        id: None,
        name: "Mock Bible Ollama".to_string(),
        provider_type: ProviderType::Ollama,
        base_url,
        api_path: None,
        model_name: "qwen2.5:14b".to_string(),
        api_key: None,
        clear_api_key: false,
        context_length: 16384,
        max_output_tokens: 2048,
        temperature: 0.1,
        timeout_secs: 30,
        max_concurrency: 1,
        is_default: true,
        enabled: true,
    })
    .await
    .unwrap();

    let proj = core
        .create_project(CreateProjectInput {
            name: "圣经保护专项测试".to_string(),
            description: String::new(),
            source_title: "圣经保护".to_string(),
            adaptation_type: None,
            target_episode_duration: Some(120),
            fidelity_level: None,
            narrative_style: None,
            pacing: None,
        })
        .await
        .unwrap();

    let txt_path = temp.path().join("bible_protect.txt");
    std::fs::write(
        &txt_path,
        "第一章 山门初遇\n林渊步入青云山门。\n玄清长老负手而立。\n",
    )
    .unwrap();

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

    // First run
    let job1 = core
        .enqueue_novel_analysis_job(&proj.id, None, false)
        .await
        .unwrap();
    core.run_analysis_job(&proj.id, &job1.id).await.unwrap();

    // Approve ALL 6 Story Bible entity types
    let chars = core.list_characters(&proj.id).await.unwrap();
    let linyuan = chars.iter().find(|c| c.name == "林渊").unwrap();
    let rels = core.list_relationships(&proj.id).await.unwrap();
    let factions = core.list_factions(&proj.id).await.unwrap();
    let rules = core.list_world_rules(&proj.id).await.unwrap();
    let events = core.list_timeline_events(&proj.id).await.unwrap();
    let foreshadows = core.list_foreshadowing(&proj.id).await.unwrap();

    core.set_bible_entity_approval(&proj.id, "character", &linyuan.id, ApprovalStatus::Approved)
        .await
        .unwrap();
    core.set_bible_entity_approval(
        &proj.id,
        "relationship",
        &rels[0].id,
        ApprovalStatus::Approved,
    )
    .await
    .unwrap();
    core.set_bible_entity_approval(
        &proj.id,
        "faction",
        &factions[0].id,
        ApprovalStatus::Approved,
    )
    .await
    .unwrap();
    core.set_bible_entity_approval(
        &proj.id,
        "world_rule",
        &rules[0].id,
        ApprovalStatus::Approved,
    )
    .await
    .unwrap();
    core.set_bible_entity_approval(
        &proj.id,
        "timeline_event",
        &events[0].id,
        ApprovalStatus::Approved,
    )
    .await
    .unwrap();
    core.set_bible_entity_approval(
        &proj.id,
        "foreshadowing",
        &foreshadows[0].id,
        ApprovalStatus::Approved,
    )
    .await
    .unwrap();

    let ev_before = core
        .list_entity_evidence(&proj.id, "character", &linyuan.id)
        .await
        .unwrap();
    assert_eq!(ev_before.len(), 1);

    // Force rerun analysis with conflicting AI output
    let job2 = core
        .enqueue_novel_analysis_job(&proj.id, None, true)
        .await
        .unwrap();
    core.run_analysis_job(&proj.id, &job2.id).await.unwrap();

    // Verify ZERO approved records were overwritten or duplicated!
    let chars_after = core.list_characters(&proj.id).await.unwrap();
    let linyuan_after = chars_after.iter().find(|c| c.id == linyuan.id).unwrap();
    assert_eq!(linyuan_after.identity.as_deref(), Some("青云宗弟子"));
    assert_eq!(linyuan_after.approval_status, ApprovalStatus::Approved);

    let rels_after = core.list_relationships(&proj.id).await.unwrap();
    assert_eq!(rels_after.len(), 1);
    assert_eq!(rels_after[0].relationship_type, "师徒");

    let factions_after = core.list_factions(&proj.id).await.unwrap();
    assert_eq!(factions_after.len(), 1);
    assert_eq!(factions_after[0].description, "百年剑宗");

    let rules_after = core.list_world_rules(&proj.id).await.unwrap();
    assert_eq!(rules_after.len(), 1);
    assert_eq!(rules_after[0].description, "须以剑心引灵");

    let events_after = core.list_timeline_events(&proj.id).await.unwrap();
    assert_eq!(events_after.len(), 1);
    assert_eq!(events_after[0].description, "雪夜拜师");
    assert_eq!(events_after[0].story_time.as_deref(), Some("天元三年冬"));

    let fs_after = core.list_foreshadowing(&proj.id).await.unwrap();
    assert_eq!(fs_after.len(), 1);
    assert_eq!(fs_after[0].description, "残剑暗藏剑灵");
    assert_eq!(fs_after[0].status, "open");

    // Verify conflict suggestions were recorded in entity_revisions for ALL 6 entity types!
    let pool = core.get_project_pool_for_id(&proj.id).await.unwrap();
    for etype in [
        "character",
        "relationship",
        "faction",
        "world_rule",
        "timeline_event",
        "foreshadowing",
    ] {
        let count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM entity_revisions WHERE entity_type = ? AND approval_status = 'conflict'",
        )
        .bind(etype)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert!(
            count >= 1,
            "expected conflict suggestion in entity_revisions for {etype}"
        );
    }

    // Verify original evidence link was preserved and not duplicated
    let ev_after = core
        .list_entity_evidence(&proj.id, "character", &linyuan.id)
        .await
        .unwrap();
    assert_eq!(ev_after.len(), 1);
    assert_eq!(ev_after[0].id, ev_before[0].id);

    let relationship = &rels_after[0];
    let other = chars_after.iter().find(|c| c.name == "玄清长老").unwrap();
    let relationship_evidence = core
        .list_entity_evidence(&proj.id, "relationship", &relationship.id)
        .await
        .unwrap();
    assert!(!relationship_evidence.is_empty());
    sqlx::query(
        "INSERT INTO character_aliases (id, character_id, alias, created_at, updated_at)
         VALUES (?, ?, ?, '2026-01-01', '2026-01-01')",
    )
    .bind(uuid::Uuid::new_v4().to_string())
    .bind(&linyuan.id)
    .bind(&other.name)
    .execute(&pool)
    .await
    .unwrap();
    assert_eq!(core.run_cross_chapter_merge(&proj.id).await.unwrap(), 0);
    let after_merge = core.list_relationships(&proj.id).await.unwrap();
    assert_eq!(after_merge.len(), 1);
    assert_eq!(
        after_merge[0].source_character_id,
        relationship.source_character_id
    );
    assert_eq!(
        after_merge[0].target_character_id,
        relationship.target_character_id
    );
    let merge_evidence = core
        .list_entity_evidence(&proj.id, "relationship", &relationship.id)
        .await
        .unwrap();
    assert_eq!(merge_evidence.len(), relationship_evidence.len());
    assert_eq!(merge_evidence[0].id, relationship_evidence[0].id);
    assert!(
        core.list_characters(&proj.id)
            .await
            .unwrap()
            .iter()
            .any(|c| c.id == other.id && c.approval_status == ApprovalStatus::Conflict,)
    );

    // Verify ON DELETE RESTRICT blocks deleting a source_segment referenced by evidence_links
    let referenced_seg_id = &ev_after[0].segment_id;
    let del_res = sqlx::query("DELETE FROM source_segments WHERE id = ?")
        .bind(referenced_seg_id)
        .execute(&pool)
        .await;
    assert!(
        del_res.is_err(),
        "SQLite ON DELETE RESTRICT must block deleting a referenced source_segment"
    );

    core.shutdown().await;
}
