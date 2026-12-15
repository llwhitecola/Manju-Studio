use async_trait::async_trait;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::error::ManjuResult;
use crate::providers::types::{
    AiChunk, AiRequest, AiResponse, ModelInfo, ProviderCapabilities, ProviderHealth,
};

#[async_trait]
pub trait AiProvider: Send + Sync {
    fn id(&self) -> &str;
    fn capabilities(&self) -> ProviderCapabilities;
    async fn test_connection(&self) -> ManjuResult<ProviderHealth>;
    async fn list_models(&self) -> ManjuResult<Vec<ModelInfo>>;
    async fn generate(
        &self,
        request: AiRequest,
        cancel: CancellationToken,
        chunks: Option<mpsc::Sender<AiChunk>>,
    ) -> ManjuResult<AiResponse>;
}

#[async_trait]
pub trait EmbeddingProvider: Send + Sync {
    fn id(&self) -> &str;
    async fn embed(
        &self,
        texts: &[String],
        cancel: CancellationToken,
    ) -> ManjuResult<Vec<Vec<f32>>>;
}
