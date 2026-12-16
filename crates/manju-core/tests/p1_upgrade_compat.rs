use manju_core::{
    CreateProjectInput, ImportCommitRequest, ImportPreviewRequest, ListProjectsQuery, ManjuCore,
    ProviderType, UpsertModelProfileInput,
};
use tempfile::TempDir;
use tokio_util::sync::CancellationToken;

#[tokio::test]
async fn test_v1_0_0_to_v1_0_1_upgrade_preserves_projects_dpapi_keys_and_handles_invalid_root() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().to_path_buf();

    // 1. Simulate an existing V1.0.0 workspace with project + novel + DPAPI-encrypted cloud key
    let secret_key = "sk-upgrade-compat-dpapi-test-key";
    let (project_id, key_ref) = {
        let core_v1 = ManjuCore::initialize(root.clone()).await.expect("init v1");
        let prof = core_v1
            .upsert_model_profile(UpsertModelProfileInput {
                id: None,
                name: "旧版云端配置".to_string(),
                provider_type: ProviderType::OpenaiCompatible,
                base_url: "https://api.example.com".to_string(),
                api_path: None,
                model_name: "gpt-4o-mini".to_string(),
                api_key: Some(secret_key.to_string()),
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

        let key_ref: String =
            sqlx::query_scalar("SELECT api_key_reference FROM model_profiles WHERE id = ?")
                .bind(&prof.id)
                .fetch_one(core_v1.app_pool())
                .await
                .unwrap();

        let proj = core_v1
            .create_project(CreateProjectInput {
                name: "V1.0.0存量项目".to_string(),
                description: "升级兼容性验证".to_string(),
                source_title: "青云问道".to_string(),
                adaptation_type: None,
                target_episode_duration: Some(120),
                fidelity_level: None,
                narrative_style: None,
                pacing: None,
            })
            .await
            .unwrap();

        let txt = temp.path().join("legacy.txt");
        std::fs::write(&txt, "第一章 旧版章节\n林渊在V1.0.0中导入的原著内容。\n").unwrap();
        let prev = core_v1
            .preview_novel_import(
                ImportPreviewRequest {
                    project_id: proj.id.clone(),
                    file_path: txt.to_string_lossy().to_string(),
                    encoding_override: None,
                    custom_chapter_regex: None,
                },
                CancellationToken::new(),
                |_| {},
            )
            .await
            .unwrap();
        core_v1
            .commit_novel_import(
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

        core_v1.shutdown().await;
        (proj.id, key_ref)
    };

    // 2. Re-open same data root after "upgrade" -> verify project, novel, DPAPI key & migrations are 100% intact
    let core_v101 = ManjuCore::initialize(root.clone())
        .await
        .expect("re-init after upgrade");
    let projects = core_v101
        .list_projects(ListProjectsQuery::default())
        .await
        .unwrap();
    assert_eq!(projects.len(), 1);
    assert_eq!(projects[0].id, project_id);

    let detail = core_v101.get_project(&project_id).await.unwrap();
    assert_eq!(detail.chapter_count, 1);

    let decrypted = core_v101
        .secret_store()
        .load_secret(&key_ref)
        .expect("existing DPAPI secret must remain readable after upgrade");
    assert_eq!(decrypted, secret_key);

    core_v101.shutdown().await;

    // 3. Invalid non-directory data root must return an explicit error (never panic or silently lose data)
    let file_as_root = temp.path().join("not_a_directory.txt");
    std::fs::write(&file_as_root, b"occupied").unwrap();
    let init_err = ManjuCore::initialize(file_as_root).await;
    assert!(
        init_err.is_err(),
        "initializing ManjuCore on an unwritable/file path must return an explicit error"
    );
}
