use std::sync::Arc;

use manju_core::ManjuCore;
use tracing_appender::non_blocking::WorkerGuard;

pub struct AppState {
    pub core: Arc<ManjuCore>,
    _log_guard: WorkerGuard,
}

impl AppState {
    pub fn new(core: ManjuCore, log_guard: WorkerGuard) -> Self {
        Self {
            core: Arc::new(core),
            _log_guard: log_guard,
        }
    }
}
