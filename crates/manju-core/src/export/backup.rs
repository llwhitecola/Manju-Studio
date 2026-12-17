use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use chrono::Utc;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::{Connection, sqlite::SqliteConnectOptions};
use tracing::info;
use uuid::Uuid;
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

use crate::domain::{PROJECT_SUBDIRS, ProjectDetail};
use crate::error::{ManjuError, ManjuResult};
use crate::import::zip_guard::MAX_ZIP_ENTRIES;
use crate::repository::db::open_and_migrate_project_db;
use crate::security::{
    is_symlink_or_reparse_point, validate_safe_input_path, validate_safe_output_path,
};
use crate::service::ManjuCore;

const MAX_BACKUP_ENTRY_BYTES: u64 = 256 * 1024 * 1024;
const MAX_BACKUP_TOTAL_BYTES: u64 = 1024 * 1024 * 1024;
const MAX_MANIFEST_BYTES: u64 = 4 * 1024 * 1024;

fn backup_entry_limit(name: &str) -> ManjuResult<u64> {
    match name {
        "manifest.json" => Ok(MAX_MANIFEST_BYTES),
        "project.db" => Ok(MAX_BACKUP_ENTRY_BYTES),
        _ if name.strip_prefix("source/").is_some_and(|file| {
            !file.is_empty()
                && file != "."
                && file != ".."
                && !file.contains(['/', '\\', ':'])
                && !file.ends_with(['.', ' '])
        }) =>
        {
            Ok(MAX_BACKUP_ENTRY_BYTES)
        }
        _ if name
            .strip_prefix("bible/visual/characters/")
            .is_some_and(|rest| {
                !rest.is_empty()
                    && !rest.contains(['\\', ':'])
                    && rest.split('/').all(|seg| {
                        !seg.is_empty() && seg != "." && seg != ".." && !seg.ends_with(['.', ' '])
                    })
            }) =>
        {
            Ok(MAX_BACKUP_ENTRY_BYTES)
        }
        _ => Err(ManjuError::Security(format!("备份包含非法路径：{name}"))),
    }
}

#[derive(Default)]
struct BackupBudget {
    entries: usize,
    bytes: u64,
}

impl BackupBudget {
    fn entry_limit(&mut self, name: &str) -> ManjuResult<u64> {
        self.entries += 1;
        if self.entries > MAX_ZIP_ENTRIES {
            return Err(ManjuError::Validation(format!(
                "备份最多包含 {MAX_ZIP_ENTRIES} 个文件"
            )));
        }
        Ok(backup_entry_limit(name)?.min(MAX_BACKUP_TOTAL_BYTES - self.bytes))
    }

    fn transfer(
        &mut self,
        name: &str,
        declared_size: u64,
        reader: impl Read,
        mut output: impl Write,
    ) -> ManjuResult<String> {
        let limit = self.entry_limit(name)?;
        let too_large = || {
            ManjuError::Validation(format!(
                "备份文件 {name} 超过剩余大小上限（{limit} 字节，单文件最多 256 MiB，合计最多 1 GiB）"
            ))
        };
        if declared_size > limit {
            return Err(too_large());
        }
        let mut reader = reader.take(limit + 1);
        let mut hash = Sha256::new();
        let mut buffer = [0; 64 * 1024];
        let mut size = 0;
        loop {
            let count = reader.read(&mut buffer)?;
            if count == 0 {
                break;
            }
            size += count as u64;
            if size > limit {
                return Err(too_large());
            }
            hash.update(&buffer[..count]);
            output.write_all(&buffer[..count])?;
        }
        if size != declared_size {
            return Err(ManjuError::Import(format!(
                "备份文件 {name} 的实际大小与记录不符"
            )));
        }
        self.bytes += size;
        Ok(hex::encode(hash.finalize()))
    }
}

/// RAII cleanup guard so temporary snapshot/restore directories never leak on error.
struct DirCleanupGuard {
    path: Option<PathBuf>,
}

impl DirCleanupGuard {
    fn new(path: PathBuf) -> Self {
        Self { path: Some(path) }
    }
    fn disarm(&mut self) {
        self.path = None;
    }
}

impl Drop for DirCleanupGuard {
    fn drop(&mut self) {
        if let Some(p) = &self.path {
            let _ = std::fs::remove_dir_all(p);
        }
    }
}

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
        let _file_operation = self.backup_file_operations.lock().await;
        let detail = self.get_project(project_id).await?;
        let pool = self.get_project_pool_for_id(project_id).await?;

        let now = Utc::now();
        let stamp = now.format("%Y%m%d_%H%M%S").to_string();
        let default_backups_dir = self.project_backup_directory(project_id)?;
        let default_zip =
            default_backups_dir.join(format!("backup_{stamp}_{}.zip", Uuid::new_v4()));
        let zip_path = match output_path
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            Some(custom) => {
                validate_safe_output_path(custom, self.data_root(), &default_backups_dir, "zip")?
            }
            None => default_zip,
        };

        if let Some(parent) = zip_path.parent() {
            std::fs::create_dir_all(parent)?;
        }

        // 1. Consistent WAL snapshot via VACUUM INTO (with RAII cleanup guard)
        let temp_snapshot_dir = Path::new(&detail.root_path)
            .join("cache")
            .join(format!("snap_{}", Uuid::new_v4()));
        std::fs::create_dir_all(&temp_snapshot_dir)?;
        let snapshot_db = temp_snapshot_dir.join("project.db");
        let snap_guard = DirCleanupGuard::new(temp_snapshot_dir);
        let escaped_path = snapshot_db.to_string_lossy().replace('\'', "''");
        let vacuum_sql = format!("VACUUM INTO '{escaped_path}'");

        sqlx::query(&vacuum_sql).execute(&pool).await?;
        let mut snapshot = sqlx::SqliteConnection::connect_with(
            &SqliteConnectOptions::new()
                .filename(&snapshot_db)
                .read_only(true),
        )
        .await?;
        let sources: Vec<String> =
            sqlx::query_scalar("SELECT DISTINCT stored_rel_path FROM source_documents")
                .fetch_all(&mut snapshot)
                .await?;
        let visual_assets: Vec<String> =
            sqlx::query_scalar("SELECT DISTINCT relative_path FROM character_visual_assets")
                .fetch_all(&mut snapshot)
                .await
                .unwrap_or_default();
        snapshot.close().await?;

        // 2. Zip snapshot DB + source/ files + manifest.json (strictly NO secrets!)
        let project_root = PathBuf::from(&detail.root_path);
        let project_name = detail.name.clone();
        let pid_owned = project_id.to_string();
        let zip_path_clone = zip_path.clone();
        let created_at = now.to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
        let created_at_clone = created_at.clone();

        let (bytes_written, file_count) =
            tokio::task::spawn_blocking(move || -> ManjuResult<(u64, usize)> {
                let _snap_guard = snap_guard;
                let parent = zip_path_clone
                    .parent()
                    .filter(|p| !p.as_os_str().is_empty())
                    .unwrap_or(Path::new("."));
                let mut temp = tempfile::NamedTempFile::new_in(parent)?;
                let mut zip = ZipWriter::new(temp.as_file_mut());
                let opts = SimpleFileOptions::default()
                    .compression_method(zip::CompressionMethod::Deflated);

                let mut checksums = HashMap::new();
                let mut budget = BackupBudget::default();
                let mut add_file = |name: &str, path: &Path| -> ManjuResult<()> {
                    let file = File::open(path)?;
                    let size = file.metadata()?.len();
                    zip.start_file(name, opts)
                        .map_err(|e| ManjuError::Io(e.to_string()))?;
                    let hash = budget.transfer(name, size, file, &mut zip)?;
                    checksums.insert(name.to_string(), hash);
                    Ok(())
                };

                add_file("project.db", &snapshot_db)?;
                let source_dir = project_root.join("source");
                if !sources.is_empty() && is_symlink_or_reparse_point(&source_dir) {
                    return Err(ManjuError::Security(
                        "原著归档目录是符号链接或重新解析点".to_string(),
                    ));
                }
                for name in sources {
                    if !name.starts_with("source/") {
                        return Err(ManjuError::Security(
                            "原著归档路径不在 source 目录".to_string(),
                        ));
                    }
                    backup_entry_limit(&name)?;
                    let path = project_root.join(&name);
                    if is_symlink_or_reparse_point(&path) || !path.is_file() {
                        return Err(ManjuError::Import(format!("无法读取归档原著：{name}")));
                    }
                    add_file(&name, &path)?;
                }

                for rel in visual_assets {
                    let norm = rel.replace('\\', "/");
                    backup_entry_limit(&norm)?;
                    let path = project_root.join(&norm);
                    if is_symlink_or_reparse_point(&path) || !path.is_file() {
                        return Err(ManjuError::Import(format!(
                            "无法读取人物视觉参考图片：{norm}"
                        )));
                    }
                    add_file(&norm, &path)?;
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
                budget.transfer(
                    "manifest.json",
                    manifest_bytes.len() as u64,
                    manifest_bytes.as_slice(),
                    &mut zip,
                )?;
                zip.finish().map_err(|e| ManjuError::Io(e.to_string()))?;
                temp.as_file().sync_all()?;
                let bytes = temp.as_file().metadata()?.len();
                temp.persist(&zip_path_clone).map_err(|e| e.error)?;
                Ok((bytes, budget.entries))
            })
            .await
            .map_err(|e| ManjuError::Internal(e.to_string()))??;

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
        let zip_path = validate_safe_input_path(backup_zip_path, &["zip"])?;

        let restore_dir_id = Uuid::new_v4().to_string();
        let target_root = self.projects_dir().join(&restore_dir_id);
        std::fs::create_dir_all(&target_root)?;
        let mut restore_guard = DirCleanupGuard::new(target_root.clone());
        for sub in PROJECT_SUBDIRS {
            std::fs::create_dir_all(target_root.join(sub))?;
        }

        let target_root_clone = target_root.clone();
        let manifest: BackupManifest =
            tokio::task::spawn_blocking(move || -> ManjuResult<BackupManifest> {
                let file = File::open(&zip_path)?;
                let mut archive = ZipArchive::new(file)
                    .map_err(|e| ManjuError::Import(format!("无效的备份 ZIP 包: {e}")))?;
                if archive.len() > MAX_ZIP_ENTRIES {
                    return Err(ManjuError::Import(format!(
                        "备份最多包含 {MAX_ZIP_ENTRIES} 个文件"
                    )));
                }

                let mut budget = BackupBudget::default();
                let mut manifest_bytes = Vec::new();
                let manifest_entry = archive
                    .by_name("manifest.json")
                    .map_err(|e| ManjuError::Import(format!("无法打开备份清单：{e}")))?;
                budget.transfer(
                    "manifest.json",
                    manifest_entry.size(),
                    manifest_entry,
                    &mut manifest_bytes,
                )?;
                let manifest: BackupManifest = serde_json::from_slice(&manifest_bytes)
                    .map_err(|e| ManjuError::Import(format!("解析 manifest.json 失败: {e}")))?;

                if manifest.format_version != 1
                    || !manifest.checksums.contains_key("project.db")
                    || manifest.checksums.len() + 1 != archive.len()
                {
                    return Err(ManjuError::Import(
                        "备份格式不受支持或清单与文件不符".to_string(),
                    ));
                }

                for (rel_path, expected_hash) in &manifest.checksums {
                    if rel_path == "manifest.json" {
                        return Err(ManjuError::Import("备份清单包含自身校验条目".to_string()));
                    }
                    backup_entry_limit(rel_path)?;
                    let entry = archive.by_name(rel_path).map_err(|e| {
                        ManjuError::Import(format!("无法打开备份文件 {rel_path}：{e}"))
                    })?;
                    let out_file = target_root_clone.join(rel_path);
                    if let Some(parent) = out_file.parent() {
                        std::fs::create_dir_all(parent)?;
                    }
                    let output = File::options()
                        .write(true)
                        .create_new(true)
                        .open(&out_file)?;
                    let actual = budget.transfer(rel_path, entry.size(), entry, output)?;
                    if &actual != expected_hash {
                        return Err(ManjuError::Import(format!(
                            "备份文件 {rel_path} SHA-256 校验失败，文件可能已损坏"
                        )));
                    }
                }

                Ok(manifest)
            })
            .await
            .map_err(|e| ManjuError::Internal(e.to_string()))??;

        // Open restored project.db, verify integrity & UUID
        let db_path = target_root.join("project.db");
        let pool = open_and_migrate_project_db(&db_path).await?;
        let integrity: String = sqlx::query_scalar("PRAGMA integrity_check")
            .fetch_one(&pool)
            .await?;
        if integrity != "ok" {
            pool.close().await;
            return Err(ManjuError::Import(format!(
                "恢复的 project.db 完整性校验失败: {integrity}"
            )));
        }

        // Verify all referenced character visual assets exist on disk (no silent missing images)
        let restored_assets: Vec<String> =
            sqlx::query_scalar("SELECT DISTINCT relative_path FROM character_visual_assets")
                .fetch_all(&pool)
                .await
                .unwrap_or_default();
        for rel in restored_assets {
            let norm = rel.replace('\\', "/");
            if backup_entry_limit(&norm).is_err() || !target_root.join(&norm).is_file() {
                pool.close().await;
                return Err(ManjuError::Import(format!(
                    "恢复的人物视觉参考图片缺失或路径非法：{norm}"
                )));
            }
        }

        let orig_id: String = sqlx::query_scalar("SELECT id FROM projects LIMIT 1")
            .fetch_one(&pool)
            .await?;
        if Uuid::parse_str(&orig_id).is_err() {
            pool.close().await;
            return Err(ManjuError::Security(format!(
                "恢复的 project.db 中项目 ID 格式非法: {orig_id}"
            )));
        }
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
            return Err(ManjuError::Conflict(format!(
                "项目 ID {orig_id}（{}）已存在于当前工作区，请在另一工作区恢复，或保留备份后移除原项目再恢复",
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

        restore_guard.disarm();
        let _ = self.recover_stale_jobs(&orig_id).await;

        info!(project_id = %orig_id, restored_dir = %canonical_root.display(), "Restored project from backup");
        self.get_project(&orig_id).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backup_limits_allow_exact_boundary_and_reject_extra_bytes() {
        let total = MAX_BACKUP_TOTAL_BYTES;
        let mut budget = BackupBudget {
            entries: 0,
            bytes: total - 10,
        };
        let ten_bytes = [0; 10];
        assert!(
            budget
                .transfer("project.db", 10, ten_bytes.as_slice(), std::io::sink())
                .is_ok()
        );
        assert!(
            budget
                .transfer("source/test.txt", 1, [0].as_slice(), std::io::sink())
                .is_err()
        );

        let limit = MAX_MANIFEST_BYTES;
        let mut budget = BackupBudget::default();
        assert!(
            budget
                .transfer(
                    "manifest.json",
                    limit,
                    std::io::repeat(0).take(limit),
                    std::io::sink()
                )
                .is_ok()
        );
        assert!(
            budget
                .transfer(
                    "manifest.json",
                    limit + 1,
                    std::io::empty(),
                    std::io::sink()
                )
                .is_err()
        );
        assert!(
            budget
                .transfer(
                    "project.db",
                    MAX_BACKUP_ENTRY_BYTES + 1,
                    std::io::empty(),
                    std::io::sink()
                )
                .is_err()
        );
        assert!(
            budget
                .transfer(
                    "manifest.json",
                    limit,
                    std::io::repeat(0).take(limit + 1),
                    std::io::sink()
                )
                .is_err()
        );
    }
}
