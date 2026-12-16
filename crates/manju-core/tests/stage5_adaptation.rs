use manju_core::{
    ApprovalStatus, CreateProjectInput, GenerateAdaptationPlanInput, GenerateEpisodesInput,
    ImportCommitRequest, ImportPreviewRequest, ManjuCore, ProviderType, UpdateAdaptationPlanInput,
    UpsertEpisodeOutlineInput, UpsertModelProfileInput,
};
use serde_json::json;
use tempfile::TempDir;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio_util::sync::CancellationToken;

async fn spawn_adaptation_mock_ollama() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().unwrap();

    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            tokio::spawn(async move {
                let mut buf = vec![0_u8; 65536];
                let n = socket.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]).to_string();

                let body = if req.contains("分集大纲") {
                    json!({
                        "message": {
                            "content": json!({
                                "episodes": [
                                    {
                                        "episode_number": 1,
                                        "title": "山门异变",
                                        "synopsis": "林渊抵达青云山门，石阶突发裂痕。",
                                        "core_conflict": "守山弟子拦截与裂痕危机同时爆发",
                                        "climax": "整座山门剧烈震动",
                                        "ending_hook": "远处山顶出现诡异光芒",
                                        "next_episode_impact": "引出长老下山追查",
                                        "estimated_duration": 120,
                                        "beats": [
                                            {"beat_type": "opening", "description": "林渊抵达山门发现裂痕", "source_chapter_number": 1},
                                            {"beat_type": "climax", "description": "山门震动警钟敲响", "source_chapter_number": 1}
                                        ]
                                    },
                                    {
                                        "episode_number": 2,
                                        "title": "断剑惊雷",
                                        "synopsis": "林渊拔剑稳住阵眼，引起长老注意。",
                                        "core_conflict": "身份暴露风险与救人抉择",
                                        "climax": "古剑共鸣镇压裂痕",
                                        "ending_hook": "长老认出断剑来历",
                                        "next_episode_impact": "林渊被带入内门审问",
                                        "estimated_duration": 135,
                                        "beats": [
                                            {"beat_type": "turn", "description": "林渊出手拔剑", "source_chapter_number": 2}
                                        ]
                                    }
                                ]
                            }).to_string()
                        },
                        "done": true
                    })
                    .to_string()
                } else {
                    json!({
                        "message": {
                            "content": json!({
                                "title": "青云问道·漫剧改编总纲",
                                "summary": "以快节奏双线推进林渊破阵成长之路。",
                                "theme": "逆境破局",
                                "main_conflict": "林渊身世之谜与青云山古阵异变",
                                "protagonist_goal": "查明断剑真相并守住山门",
                                "main_antagonist": "暗影教幕后黑手",
                                "main_storyline": "山门异变→内门试炼→破阵真相",
                                "subplot_plan": "守山弟子由敌转友",
                                "turning_points": ["山门裂痕爆发", "断剑共鸣"],
                                "climax_design": "护山大阵彻底失控前夕林渊挺身而出",
                                "ending_plan": "第一季留暗影教首领现身悬念",
                                "changes": [
                                    {
                                        "change_type": "keep",
                                        "description": "完整保留第一章山门石阶裂痕与守山弟子对峙",
                                        "rationale": "开篇视觉冲击力强，适合漫剧前30秒留存",
                                        "source_chapters": [1]
                                    },
                                    {
                                        "change_type": "merge",
                                        "description": "合并第二章长老回忆段落至对白台词",
                                        "rationale": "适配120秒快节奏短集时长",
                                        "source_chapters": [2]
                                    }
                                ],
                                "seasons": [
                                    {
                                        "season_number": 1,
                                        "title": "第一季：青云异变",
                                        "synopsis": "林渊初入青云山并卷入护山大阵危机。",
                                        "core_conflict": "外来少年与宗门秘密的碰撞",
                                        "episode_count": 12,
                                        "climax": "护山大阵决战",
                                        "ending_hook": "幕后黑手现身",
                                        "bridge_to_next": "开启第二季宗门大比"
                                    }
                                ]
                            }).to_string()
                        },
                        "done": true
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
async fn test_adaptation_plan_revisions_seasons_and_episode_outlines() {
    let base_url = spawn_adaptation_mock_ollama().await;
    let temp = TempDir::new().unwrap();
    let core = ManjuCore::initialize(temp.path().to_path_buf())
        .await
        .unwrap();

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
        temperature: 0.3,
        timeout_secs: 30,
        max_concurrency: 2,
        is_default: true,
        enabled: true,
    })
    .await
    .unwrap();

    let proj = core
        .create_project(CreateProjectInput {
            name: "改编引擎测试".to_string(),
            description: String::new(),
            source_title: "青云问道".to_string(),
            adaptation_type: None,
            target_episode_duration: Some(120),
            fidelity_level: None,
            narrative_style: None,
            pacing: None,
        })
        .await
        .unwrap();

    let txt_path = temp.path().join("src.txt");
    std::fs::write(
        &txt_path,
        "第一章 山门异变\n石阶裂痕蔓延。\n\n第二章 断剑惊雷\n林渊拔出断剑。\n",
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

    let old_ids: Vec<_> = core
        .list_chapters(&proj.id, None)
        .await
        .unwrap()
        .into_iter()
        .map(|c| c.id)
        .collect();
    std::fs::write(
        &txt_path,
        "第一章 重修山门\n新版一。\n\n第二章 改写断剑\n新版二。\n",
    )
    .unwrap();
    let preview = core
        .preview_novel_import(
            ImportPreviewRequest {
                project_id: proj.id.clone(),
                file_path: txt_path.to_string_lossy().into_owned(),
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
    let current_ids: std::collections::HashSet<_> = core
        .list_chapters(&proj.id, None)
        .await
        .unwrap()
        .into_iter()
        .map(|c| c.id)
        .collect();
    assert!(old_ids.iter().all(|id| !current_ids.contains(id)));
    // 1. Generate v1 plan
    let plan_v1 = core
        .generate_adaptation_plan(GenerateAdaptationPlanInput {
            project_id: proj.id.clone(),
            adaptation_mode: "faithful".to_string(),
            target_episode_count: 12,
            target_episode_duration: 120,
            pacing: Some("中快节奏".to_string()),
            subplot_ratio: Some("80%主线/20%支线".to_string()),
            user_instructions: None,
        })
        .await
        .expect("generate v1");

    assert_eq!(plan_v1.revision, 1);
    assert_eq!(plan_v1.changes.len(), 2);
    assert!(
        !plan_v1.changes[0].source_chapter_ids.is_empty()
            && plan_v1
                .changes
                .iter()
                .flat_map(|c| &c.source_chapter_ids)
                .all(|id| current_ids.contains(id)),
        "adaptation changes must link to real source chapter IDs"
    );

    // Approve v1
    let approved_v1 = core
        .update_adaptation_plan(UpdateAdaptationPlanInput {
            project_id: proj.id.clone(),
            id: plan_v1.id.clone(),
            title: "青云问道·已确认总纲 v1".to_string(),
            summary: plan_v1.summary.clone(),
            theme: plan_v1.theme.clone(),
            main_conflict: plan_v1.main_conflict.clone(),
            protagonist_goal: plan_v1.protagonist_goal.clone(),
            main_antagonist: plan_v1.main_antagonist.clone(),
            main_storyline: plan_v1.main_storyline.clone(),
            subplot_plan: plan_v1.subplot_plan.clone(),
            climax_design: plan_v1.climax_design.clone(),
            ending_plan: plan_v1.ending_plan.clone(),
            approval_status: Some(ApprovalStatus::Approved),
        })
        .await
        .unwrap();
    assert_eq!(approved_v1.approval_status, ApprovalStatus::Approved);

    // 2. Regenerate creates v2 without overwriting approved v1
    let plan_v2 = core
        .generate_adaptation_plan(GenerateAdaptationPlanInput {
            project_id: proj.id.clone(),
            adaptation_mode: "balanced".to_string(),
            target_episode_count: 10,
            target_episode_duration: 120,
            pacing: None,
            subplot_ratio: None,
            user_instructions: None,
        })
        .await
        .expect("generate v2");
    assert_eq!(plan_v2.revision, 2);

    let all_plans = core.list_adaptation_plans(&proj.id).await.unwrap();
    assert_eq!(all_plans.len(), 2);
    assert_eq!(all_plans[1].title, "青云问道·已确认总纲 v1");

    // 3. Seasons & Episode Outlines
    let seasons = core
        .list_seasons(&proj.id, Some(&plan_v1.id))
        .await
        .unwrap();
    assert_eq!(seasons.len(), 1);

    let episodes = core
        .generate_episode_outlines(GenerateEpisodesInput {
            project_id: proj.id.clone(),
            season_id: seasons[0].id.clone(),
            episode_count: 2,
            target_episode_duration: 120,
            user_instructions: None,
        })
        .await
        .expect("generate episodes");

    assert_eq!(episodes.len(), 2);
    assert_eq!(episodes[0].beats.len(), 2);
    assert!(
        episodes[0].beats[0]
            .source_chapter_id
            .as_ref()
            .is_some_and(|id| current_ids.contains(id))
    );

    // Edit & reorder episodes
    core.upsert_episode(UpsertEpisodeOutlineInput {
        project_id: proj.id.clone(),
        season_id: seasons[0].id.clone(),
        id: Some(episodes[0].id.clone()),
        episode_number: 1,
        title: "山门异变（人工精修）".to_string(),
        synopsis: episodes[0].synopsis.clone(),
        core_conflict: episodes[0].core_conflict.clone(),
        climax: episodes[0].climax.clone(),
        ending_hook: episodes[0].ending_hook.clone(),
        next_episode_impact: episodes[0].next_episode_impact.clone(),
        estimated_duration: 125,
        status: Some("approved".to_string()),
    })
    .await
    .unwrap();

    let reordered = core
        .reorder_episodes(
            &proj.id,
            &seasons[0].id,
            &[episodes[1].id.clone(), episodes[0].id.clone()],
        )
        .await
        .unwrap();
    assert_eq!(reordered[0].title, "断剑惊雷");
    assert_eq!(reordered[1].title, "山门异变（人工精修）");

    core.shutdown().await;
}
