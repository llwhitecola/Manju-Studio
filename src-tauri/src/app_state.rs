use std::collections::HashMap;
use std::sync::Arc;

use manju_core::ManjuCore;
use tokio::sync::RwLock;
use tokio_util::sync::CancellationToken;
use tracing_appender::non_blocking::WorkerGuard;

pub struct AppState {
    pub core: Arc<ManjuCore>,
    pub import_cancels: Arc<RwLock<HashMap<String, CancellationToken>>>,
    _log_guard: WorkerGuard,
}

impl AppState {
    pub fn new(core: ManjuCore, log_guard: WorkerGuard) -> Self {
        Self {
            core: Arc::new(core),
            import_cancels: Arc::new(RwLock::new(HashMap::new())),
            _log_guard: log_guard,
        }
    }

    pub async fn register_import_cancel(&self, project_id: &str) -> CancellationToken {
        let token = CancellationToken::new();
        let mut map = self.import_cancels.write().await;
        if let Some(prev) = map.insert(project_id.to_string(), token.clone()) {
            prev.cancel();
        }
        token
    }

    pub async fn cancel_import(&self, project_id: &str) -> bool {
        let map = self.import_cancels.read().await;
        if let Some(token) = map.get(project_id) {
            token.cancel();
            true
        } else {
            false
        }
    }

    pub async fn clear_import_cancel(&self, project_id: &str) {
        self.import_cancels.write().await.remove(project_id);
    }
}
