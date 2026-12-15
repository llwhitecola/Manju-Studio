use std::path::Path;

use manju_core::{
    CreateProjectInput, DeleteProjectInput, FidelityLevel, ListProjectsQuery, ManjuCore,
    PROJECT_SUBDIRS, PrivacyMode, ProjectStatus, UpdateProjectInput,
};
use tempfile::TempDir;

#[tokio::test]
async fn test_pragmas_migrations_and_fts5_trigram() {
    let temp = TempDir::new().expect("temp dir");
    let core = ManjuCore::initialize(temp.path().to_path_buf())
        .await
        .expect("init core");

    let boot = core.bootstrap_info().await.expect("bootstrap");
    assert!(boot.fts5_trigram_ready, "FTS5 trigram must be enabled");
    assert_eq!(boot.privacy_mode, PrivacyMode::LocalOnly);

    let fk: i64 = sqlx::query_scalar("PRAGMA foreign_keys")
        .fetch_one(core.app_pool())
        .await
        .expect("pragma fk");
    assert_eq!(fk, 1, "app.db must enable foreign_keys");

    let journal: String = sqlx::query_scalar("PRAGMA journal_mode")
        .fetch_one(core.app_pool())
        .await
        .expect("pragma wal");
    assert_eq!(journal.to_lowercase(), "wal", "app.db must use WAL");

    let created = core
        .create_project(CreateProjectInput {
            name: "青云问道".to_string(),
            description: "测试小说项目".to_string(),
            source_title: "青云问道原著".to_string(),
            adaptation_type: None,
            target_episode_duration: Some(120),
            fidelity_level: Some(FidelityLevel::Faithful),
            narrative_style: None,
            pacing: None,
        })
        .await
        .expect("create project");

    let ppool = core
        .get_project_pool_for_id(&created.id)
        .await
        .expect("project pool");

    let pfk: i64 = sqlx::query_scalar("PRAGMA foreign_keys")
        .fetch_one(&ppool)
        .await
        .expect("project fk");
    assert_eq!(pfk, 1, "project.db must enable foreign_keys");

    let pjournal: String = sqlx::query_scalar("PRAGMA journal_mode")
        .fetch_one(&ppool)
        .await
        .expect("project wal");
    assert_eq!(pjournal.to_lowercase(), "wal", "project.db must use WAL");

    core.shutdown().await;
}

#[tokio::test]
async fn test_project_crud_directory_creation_and_restart_persistence() {
    let temp = TempDir::new().expect("temp dir");
    let data_root = temp.path().to_path_buf();
    let project_id: String;

    // Session 1: Create & Update & Archive
    {
        let core = ManjuCore::initialize(data_root.clone())
            .await
            .expect("init session 1");

        let created = core
            .create_project(CreateProjectInput {
                name: "山海异闻录".to_string(),
                description: "第一版简介".to_string(),
                source_title: "山海异闻录（完整版）".to_string(),
                adaptation_type: Some("AI 动漫漫剧".to_string()),
                target_episode_duration: Some(150),
                fidelity_level: Some(FidelityLevel::Balanced),
                narrative_style: Some("连续剧集".to_string()),
                pacing: Some("快节奏".to_string()),
            })
            .await
            .expect("create project");

        project_id = created.id.clone();

        // Verify all 8 subdirectories + project.db exist
        let root = Path::new(&created.root_path);
        assert!(root.join("project.db").is_file());
        for sub in PROJECT_SUBDIRS {
            assert!(root.join(sub).is_dir(), "missing subdir {sub}");
        }
        assert!(created.directory_health.missing_subdirs.is_empty());

        // Update project
        let updated = core
            .update_project(UpdateProjectInput {
                id: project_id.clone(),
                name: Some("山海异闻录·修订版".to_string()),
                description: Some("已保存的修订简介".to_string()),
                source_title: None,
                adaptation_type: None,
                target_episode_duration: Some(135),
                min_episode_duration: Some(60),
                max_episode_duration: Some(180),
                fidelity_level: Some(FidelityLevel::Faithful),
                narrative_style: None,
                pacing: None,
            })
            .await
            .expect("update project");

        assert_eq!(updated.name, "山海异闻录·修订版");
        assert_eq!(updated.target_episode_duration, 135);
        assert_eq!(updated.fidelity_level, FidelityLevel::Faithful);

        // Archive project
        let archived = core
            .set_project_status(&project_id, ProjectStatus::Archived)
            .await
            .expect("archive");
        assert_eq!(archived.status, ProjectStatus::Archived);

        core.shutdown().await;
    }

    // Session 2: Simulate full application restart
    {
        let core = ManjuCore::initialize(data_root)
            .await
            .expect("init session 2");

        let archived_list = core
            .list_projects(ListProjectsQuery {
                search: Some("修订版".to_string()),
                status: Some(ProjectStatus::Archived),
            })
            .await
            .expect("list archived");

        assert_eq!(archived_list.len(), 1);
        assert_eq!(archived_list[0].id, project_id);

        let restored_detail = core
            .get_project(&project_id)
            .await
            .expect("get after restart");
        assert_eq!(restored_detail.name, "山海异闻录·修订版");
        assert_eq!(restored_detail.description, "已保存的修订简介");
        assert_eq!(restored_detail.target_episode_duration, 135);
        assert_eq!(restored_detail.status, ProjectStatus::Archived);

        // Unarchive
        let active = core
            .set_project_status(&project_id, ProjectStatus::Active)
            .await
            .expect("unarchive");
        assert_eq!(active.status, ProjectStatus::Active);

        core.shutdown().await;
    }
}

#[tokio::test]
async fn test_dual_database_isolation_between_projects() {
    let temp = TempDir::new().expect("temp dir");
    let core = ManjuCore::initialize(temp.path().to_path_buf())
        .await
        .expect("init core");

    let proj_a = core
        .create_project(CreateProjectInput {
            name: "项目A".to_string(),
            description: "独立库A".to_string(),
            source_title: "原著A".to_string(),
            adaptation_type: None,
            target_episode_duration: Some(120),
            fidelity_level: None,
            narrative_style: None,
            pacing: None,
        })
        .await
        .expect("create A");

    let proj_b = core
        .create_project(CreateProjectInput {
            name: "项目B".to_string(),
            description: "独立库B".to_string(),
            source_title: "原著B".to_string(),
            adaptation_type: None,
            target_episode_duration: Some(90),
            fidelity_level: None,
            narrative_style: None,
            pacing: None,
        })
        .await
        .expect("create B");

    assert_ne!(proj_a.root_path, proj_b.root_path);
    assert!(Path::new(&proj_a.root_path).join("project.db").is_file());
    assert!(Path::new(&proj_b.root_path).join("project.db").is_file());

    // Delete project B and ensure project A's database & records remain completely intact
    core.delete_project(DeleteProjectInput {
        id: proj_b.id.clone(),
        confirm_name: "项目B".to_string(),
    })
    .await
    .expect("delete B");

    assert!(!Path::new(&proj_b.root_path).exists());

    let proj_a_after = core.get_project(&proj_a.id).await.expect("get A intact");
    assert_eq!(proj_a_after.name, "项目A");
    assert_eq!(proj_a_after.description, "独立库A");

    let remaining = core
        .list_projects(ListProjectsQuery::default())
        .await
        .expect("list remaining");
    assert_eq!(remaining.len(), 1);
    assert_eq!(remaining[0].id, proj_a.id);

    core.shutdown().await;
}

#[tokio::test]
async fn test_input_validation_and_security_boundaries() {
    let temp = TempDir::new().expect("temp dir");
    let core = ManjuCore::initialize(temp.path().to_path_buf())
        .await
        .expect("init core");

    // Empty name
    let err = core
        .create_project(CreateProjectInput {
            name: "   ".to_string(),
            description: String::new(),
            source_title: String::new(),
            adaptation_type: None,
            target_episode_duration: Some(120),
            fidelity_level: None,
            narrative_style: None,
            pacing: None,
        })
        .await
        .unwrap_err();
    assert_eq!(err.code(), "VALIDATION_ERROR");

    // Path traversal attempt in project name
    let err = core
        .create_project(CreateProjectInput {
            name: "../evil".to_string(),
            description: String::new(),
            source_title: String::new(),
            adaptation_type: None,
            target_episode_duration: Some(120),
            fidelity_level: None,
            narrative_style: None,
            pacing: None,
        })
        .await
        .unwrap_err();
    assert_eq!(err.code(), "VALIDATION_ERROR");

    // Out-of-range duration
    let err = core
        .create_project(CreateProjectInput {
            name: "合法名称".to_string(),
            description: String::new(),
            source_title: String::new(),
            adaptation_type: None,
            target_episode_duration: Some(300),
            fidelity_level: None,
            narrative_style: None,
            pacing: None,
        })
        .await
        .unwrap_err();
    assert_eq!(err.code(), "VALIDATION_ERROR");

    // Invalid UUID on lookup
    let err = core.get_project("../../etc/passwd").await.unwrap_err();
    assert_eq!(err.code(), "VALIDATION_ERROR");

    // Wrong confirm_name on delete
    let proj = core
        .create_project(CreateProjectInput {
            name: "安全删除测试".to_string(),
            description: String::new(),
            source_title: String::new(),
            adaptation_type: None,
            target_episode_duration: Some(120),
            fidelity_level: None,
            narrative_style: None,
            pacing: None,
        })
        .await
        .expect("create");

    let err = core
        .delete_project(DeleteProjectInput {
            id: proj.id.clone(),
            confirm_name: "错误名称".to_string(),
        })
        .await
        .unwrap_err();
    assert_eq!(err.code(), "VALIDATION_ERROR");

    core.shutdown().await;
}
