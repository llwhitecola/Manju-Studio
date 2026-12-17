use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex as StdMutex, OnceLock};
use std::time::Duration;

use sha2::{Digest, Sha384};
use sqlx::SqlitePool;
use sqlx::migrate::Migrator;
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous};
use tokio::sync::Mutex as AsyncMutex;

use crate::error::ManjuResult;

pub static APP_MIGRATOR: Migrator = sqlx::migrate!("./migrations/app");
pub static PROJECT_MIGRATOR: Migrator = sqlx::migrate!("./migrations/project");

fn migration_lock_for_path(db_path: &Path) -> Arc<AsyncMutex<()>> {
    static LOCKS: OnceLock<StdMutex<HashMap<PathBuf, Arc<AsyncMutex<()>>>>> = OnceLock::new();
    // Canonicalize the parent directory (which exists or is created before opening) plus the
    // file name so the lock key is identical before and after the SQLite file is first created.
    let key = match (db_path.parent(), db_path.file_name()) {
        (Some(parent), Some(name)) => {
            let _ = std::fs::create_dir_all(parent);
            dunce::canonicalize(parent)
                .unwrap_or_else(|_| parent.to_path_buf())
                .join(name)
        }
        _ => dunce::canonicalize(db_path).unwrap_or_else(|_| db_path.to_path_buf()),
    };
    let mut map = LOCKS
        .get_or_init(|| StdMutex::new(HashMap::new()))
        .lock()
        .expect("migration lock map poisoned");
    map.entry(key)
        .or_insert_with(|| Arc::new(AsyncMutex::new(())))
        .clone()
}

pub async fn open_sqlite_pool(db_path: &Path, max_connections: u32) -> ManjuResult<SqlitePool> {
    if let Some(parent) = db_path.parent() {
        std::fs::create_dir_all(parent)?;
    }

    // Use `.filename(db_path)` directly instead of `sqlite://` URI parsing so paths
    // containing `#`, `?`, or `%` work safely on Windows/POSIX.
    let options = SqliteConnectOptions::new()
        .filename(db_path)
        .create_if_missing(true)
        .foreign_keys(true)
        .journal_mode(SqliteJournalMode::Wal)
        .synchronous(SqliteSynchronous::Normal)
        .busy_timeout(Duration::from_millis(5000));

    let pool = SqlitePoolOptions::new()
        .max_connections(max_connections)
        .connect_with(options)
        .await?;

    Ok(pool)
}

pub async fn open_and_migrate_app_db(db_path: &Path) -> ManjuResult<SqlitePool> {
    let lock = migration_lock_for_path(db_path);
    let _guard = lock.lock().await;
    let pool = open_sqlite_pool(db_path, 4).await?;
    reconcile_eol_migration_checksums(&pool, &APP_MIGRATOR).await?;
    APP_MIGRATOR.run(&pool).await?;
    Ok(pool)
}

pub async fn open_and_migrate_project_db(db_path: &Path) -> ManjuResult<SqlitePool> {
    let lock = migration_lock_for_path(db_path);
    let _guard = lock.lock().await;
    let pool = open_sqlite_pool(db_path, 4).await?;
    reconcile_eol_migration_checksums(&pool, &PROJECT_MIGRATOR).await?;
    PROJECT_MIGRATOR.run(&pool).await?;
    Ok(pool)
}

/// Reconcile `_sqlx_migrations` checksums when an already-applied migration differs ONLY by
/// LF vs CRLF line endings (e.g. databases created by V1.0.1/V1.0.2 Windows builds before
/// `.gitattributes` enforced LF on `migrations/**/*.sql`).
///
/// Any checksum that does not match either the LF or CRLF SHA-384 of the embedded SQL is left
/// untouched so SQLx still rejects genuine tampering or corruption.
async fn reconcile_eol_migration_checksums(
    pool: &SqlitePool,
    migrator: &Migrator,
) -> ManjuResult<()> {
    let table_exists: Option<i64> = sqlx::query_scalar(
        "SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = '_sqlx_migrations'",
    )
    .fetch_optional(pool)
    .await?;

    if table_exists.is_none() {
        return Ok(());
    }

    let applied: Vec<(i64, Vec<u8>)> =
        sqlx::query_as("SELECT version, checksum FROM _sqlx_migrations")
            .fetch_all(pool)
            .await?;

    for (version, stored_checksum) in applied {
        let Some(migration) = migrator.iter().find(|m| m.version == version) else {
            continue;
        };
        if stored_checksum.as_slice() == migration.checksum.as_ref() {
            continue;
        }

        let lf_sql = migration.sql.replace("\r\n", "\n");
        let crlf_sql = lf_sql.replace('\n', "\r\n");
        let lf_checksum = Sha384::digest(lf_sql.as_bytes());
        let crlf_checksum = Sha384::digest(crlf_sql.as_bytes());

        if stored_checksum.as_slice() == lf_checksum.as_slice()
            || stored_checksum.as_slice() == crlf_checksum.as_slice()
        {
            sqlx::query("UPDATE _sqlx_migrations SET checksum = ?1 WHERE version = ?2")
                .bind(migration.checksum.as_ref())
                .bind(version)
                .execute(pool)
                .await?;
            tracing::info!(
                migration_version = version,
                "Normalized EOL-only checksum difference in _sqlx_migrations"
            );
        }
    }

    Ok(())
}

/// 启动自检：在单连接上确认 SQLite 编译支持 FTS5 且 trigram 分词器可用
pub async fn verify_fts5_trigram(pool: &SqlitePool) -> ManjuResult<bool> {
    let mut conn = pool.acquire().await?;
    let fts5_enabled: i64 = sqlx::query_scalar("SELECT sqlite_compileoption_used('ENABLE_FTS5')")
        .fetch_one(&mut *conn)
        .await?;

    if fts5_enabled == 0 {
        return Ok(false);
    }

    sqlx::query(
        "CREATE VIRTUAL TABLE IF NOT EXISTS temp._fts5_trigram_probe USING fts5(content, tokenize='trigram')",
    )
    .execute(&mut *conn)
    .await?;

    sqlx::query("DROP TABLE IF EXISTS temp._fts5_trigram_probe")
        .execute(&mut *conn)
        .await?;

    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::ManjuError;

    #[tokio::test]
    async fn test_reconcile_eol_migration_checksum_heals_crlf_and_rejects_tamper() {
        let dir = tempfile::tempdir().expect("tempdir");
        let db_path = dir.path().join("project.db");

        // 1. Create a migrated project database.
        let pool = open_and_migrate_project_db(&db_path)
            .await
            .expect("initial migrate");

        // 2. Replace migration 3's stored checksum with its CRLF SHA-384 (as produced by
        //    Windows builds before `.gitattributes` enforced LF).
        let m3 = PROJECT_MIGRATOR
            .iter()
            .find(|m| m.version == 3)
            .expect("migration 3 exists");
        let lf_sql = m3.sql.replace("\r\n", "\n");
        let crlf_sql = lf_sql.replace('\n', "\r\n");
        let crlf_checksum = Sha384::digest(crlf_sql.as_bytes());
        assert_ne!(
            crlf_checksum.as_slice(),
            m3.checksum.as_ref(),
            "migration 3 must be embedded with LF so CRLF checksum differs"
        );

        sqlx::query("UPDATE _sqlx_migrations SET checksum = ?1 WHERE version = 3")
            .bind(crlf_checksum.as_slice())
            .execute(&pool)
            .await
            .expect("inject crlf checksum");
        pool.close().await;

        // 3. Reopening must transparently reconcile the EOL-only mismatch and succeed.
        let healed_pool = open_and_migrate_project_db(&db_path)
            .await
            .expect("EOL-only checksum mismatch should be reconciled");
        let stored_after: Vec<u8> =
            sqlx::query_scalar("SELECT checksum FROM _sqlx_migrations WHERE version = 3")
                .fetch_one(&healed_pool)
                .await
                .expect("fetch reconciled checksum");
        assert_eq!(stored_after.as_slice(), m3.checksum.as_ref());

        // 4. Genuine tampering (neither LF nor CRLF checksum) must still be rejected.
        let tampered = vec![0xABu8; 48];
        sqlx::query("UPDATE _sqlx_migrations SET checksum = ?1 WHERE version = 3")
            .bind(tampered.as_slice())
            .execute(&healed_pool)
            .await
            .expect("inject tampered checksum");
        healed_pool.close().await;

        let err = open_and_migrate_project_db(&db_path)
            .await
            .expect_err("tampered migration checksum must still fail");
        assert!(
            matches!(err, ManjuError::Migration(_)),
            "expected Migration error, got: {err:?}"
        );
    }

    #[tokio::test]
    async fn test_concurrent_open_and_migrate_project_db_does_not_race() {
        let dir = tempfile::tempdir().expect("tempdir");
        let db_path = dir.path().join("project.db");

        // Spawn 16 concurrent cold opens against the same unmigrated project.db
        // (reproduces the multi-IPC race that previously caused
        // `duplicate column name: document_id` on migration 4).
        let tasks = (0..16).map(|_| {
            let p = db_path.clone();
            tokio::spawn(async move { open_and_migrate_project_db(&p).await })
        });

        let results = futures_util::future::join_all(tasks).await;
        for res in results {
            let pool = res
                .expect("task join succeeded")
                .expect("concurrent migration must succeed without duplicate column race");
            pool.close().await;
        }
    }
}
