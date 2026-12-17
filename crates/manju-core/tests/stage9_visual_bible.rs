use std::io::Read;

use manju_core::{
    BodyDetails, ColorSwatch, CreateProjectInput, EyeFeatures, FacialFeatures, HairFeatures,
    ImportCharacterVisualAssetInput, ManjuCore, OtherVisualTraits, UpdateCharacterVisualAssetInput,
    UpsertCharacterInput, UpsertCharacterVisualLookInput, UpsertCharacterVisualProfileInput,
    VisualColorPalette, VisualExportRequest,
};
use tempfile::TempDir;

/// Minimal valid 2x3 PNG binary (IHDR + empty IDAT + IEND) for real magic-byte & dimension testing.
fn make_minimal_png(width: u32, height: u32) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(b"\x89PNG\r\n\x1a\n");
    out.extend_from_slice(&13u32.to_be_bytes());
    out.extend_from_slice(b"IHDR");
    out.extend_from_slice(&width.to_be_bytes());
    out.extend_from_slice(&height.to_be_bytes());
    out.extend_from_slice(&[8, 2, 0, 0, 0]);
    out.extend_from_slice(&[0, 0, 0, 0]); // CRC placeholder (magic + IHDR dimensions are verified)
    out.extend_from_slice(&0u32.to_be_bytes());
    out.extend_from_slice(b"IEND");
    out.extend_from_slice(&[0xAE, 0x42, 0x60, 0x82]);
    out
}

#[tokio::test]
async fn test_stage9_visual_bible_profiles_looks_assets_revisions_export_and_backup() {
    let temp = TempDir::new().unwrap();
    let core = ManjuCore::initialize(temp.path().to_path_buf())
        .await
        .expect("init");

    let proj = core
        .create_project(CreateProjectInput {
            name: "青云问道视觉测试".to_string(),
            description: "Stage 9 人物视觉设定集成测试".to_string(),
            source_title: "青云问道".to_string(),
            adaptation_type: None,
            target_episode_duration: Some(120),
            fidelity_level: None,
            narrative_style: None,
            pacing: None,
        })
        .await
        .unwrap();

    // 1. Create a character in Story Bible (Visual Bible must link to existing character_id)
    let ch = core
        .upsert_character(UpsertCharacterInput {
            id: None,
            project_id: proj.id.clone(),
            name: "林渊".to_string(),
            aliases: vec!["阿渊".to_string()],
            gender: Some("男".to_string()),
            age: Some("18".to_string()),
            identity: Some("外门弟子".to_string()),
            description: "青云宗外门剑修".to_string(),
            personality: "冷静果敢".to_string(),
            appearance: "黑发瘦高，左眉上方有一道旧疤".to_string(),
            background: "出身寒门".to_string(),
            motivation: "查明断剑真相".to_string(),
            goal: "突破剑阵".to_string(),
            abilities: "青云剑诀".to_string(),
            growth_arc: "从外门弟子成长为剑道传人".to_string(),
            current_status: "初入山门".to_string(),
            approval_status: None,
        })
        .await
        .unwrap();

    // Overview lists existing character even before visual profile is created
    let overview_before = core.list_character_visual_profiles(&proj.id).await.unwrap();
    assert_eq!(overview_before.len(), 1);
    assert!(!overview_before[0].has_visual_profile);
    assert_eq!(overview_before[0].visual_status, "not_created");

    // 2. Reject invalid HEX color
    let bad_hex = core
        .upsert_character_visual_profile(UpsertCharacterVisualProfileInput {
            project_id: proj.id.clone(),
            character_id: ch.id.clone(),
            apparent_age: "20".to_string(),
            gender_expression: "男性".to_string(),
            height: "185cm".to_string(),
            body_type: "修长健壮".to_string(),
            body_proportions: "八头身".to_string(),
            temperament: "冷峻".to_string(),
            silhouette: "利落剑客".to_string(),
            face_shape: "棱角分明".to_string(),
            facial_features: FacialFeatures::default(),
            eyes: EyeFeatures::default(),
            hair: HairFeatures::default(),
            body_details: BodyDetails::default(),
            skin_tone: "自然麦色".to_string(),
            distinctive_features: vec![],
            color_palette: VisualColorPalette {
                primary: ColorSwatch {
                    name: "玄黑".to_string(),
                    hex: "NOT_HEX".to_string(),
                },
                ..Default::default()
            },
            fixed_traits: vec![],
            variable_traits: vec![],
            other_traits: OtherVisualTraits::default(),
            visual_style: String::new(),
            visual_description: String::new(),
            positive_prompt: String::new(),
            negative_prompt: String::new(),
            evidence: vec![],
            change_reason: None,
        })
        .await;
    assert!(bad_hex.is_err(), "invalid HEX color must be rejected");

    // 3. Create valid visual profile
    let profile = core
        .upsert_character_visual_profile(UpsertCharacterVisualProfileInput {
            project_id: proj.id.clone(),
            character_id: ch.id.clone(),
            apparent_age: "20".to_string(),
            gender_expression: "男性".to_string(),
            height: "185cm".to_string(),
            body_type: "修长健壮".to_string(),
            body_proportions: "八头身".to_string(),
            temperament: "冷峻沉稳".to_string(),
            silhouette: "窄肩束腰剑客轮廓".to_string(),
            face_shape: "轮廓分明".to_string(),
            facial_features: FacialFeatures {
                forehead: "饱满".to_string(),
                eyebrows: "剑眉".to_string(),
                nose: "挺直".to_string(),
                lips: "薄唇".to_string(),
                jawline: "清晰".to_string(),
                special_marks: "左眉上方一道浅色旧疤".to_string(),
            },
            eyes: EyeFeatures {
                shape: "细长凤眼".to_string(),
                pupil_color: "深棕色".to_string(),
                pupil_hex: "#3B281E".to_string(),
                gaze: "锐利".to_string(),
            },
            hair: HairFeatures {
                style: "高马尾碎刘海".to_string(),
                color: "纯黑".to_string(),
                color_hex: "#181A20".to_string(),
                length: "过肩".to_string(),
                bangs: "碎发偏分".to_string(),
                texture: "微硬直发".to_string(),
                accessories: "墨玉发冠".to_string(),
            },
            body_details: BodyDetails {
                scars: "左眉旧疤".to_string(),
                ..Default::default()
            },
            skin_tone: "冷白微麦".to_string(),
            distinctive_features: vec!["左眉旧疤".to_string(), "腰间断剑".to_string()],
            color_palette: VisualColorPalette {
                primary: ColorSwatch {
                    name: "玄黑".to_string(),
                    hex: "#20242C".to_string(),
                },
                secondary: ColorSwatch {
                    name: "青灰".to_string(),
                    hex: "#555B66".to_string(),
                },
                accent: ColorSwatch {
                    name: "月银".to_string(),
                    hex: "#A8A8A8".to_string(),
                },
                ..Default::default()
            },
            fixed_traits: vec![
                "黑色长发".to_string(),
                "深棕色瞳孔".to_string(),
                "左眉上方旧疤".to_string(),
            ],
            variable_traits: vec!["日常外门服/战斗黑衣".to_string()],
            other_traits: OtherVisualTraits {
                signature_props: "半截青铜断剑".to_string(),
                forbidden_changes: vec!["不可去掉左眉伤疤".to_string()],
                ..Default::default()
            },
            visual_style: "国风仙侠厚涂".to_string(),
            visual_description: "黑发深棕眸的瘦高青年剑客，左眉有旧疤。".to_string(),
            positive_prompt:
                "tall slim young swordsman, black hair, deep brown eyes, left eyebrow scar"
                    .to_string(),
            negative_prompt: "blonde hair, missing eyebrow scar".to_string(),
            evidence: vec![],
            change_reason: Some("初始化视觉档案".to_string()),
        })
        .await
        .unwrap();
    assert_eq!(profile.version, 1);
    assert_eq!(profile.approval_status, "pending");

    // 4. Approve and lock -> further edits must fail until unlocked
    let approved = core
        .approve_character_visual_profile(&proj.id, &ch.id, "approved")
        .await
        .unwrap();
    assert_eq!(approved.approval_status, "approved");

    let locked = core
        .set_character_visual_profile_lock(&proj.id, &ch.id, true, None)
        .await
        .unwrap();
    assert!(locked.is_locked);

    let blocked_edit = core
        .upsert_character_visual_profile(UpsertCharacterVisualProfileInput {
            project_id: proj.id.clone(),
            character_id: ch.id.clone(),
            apparent_age: "25".to_string(),
            gender_expression: String::new(),
            height: String::new(),
            body_type: String::new(),
            body_proportions: String::new(),
            temperament: String::new(),
            silhouette: String::new(),
            face_shape: String::new(),
            facial_features: FacialFeatures::default(),
            eyes: EyeFeatures::default(),
            hair: HairFeatures::default(),
            body_details: BodyDetails::default(),
            skin_tone: String::new(),
            distinctive_features: vec![],
            color_palette: VisualColorPalette::default(),
            fixed_traits: vec![],
            variable_traits: vec![],
            other_traits: OtherVisualTraits::default(),
            visual_style: String::new(),
            visual_description: String::new(),
            positive_prompt: String::new(),
            negative_prompt: String::new(),
            evidence: vec![],
            change_reason: None,
        })
        .await;
    assert!(blocked_edit.is_err(), "locked profile must reject edits");

    // Unlock and modify, then restore revision v1 (preserving intermediate history)
    core.set_character_visual_profile_lock(&proj.id, &ch.id, false, None)
        .await
        .unwrap();
    let v2 = core
        .upsert_character_visual_profile(UpsertCharacterVisualProfileInput {
            project_id: proj.id.clone(),
            character_id: ch.id.clone(),
            apparent_age: "22".to_string(),
            gender_expression: "男性".to_string(),
            height: "186cm".to_string(),
            body_type: "修长健壮".to_string(),
            body_proportions: "八头身".to_string(),
            temperament: "冷峻".to_string(),
            silhouette: String::new(),
            face_shape: "轮廓分明".to_string(),
            facial_features: FacialFeatures::default(),
            eyes: profile.eyes.clone(),
            hair: profile.hair.clone(),
            body_details: BodyDetails::default(),
            skin_tone: "冷白微麦".to_string(),
            distinctive_features: vec!["左眉旧疤".to_string()],
            color_palette: profile.color_palette.clone(),
            fixed_traits: profile.fixed_traits.clone(),
            variable_traits: vec![],
            other_traits: profile.other_traits.clone(),
            visual_style: "国风仙侠厚涂".to_string(),
            visual_description: "v2 更新描述".to_string(),
            positive_prompt: String::new(),
            negative_prompt: String::new(),
            evidence: vec![],
            change_reason: Some("微调年龄与身高".to_string()),
        })
        .await
        .unwrap();
    assert_eq!(v2.version, 2);
    assert_eq!(v2.apparent_age, "22");

    let revs = core
        .list_character_visual_revisions(&proj.id, &ch.id)
        .await
        .unwrap();
    assert!(revs.len() >= 3);
    let rev1 = revs.iter().find(|r| r.revision_number == 1).unwrap();
    let restored = core
        .restore_character_visual_revision(&proj.id, &rev1.id)
        .await
        .unwrap();
    assert_eq!(restored.apparent_age, "20");
    assert_eq!(restored.version, 3);

    // 5. Create multiple looks and detect chapter range overlap
    let look1 = core
        .upsert_character_visual_look(UpsertCharacterVisualLookInput {
            id: None,
            project_id: proj.id.clone(),
            character_id: ch.id.clone(),
            look_name: "日常外门服".to_string(),
            look_type: "daily".to_string(),
            age_stage: "少年期".to_string(),
            chapter_start: Some(1),
            chapter_end: Some(20),
            episode_start: Some(1),
            episode_end: Some(5),
            story_stage: "入门篇".to_string(),
            outfit: "青灰布衣劲装".to_string(),
            hairstyle: String::new(),
            accessories: vec!["麻绳束带".to_string()],
            footwear: "黑布短靴".to_string(),
            body_condition: "完好".to_string(),
            color_palette: VisualColorPalette::default(),
            visual_description: "简洁利落的青灰外门弟子服".to_string(),
            positive_prompt: String::new(),
            negative_prompt: String::new(),
            is_default: true,
            sort_order: None,
            change_reason: None,
        })
        .await
        .unwrap();
    assert!(look1.is_default);

    let look2 = core
        .upsert_character_visual_look(UpsertCharacterVisualLookInput {
            id: None,
            project_id: proj.id.clone(),
            character_id: ch.id.clone(),
            look_name: "夜战黑衣".to_string(),
            look_type: "combat".to_string(),
            age_stage: "少年期".to_string(),
            chapter_start: Some(15),
            chapter_end: Some(30),
            episode_start: None,
            episode_end: None,
            story_stage: "山门之战".to_string(),
            outfit: "玄黑作战服，袖口微破".to_string(),
            hairstyle: "散落几缕碎发".to_string(),
            accessories: vec!["暗皮护腕".to_string()],
            footwear: "暗皮战靴".to_string(),
            body_condition: "左臂轻伤".to_string(),
            color_palette: VisualColorPalette::default(),
            visual_description: "黑色夜战装束".to_string(),
            positive_prompt: String::new(),
            negative_prompt: String::new(),
            is_default: false,
            sort_order: None,
            change_reason: None,
        })
        .await
        .unwrap();
    assert!(
        !look2.range_overlap_warnings.is_empty(),
        "overlapping chapter range 15..30 vs 1..20 must emit warning"
    );

    // 6. Compose prompt text (must include fixed anchors + combat outfit override)
    let prompt_text = core
        .compose_character_visual_prompt(&proj.id, &ch.id, Some(&look2.id))
        .await
        .unwrap();
    assert!(prompt_text.contains("林渊"));
    assert!(prompt_text.contains("左眉上方旧疤"));
    assert!(prompt_text.contains("玄黑作战服"));

    // 7. Import real PNG reference image + reject spoofed non-image + detect duplicate
    let fake_img = temp.path().join("fake.png");
    std::fs::write(&fake_img, b"not a real png file at all").unwrap();
    let fake_res = core
        .import_character_visual_asset(ImportCharacterVisualAssetInput {
            project_id: proj.id.clone(),
            character_id: ch.id.clone(),
            look_id: None,
            source_file_path: fake_img.to_string_lossy().to_string(),
            asset_type: "portrait".to_string(),
            description: String::new(),
            tags: vec![],
        })
        .await;
    assert!(
        fake_res.is_err(),
        "spoofed PNG must be rejected by magic bytes"
    );

    let real_png = temp.path().join("linyuan_portrait.png");
    std::fs::write(&real_png, make_minimal_png(640, 960)).unwrap();
    let asset1 = core
        .import_character_visual_asset(ImportCharacterVisualAssetInput {
            project_id: proj.id.clone(),
            character_id: ch.id.clone(),
            look_id: Some(look1.id.clone()),
            source_file_path: real_png.to_string_lossy().to_string(),
            asset_type: "portrait".to_string(),
            description: "正面头像".to_string(),
            tags: vec!["主角".to_string(), "正面".to_string()],
        })
        .await
        .unwrap();
    assert_eq!(asset1.width, 640);
    assert_eq!(asset1.height, 960);
    assert!(asset1.file_exists);
    assert!(!asset1.is_duplicate_hash);

    // Import identical file -> duplicate hash flag must be true
    let asset2 = core
        .import_character_visual_asset(ImportCharacterVisualAssetInput {
            project_id: proj.id.clone(),
            character_id: ch.id.clone(),
            look_id: None,
            source_file_path: real_png.to_string_lossy().to_string(),
            asset_type: "face_reference".to_string(),
            description: "重复测试".to_string(),
            tags: vec![],
        })
        .await
        .unwrap();
    assert!(asset2.is_duplicate_hash);

    // Data URL preview works
    let data_url = core
        .read_character_visual_asset_data_url(&proj.id, &asset1.id)
        .await
        .unwrap();
    assert!(data_url.starts_with("data:image/png;base64,"));

    // Lock asset2 -> delete must fail until unlocked
    core.update_character_visual_asset(UpdateCharacterVisualAssetInput {
        project_id: proj.id.clone(),
        asset_id: asset2.id.clone(),
        look_id: None,
        clear_look_id: false,
        asset_type: None,
        file_name: None,
        description: None,
        tags: None,
        sort_order: None,
        is_locked: Some(true),
    })
    .await
    .unwrap();
    assert!(
        core.delete_character_visual_asset(&proj.id, &asset2.id)
            .await
            .is_err()
    );
    core.update_character_visual_asset(UpdateCharacterVisualAssetInput {
        project_id: proj.id.clone(),
        asset_id: asset2.id.clone(),
        look_id: None,
        clear_look_id: false,
        asset_type: None,
        file_name: None,
        description: None,
        tags: None,
        sort_order: None,
        is_locked: Some(false),
    })
    .await
    .unwrap();
    core.delete_character_visual_asset(&proj.id, &asset2.id)
        .await
        .unwrap();

    // 8. Export ZIP visual pack and verify structure & independent JSON parsing
    let export_temp = TempDir::new().unwrap();
    let zip_out = export_temp.path().join("visual_pack_test.zip");
    let exported = core
        .export_character_visual_pack(VisualExportRequest {
            project_id: proj.id.clone(),
            character_ids: None,
            format: "zip".to_string(),
            include_assets: true,
            output_path: Some(zip_out.to_string_lossy().to_string()),
        })
        .await
        .unwrap();
    assert_eq!(exported.character_count, 1);
    assert_eq!(exported.look_count, 2);
    assert_eq!(exported.asset_count, 1);

    let mut archive = zip::ZipArchive::new(std::fs::File::open(&zip_out).unwrap()).unwrap();
    let mut manifest_str = String::new();
    archive
        .by_name("manifest.json")
        .unwrap()
        .read_to_string(&mut manifest_str)
        .unwrap();
    let manifest_json: serde_json::Value = serde_json::from_str(&manifest_str).unwrap();
    assert_eq!(manifest_json["schemaVersion"], "1.0");
    assert!(archive.by_name("character_index.json").is_ok());
    assert!(archive.by_name("metadata/character_mapping.json").is_ok());
    assert!(
        archive
            .by_name(&format!("characters/{}/profile.json", ch.id))
            .is_ok()
    );

    // 9. Backup & restore into a fresh workspace must preserve visual profiles, looks, AND reference images
    let backup = core
        .create_project_backup(&proj.id, None)
        .await
        .expect("backup with visual assets");
    let restore_temp = TempDir::new().unwrap();
    let restore_core = ManjuCore::initialize(restore_temp.path().to_path_buf())
        .await
        .expect("init restore core");
    let restored_proj = restore_core
        .restore_project_backup(&backup.backup_path, Some("视觉恢复项目".to_string()))
        .await
        .expect("restore with visual assets");

    let restored_assets = restore_core
        .list_character_visual_assets(&restored_proj.id, &ch.id, None)
        .await
        .unwrap();
    assert_eq!(restored_assets.len(), 1);
    assert!(
        restored_assets[0].file_exists,
        "restored visual reference image must exist on disk"
    );
    assert_eq!(restored_assets[0].sha256, asset1.sha256);

    restore_core.shutdown().await;
    core.shutdown().await;
}

#[tokio::test]
async fn test_stage9_ai_visual_extraction_respects_lock_and_records_evidence() {
    use manju_core::{PrivacyMode, ProviderType, UpsertModelProfileInput};
    use serde_json::json;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            tokio::spawn(async move {
                let mut buf = vec![0_u8; 32768];
                let _ = socket.read(&mut buf).await;
                let body = json!({
                    "message": {
                        "content": json!({
                            "apparent_age": "19岁",
                            "gender_expression": "清冷少年",
                            "height": "182cm",
                            "body_type": "清瘦挺拔",
                            "face_shape": "俊朗立体",
                            "skin_tone": "冷白",
                            "eye_shape": "凤眼",
                            "pupil_color": "深棕色",
                            "hair_style": "束发长马尾",
                            "hair_color": "墨黑",
                            "hair_length": "及肩",
                            "scars_or_marks": "左眉旧疤",
                            "primary_color_name": "玄青",
                            "visual_style": "国风漫剧",
                            "visual_description": "墨黑束发的清瘦剑修少年，左眉有浅色旧疤。",
                            "fixed_traits": ["墨黑长发", "深棕色瞳孔", "左眉旧疤"],
                            "variable_traits": ["青云外门弟子服"],
                            "evidence": [
                                {"field": "hair_color", "value": "墨黑", "source": "novel_explicit", "quote": "黑发瘦高"},
                                {"field": "height", "value": "182cm", "source": "ai_inferred", "quote": ""}
                            ]
                        }).to_string()
                    },
                    "done": true,
                    "prompt_eval_count": 120,
                    "eval_count": 90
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

    let temp = TempDir::new().unwrap();
    let core = ManjuCore::initialize(temp.path().to_path_buf())
        .await
        .unwrap();
    core.set_privacy_mode(PrivacyMode::LocalOnly).await.unwrap();
    core.upsert_model_profile(UpsertModelProfileInput {
        id: None,
        name: "Mock Visual Ollama".to_string(),
        provider_type: ProviderType::Ollama,
        base_url: format!("http://127.0.0.1:{port}"),
        api_path: Some("/api/chat".to_string()),
        model_name: "qwen3.5:4b".to_string(),
        api_key: None,
        clear_api_key: false,
        context_length: 8192,
        max_output_tokens: 1024,
        temperature: 0.2,
        timeout_secs: 30,
        max_concurrency: 1,
        is_default: true,
        enabled: true,
    })
    .await
    .unwrap();

    let proj = core
        .create_project(CreateProjectInput {
            name: "AI视觉提取测试".to_string(),
            description: String::new(),
            source_title: "视觉提取".to_string(),
            adaptation_type: None,
            target_episode_duration: Some(120),
            fidelity_level: None,
            narrative_style: None,
            pacing: None,
        })
        .await
        .unwrap();
    let ch = core
        .upsert_character(UpsertCharacterInput {
            id: None,
            project_id: proj.id.clone(),
            name: "林渊".to_string(),
            aliases: vec![],
            gender: Some("男".to_string()),
            age: Some("18".to_string()),
            identity: Some("外门弟子".to_string()),
            description: String::new(),
            personality: "冷静".to_string(),
            appearance: "黑发瘦高，左眉有旧疤".to_string(),
            background: String::new(),
            motivation: String::new(),
            goal: String::new(),
            abilities: String::new(),
            growth_arc: String::new(),
            current_status: String::new(),
            approval_status: None,
        })
        .await
        .unwrap();

    // 1. First AI extraction populates pending profile with novel_explicit & ai_inferred evidence
    let extracted = core
        .extract_character_visual_with_ai(&proj.id, &ch.id)
        .await
        .unwrap();
    assert_eq!(extracted.approval_status, "pending");
    assert_eq!(extracted.hair.color, "墨黑");
    assert_eq!(extracted.evidence.len(), 2);
    assert_eq!(extracted.evidence[0].source, "novel_explicit");
    assert_eq!(extracted.evidence[1].source, "ai_inferred");

    // 2. Lock profile -> subsequent AI extraction MUST NOT overwrite locked values
    core.approve_character_visual_profile(&proj.id, &ch.id, "approved")
        .await
        .unwrap();
    core.set_character_visual_profile_lock(&proj.id, &ch.id, true, None)
        .await
        .unwrap();
    let after_locked_ai = core
        .extract_character_visual_with_ai(&proj.id, &ch.id)
        .await
        .unwrap();
    assert!(after_locked_ai.is_locked);
    assert_eq!(after_locked_ai.approval_status, "approved");

    let revs = core
        .list_character_visual_revisions(&proj.id, &ch.id)
        .await
        .unwrap();
    assert!(
        revs.iter()
            .any(|r| r.change_source == "ai_extract" && r.approval_status == "conflict"),
        "AI extraction on locked profile must record conflict suggestion revision without overwriting"
    );

    core.shutdown().await;
}

#[tokio::test]
async fn test_stage9_script_character_refs_context_injection_and_visual_review() {
    use manju_core::{
        RunReviewInput, SaveScriptDraftInput, SceneCharacterRef, SceneItem, ScriptContentPayload,
        UpsertEpisodeOutlineInput, UpsertSeasonInput,
    };

    let temp = TempDir::new().unwrap();
    let core = ManjuCore::initialize(temp.path().to_path_buf())
        .await
        .unwrap();
    let proj = core
        .create_project(CreateProjectInput {
            name: "剧本视觉关联测试".to_string(),
            description: String::new(),
            source_title: "剧本视觉".to_string(),
            adaptation_type: None,
            target_episode_duration: Some(120),
            fidelity_level: None,
            narrative_style: None,
            pacing: None,
        })
        .await
        .unwrap();

    let ch = core
        .upsert_character(UpsertCharacterInput {
            id: None,
            project_id: proj.id.clone(),
            name: "林渊".to_string(),
            aliases: vec!["阿渊".to_string()],
            gender: Some("男".to_string()),
            age: Some("18".to_string()),
            identity: Some("外门弟子".to_string()),
            description: String::new(),
            personality: "冷静".to_string(),
            appearance: "黑发".to_string(),
            background: String::new(),
            motivation: String::new(),
            goal: String::new(),
            abilities: String::new(),
            growth_arc: String::new(),
            current_status: String::new(),
            approval_status: None,
        })
        .await
        .unwrap();

    // Create an approved visual profile with a fixed visual anchor
    let _vp = core
        .upsert_character_visual_profile(UpsertCharacterVisualProfileInput {
            project_id: proj.id.clone(),
            character_id: ch.id.clone(),
            apparent_age: "18".to_string(),
            gender_expression: "男性".to_string(),
            height: "182cm".to_string(),
            body_type: "修长".to_string(),
            body_proportions: "八头身".to_string(),
            temperament: "冷峻".to_string(),
            silhouette: "剑修轮廓".to_string(),
            face_shape: "轮廓分明".to_string(),
            facial_features: FacialFeatures::default(),
            eyes: EyeFeatures::default(),
            hair: HairFeatures::default(),
            body_details: BodyDetails::default(),
            skin_tone: "冷白".to_string(),
            distinctive_features: vec!["右眉骨淡疤".to_string()],
            color_palette: VisualColorPalette::default(),
            fixed_traits: vec!["右眉骨淡疤".to_string()],
            variable_traits: vec![],
            other_traits: OtherVisualTraits::default(),
            visual_style: "国风仙侠".to_string(),
            visual_description: "黑发冷峻少年剑修".to_string(),
            positive_prompt: String::new(),
            negative_prompt: String::new(),
            evidence: vec![],
            change_reason: None,
        })
        .await
        .unwrap();
    core.approve_character_visual_profile(&proj.id, &ch.id, "approved")
        .await
        .unwrap();

    // Create a look valid ONLY for episodes 5..10
    let late_look = core
        .upsert_character_visual_look(UpsertCharacterVisualLookInput {
            id: None,
            project_id: proj.id.clone(),
            character_id: ch.id.clone(),
            look_name: "后期黑甲造型".to_string(),
            look_type: "combat".to_string(),
            age_stage: "后期".to_string(),
            chapter_start: None,
            chapter_end: None,
            episode_start: Some(5),
            episode_end: Some(10),
            story_stage: "决战篇".to_string(),
            outfit: "玄铁黑甲".to_string(),
            hairstyle: String::new(),
            accessories: vec![],
            footwear: String::new(),
            body_condition: String::new(),
            color_palette: VisualColorPalette::default(),
            visual_description: String::new(),
            positive_prompt: String::new(),
            negative_prompt: String::new(),
            is_default: false,
            sort_order: None,
            change_reason: None,
        })
        .await
        .unwrap();

    let ppool = core.get_project_pool_for_id(&proj.id).await.unwrap();
    let plan_id = uuid::Uuid::new_v4().to_string();
    let now = chrono::Utc::now().to_rfc3339();
    sqlx::query(
        "INSERT INTO adaptation_plans (id, project_id, title, adaptation_mode, created_at, updated_at) VALUES (?, ?, '视觉测试总纲', 'faithful', ?, ?)",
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
            id: None,
            project_id: proj.id.clone(),
            adaptation_plan_id: plan_id,
            season_number: 1,
            title: "第一季".to_string(),
            synopsis: "视觉设定联动测试".to_string(),
            core_conflict: "山门试炼".to_string(),
            episode_count: 10,
            climax: "决战".to_string(),
            ending_hook: "悬念".to_string(),
            bridge_to_next: String::new(),
            approval_status: None,
        })
        .await
        .unwrap();
    let ep1 = core
        .upsert_episode(UpsertEpisodeOutlineInput {
            id: None,
            project_id: proj.id.clone(),
            season_id: season.id.clone(),
            episode_number: 1,
            title: "初入山门".to_string(),
            synopsis: "林渊抵达山门".to_string(),
            core_conflict: "山门试炼".to_string(),
            climax: "发现裂痕".to_string(),
            ending_hook: "石阶震动".to_string(),
            next_episode_impact: String::new(),
            estimated_duration: 120,
            status: Some("approved".to_string()),
        })
        .await
        .unwrap();

    // 0. Context pack for episode 1 should inject confirmed visual anchors & NOT the ep 5..10 look
    let ctx_pack =
        manju_core::script::build_episode_context_pack(&ppool, &proj.id, &ep1.id, 16384, None)
            .await
            .unwrap();
    assert!(
        ctx_pack.system_prompt.contains("右眉骨淡疤")
            || ctx_pack.user_prompt.contains("右眉骨淡疤"),
        "context pack should inject confirmed fixed_traits_json into script prompt"
    );
    assert!(
        !ctx_pack.system_prompt.contains("后期黑甲造型")
            && !ctx_pack.user_prompt.contains("后期黑甲造型"),
        "context pack for ep 1 must NOT inject ep 5..10 look"
    );

    // 1. Non-existent look_id must be rejected on save
    let bad_save = core
        .save_script_draft(SaveScriptDraftInput {
            project_id: proj.id.clone(),
            episode_id: ep1.id.clone(),
            version_id: None,
            revision_note: Some("非法造型测试".to_string()),
            chars_per_minute: None,
            content: ScriptContentPayload {
                title: "初入山门".to_string(),
                synopsis: "简介".to_string(),
                ending_hook: "悬念".to_string(),
                scenes: vec![SceneItem {
                    scene_number: 1,
                    location: "山门".to_string(),
                    time_description: "清晨".to_string(),
                    characters: vec!["林渊".to_string()],
                    character_refs: vec![SceneCharacterRef {
                        character_id: ch.id.clone(),
                        character_name: "林渊".to_string(),
                        look_id: Some("non-existent-look-id".to_string()),
                    }],
                    scene_description: "林渊走上山门".to_string(),
                    actions: vec![],
                    expressions: vec![],
                    dialogues: vec![],
                    narration: vec![],
                    inner_monologue: vec![],
                    emotion_cues: vec![],
                    sound_effects: vec![],
                    transition: "切至".to_string(),
                    transition_secs: 1.0,
                    pause_secs: 1.5,
                    estimated_duration_secs: 10,
                }],
            },
        })
        .await;
    assert!(
        bad_save.is_err(),
        "non-existent look_id must be intercepted"
    );

    // 2. Valid look_id from wrong episode (ep 5..10 used in ep 1) saves, and quality review flags it!
    let saved = core
        .save_script_draft(SaveScriptDraftInput {
            project_id: proj.id.clone(),
            episode_id: ep1.id.clone(),
            version_id: None,
            revision_note: Some("跨期造型测试".to_string()),
            chars_per_minute: None,
            content: ScriptContentPayload {
                title: "初入山门".to_string(),
                synopsis: "简介".to_string(),
                ending_hook: "悬念".to_string(),
                scenes: vec![SceneItem {
                    scene_number: 1,
                    location: "山门".to_string(),
                    time_description: "清晨".to_string(),
                    characters: vec!["林渊".to_string()],
                    character_refs: vec![SceneCharacterRef {
                        character_id: ch.id.clone(),
                        character_name: "林渊".to_string(),
                        look_id: Some(late_look.id.clone()),
                    }],
                    scene_description: "林渊走上山门".to_string(),
                    actions: vec![],
                    expressions: vec![],
                    dialogues: vec![],
                    narration: vec![],
                    inner_monologue: vec![],
                    emotion_cues: vec![],
                    sound_effects: vec![],
                    transition: "切至".to_string(),
                    transition_secs: 1.0,
                    pause_secs: 1.5,
                    estimated_duration_secs: 10,
                }],
            },
        })
        .await
        .unwrap();
    assert_eq!(saved.content.scenes[0].character_refs.len(), 1);

    let review = core
        .run_episode_review(RunReviewInput {
            project_id: proj.id.clone(),
            episode_id: ep1.id.clone(),
            script_version_id: Some(saved.id.clone()),
        })
        .await
        .unwrap();
    assert!(
        review
            .issues
            .iter()
            .any(|i| i.issue_type == "visual_consistency" && i.severity == "high"),
        "quality review must flag wrong-episode look usage as high visual_consistency issue"
    );

    core.shutdown().await;
}
