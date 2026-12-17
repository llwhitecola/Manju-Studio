use std::io::Write;

use manju_core::script::build_episode_context_pack;
use manju_core::{
    ActionItem, ApprovalStatus, CreateProjectInput, DialogueItem, ImportPreviewRequest, ManjuCore,
    ProviderType, SaveScriptDraftInput, SceneItem, ScriptContentPayload, UpsertCharacterInput,
    UpsertEpisodeOutlineInput, UpsertModelProfileInput, UpsertSeasonInput,
};
use tempfile::TempDir;
use tokio_util::sync::CancellationToken;
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

#[tokio::test]
async fn test_sqlite_path_with_hash_and_percent_and_epub_percent_decoded_href() {
    let temp = TempDir::new().unwrap();
    // Folder name with `#` and `%20` that previously broke `sqlite://` URI parsing
    let weird_root = temp.path().join("Manju#1%20Workspace");
    let core = ManjuCore::initialize(weird_root)
        .await
        .expect("SQLite must open cleanly even with # and % in path");

    let proj = core
        .create_project(CreateProjectInput {
            name: "特殊路径与EPUB解码测试".to_string(),
            description: String::new(),
            source_title: "测试".to_string(),
            adaptation_type: None,
            target_episode_duration: Some(120),
            fidelity_level: None,
            narrative_style: None,
            pacing: None,
        })
        .await
        .unwrap();

    // Build an EPUB with spaces & Chinese characters in XHTML filename, percent-encoded in OPF href!
    let epub_path = temp.path().join("encoded_href.epub");
    {
        let f = std::fs::File::create(&epub_path).unwrap();
        let mut z = ZipWriter::new(f);
        let opts =
            SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        z.start_file("META-INF/container.xml", opts).unwrap();
        z.write_all(
            br#"<?xml version="1.0" encoding="UTF-8"?>
<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
  <rootfiles><rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/></rootfiles>
</container>"#,
        )
        .unwrap();
        z.start_file("OEBPS/content.opf", opts).unwrap();
        z.write_all(
            br#"<?xml version="1.0" encoding="UTF-8"?>
<package xmlns="http://www.idpf.org/opf" version="3.0">
  <manifest>
    <item id="c1" href="%E7%AC%AC1%E7%AB%A0%20%E5%AF%92%E5%B1%B1.xhtml" media-type="application/xhtml+xml"/>
  </manifest>
  <spine><itemref idref="c1"/></spine>
</package>"#,
        )
        .unwrap();
        z.start_file("OEBPS/第1章 寒山.xhtml", opts).unwrap();
        z.write_all(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?><html xmlns=\"http://www.w3.org/1999/xhtml\"><body><h1>第一章 寒山</h1><p>林渊立于山门之前。</p></body></html>"
                .as_bytes(),
        )
        .unwrap();
        z.finish().unwrap();
    }

    let preview = core
        .preview_novel_import(
            ImportPreviewRequest {
                project_id: proj.id.clone(),
                file_path: epub_path.to_string_lossy().to_string(),
                encoding_override: None,
                custom_chapter_regex: None,
            },
            CancellationToken::new(),
            |_| {},
        )
        .await
        .expect("EPUB with percent-encoded Chinese/space href must parse cleanly");
    assert_eq!(preview.chapters.len(), 1);
    assert!(preview.chapters[0].excerpt.contains("林渊立于山门之前"));

    core.shutdown().await;
}

#[tokio::test]
async fn test_rejected_bible_excluded_full_scene_diff_and_dpapi_rollback_safety() {
    let temp = TempDir::new().unwrap();
    let core = ManjuCore::initialize(temp.path().to_path_buf())
        .await
        .unwrap();

    // 1. DPAPI rollback safety: updating profile to a duplicate name must NOT delete existing API key!
    let p1 = core
        .upsert_model_profile(UpsertModelProfileInput {
            id: None,
            name: "配置A".to_string(),
            provider_type: ProviderType::OpenaiCompatible,
            base_url: "https://api.example.com".to_string(),
            api_path: None,
            model_name: "gpt-4o".to_string(),
            api_key: Some("sk-original-must-survive".to_string()),
            clear_api_key: false,
            context_length: 16384,
            max_output_tokens: 2048,
            temperature: 0.2,
            timeout_secs: 30,
            max_concurrency: 1,
            is_default: false,
            enabled: true,
        })
        .await
        .unwrap();
    let _p2 = core
        .upsert_model_profile(UpsertModelProfileInput {
            id: None,
            name: "配置B".to_string(),
            provider_type: ProviderType::Ollama,
            base_url: "http://127.0.0.1:11434".to_string(),
            api_path: None,
            model_name: "qwen".to_string(),
            api_key: None,
            clear_api_key: false,
            context_length: 8192,
            max_output_tokens: 1024,
            temperature: 0.2,
            timeout_secs: 30,
            max_concurrency: 1,
            is_default: false,
            enabled: true,
        })
        .await
        .unwrap();

    // Attempt to rename 配置A -> 配置B while clearing/replacing key (fails UNIQUE constraint)
    let conflict_err = core
        .upsert_model_profile(UpsertModelProfileInput {
            id: Some(p1.id.clone()),
            name: "配置B".to_string(),
            provider_type: ProviderType::OpenaiCompatible,
            base_url: "https://api.example.com".to_string(),
            api_path: None,
            model_name: "gpt-4o".to_string(),
            api_key: Some("sk-new-rolled-back".to_string()),
            clear_api_key: false,
            context_length: 16384,
            max_output_tokens: 2048,
            temperature: 0.2,
            timeout_secs: 30,
            max_concurrency: 1,
            is_default: false,
            enabled: true,
        })
        .await;
    assert!(conflict_err.is_err());

    // Original DPAPI secret for 配置A must still be readable!
    let key_ref: String =
        sqlx::query_scalar("SELECT api_key_reference FROM model_profiles WHERE id = ?")
            .bind(&p1.id)
            .fetch_one(core.app_pool())
            .await
            .unwrap();
    assert_eq!(
        core.secret_store().load_secret(&key_ref).unwrap(),
        "sk-original-must-survive"
    );

    // 2. ContextBuilder must exclude rejected Story Bible entities + full scene diff must detect dialogue text changes
    let proj = core
        .create_project(CreateProjectInput {
            name: "上下文过滤与全量对比".to_string(),
            description: String::new(),
            source_title: "测试".to_string(),
            adaptation_type: None,
            target_episode_duration: Some(120),
            fidelity_level: None,
            narrative_style: None,
            pacing: None,
        })
        .await
        .unwrap();

    core.upsert_character(UpsertCharacterInput {
        project_id: proj.id.clone(),
        id: None,
        name: "林渊".to_string(),
        aliases: vec![],
        gender: None,
        age: None,
        identity: Some("主角".to_string()),
        description: String::new(),
        personality: String::new(),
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
    core.upsert_character(UpsertCharacterInput {
        project_id: proj.id.clone(),
        id: None,
        name: "已驳回幻觉人物".to_string(),
        aliases: vec![],
        gender: None,
        age: None,
        identity: Some("错误提取".to_string()),
        description: String::new(),
        personality: String::new(),
        background: String::new(),
        abilities: String::new(),
        motivation: String::new(),
        goal: String::new(),
        growth_arc: String::new(),
        appearance: String::new(),
        current_status: String::new(),
        approval_status: Some(ApprovalStatus::Rejected),
    })
    .await
    .unwrap();

    let ppool = core.get_project_pool_for_id(&proj.id).await.unwrap();
    let plan_id = uuid::Uuid::new_v4().to_string();
    let now = chrono::Utc::now().to_rfc3339();
    sqlx::query(
        "INSERT INTO adaptation_plans (id, project_id, title, adaptation_mode, created_at, updated_at) VALUES (?, ?, '总纲', 'faithful', ?, ?)",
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
            synopsis: String::new(),
            core_conflict: String::new(),
            episode_count: 1,
            climax: String::new(),
            ending_hook: String::new(),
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
            title: "第一集".to_string(),
            synopsis: String::new(),
            core_conflict: String::new(),
            climax: String::new(),
            ending_hook: String::new(),
            next_episode_impact: String::new(),
            estimated_duration: 120,
            status: None,
        })
        .await
        .unwrap();

    let ctx = build_episode_context_pack(&ppool, &proj.id, &ep.id, 16384, None)
        .await
        .unwrap();
    assert!(ctx.user_prompt.contains("林渊"));
    assert!(
        !ctx.user_prompt.contains("已驳回幻觉人物"),
        "rejected characters must NEVER be injected into script ContextPack"
    );

    // Full scene diff test: change ONLY dialogue text while keeping location, description & dialogue count identical
    let base_scene = SceneItem {
        scene_number: 1,
        location: "青云山门".to_string(),
        time_description: "日".to_string(),
        characters: vec!["林渊".to_string()],
        character_refs: vec![],
        scene_description: "林渊静立石阶。".to_string(),
        actions: vec![ActionItem {
            text: "抱拳".to_string(),
            duration_secs: 3.0,
        }],
        expressions: vec![],
        dialogues: vec![DialogueItem {
            character: "林渊".to_string(),
            line: "原版台词".to_string(),
            emotion: "平静".to_string(),
        }],
        narration: vec![],
        inner_monologue: vec![],
        emotion_cues: vec![],
        sound_effects: vec![],
        transition: "切至".to_string(),
        transition_secs: 1.0,
        pause_secs: 1.0,
        estimated_duration_secs: 10,
    };
    let v1 = core
        .save_script_draft(SaveScriptDraftInput {
            project_id: proj.id.clone(),
            episode_id: ep.id.clone(),
            version_id: None,
            content: ScriptContentPayload {
                title: "第一集".to_string(),
                synopsis: String::new(),
                ending_hook: String::new(),
                scenes: vec![base_scene.clone()],
            },
            revision_note: None,
            chars_per_minute: Some(240.0),
        })
        .await
        .unwrap();

    let mut edited_scene = base_scene;
    edited_scene.dialogues[0].line = "修改后的全新台词内容".to_string();
    let v2 = core
        .save_script_draft(SaveScriptDraftInput {
            project_id: proj.id.clone(),
            episode_id: ep.id.clone(),
            version_id: None,
            content: ScriptContentPayload {
                title: "第一集".to_string(),
                synopsis: String::new(),
                ending_hook: String::new(),
                scenes: vec![edited_scene],
            },
            revision_note: None,
            chars_per_minute: Some(240.0),
        })
        .await
        .unwrap();

    let diff = core
        .diff_script_versions(&proj.id, &v1.id, &v2.id)
        .await
        .unwrap();
    assert_eq!(
        diff.items[0].status, "modified",
        "dialogue line text edits must be detected as modified"
    );

    core.shutdown().await;
}
