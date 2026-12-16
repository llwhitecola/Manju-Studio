use manju_core::{
    ApprovalStatus, CreateProjectInput, ExportFormat, ExportRequest, ExportScope,
    ImportCommitRequest, ImportPreviewRequest, ManjuCore, ProviderType, UpsertCharacterInput,
    UpsertModelProfileInput,
};
use tempfile::TempDir;
use tokio_util::sync::CancellationToken;

#[tokio::test]
async fn test_offline_no_model_workflow_and_ollama_down_resilience() {
    let temp = TempDir::new().unwrap();
    let core = ManjuCore::initialize(temp.path().to_path_buf())
        .await
        .expect("init core");

    // 1. Onboarding starts false, persists true
    let b0 = core.bootstrap_info().await.unwrap();
    assert!(!b0.onboarding_completed);
    assert_eq!(b0.app_version, env!("CARGO_PKG_VERSION"));
    core.set_onboarding_completed(true).await.unwrap();
    let b1 = core.bootstrap_info().await.unwrap();
    assert!(b1.onboarding_completed);

    // 2. With ZERO models configured: create project, import novel, search, edit Story Bible, export DOCX, backup
    let proj = core
        .create_project(CreateProjectInput {
            name: "纯离线无模型创作项目".to_string(),
            description: "验证无模型无网络时所有基础与手动功能完全可用".to_string(),
            source_title: "离线测试原著".to_string(),
            adaptation_type: None,
            target_episode_duration: Some(120),
            fidelity_level: None,
            narrative_style: None,
            pacing: None,
        })
        .await
        .unwrap();

    let txt_path = temp.path().join("offline.txt");
    std::fs::write(
        &txt_path,
        "第一章 离世孤峰\n林渊独自立于绝壁之上，风雪扑面。\n",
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

    let hits = core
        .search_novel(&proj.id, "林渊", None, Some(10))
        .await
        .unwrap();
    assert_eq!(hits.len(), 1);

    core.upsert_character(UpsertCharacterInput {
        project_id: proj.id.clone(),
        id: None,
        name: "林渊".to_string(),
        aliases: vec![],
        gender: Some("男".to_string()),
        age: None,
        identity: Some("主角".to_string()),
        description: "纯离线手动录入的人物档案".to_string(),
        personality: "坚毅".to_string(),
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

    let exp = core
        .export_project_content(ExportRequest {
            project_id: proj.id.clone(),
            scope: ExportScope::StoryBible,
            format: ExportFormat::Docx,
            season_id: None,
            episode_ids: None,
            output_path: None,
        })
        .await
        .expect("offline bible docx export");
    assert!(exp.bytes_written > 0);

    let backup = core.create_project_backup(&proj.id, None).await.unwrap();
    assert!(backup.bytes_written > 0);

    // 3. Ollama shut down / unreachable port must fail gracefully without crashing
    let dead_ollama = core
        .upsert_model_profile(UpsertModelProfileInput {
            id: None,
            name: "已关闭的 Ollama".to_string(),
            provider_type: ProviderType::Ollama,
            base_url: "http://127.0.0.1:1".to_string(),
            api_path: None,
            model_name: "qwen2.5:14b".to_string(),
            api_key: None,
            clear_api_key: false,
            context_length: 8192,
            max_output_tokens: 1024,
            temperature: 0.2,
            timeout_secs: 5,
            max_concurrency: 1,
            is_default: true,
            enabled: true,
        })
        .await
        .unwrap();

    let err = core.test_model_profile(&dead_ollama.id).await.unwrap_err();
    assert_eq!(err.code(), "PROVIDER_ERROR");

    // 4. Re-opening workspace is idempotent and preserves onboarding + project
    core.shutdown().await;
    let core_reopened = ManjuCore::initialize(temp.path().to_path_buf())
        .await
        .expect("reopen core");
    let b2 = core_reopened.bootstrap_info().await.unwrap();
    assert!(b2.onboarding_completed);
    assert_eq!(b2.active_project_count, 1);
    core_reopened.shutdown().await;
}
