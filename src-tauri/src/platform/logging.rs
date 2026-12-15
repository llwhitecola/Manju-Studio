use std::path::Path;

use tracing_appender::non_blocking::WorkerGuard;
use tracing_subscriber::EnvFilter;
use tracing_subscriber::fmt;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;

/// 初始化结构化滚动日志，写入 `<data_root>/Logs/manju-studio.log`。
/// 返回的 `WorkerGuard` 必须在应用生命周期内持有以保证日志刷新落盘。
pub fn init_logging(logs_dir: &Path) -> Result<WorkerGuard, String> {
    std::fs::create_dir_all(logs_dir).map_err(|e| format!("创建日志目录失败: {e}"))?;

    let file_appender = tracing_appender::rolling::daily(logs_dir, "manju-studio.log");
    let (non_blocking, guard) = tracing_appender::non_blocking(file_appender);

    let env_filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info,manju_core=debug,manju_studio_lib=debug"));

    let file_layer = fmt::layer()
        .with_ansi(false)
        .with_target(true)
        .with_writer(non_blocking);

    let stderr_layer = fmt::layer().with_target(true);

    let _ = tracing_subscriber::registry()
        .with(env_filter)
        .with(file_layer)
        .with(stderr_layer)
        .try_init();

    Ok(guard)
}
