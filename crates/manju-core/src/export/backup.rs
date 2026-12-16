use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use chrono::Utc;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tracing::info;
use uuid::Uuid;
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

use crate::domain::{PROJECT_SUBDIRS, ProjectDetail};
use crate::error::{ManjuError, ManjuResult};
use crate::import::zip_guard::validate_zip_archive;
use crate::repository::db::open_and_migrate_project_db;
use crate::service::ManjuCore;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupResultDto {
    pub backup_path: String,
    pub bytes_written: u64,
    pub file_count: usize,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct BackupManifest {
    format_version: u32,
    app_version: String,
    original_project_id: String,
    project_name: String,
    created_at: String,
    checksums: HashMap<String, String>,
}

impl ManjuCore {
    /// 生成 WAL 一致性项目备份包（.zip）：
    /// - 通过 SQLite `VACUUM INTO` 生成事务一致性 `project.db` 快照
    /// - 打包 `project.db`、`source/` 原始小说与 `manifest.json`（含 SHA-256）
    /// - 严禁包含 `app.db` 或任何 DPAPI 密钥密文
    pub async fn create_project_backup(
        &self,
        project_id: &str,
        output_path: Option<String>,
    ) -> ManjuResult<BackupResultDto> {
        let detail = self.get_project(project_id).await?;
        let pool = self.get_project_pool_for_id(project_id).await?;

        let now = Utc::now();
        let stamp = now.format("%Y%m%d_%H%M%S").to_string();
        let default_zip = Path::new(&detail.root_path)
            .join("backups")
            .join(format!("backup_{stamp}.zip"));
        let zip_path = output_path
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
            .unwrap_or(default_zip);

        if let Some(parent) = zip_path.parent() {
            std::fs::create_dir_all(parent)?;
        }

        // 1. Consistent WAL snapshot via VACUUM INTO
        let temp_snapshot_dir = Path::new(&detail.root_path)
            .join("cache")
            .join(format!("snap_{}", Uuid::new_v4()));
        std::fs::create_dir_all(&temp_snapshot_dir)?;
        let snapshot_db = temp_snapshot_dir.join("project.db");
        let escaped_path = snapshot_db.to_string_lossy().replace('\'', "''");
        let vacuum_sql = format!("VACUUM INTO '{escaped_path}'");

        let vacuum_res = sqlx::query(&vacuum_sql).execute(&pool).await;
        if let Err(e) = vacuum_res {
            let _ = std::fs::remove_dir_all(&temp_snapshot_dir);
            return Err(e.into());
        }

        // 2. Zip snapshot DB + source/ files + manifest.json (strictly NO secrets!)
        let project_root = PathBuf::from(&detail.root_path);
        let project_name = detail.name.clone();
        let pid_owned = project_id.to_string();
        let zip_path_clone = zip_path.clone();
        let created_at = now.to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
        let created_at_clone = created_at.clone();

        let (bytes_written, file_count) =
            tokio::task::spawn_blocking(move || -> ManjuResult<(u64, usize)> {
                let file = File::create(&zip_path_clone)?;
                let mut zip = ZipWriter::new(file);
                let opts = SimpleFileOptions::default()
                    .compression_method(zip::CompressionMethod::Deflated);

                let mut checksums = HashMap::new();
                let mut count = 0_usize;

                // Add consistent project.db
                let db_bytes = std::fs::read(&snapshot_db)?;
                checksums.insert("project.db".to_string(), sha256_bytes(&db_bytes));
                zip.start_file("project.db", opts)
                    .map_err(|e| ManjuError::Io(e.to_string()))?;
                zip.write_all(&db_bytes)?;
                count += 1;

                // Add source/ files
                let source_dir = project_root.join("source");
                if source_dir.is_dir() {
                    for entry in std::fs::read_dir(&source_dir)? {
                        let entry = entry?;
                        let p = entry.path();
                        if p.is_file()
                            && let Some(fname) = p.file_name().and_then(|s| s.to_str())
                        {
                            let rel = format!("source/{fname}");
                            let data = std::fs::read(&p)?;
                            checksums.insert(rel.clone(), sha256_bytes(&data));
                            zip.start_file(&rel, opts)
                                .map_err(|e| ManjuError::Io(e.to_string()))?;
                            zip.write_all(&data)?;
                            count += 1;
                        }
                    }
                }

                let manifest = BackupManifest {
                    format_version: 1,
                    app_version: env!("CARGO_PKG_VERSION").to_string(),
                    original_project_id: pid_owned,
                    project_name,
                    created_at: created_at_clone,
                    checksums,
                };
                let manifest_bytes = serde_json::to_vec_pretty(&manifest)
                    .map_err(|e| ManjuError::Internal(e.to_string()))?;
                zip.start_file("manifest.json", opts)
                    .map_err(|e| ManjuError::Io(e.to_string()))?;
                zip.write_all(&manifest_bytes)?;
                count += 1;

                zip.finish().map_err(|e| ManjuError::Io(e.to_string()))?;
                let meta = std::fs::metadata(&zip_path_clone)?;
                Ok((meta.len(), count))
            })
            .await
            .map_err(|e| ManjuError::Internal(e.to_string()))??;

        let _ = std::fs::remove_dir_all(&temp_snapshot_dir);

        info!(
            project_id = %project_id,
            backup_path = %zip_path.display(),
            bytes = bytes_written,
            "Created consistent project backup"
        );

        Ok(BackupResultDto {
            backup_path: zip_path.to_string_lossy().to_string(),
            bytes_written,
            file_count,
            created_at,
        })
    }

    /// 从一致性备份包恢复为独立项目（分配新目录、校验 SHA-256、注册至 app.db）。
    pub async fn restore_project_backup(
        &self,
        backup_zip_path: &str,
        override_name: Option<String>,
    ) -> ManjuResult<ProjectDetail> {
        let zip_path = PathBuf::from(backup_zip_path);
        if !zip_path.is_file() {
            return Err(ManjuError::Validation(format!(
                "备份文件不存在: {backup_zip_path}"
            )));
        }

        let restore_dir_id = Uuid::new_v4().to_string();
        let target_root = self.projects_dir().join(&restore_dir_id);
        std::fs::create_dir_all(&target_root)?;
        for sub in PROJECT_SUBDIRS {
            std::fs::create_dir_all(target_root.join(sub))?;
        }

        let target_root_clone = target_root.clone();
        let manifest: BackupManifest =
            tokio::task::spawn_blocking(move || -> ManjuResult<BackupManifest> {
                let file = File::open(&zip_path)?;
                let mut archive = ZipArchive::new(file)
                    .map_err(|e| ManjuError::Import(format!("无效的备份 ZIP 包: {e}")))?;
                validate_zip_archive(&mut archive)?;

                // Read manifest.json
                let mut manifest_bytes = Vec::new();
                archive
                    .by_name("manifest.json")
                    .map_err(|_| ManjuError::Import("备份包缺少 manifest.json".to_string()))?
                    .read_to_end(&mut manifest_bytes)?;
                let manifest: BackupManifest = serde_json::from_slice(&manifest_bytes)
                    .map_err(|e| ManjuError::Import(format!("解析 manifest.json 失败: {e}")))?;

                for (rel_path, expected_hash) in &manifest.checksums {
                    if rel_path != "project.db" && !rel_path.starts_with("source/") {
                        return Err(ManjuError::Security(format!(
                            "备份包包含非白名单条目: {rel_path}"
                        )));
                    }
                    let mut data = Vec::new();
                    archive
                        .by_name(rel_path)
                        .map_err(|_| ManjuError::Import(format!("备份包缺少文件: {rel_path}")))?
                        .read_to_end(&mut data)?;
                    let actual = sha256_bytes(&data);
                    if &actual != expected_hash {
                        return Err(ManjuError::Import(format!(
                            "备份文件 {rel_path} SHA-256 校验失败，文件可能已损坏"
                        )));
                    }
                    let out_file = target_root_clone.join(rel_path);
                    if let Some(p) = out_file.parent() {
                        std::fs::create_dir_all(p)?;
                    }
                    std::fs::write(&out_file, &data)?;
                }

                Ok(manifest)
            })
            .await
            .map_err(|e| ManjuError::Internal(e.to_string()))??;

        // Open restored project.db, read its original project_id (or keep it if unique in app.db)
        let db_path = target_root.join("project.db");
        let pool = open_and_migrate_project_db(&db_path).await?;
        let orig_id: String = sqlx::query_scalar("SELECT id FROM projects LIMIT 1")
            .fetch_one(&pool)
            .await?;
        let orig_name: String = sqlx::query_scalar("SELECT name FROM projects LIMIT 1")
            .fetch_one(&pool)
            .await?;
        let orig_desc: String = sqlx::query_scalar("SELECT description FROM projects LIMIT 1")
            .fetch_one(&pool)
            .await?;
        let orig_src: String = sqlx::query_scalar("SELECT source_title FROM projects LIMIT 1")
            .fetch_one(&pool)
            .await?;
        let orig_dur: i64 =
            sqlx::query_scalar("SELECT target_episode_duration FROM projects LIMIT 1")
                .fetch_one(&pool)
                .await?;
        let orig_fid: String = sqlx::query_scalar("SELECT fidelity_level FROM projects LIMIT 1")
            .fetch_one(&pool)
            .await?;

        // Check if orig_id already exists in app.db
        let exists: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM project_registry WHERE id = ?")
            .bind(&orig_id)
            .fetch_one(self.app_pool())
            .await?;

        if exists > 0 {
            pool.close().await;
            let _ = std::fs::remove_dir_all(&target_root);
            return Err(ManjuError::Conflict(format!(
                "项目 ID {orig_id}（{}）已存在于当前工作区，请先删除或备份原项目后再恢复",
                manifest.project_name
            )));
        }

        let final_name = override_name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(&orig_name)
            .to_string();

        let now = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
        if final_name != orig_name {
            sqlx::query("UPDATE projects SET name = ?, updated_at = ? WHERE id = ?")
                .bind(&final_name)
                .bind(&now)
                .bind(&orig_id)
                .execute(&pool)
                .await?;
        }
        pool.close().await;

        let canonical_root = dunce::canonicalize(&target_root)?;
        sqlx::query(
            "INSERT INTO project_registry (
                id, name, description, source_title, root_path, adaptation_type,
                target_episode_duration, fidelity_level, status, last_opened_at,
                created_at, updated_at
             ) VALUES (?, ?, ?, ?, ?, 'AI 动漫漫剧', ?, ?, 'active', ?, ?, ?)",
        )
        .bind(&orig_id)
        .bind(&final_name)
        .bind(&orig_desc)
        .bind(&orig_src)
        .bind(canonical_root.to_string_lossy().to_string())
        .bind(orig_dur)
        .bind(&orig_fid)
        .bind(&now)
        .bind(&now)
        .bind(&now)
        .execute(self.app_pool())
        .await?;

        info!(project_id = %orig_id, restored_dir = %canonical_root.display(), "Restored project from backup");
        self.get_project(&orig_id).await
    }
}

fn sha256_bytes(data: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(data);
    hex::encode(h.finalize())
}
