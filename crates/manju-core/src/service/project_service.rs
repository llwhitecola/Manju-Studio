use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use chrono::Utc;
use sqlx::{Row, SqlitePool};
use tokio::sync::RwLock;
use tracing::{info, warn};
use uuid::Uuid;

use crate::analysis::JobControlRegistry;
use crate::domain::{
    AppBootstrapInfo, CreateProjectInput, DeleteProjectInput, FidelityLevel, JobSummary,
    ListProjectsQuery, ModelProfileSummary, PROJECT_SUBDIRS, PrivacyMode, ProjectDetail,
    ProjectDirectoryHealth, ProjectStatus, ProjectSummary, UpdateProjectInput,
};
use crate::error::{ManjuError, ManjuResult};
use crate::repository::db::{
    open_and_migrate_app_db, open_and_migrate_project_db, verify_fts5_trigram,
};
use crate::security::SecretStore;
use crate::service::novel_service::StagedImportPreview;

const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

pub struct ManjuCore {
    data_root: PathBuf,
    app_db_path: PathBuf,
    logs_dir: PathBuf,
    projects_dir: PathBuf,
    secret_store: SecretStore,
    app_pool: SqlitePool,
    project_pools: Arc<RwLock<HashMap<String, SqlitePool>>>,
    staged_previews: Arc<RwLock<HashMap<String, StagedImportPreview>>>,
    job_controls: Arc<JobControlRegistry>,
    pub(crate) backup_file_operations: tokio::sync::Mutex<()>,
    fts5_trigram_ready: bool,
}

impl ManjuCore {
    pub async fn initialize(data_root: PathBuf) -> ManjuResult<Self> {
        std::fs::create_dir_all(&data_root)?;
        let canonical_root = dunce::canonicalize(&data_root)?;

        let config_dir = canonical_root.join("Config");
        let secrets_dir = config_dir.join("secrets");
        let logs_dir = canonical_root.join("Logs");
        let models_dir = canonical_root.join("Models");
        let projects_dir = canonical_root.join("Projects");

        for dir in [
            &config_dir,
            &secrets_dir,
            &logs_dir,
            &models_dir,
            &projects_dir,
        ] {
            std::fs::create_dir_all(dir)?;
        }

        let app_db_path = config_dir.join("app.db");
        let app_pool = open_and_migrate_app_db(&app_db_path).await?;
        let fts5_trigram_ready = verify_fts5_trigram(&app_pool).await?;

        if !fts5_trigram_ready {
            warn!("SQLite FTS5 trigram self-check returned false");
        }

        // Seed default privacy mode if not set
        let now = now_utc_iso();
        sqlx::query(
            "INSERT OR IGNORE INTO app_settings (key, value_json, updated_at) VALUES ('privacy_mode', '\"local_only\"', ?)",
        )
        .bind(&now)
        .execute(&app_pool)
        .await?;

        info!(
            data_root = %canonical_root.display(),
            fts5_trigram_ready = fts5_trigram_ready,
            "ManjuCore initialized"
        );

        let secret_store = SecretStore::new(secrets_dir)?;

        Ok(Self {
            data_root: canonical_root,
            app_db_path,
            logs_dir,
            projects_dir,
            secret_store,
            app_pool,
            project_pools: Arc::new(RwLock::new(HashMap::new())),
            staged_previews: Arc::new(RwLock::new(HashMap::new())),
            job_controls: Arc::new(JobControlRegistry::default()),
            backup_file_operations: tokio::sync::Mutex::new(()),
            fts5_trigram_ready,
        })
    }

    pub fn job_controls(&self) -> &JobControlRegistry {
        &self.job_controls
    }

    pub fn secret_store(&self) -> &SecretStore {
        &self.secret_store
    }

    pub(crate) async fn store_staged_preview(&self, id: String, preview: StagedImportPreview) {
        let mut cache = self.staged_previews.write().await;
        if cache.len() >= 8
            && let Some(first_key) = cache.keys().next().cloned()
        {
            cache.remove(&first_key);
        }
        cache.insert(id, preview);
    }

    pub(crate) async fn get_staged_preview(&self, id: &str) -> Option<StagedImportPreview> {
        self.staged_previews.read().await.get(id).cloned()
    }

    pub(crate) async fn remove_staged_preview(&self, id: &str) {
        self.staged_previews.write().await.remove(id);
    }

    pub fn data_root(&self) -> &Path {
        &self.data_root
    }

    pub fn app_db_path(&self) -> &Path {
        &self.app_db_path
    }

    pub fn logs_dir(&self) -> &Path {
        &self.logs_dir
    }

    pub fn projects_dir(&self) -> &Path {
        &self.projects_dir
    }

    pub fn app_pool(&self) -> &SqlitePool {
        &self.app_pool
    }

    pub async fn bootstrap_info(&self) -> ManjuResult<AppBootstrapInfo> {
        let privacy_mode = self.get_privacy_mode().await?;

        let active_project_count: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM project_registry WHERE status = 'active'")
                .fetch_one(&self.app_pool)
                .await?;

        let archived_project_count: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM project_registry WHERE status = 'archived'")
                .fetch_one(&self.app_pool)
                .await?;

        let model_profile_count: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM model_profiles WHERE enabled = 1")
                .fetch_one(&self.app_pool)
                .await?;

        let onboarding_raw: Option<String> = sqlx::query_scalar(
            "SELECT value_json FROM app_settings WHERE key = 'onboarding_completed'",
        )
        .fetch_optional(&self.app_pool)
        .await?;
        let onboarding_completed = onboarding_raw
            .as_deref()
            .and_then(|s| serde_json::from_str::<bool>(s).ok())
            .unwrap_or(false);

        Ok(AppBootstrapInfo {
            app_version: APP_VERSION.to_string(),
            data_root: self.data_root.to_string_lossy().to_string(),
            app_db_path: self.app_db_path.to_string_lossy().to_string(),
            logs_dir: self.logs_dir.to_string_lossy().to_string(),
            privacy_mode,
            fts5_trigram_ready: self.fts5_trigram_ready,
            active_project_count,
            archived_project_count,
            model_profile_count,
            onboarding_completed,
        })
    }

    pub async fn set_onboarding_completed(&self, completed: bool) -> ManjuResult<bool> {
        let now = now_utc_iso();
        let val = if completed { "true" } else { "false" };
        sqlx::query(
            "INSERT INTO app_settings (key, value_json, updated_at) VALUES ('onboarding_completed', ?, ?)
             ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json, updated_at = excluded.updated_at",
        )
        .bind(val)
        .bind(&now)
        .execute(&self.app_pool)
        .await?;
        Ok(completed)
    }

    pub async fn get_privacy_mode(&self) -> ManjuResult<PrivacyMode> {
        let raw: Option<String> =
            sqlx::query_scalar("SELECT value_json FROM app_settings WHERE key = 'privacy_mode'")
                .fetch_optional(&self.app_pool)
                .await?;

        let mode = match raw {
            Some(json_str) => serde_json::from_str::<String>(&json_str)
                .ok()
                .and_then(|s| PrivacyMode::parse(&s))
                .unwrap_or(PrivacyMode::LocalOnly),
            None => PrivacyMode::LocalOnly,
        };
        Ok(mode)
    }

    pub async fn set_privacy_mode(&self, mode: PrivacyMode) -> ManjuResult<PrivacyMode> {
        let now = now_utc_iso();
        let value_json = serde_json::to_string(mode.as_str())
            .map_err(|e| ManjuError::Internal(e.to_string()))?;

        sqlx::query(
            "INSERT INTO app_settings (key, value_json, updated_at) VALUES ('privacy_mode', ?, ?)
             ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json, updated_at = excluded.updated_at",
        )
        .bind(&value_json)
        .bind(&now)
        .execute(&self.app_pool)
        .await?;

        info!(privacy_mode = mode.as_str(), "Updated global privacy mode");
        Ok(mode)
    }

    pub async fn list_model_profiles(&self) -> ManjuResult<Vec<ModelProfileSummary>> {
        let rows = sqlx::query(
            "SELECT id, name, provider_type, base_url, model_name, api_key_reference, is_local, is_default, enabled
             FROM model_profiles
             ORDER BY is_default DESC, name ASC",
        )
        .fetch_all(&self.app_pool)
        .await?;

        let mut items = Vec::with_capacity(rows.len());
        for row in rows {
            let api_key_ref: Option<String> = row.try_get("api_key_reference")?;
            items.push(ModelProfileSummary {
                id: row.try_get("id")?,
                name: row.try_get("name")?,
                provider_type: row.try_get("provider_type")?,
                base_url: row.try_get("base_url")?,
                model_name: row.try_get("model_name")?,
                is_local: row.try_get::<i64, _>("is_local")? != 0,
                is_default: row.try_get::<i64, _>("is_default")? != 0,
                enabled: row.try_get::<i64, _>("enabled")? != 0,
                has_api_key: api_key_ref.is_some_and(|s| !s.is_empty()),
            });
        }
        Ok(items)
    }

    pub async fn list_projects(
        &self,
        query: ListProjectsQuery,
    ) -> ManjuResult<Vec<ProjectSummary>> {
        let search_trimmed = query
            .search
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| {
                let escaped = s
                    .replace('\\', "\\\\")
                    .replace('%', "\\%")
                    .replace('_', "\\_");
                format!("%{escaped}%")
            });

        let status_filter = query.status.map(|s| s.as_str().to_string());

        let rows = sqlx::query(
            "SELECT id, name, description, source_title, root_path, adaptation_type,
                    target_episode_duration, fidelity_level, status, last_opened_at,
                    created_at, updated_at
             FROM project_registry
             WHERE (?1 IS NULL OR status = ?1)
               AND (?2 IS NULL OR name LIKE ?2 ESCAPE '\\' OR description LIKE ?2 ESCAPE '\\' OR source_title LIKE ?2 ESCAPE '\\')
             ORDER BY updated_at DESC",
        )
        .bind(status_filter)
        .bind(search_trimmed)
        .fetch_all(&self.app_pool)
        .await?;

        let mut list = Vec::with_capacity(rows.len());
        for row in rows {
            let fidelity_raw: String = row.try_get("fidelity_level")?;
            let status_raw: String = row.try_get("status")?;
            list.push(ProjectSummary {
                id: row.try_get("id")?,
                name: row.try_get("name")?,
                description: row.try_get("description")?,
                source_title: row.try_get("source_title")?,
                root_path: row.try_get("root_path")?,
                adaptation_type: row.try_get("adaptation_type")?,
                target_episode_duration: row.try_get("target_episode_duration")?,
                fidelity_level: FidelityLevel::parse(&fidelity_raw)
                    .unwrap_or(FidelityLevel::Faithful),
                status: ProjectStatus::parse(&status_raw).unwrap_or(ProjectStatus::Active),
                last_opened_at: row.try_get("last_opened_at")?,
                created_at: row.try_get("created_at")?,
                updated_at: row.try_get("updated_at")?,
            });
        }
        Ok(list)
    }

    pub async fn create_project(&self, input: CreateProjectInput) -> ManjuResult<ProjectDetail> {
        let name = validate_project_name(&input.name)?;
        let description = validate_text_len(&input.description, 2000, "项目简介")?;
        let source_title = validate_text_len(&input.source_title, 200, "原著标题")?;
        let adaptation_type = validate_text_len(
            input.adaptation_type.as_deref().unwrap_or("AI 动漫漫剧"),
            100,
            "改编类型",
        )?;
        let target_duration = input.target_episode_duration.unwrap_or(120);
        validate_episode_duration(target_duration, 60, 180)?;
        let fidelity = input.fidelity_level.unwrap_or(FidelityLevel::Faithful);
        let narrative_style = validate_text_len(
            input.narrative_style.as_deref().unwrap_or("连续剧集"),
            100,
            "叙事方式",
        )?;
        let pacing = validate_text_len(
            input.pacing.as_deref().unwrap_or("中快节奏"),
            100,
            "叙事节奏",
        )?;

        let id = Uuid::new_v4().to_string();
        let now = now_utc_iso();
        let project_root = self.projects_dir.join(&id);
        std::fs::create_dir_all(&project_root)?;
        for subdir in PROJECT_SUBDIRS {
            std::fs::create_dir_all(project_root.join(subdir))?;
        }

        let canonical_project_root = self.validate_project_root(&project_root)?;
        let project_db_path = canonical_project_root.join("project.db");
        let project_pool = open_and_migrate_project_db(&project_db_path).await?;

        // 1. Write authoritative record to project.db
        let mut ptx = project_pool.begin().await?;
        sqlx::query(
            "INSERT INTO projects (
                id, name, description, source_title, adaptation_type,
                target_episode_duration, min_episode_duration, max_episode_duration,
                fidelity_level, narrative_style, pacing, language, status,
                created_at, updated_at
             ) VALUES (?, ?, ?, ?, ?, ?, 60, 180, ?, ?, ?, 'zh-CN', 'active', ?, ?)",
        )
        .bind(&id)
        .bind(&name)
        .bind(&description)
        .bind(&source_title)
        .bind(&adaptation_type)
        .bind(target_duration)
        .bind(fidelity.as_str())
        .bind(&narrative_style)
        .bind(&pacing)
        .bind(&now)
        .bind(&now)
        .execute(&mut *ptx)
        .await?;
        ptx.commit().await?;

        // 2. Register in app.db
        let root_path_str = canonical_project_root.to_string_lossy().to_string();
        let mut atx = self.app_pool.begin().await?;
        sqlx::query(
            "INSERT INTO project_registry (
                id, name, description, source_title, root_path, adaptation_type,
                target_episode_duration, fidelity_level, status, last_opened_at,
                created_at, updated_at
             ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, 'active', ?, ?, ?)",
        )
        .bind(&id)
        .bind(&name)
        .bind(&description)
        .bind(&source_title)
        .bind(&root_path_str)
        .bind(&adaptation_type)
        .bind(target_duration)
        .bind(fidelity.as_str())
        .bind(&now)
        .bind(&now)
        .bind(&now)
        .execute(&mut *atx)
        .await?;
        atx.commit().await?;

        {
            let mut pools = self.project_pools.write().await;
            pools.insert(id.clone(), project_pool);
        }

        info!(project_id = %id, name = %name, "Created project with isolated project.db");
        self.get_project(&id).await
    }

    pub async fn get_project(&self, id: &str) -> ManjuResult<ProjectDetail> {
        validate_uuid(id, "project_id")?;
        let root_path = self.lookup_project_root(id).await?;
        let pool = self.get_or_open_project_pool(id, &root_path).await?;

        // Update last_opened_at in app.db
        let now = now_utc_iso();
        sqlx::query("UPDATE project_registry SET last_opened_at = ? WHERE id = ?")
            .bind(&now)
            .bind(id)
            .execute(&self.app_pool)
            .await?;

        self.read_project_detail(&pool, id, &root_path).await
    }

    pub async fn update_project(&self, input: UpdateProjectInput) -> ManjuResult<ProjectDetail> {
        validate_uuid(&input.id, "project_id")?;
        let root_path = self.lookup_project_root(&input.id).await?;
        let pool = self.get_or_open_project_pool(&input.id, &root_path).await?;
        let current = self
            .read_project_detail(&pool, &input.id, &root_path)
            .await?;

        let name = match &input.name {
            Some(v) => validate_project_name(v)?,
            None => current.name,
        };
        let description = match &input.description {
            Some(v) => validate_text_len(v, 2000, "项目简介")?,
            None => current.description,
        };
        let source_title = match &input.source_title {
            Some(v) => validate_text_len(v, 200, "原著标题")?,
            None => current.source_title,
        };
        let adaptation_type = match &input.adaptation_type {
            Some(v) => validate_text_len(v, 100, "改编类型")?,
            None => current.adaptation_type,
        };
        let min_duration = input
            .min_episode_duration
            .unwrap_or(current.min_episode_duration);
        let max_duration = input
            .max_episode_duration
            .unwrap_or(current.max_episode_duration);
        let target_duration = input
            .target_episode_duration
            .unwrap_or(current.target_episode_duration);
        validate_episode_duration(target_duration, min_duration, max_duration)?;

        let fidelity = input.fidelity_level.unwrap_or(current.fidelity_level);
        let narrative_style = match &input.narrative_style {
            Some(v) => validate_text_len(v, 100, "叙事方式")?,
            None => current.narrative_style,
        };
        let pacing = match &input.pacing {
            Some(v) => validate_text_len(v, 100, "叙事节奏")?,
            None => current.pacing,
        };

        let now = now_utc_iso();

        let mut ptx = pool.begin().await?;
        sqlx::query(
            "UPDATE projects
             SET name = ?, description = ?, source_title = ?, adaptation_type = ?,
                 target_episode_duration = ?, min_episode_duration = ?, max_episode_duration = ?,
                 fidelity_level = ?, narrative_style = ?, pacing = ?, updated_at = ?
             WHERE id = ?",
        )
        .bind(&name)
        .bind(&description)
        .bind(&source_title)
        .bind(&adaptation_type)
        .bind(target_duration)
        .bind(min_duration)
        .bind(max_duration)
        .bind(fidelity.as_str())
        .bind(&narrative_style)
        .bind(&pacing)
        .bind(&now)
        .bind(&input.id)
        .execute(&mut *ptx)
        .await?;
        ptx.commit().await?;

        let mut atx = self.app_pool.begin().await?;
        sqlx::query(
            "UPDATE project_registry
             SET name = ?, description = ?, source_title = ?, adaptation_type = ?,
                 target_episode_duration = ?, fidelity_level = ?, updated_at = ?
             WHERE id = ?",
        )
        .bind(&name)
        .bind(&description)
        .bind(&source_title)
        .bind(&adaptation_type)
        .bind(target_duration)
        .bind(fidelity.as_str())
        .bind(&now)
        .bind(&input.id)
        .execute(&mut *atx)
        .await?;
        atx.commit().await?;

        info!(project_id = %input.id, "Updated project metadata");
        self.read_project_detail(&pool, &input.id, &root_path).await
    }

    pub async fn set_project_status(
        &self,
        id: &str,
        status: ProjectStatus,
    ) -> ManjuResult<ProjectDetail> {
        validate_uuid(id, "project_id")?;
        let root_path = self.lookup_project_root(id).await?;
        let pool = self.get_or_open_project_pool(id, &root_path).await?;
        let now = now_utc_iso();

        let mut ptx = pool.begin().await?;
        sqlx::query("UPDATE projects SET status = ?, updated_at = ? WHERE id = ?")
            .bind(status.as_str())
            .bind(&now)
            .bind(id)
            .execute(&mut *ptx)
            .await?;
        ptx.commit().await?;

        let mut atx = self.app_pool.begin().await?;
        sqlx::query("UPDATE project_registry SET status = ?, updated_at = ? WHERE id = ?")
            .bind(status.as_str())
            .bind(&now)
            .bind(id)
            .execute(&mut *atx)
            .await?;
        atx.commit().await?;

        info!(project_id = %id, status = status.as_str(), "Updated project status");
        self.read_project_detail(&pool, id, &root_path).await
    }

    pub async fn duplicate_project(
        &self,
        source_id: &str,
        new_name: Option<String>,
    ) -> ManjuResult<ProjectDetail> {
        let src = self.get_project(source_id).await?;
        let name = new_name.unwrap_or_else(|| format!("{} (副本)", src.name));
        self.create_project(CreateProjectInput {
            name,
            description: src.description,
            source_title: src.source_title,
            adaptation_type: Some(src.adaptation_type),
            target_episode_duration: Some(src.target_episode_duration),
            fidelity_level: Some(src.fidelity_level),
            narrative_style: Some(src.narrative_style),
            pacing: Some(src.pacing),
        })
        .await
    }

    pub(crate) fn project_backup_directory(&self, id: &str) -> ManjuResult<PathBuf> {
        validate_uuid(id, "project_id")?;
        let backups = self.data_root.join("Backups");
        let project_backups = backups.join(id);
        for path in [&backups, &project_backups] {
            if crate::security::is_symlink_or_reparse_point(path) {
                return Err(ManjuError::Security(
                    "备份目录包含符号链接或重新解析点".to_string(),
                ));
            }
            if !path.is_dir() {
                match std::fs::create_dir(path) {
                    Ok(()) => {}
                    Err(err)
                        if err.kind() == std::io::ErrorKind::AlreadyExists && path.is_dir() => {}
                    Err(err) => return Err(err.into()),
                }
            }
        }
        Ok(project_backups)
    }

    pub async fn delete_project(&self, input: DeleteProjectInput) -> ManjuResult<()> {
        let _file_operation = self.backup_file_operations.lock().await;
        validate_uuid(&input.id, "project_id")?;
        let detail = self.get_project(&input.id).await?;
        if input.confirm_name.trim() != detail.name {
            return Err(ManjuError::Validation(
                "二次确认失败：输入的项目名称与当前项目名称不一致".to_string(),
            ));
        }

        let root_path = PathBuf::from(&detail.root_path);
        let validated = self.validate_project_root(&root_path)?;
        let legacy = validated.join("backups");
        if crate::security::is_symlink_or_reparse_point(&legacy) {
            return Err(ManjuError::Security(
                "旧版备份目录是链接，请先将备份移至独立目录".to_string(),
            ));
        }
        if legacy.exists() && std::fs::read_dir(&legacy)?.next().transpose()?.is_some() {
            let preserved = self
                .project_backup_directory(&input.id)?
                .join(format!("legacy-{}", Uuid::new_v4()));
            std::fs::rename(&legacy, &preserved)?;
        }

        // Close cached project.db pool before removing directory on Windows
        if let Some(pool) = self.project_pools.write().await.remove(&input.id) {
            pool.close().await;
        }

        let mut atx = self.app_pool.begin().await?;
        sqlx::query("DELETE FROM project_registry WHERE id = ?")
            .bind(&input.id)
            .execute(&mut *atx)
            .await?;
        atx.commit().await?;

        if validated.exists() {
            let mut last_err = None;
            for _ in 0..8 {
                match std::fs::remove_dir_all(&validated) {
                    Ok(()) => {
                        last_err = None;
                        break;
                    }
                    Err(e) => {
                        last_err = Some(e);
                        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
                    }
                }
            }
            if let Some(e) = last_err {
                return Err(e.into());
            }
        }

        info!(project_id = %input.id, "Deleted project after explicit confirmation");
        Ok(())
    }

    pub async fn list_project_jobs(&self, project_id: &str) -> ManjuResult<Vec<JobSummary>> {
        validate_uuid(project_id, "project_id")?;
        let root_path = self.lookup_project_root(project_id).await?;
        let pool = self
            .get_or_open_project_pool(project_id, &root_path)
            .await?;

        let rows = sqlx::query(
            "SELECT id, project_id, task_type, status, progress, current_step, last_error, created_at, updated_at
             FROM jobs
             ORDER BY created_at DESC
             LIMIT 100",
        )
        .fetch_all(&pool)
        .await?;

        let mut jobs = Vec::with_capacity(rows.len());
        for row in rows {
            jobs.push(JobSummary {
                id: row.try_get("id")?,
                project_id: row.try_get("project_id")?,
                task_type: row.try_get("task_type")?,
                status: row.try_get("status")?,
                progress: row.try_get("progress")?,
                current_step: row.try_get("current_step")?,
                last_error: row.try_get("last_error")?,
                created_at: row.try_get("created_at")?,
                updated_at: row.try_get("updated_at")?,
            });
        }
        Ok(jobs)
    }

    pub async fn get_project_pool_for_id(&self, project_id: &str) -> ManjuResult<SqlitePool> {
        validate_uuid(project_id, "project_id")?;
        let root_path = self.lookup_project_root(project_id).await?;
        self.get_or_open_project_pool(project_id, &root_path).await
    }

    pub async fn shutdown(&self) {
        let mut pools = self.project_pools.write().await;
        for (_, pool) in pools.drain() {
            pool.close().await;
        }
        self.app_pool.close().await;
    }

    async fn lookup_project_root(&self, id: &str) -> ManjuResult<PathBuf> {
        let row: Option<String> =
            sqlx::query_scalar("SELECT root_path FROM project_registry WHERE id = ?")
                .bind(id)
                .fetch_optional(&self.app_pool)
                .await?;

        let path_str = row.ok_or_else(|| ManjuError::NotFound(format!("项目 {id} 不存在")))?;
        self.validate_project_root(Path::new(&path_str))
    }

    fn validate_project_root(&self, candidate: &Path) -> ManjuResult<PathBuf> {
        let canonical = dunce::canonicalize(candidate).map_err(|_| {
            ManjuError::Security(format!("项目路径不存在或不可访问: {}", candidate.display()))
        })?;

        if !canonical.starts_with(&self.projects_dir) || canonical == self.projects_dir {
            return Err(ManjuError::Security(
                "项目路径越界：必须在应用 Projects 目录内".to_string(),
            ));
        }

        Ok(canonical)
    }

    async fn get_or_open_project_pool(
        &self,
        id: &str,
        root_path: &Path,
    ) -> ManjuResult<SqlitePool> {
        if let Some(existing) = self.project_pools.read().await.get(id).cloned() {
            return Ok(existing);
        }

        // Double-checked locking: serialize cold-open + SQLx migration for the same project
        // so concurrent frontend IPC calls cannot race `PROJECT_MIGRATOR.run` or leak pools.
        let mut pools = self.project_pools.write().await;
        if let Some(existing) = pools.get(id).cloned() {
            return Ok(existing);
        }

        let db_path = root_path.join("project.db");
        let pool = open_and_migrate_project_db(&db_path).await?;
        pools.insert(id.to_string(), pool.clone());
        Ok(pool)
    }

    async fn read_project_detail(
        &self,
        pool: &SqlitePool,
        id: &str,
        root_path: &Path,
    ) -> ManjuResult<ProjectDetail> {
        let row = sqlx::query(
            "SELECT id, name, description, cover_path, source_title, adaptation_type,
                    target_episode_duration, min_episode_duration, max_episode_duration,
                    fidelity_level, narrative_style, pacing, language, status,
                    created_at, updated_at
             FROM projects
             WHERE id = ?",
        )
        .bind(id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| ManjuError::NotFound(format!("project.db 中未找到项目 {id}")))?;

        let chapter_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM chapters")
            .fetch_one(pool)
            .await?;
        let character_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM characters")
            .fetch_one(pool)
            .await?;
        let episode_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM episodes")
            .fetch_one(pool)
            .await?;
        let job_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM jobs")
            .fetch_one(pool)
            .await?;

        let fidelity_raw: String = row.try_get("fidelity_level")?;
        let status_raw: String = row.try_get("status")?;

        Ok(ProjectDetail {
            id: row.try_get("id")?,
            name: row.try_get("name")?,
            description: row.try_get("description")?,
            cover_path: row.try_get("cover_path")?,
            source_title: row.try_get("source_title")?,
            root_path: root_path.to_string_lossy().to_string(),
            adaptation_type: row.try_get("adaptation_type")?,
            target_episode_duration: row.try_get("target_episode_duration")?,
            min_episode_duration: row.try_get("min_episode_duration")?,
            max_episode_duration: row.try_get("max_episode_duration")?,
            fidelity_level: FidelityLevel::parse(&fidelity_raw).unwrap_or(FidelityLevel::Faithful),
            narrative_style: row.try_get("narrative_style")?,
            pacing: row.try_get("pacing")?,
            language: row.try_get("language")?,
            status: ProjectStatus::parse(&status_raw).unwrap_or(ProjectStatus::Active),
            created_at: row.try_get("created_at")?,
            updated_at: row.try_get("updated_at")?,
            directory_health: inspect_directory_health(root_path),
            chapter_count,
            character_count,
            episode_count,
            job_count,
        })
    }
}

fn inspect_directory_health(root_path: &Path) -> ProjectDirectoryHealth {
    let root_exists = root_path.is_dir();
    let project_db_exists = root_path.join("project.db").is_file();
    let mut existing_subdirs = Vec::new();
    let mut missing_subdirs = Vec::new();

    for subdir in PROJECT_SUBDIRS {
        if root_path.join(subdir).is_dir() {
            existing_subdirs.push(subdir.to_string());
        } else {
            missing_subdirs.push(subdir.to_string());
        }
    }

    ProjectDirectoryHealth {
        root_exists,
        project_db_exists,
        existing_subdirs,
        missing_subdirs,
    }
}

fn now_utc_iso() -> String {
    Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

fn validate_uuid(value: &str, field: &str) -> ManjuResult<()> {
    Uuid::parse_str(value)
        .map(|_| ())
        .map_err(|_| ManjuError::Validation(format!("{field} 必须是合法 UUID")))
}

fn validate_project_name(raw: &str) -> ManjuResult<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(ManjuError::Validation("项目名称不能为空".to_string()));
    }
    if trimmed.chars().count() > 120 {
        return Err(ManjuError::Validation(
            "项目名称长度不能超过 120 个字符".to_string(),
        ));
    }
    if trimmed.contains("..") || trimmed.contains('/') || trimmed.contains('\\') {
        return Err(ManjuError::Validation(
            "项目名称不能包含路径分隔符或 '..'".to_string(),
        ));
    }
    Ok(trimmed.to_string())
}

fn validate_text_len(raw: &str, max_chars: usize, field: &str) -> ManjuResult<String> {
    let trimmed = raw.trim();
    if trimmed.chars().count() > max_chars {
        return Err(ManjuError::Validation(format!(
            "{field}长度不能超过 {max_chars} 个字符"
        )));
    }
    Ok(trimmed.to_string())
}

fn validate_episode_duration(target: i64, min: i64, max: i64) -> ManjuResult<()> {
    if min < 30 || max > 300 || min > max {
        return Err(ManjuError::Validation(
            "单集时长范围不合法（最小需 >= 30 秒且不大于最大时长）".to_string(),
        ));
    }
    if !(60..=180).contains(&target) {
        return Err(ManjuError::Validation(
            "目标单集时长必须在 60～180 秒之间".to_string(),
        ));
    }
    if target < min || target > max {
        return Err(ManjuError::Validation(
            "目标单集时长必须位于最小和最大时长范围内".to_string(),
        ));
    }
    Ok(())
}
