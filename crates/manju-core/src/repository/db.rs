use std::path::Path;
use std::str::FromStr;
use std::time::Duration;

use sqlx::SqlitePool;
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous};

use crate::error::{ManjuError, ManjuResult};

pub static APP_MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!("./migrations/app");
pub static PROJECT_MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!("./migrations/project");

pub async fn open_sqlite_pool(db_path: &Path, max_connections: u32) -> ManjuResult<SqlitePool> {
    if let Some(parent) = db_path.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let url = format!("sqlite://{}", db_path.to_string_lossy());
    let options = SqliteConnectOptions::from_str(&url)
        .map_err(|e| ManjuError::Database(format!("无效的 SQLite 路径: {e}")))?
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
    let pool = open_sqlite_pool(db_path, 4).await?;
    APP_MIGRATOR.run(&pool).await?;
    Ok(pool)
}

pub async fn open_and_migrate_project_db(db_path: &Path) -> ManjuResult<SqlitePool> {
    let pool = open_sqlite_pool(db_path, 4).await?;
    PROJECT_MIGRATOR.run(&pool).await?;
    Ok(pool)
}

/// 启动自检：确认 SQLite 编译支持 FTS5 且 trigram 分词器可用
pub async fn verify_fts5_trigram(pool: &SqlitePool) -> ManjuResult<bool> {
    let fts5_enabled: i64 = sqlx::query_scalar("SELECT sqlite_compileoption_used('ENABLE_FTS5')")
        .fetch_one(pool)
        .await?;

    if fts5_enabled == 0 {
        return Ok(false);
    }

    sqlx::query(
        "CREATE VIRTUAL TABLE IF NOT EXISTS temp._fts5_trigram_probe USING fts5(content, tokenize='trigram')",
    )
    .execute(pool)
    .await?;

    sqlx::query("DROP TABLE IF EXISTS temp._fts5_trigram_probe")
        .execute(pool)
        .await?;

    Ok(true)
}
