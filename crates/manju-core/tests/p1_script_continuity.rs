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

async fn spawn_ten_ep_mock_ollama() -> String {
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
                                "location": "青云山·山门（单场重写版）",
                                "time_description": "暮色降临",
                                "characters": ["林渊", "玄清长老"],
                                "scene_description": "寒风骤起，石阶裂痕泛起幽光。",
                                "actions": [{"text": "林渊按剑戒备。", "duration_secs": 12.0}],
                                "expressions": ["警觉"],
                                "dialogues": [
                                    {"character": "林渊", "line": "长老，这裂痕之下似乎封着古阵！", "emotion": "急切"}
                                ],
                                "narration": ["空气瞬间凝固。"],
                                "inner_monologue": [],
                                "emotion_cues": ["紧张"],
                                "sound_effects": ["石裂声"],
                                "transition": "急切至",
                                "transition_secs": 1.5,
                                "pause_secs": 2.0
                            }).to_string()
                        },
                        "done": true
                    })
                    .to_string()
                } else {
                    json!({
                        "message": {
                            "content": json!({
                                "title": "连续分集剧本",
                                "synopsis": "林渊推进试炼并衔接前集人物状态。",
                                "ending_hook": "古剑再次震颤，指向下一关秘境入口。",
                                "scenes": [
                                    {
                                        "scene_number": 1,
                                        "location": "青云山·试炼石阶",
                                        "time_description": "黄昏",
                                        "characters": ["林渊", "玄清长老"],
                                        "scene_description": "暮雪纷飞，林渊持残剑迈上石阶。",
                                        "actions": [
                                            {"text": "林渊驻足观察阵纹，玄清长老在侧护法。", "duration_secs": 20.0}
                                        ],
                                        "expressions": ["冷静"],
                                        "dialogues": [
                                            {"character": "林渊", "line": "玄清长老，前方灵脉波动比昨日更加剧烈了。", "emotion": "沉着"},
                                            {"character": "玄清长老", "line": "稳住剑心，不可轻举妄动，静观其变。", "emotion": "威严"}
                                        ],
                                        "narration": ["天元三年冬，青云试炼进入最凶险的关头。"],
                                        "inner_monologue": [],
                                        "emotion_cues": ["凝重"],
                                        "sound_effects": ["山风呼啸"],
                                        "transition": "切至",
                                        "transition_secs": 2.0,
                                        "pause_secs": 3.0
                                    },
                                    {
                                        "scene_number": 2,
                                        "location": "青云山·秘境碑林",
                                        "time_description": "夜",
                                        "characters": ["林渊", "玄清长老"],
                                        "scene_description": "石碑亮起微光，残剑与碑文产生强烈共鸣。",
                                        "actions": [
                                            {"text": "林渊拔剑出鞘，一道寒光划过碑面。", "duration_secs": 22.0}
                                        ],
                                        "expressions": ["震动"],
                                        "dialogues": [
                                            {"character": "玄清长老", "line": "果然是百年前的剑意印记，你且记牢此刻心境。", "emotion": "肃然"}
                                        ],
                                        "narration": ["远处主峰钟声骤响，新的风暴正在逼近。"],
                                        "inner_monologue": [],
                                        "emotion_cues": ["悬念"],
                                        "sound_effects": ["剑鸣", "钟声"],
                                        "transition": "黑屏",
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
fn test_duration_estimator_accounts_for_all_five_components_independently() {
    let mut scenes = vec![SceneItem {
        scene_number: 1,
        location: "山门".to_string(),
        time_description: "夜".to_string(),
        characters: vec!["林渊".to_string()],
        character_refs: vec![],
        scene_description: "风雪交加。".to_string(),
        actions: vec![ActionItem {
            text: "林渊拔剑挥斩三招。".to_string(),
            duration_secs: 25.0,
        }],
        expressions: vec!["冷峻".to_string()],
        dialogues: vec![DialogueItem {
            character: "林渊".to_string(),
            line: "这一剑我等了整整十年今日必斩破青云山门前的迷雾与旧怨绝不退缩一步。".to_string(),
            emotion: "坚定".to_string(),
        }],
        narration: vec![
            "雪夜之下孤剑鸣响一场跨越百年的恩怨就此揭开序幕谁也无法置身事外。".to_string(),
        ],
        inner_monologue: vec![DialogueItem {
            character: "林渊".to_string(),
            line: "绝不能在此退缩。".to_string(),
            emotion: "决绝".to_string(),
        }],
        emotion_cues: vec!["高燃".to_string()],
        sound_effects: vec!["剑鸣".to_string()],
        transition: "黑屏".to_string(),
        transition_secs: 4.0,
        pause_secs: 6.0,
        estimated_duration_secs: 0,
    }];

    let rep = estimate_script_duration(&mut scenes, Some(240.0));
    assert!(rep.dialogue_secs > 0.0, "dialogue must contribute");
    assert!(rep.narration_secs > 0.0, "narration must contribute");
    assert!(
        (rep.action_secs - 25.0).abs() < 0.01,
        "action duration must be preserved"
    );
    assert!(
        (rep.transition_secs - 4.0).abs() < 0.01,
        "transition duration must be counted"
    );
    assert!(
        (rep.pause_secs - 6.0).abs() < 0.01,
        "pause duration must be counted"
    );
    let sum = (rep.dialogue_secs
        + rep.narration_secs
        + rep.action_secs
        + rep.transition_secs
        + rep.pause_secs)
        .round() as i64;
    assert_eq!(rep.total_secs, sum);
}

#[tokio::test]
async fn test_ten_consecutive_episodes_anti_spoiler_snapshots_and_scene_isolation() {
    let base_url = spawn_ten_ep_mock_ollama().await;
    let temp = TempDir::new().unwrap();
    let core = ManjuCore::initialize(temp.path().to_path_buf())
        .await
        .unwrap();

    core.upsert_model_profile(UpsertModelProfileInput {
        id: None,
        name: "Mock 10Ep Ollama".to_string(),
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
            name: "十集连续剧本测试".to_string(),
            description: "P1-4 连续性与防剧透回归".to_string(),
            source_title: "青云问道".to_string(),
            adaptation_type: None,
            target_episode_duration: Some(120),
            fidelity_level: None,
            narrative_style: None,
            pacing: None,
        })
        .await
        .unwrap();

    // Import 10 chapters where Chapter 10 contains a major future twist
    let mut novel = String::new();
    for ch in 1..=9 {
        novel.push_str(&format!(
            "第{ch}章 试炼第{ch}关\n林渊与玄清长老推进第{ch}关试炼。\n\n"
        ));
    }
    novel.push_str("第10章 终极反转\n绝密大反转：青云宗掌门竟然才是暗影教幕后教主！\n");
    let txt_path = temp.path().join("ten_ep_novel.txt");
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

    let ppool = core.get_project_pool_for_id(&proj.id).await.unwrap();
    let plan_id = uuid::Uuid::new_v4().to_string();
    let now = chrono::Utc::now().to_rfc3339();
    sqlx::query(
        "INSERT INTO adaptation_plans (id, project_id, title, adaptation_mode, created_at, updated_at) VALUES (?, ?, '十集测试总纲', 'faithful', ?, ?)",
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
            title: "第一季（十集）".to_string(),
            synopsis: "十集连续性测试".to_string(),
            core_conflict: "试炼迷局".to_string(),
            episode_count: 10,
            climax: "终章揭秘".to_string(),
            ending_hook: "跨季悬念".to_string(),
            bridge_to_next: String::new(),
            approval_status: None,
        })
        .await
        .unwrap();

    let mut episode_ids = Vec::with_capacity(10);
    for ep_num in 1..=10 {
        let ep = core
            .upsert_episode(UpsertEpisodeOutlineInput {
                project_id: proj.id.clone(),
                season_id: season.id.clone(),
                id: None,
                episode_number: ep_num,
                title: format!("第{ep_num}集"),
                synopsis: format!("第{ep_num}集试炼剧情"),
                core_conflict: "秘境考验".to_string(),
                climax: "破局".to_string(),
                ending_hook: format!("第{ep_num}集结尾钩子"),
                next_episode_impact: format!("影响第{}集", ep_num + 1),
                estimated_duration: 120,
                status: Some("approved".to_string()),
            })
            .await
            .unwrap();
        episode_ids.push(ep.id);
    }

    // 1. Verify anti-spoiler across ALL 10 episodes + sequential continuity snapshot propagation
    let mut ep1_v1_id = String::new();
    for (idx, eid) in episode_ids.iter().enumerate() {
        let ep_num = (idx + 1) as i64;
        let ctx = build_episode_context_pack(&ppool, &proj.id, eid, 16384, None)
            .await
            .expect("context pack");
        assert_eq!(ctx.max_allowed_chapter_number, ep_num);

        if ep_num < 10 {
            assert!(
                !ctx.user_prompt.contains("绝密大反转"),
                "EP{ep_num:03} must NEVER leak Chapter 10 spoiler!"
            );
        }
        if ep_num > 1 {
            // Prior approved episode continuity snapshot should be carried into this episode's context
            assert!(
                ctx.user_prompt.contains("古剑再次震颤"),
                "EP{ep_num:03} ContextPack should carry prior episode continuity state"
            );
        }

        let ver = core
            .generate_episode_script(GenerateScriptInput {
                project_id: proj.id.clone(),
                episode_id: eid.clone(),
                user_instructions: None,
                chars_per_minute: Some(240.0),
            })
            .await
            .expect("generate script");
        assert_eq!(ver.version_number, 1);
        assert!(
            ver.duration_report.total_secs >= 60 && ver.duration_report.total_secs <= 180,
            "EP{ep_num:03} duration {}s out of 60..=180s",
            ver.duration_report.total_secs
        );

        let approved = core
            .approve_script_version(&proj.id, eid, &ver.id)
            .await
            .expect("approve");
        assert!(approved.is_approved);
        if idx == 0 {
            ep1_v1_id = ver.id;
        }
    }

    let snap_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM continuity_snapshots")
        .fetch_one(&ppool)
        .await
        .unwrap();
    assert_eq!(
        snap_count, 10,
        "all 10 approved episodes must generate continuity snapshots"
    );

    // 2. Single-scene rewrite on EP001 Scene 1 must leave Scene 2 completely untouched AND keep v1 intact
    let v1_before = core
        .get_script_version(&proj.id, &ep1_v1_id, None)
        .await
        .unwrap();
    let ep1_v2 = core
        .regenerate_single_scene(RegenerateSceneInput {
            project_id: proj.id.clone(),
            episode_id: episode_ids[0].clone(),
            base_version_id: ep1_v1_id.clone(),
            scene_number: 1,
            user_instructions: Some("加强危机感".to_string()),
        })
        .await
        .unwrap();
    assert_eq!(ep1_v2.version_number, 2);
    assert_eq!(
        ep1_v2.content.scenes[0].location,
        "青云山·山门（单场重写版）"
    );
    assert_eq!(
        ep1_v2.content.scenes[1].location, v1_before.content.scenes[1].location,
        "single-scene rewrite must NOT alter Scene 2"
    );
    assert_eq!(
        ep1_v2.content.scenes[1].dialogues[0].line,
        v1_before.content.scenes[1].dialogues[0].line
    );

    let diff = core
        .diff_script_versions(&proj.id, &ep1_v1_id, &ep1_v2.id)
        .await
        .unwrap();
    assert_eq!(diff.items[0].status, "modified");
    assert_eq!(diff.items[1].status, "unchanged");

    // Approval alone preserves the revalidation request caused by earlier episodes.
    let before_edit = core.list_episodes(&proj.id, &season.id).await.unwrap();
    assert!(before_edit[1].needs_revalidation);
    // Model a baseline in which all current versions have since been audited.
    sqlx::query("UPDATE episodes SET needs_revalidation = 0, reviewed_script_version_id = approved_script_version_id")
        .execute(&ppool).await.unwrap();

    // 3. Edit EP004 -> verify EP005..EP010 flagged needs_revalidation = true, EP001..EP003 stay false
    let ep4_vers = core
        .list_script_versions(&proj.id, &episode_ids[3])
        .await
        .unwrap();
    let mut edited = ep4_vers[0].content.clone();
    edited.synopsis = "人工修改第4集关键抉择".to_string();
    core.save_script_draft(SaveScriptDraftInput {
        project_id: proj.id.clone(),
        episode_id: episode_ids[3].clone(),
        version_id: Some(ep4_vers[0].id.clone()),
        content: edited,
        revision_note: Some("修改第4集".to_string()),
        chars_per_minute: None,
    })
    .await
    .unwrap();

    let eps_after = core.list_episodes(&proj.id, &season.id).await.unwrap();
    for (idx, ep) in eps_after.iter().enumerate() {
        let ep_num = idx + 1;
        if ep_num <= 4 {
            assert!(
                !ep.needs_revalidation,
                "EP{ep_num:03} should NOT be flagged needs_revalidation"
            );
        } else {
            assert!(
                ep.needs_revalidation,
                "EP{ep_num:03} MUST be flagged needs_revalidation after EP004 edit"
            );
        }
    }

    core.shutdown().await;
}
