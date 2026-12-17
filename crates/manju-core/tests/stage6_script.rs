use manju_core::script::{build_episode_context_pack, estimate_script_duration};
use manju_core::{
    ActionItem, CreateProjectInput, DialogueItem, GenerateScriptInput, ImportCommitRequest,
    ImportPreviewRequest, ManjuCore, ProviderType, RegenerateSceneInput, SaveScriptDraftInput,
    SceneItem, UpsertEpisodeOutlineInput, UpsertModelProfileInput, UpsertSeasonInput,
};
use serde_json::json;
use tempfile::TempDir;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio_util::sync::CancellationToken;

async fn spawn_script_mock_ollama() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().unwrap();

    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            tokio::spawn(async move {
                let mut buf = vec![0_u8; 65536];
                let n = socket.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]).to_string();

                let body = if req.contains("需要重写的原场景") {
                    json!({
                        "message": {
                            "content": json!({
                                "location": "青云山·山门（重写版）",
                                "time_description": "暮色降临",
                                "characters": ["林渊", "守山弟子"],
                                "scene_description": "狂风骤起，裂痕中渗出幽蓝灵光。",
                                "actions": [{"text": "林渊按住剑柄，眼神锐利。", "duration_secs": 4.0}],
                                "expressions": ["林渊冷静", "守山弟子惊恐"],
                                "dialogues": [
                                    {"character": "守山弟子", "line": "裂痕在扩散！快退后！", "emotion": "惊慌"},
                                    {"character": "林渊", "line": "来不及了，这下面镇压着东西。", "emotion": "沉着"}
                                ],
                                "narration": [],
                                "inner_monologue": [],
                                "emotion_cues": ["紧张急促"],
                                "sound_effects": ["石裂声", "狂风呼啸"],
                                "transition": "急切至",
                                "transition_secs": 1.0,
                                "pause_secs": 1.5
                            }).to_string()
                        },
                        "done": true
                    })
                    .to_string()
                } else {
                    json!({
                        "message": {
                            "content": json!({
                                "title": "异变起",
                                "synopsis": "林渊抵达山门并遭遇石阶异变。",
                                "ending_hook": "远处山顶突然升起一道诡异光芒。",
                                "scenes": [
                                    {
                                        "scene_number": 1,
                                        "location": "青云山·山门",
                                        "time_description": "黄昏",
                                        "characters": ["林渊", "守山弟子"],
                                        "scene_description": "夕阳下，山门前的石阶上出现一道裂痕，碎石不断滚落。",
                                        "actions": [
                                            {"text": "林渊停下脚步，缓步蹲下低头观察石阶上的裂痕。", "duration_secs": 15.0},
                                            {"text": "守山弟子握紧长枪大步上前拦住去路。", "duration_secs": 15.0}
                                        ],
                                        "expressions": ["守山弟子警惕", "林渊平静"],
                                        "dialogues": [
                                            {"character": "守山弟子", "line": "站住！来者何人？此乃青云宗山门重地，闲人免进！", "emotion": "警惕"},
                                            {"character": "林渊", "line": "我只是路过，不过你们山门下的古阵，恐怕快撑不住了。", "emotion": "平静"}
                                        ],
                                        "narration": ["青云山千年来从未出现过如此异象，而这一切才刚刚开始。"],
                                        "inner_monologue": [],
                                        "emotion_cues": ["压迫感渐强"],
                                        "sound_effects": ["山风", "石块碎裂声"],
                                        "transition": "切至",
                                        "transition_secs": 2.0,
                                        "pause_secs": 3.0
                                    },
                                    {
                                        "scene_number": 2,
                                        "location": "青云山·山门广场",
                                        "time_description": "连续",
                                        "characters": ["林渊", "守山弟子"],
                                        "scene_description": "裂痕骤然蔓延十丈，整座山门剧烈震动，钟楼开始晃动。",
                                        "actions": [
                                            {"text": "守山弟子猛然转身冲向山门警钟，林渊抬头望向主峰。", "duration_secs": 18.0}
                                        ],
                                        "expressions": ["惊骇"],
                                        "dialogues": [
                                            {"character": "守山弟子", "line": "不好！护山大阵出现破口，快敲警钟通知诸位长老！", "emotion": "焦急"}
                                        ],
                                        "narration": ["远处山顶突然迸发出一道撕裂苍穹的诡异光芒，照亮了整个青云山脉。"],
                                        "inner_monologue": [],
                                        "emotion_cues": ["悬念拉满"],
                                        "sound_effects": ["警钟长鸣", "地动山摇"],
                                        "transition": "黑屏留白",
                                        "transition_secs": 2.0,
                                        "pause_secs": 3.0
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

#[test]
fn test_duration_estimator_bounds_and_trim_candidates() {
    // 1. Too short (< 60s)
    let mut short_scenes = vec![SceneItem {
        scene_number: 1,
        location: "山门".to_string(),
        time_description: "日".to_string(),
        characters: vec!["林渊".to_string()],
        character_refs: vec![],
        scene_description: "林渊走过。".to_string(),
        actions: vec![ActionItem {
            text: "停步".to_string(),
            duration_secs: 3.0,
        }],
        expressions: vec![],
        dialogues: vec![DialogueItem {
            character: "林渊".to_string(),
            line: "你好。".to_string(),
            emotion: String::new(),
        }],
        narration: vec![],
        inner_monologue: vec![],
        emotion_cues: vec![],
        sound_effects: vec![],
        transition: "切".to_string(),
        transition_secs: 1.0,
        pause_secs: 1.0,
        estimated_duration_secs: 0,
    }];
    let short_rep = estimate_script_duration(&mut short_scenes, Some(240.0));
    assert_eq!(short_rep.status, "too_short");
    assert!(!short_rep.warnings.is_empty());

    // 2. Too long (> 180s)
    let mut long_scenes = vec![
        SceneItem {
            scene_number: 1,
            dialogues: vec![DialogueItem {
                character: "林渊".to_string(),
                line: "这是一段非常漫长的说明对白内容。".repeat(30), // 480 chars => 120s
                emotion: String::new(),
            }],
            ..short_scenes[0].clone()
        },
        SceneItem {
            scene_number: 2,
            dialogues: vec![DialogueItem {
                character: "长老".to_string(),
                line: "这是第二段冗长过渡对白内容。".repeat(25), // 350 chars => 87.5s
                emotion: String::new(),
            }],
            ..short_scenes[0].clone()
        },
    ];
    let long_rep = estimate_script_duration(&mut long_scenes, Some(240.0));
    assert_eq!(long_rep.status, "too_long");
    assert!(long_rep.total_secs > 180);
    assert!(!long_rep.trim_candidate_scenes.is_empty());
}

#[tokio::test]
async fn test_five_consecutive_episodes_anti_spoiler_versioning_and_revalidation() {
    let base_url = spawn_script_mock_ollama().await;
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
            name: "五集连续剧本测试".to_string(),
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

    // Import 10 chapters where Chapter 10 holds a future spoiler!
    let mut novel = String::new();
    for ch in 1..=9 {
        novel.push_str(&format!(
            "第{ch}章 试炼第{ch}关\n林渊在青云山第{ch}关稳步前行。\n\n"
        ));
    }
    novel.push_str("第10章 终极真相\n绝密大反转：青云宗掌门竟然才是暗影教幕后教主！\n");
    let txt_path = temp.path().join("ten_chapters.txt");
    std::fs::write(&txt_path, novel.as_bytes()).unwrap();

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

    // Create a plan + season + 5 episodes manually
    let ppool = core.get_project_pool_for_id(&proj.id).await.unwrap();
    let plan_id = uuid::Uuid::new_v4().to_string();
    let now = chrono::Utc::now().to_rfc3339();
    sqlx::query(
        "INSERT INTO adaptation_plans (id, project_id, title, adaptation_mode, created_at, updated_at) VALUES (?, ?, '测试总纲', 'faithful', ?, ?)",
    )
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
            synopsis: "五集连续测试".to_string(),
            core_conflict: "山门异变".to_string(),
            episode_count: 5,
            climax: "阵法决战".to_string(),
            ending_hook: "悬念".to_string(),
            bridge_to_next: String::new(),
            approval_status: None,
        })
        .await
        .unwrap();

    let mut episode_ids = Vec::new();
    for ep_num in 1..=5 {
        let ep = core
            .upsert_episode(UpsertEpisodeOutlineInput {
                project_id: proj.id.clone(),
                season_id: season.id.clone(),
                id: None,
                episode_number: ep_num,
                title: format!("第{ep_num}集"),
                synopsis: format!("第{ep_num}集剧情"),
                core_conflict: "冲突".to_string(),
                climax: "高潮".to_string(),
                ending_hook: format!("第{ep_num}集结尾悬念"),
                next_episode_impact: String::new(),
                estimated_duration: 120,
                status: Some("approved".to_string()),
            })
            .await
            .unwrap();
        episode_ids.push(ep.id);
    }

    // 1. Verify anti-spoiler ContextPack for Episode 1 NEVER leaks Chapter 10's secret!
    let ctx1 = build_episode_context_pack(&ppool, &proj.id, &episode_ids[0], 16384, None)
        .await
        .expect("context pack ep1");
    assert_eq!(ctx1.max_allowed_chapter_number, 1);
    assert!(
        !ctx1.user_prompt.contains("绝密大反转"),
        "ContextPack for EP001 must NEVER leak Chapter 10 spoiler!"
    );

    // 2. Generate & approve 5 consecutive episodes sequentially
    let mut first_ep_v1_id = String::new();
    for (idx, eid) in episode_ids.iter().enumerate() {
        let ver = core
            .generate_episode_script(GenerateScriptInput {
                project_id: proj.id.clone(),
                episode_id: eid.clone(),
                user_instructions: None,
                chars_per_minute: Some(240.0),
            })
            .await
            .expect("generate ep script");
        assert_eq!(ver.version_number, 1);
        assert!(ver.duration_report.total_secs >= 60 && ver.duration_report.total_secs <= 180);

        let approved = core
            .approve_script_version(&proj.id, eid, &ver.id)
            .await
            .expect("approve ep");
        assert!(approved.is_approved);
        if idx == 0 {
            first_ep_v1_id = ver.id;
        }
    }

    // 3. Regenerate EP001 and single-scene regenerate -> verify v1 is NEVER overwritten
    let ep1_v2 = core
        .generate_episode_script(GenerateScriptInput {
            project_id: proj.id.clone(),
            episode_id: episode_ids[0].clone(),
            user_instructions: Some("第二版尝试".to_string()),
            chars_per_minute: None,
        })
        .await
        .unwrap();
    assert_eq!(ep1_v2.version_number, 2);

    let ep1_v3 = core
        .regenerate_single_scene(RegenerateSceneInput {
            project_id: proj.id.clone(),
            episode_id: episode_ids[0].clone(),
            base_version_id: first_ep_v1_id.clone(),
            scene_number: 1,
            user_instructions: Some("增强紧张感".to_string()),
        })
        .await
        .unwrap();
    assert_eq!(ep1_v3.version_number, 3);
    assert_eq!(ep1_v3.content.scenes[0].location, "青云山·山门（重写版）");

    let v1_still_intact = core
        .get_script_version(&proj.id, &first_ep_v1_id, None)
        .await
        .unwrap();
    assert_eq!(v1_still_intact.content.scenes[0].location, "青云山·山门");
    assert!(v1_still_intact.is_approved);

    let diff = core
        .diff_script_versions(&proj.id, &first_ep_v1_id, &ep1_v3.id)
        .await
        .unwrap();
    assert_eq!(diff.items[0].status, "modified");

    // 4. Edit EP002 -> verify EP003, EP004, EP005 are marked needs_revalidation = true, EP001 stays false!
    // First clear EP001 revalidation by re-approving EP001 v1, then approve EP002..EP005, then edit EP002:
    let ep2_vers = core
        .list_script_versions(&proj.id, &episode_ids[1])
        .await
        .unwrap();
    let mut edited_content = ep2_vers[0].content.clone();
    edited_content.synopsis = "人工修改第二集剧情".to_string();
    core.save_script_draft(SaveScriptDraftInput {
        project_id: proj.id.clone(),
        episode_id: episode_ids[1].clone(),
        version_id: Some(ep2_vers[0].id.clone()),
        content: edited_content,
        revision_note: Some("修改第二集".to_string()),
        chars_per_minute: None,
    })
    .await
    .unwrap();

    let eps_after = core.list_episodes(&proj.id, &season.id).await.unwrap();
    assert!(
        !eps_after[0].needs_revalidation,
        "EP001 should not need revalidation"
    );
    assert!(
        eps_after[2].needs_revalidation,
        "EP003 must be flagged needs_revalidation"
    );
    assert!(
        eps_after[3].needs_revalidation,
        "EP004 must be flagged needs_revalidation"
    );
    assert!(
        eps_after[4].needs_revalidation,
        "EP005 must be flagged needs_revalidation"
    );

    core.shutdown().await;
}
