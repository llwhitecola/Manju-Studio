use manju_core::{
    ApprovalStatus, CreateProjectInput, ImportCommitRequest, ImportPreviewRequest, ManjuCore,
    ProviderType, UpsertCharacterInput, UpsertModelProfileInput,
};
use serde_json::json;
use tempfile::TempDir;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio_util::sync::CancellationToken;

async fn spawn_corpus_mock_ollama() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().unwrap();

    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            tokio::spawn(async move {
                let mut buf = vec![0_u8; 65536];
                let n = socket.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]).to_string();

                let content_json = if req.contains("第一章") {
                    json!({
                        "summary": "林渊初入青云宗，与沈寒发生冲突。",
                        "characters": [
                            {
                                "name": "林渊",
                                "aliases": ["阿渊"],
                                "identity": "外门弟子",
                                "personality": "冷静隐忍",
                                "current_status": "存活",
                                "quote": "林渊背负玄铁残剑立于青云山门前。"
                            },
                            {
                                "name": "沈寒",
                                "aliases": [],
                                "identity": "内门大师兄",
                                "personality": "高傲冷峻",
                                "current_status": "存活",
                                "quote": "沈寒拔剑拦路，冷声喝退外门少年。"
                            }
                        ],
                        "relationships": [
                            {
                                "source": "林渊",
                                "target": "沈寒",
                                "relationship_type": "敌对",
                                "description": "山门试炼发生冲突",
                                "quote": "沈寒拔剑拦路，冷声喝退外门少年。"
                            }
                        ],
                        "world_rules": [
                            {
                                "category": "修炼体系",
                                "title": "灵脉禁制",
                                "description": "凡未结剑心者不得踏入剑冢",
                                "limitations": "违者灵力反噬",
                                "quote": "青云祖训：未结剑心者不得踏入剑冢半步。"
                            }
                        ],
                        "events": [
                            {
                                "title": "山门冲突",
                                "description": "林渊与沈寒首次交锋",
                                "story_time": "天元三年春",
                                "is_time_uncertain": false,
                                "quote": "沈寒拔剑拦路，冷声喝退外门少年。"
                            }
                        ],
                        "foreshadowing": [
                            {
                                "title": "断剑剑灵异动",
                                "description": "残剑发出微鸣",
                                "status": "open",
                                "quote": "这是模型臆造的句子，原著中并不存在。"
                            }
                        ]
                    })
                } else {
                    json!({
                        "summary": "林渊在剑冢险象环生，一度失踪后晋升剑阁传人，并与沈寒化敌为友。",
                        "characters": [
                            {
                                "name": "林渊",
                                "aliases": ["剑阁少主"],
                                "identity": "剑阁传人",
                                "personality": "冷静隐忍",
                                "current_status": "失踪后重伤归来",
                                "quote": "三日后林渊自剑冢深处归来，已承剑阁传人之位。"
                            },
                            {
                                "name": "阿渊",
                                "aliases": [],
                                "identity": "外门弟子",
                                "personality": "坚毅",
                                "current_status": "存活",
                                "quote": "阿渊在暗巷中留下一道剑痕。"
                            }
                        ],
                        "relationships": [
                            {
                                "source": "林渊",
                                "target": "沈寒",
                                "relationship_type": "合作",
                                "description": "共同抵御剑冢异兽",
                                "quote": "林渊与沈寒并肩迎敌，化解旧怨。"
                            }
                        ],
                        "world_rules": [],
                        "events": [
                            {
                                "title": "剑冢异动（时间不详）",
                                "description": "古老碑文骤然亮起",
                                "story_time": "",
                                "is_time_uncertain": true,
                                "quote": "碑文在不知何时的尘封中骤然亮起。"
                            }
                        ],
                        "foreshadowing": []
                    })
                };

                let body = json!({
                    "message": { "content": content_json.to_string() },
                    "done": true,
                    "prompt_eval_count": 150,
                    "eval_count": 120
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
async fn test_analysis_accuracy_disambiguation_homonyms_history_and_evidence() {
    let base_url = spawn_corpus_mock_ollama().await;
    let temp = TempDir::new().unwrap();
    let core = ManjuCore::initialize(temp.path().to_path_buf())
        .await
        .expect("init");

    core.upsert_model_profile(UpsertModelProfileInput {
        id: None,
        name: "Mock Corpus Ollama".to_string(),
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
        max_concurrency: 2,
        is_default: true,
        enabled: true,
    })
    .await
    .unwrap();

    let proj = core
        .create_project(CreateProjectInput {
            name: "AI分析准确性语料".to_string(),
            description: "固定标注语料回归测试".to_string(),
            source_title: "青云问道测试语料".to_string(),
            adaptation_type: None,
            target_episode_duration: Some(120),
            fidelity_level: None,
            narrative_style: None,
            pacing: None,
        })
        .await
        .unwrap();

    let corpus = "\
第一章 寒山立雪\n\
林渊背负玄铁残剑立于青云山门前。\n\
青云祖训：未结剑心者不得踏入剑冢半步。\n\
沈寒拔剑拦路，冷声喝退外门少年。\n\
\n\
第二章 剑冢试炼\n\
碑文在不知何时的尘封中骤然亮起。\n\
阿渊在暗巷中留下一道剑痕。\n\
林渊与沈寒并肩迎敌，化解旧怨。\n\
三日后林渊自剑冢深处归来，已承剑阁传人之位。\n";

    let txt_path = temp.path().join("ground_truth_corpus.txt");
    std::fs::write(&txt_path, corpus.as_bytes()).unwrap();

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

    // Run 2-chapter analysis
    let job = core
        .enqueue_novel_analysis_job(&proj.id, None, false)
        .await
        .unwrap();
    let res = core.run_analysis_job(&proj.id, &job.id).await.unwrap();
    assert_eq!(res.status, "completed");

    // 1. Add two distinct homonyms (same name "王五", conflicting non-empty identities)
    core.upsert_character(UpsertCharacterInput {
        project_id: proj.id.clone(),
        id: None,
        name: "王五".to_string(),
        aliases: vec![],
        gender: Some("男".to_string()),
        age: Some("45".to_string()),
        identity: Some("青云宗外门执事".to_string()),
        description: "掌管山门名册".to_string(),
        personality: String::new(),
        background: String::new(),
        abilities: String::new(),
        motivation: String::new(),
        goal: String::new(),
        growth_arc: String::new(),
        appearance: String::new(),
        current_status: "存活".to_string(),
        approval_status: Some(ApprovalStatus::Pending),
    })
    .await
    .unwrap();
    core.upsert_character(UpsertCharacterInput {
        project_id: proj.id.clone(),
        id: None,
        name: "王五".to_string(),
        aliases: vec![],
        gender: Some("男".to_string()),
        age: Some("30".to_string()),
        identity: Some("北境铁匠铺老板".to_string()),
        description: "打造凡铁兵器".to_string(),
        personality: String::new(),
        background: String::new(),
        abilities: String::new(),
        motivation: String::new(),
        goal: String::new(),
        growth_arc: String::new(),
        appearance: String::new(),
        current_status: "存活".to_string(),
        approval_status: Some(ApprovalStatus::Pending),
    })
    .await
    .unwrap();

    // 2. Run cross-chapter merge:
    //    - "阿渊" (alias of "林渊") MUST merge into "林渊"
    //    - Two distinct "王五" with conflicting identities MUST NOT be merged!
    let merged = core.run_cross_chapter_merge(&proj.id).await.unwrap();
    assert_eq!(
        merged, 1,
        "only alias character 阿渊 should merge into 林渊"
    );

    let chars = core.list_characters(&proj.id).await.unwrap();
    assert!(
        !chars.iter().any(|c| c.name == "阿渊"),
        "alias duplicate 阿渊 must be merged into 林渊"
    );
    let wang_wu_count = chars.iter().filter(|c| c.name == "王五").count();
    assert_eq!(
        wang_wu_count, 2,
        "homonyms with different identities must NOT be falsely merged"
    );

    // 3. Verify character identity & status evolution history was recorded in entity_revisions
    let linyuan = chars.iter().find(|c| c.name == "林渊").unwrap();
    assert_eq!(linyuan.identity.as_deref(), Some("剑阁传人"));
    assert_eq!(linyuan.current_status, "失踪后重伤归来");

    let pool = core.get_project_pool_for_id(&proj.id).await.unwrap();
    let rev_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM entity_revisions WHERE entity_type = 'character' AND entity_id = ?",
    )
    .bind(&linyuan.id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(
        rev_count >= 1,
        "character identity/status evolution must preserve prior state in entity_revisions"
    );

    // 4. Verify relationship evolution: ch1 敌对 + ch2 合作 both preserved with valid_from_chapter
    let rels = core.list_relationships(&proj.id).await.unwrap();
    assert!(
        rels.iter()
            .any(|r| r.relationship_type == "敌对" && r.valid_from_chapter == Some(1))
    );
    assert!(
        rels.iter()
            .any(|r| r.relationship_type == "合作" && r.valid_from_chapter == Some(2))
    );

    // 5. Verify verbatim evidence vs fabricated quote
    let linyuan_ev = core
        .list_entity_evidence(&proj.id, "character", &linyuan.id)
        .await
        .unwrap();
    assert!(
        linyuan_ev.iter().all(|e| e.is_verified),
        "all verbatim quotes for 林渊 (including redirected 阿渊 evidence) must be verified"
    );
    assert!(
        linyuan_ev.len() >= 2,
        "redirected evidence from merged alias 阿渊 must be preserved on 林渊"
    );

    let fs_list = core.list_foreshadowing(&proj.id).await.unwrap();
    assert_eq!(fs_list.len(), 1);
    let fs_ev = core
        .list_entity_evidence(&proj.id, "foreshadowing", &fs_list[0].id)
        .await
        .unwrap();
    assert_eq!(fs_ev.len(), 1);
    assert!(
        !fs_ev[0].is_verified,
        "fabricated quote must be marked is_verified = false"
    );

    // 6. Verify timeline ordering & uncertain time flag
    let timeline = core.list_timeline_events(&proj.id).await.unwrap();
    assert_eq!(timeline.len(), 2);
    assert!(timeline[0].narrative_order < timeline[1].narrative_order);
    assert!(!timeline[0].is_time_uncertain);
    assert!(
        timeline[1].is_time_uncertain && timeline[1].story_time.is_none(),
        "uncertain story time must preserve is_time_uncertain = true"
    );

    core.shutdown().await;
}
