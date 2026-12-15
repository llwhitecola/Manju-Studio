use serde::Serialize;
use thiserror::Error;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppErrorDto {
    pub code: String,
    pub message: String,
    pub retryable: bool,
    pub details: Option<serde_json::Value>,
}

#[derive(Debug, Error)]
pub enum ManjuError {
    #[error("参数校验失败：{0}")]
    Validation(String),

    #[error("安全策略拦截：{0}")]
    Security(String),

    #[error("未找到目标资源：{0}")]
    NotFound(String),

    #[error("操作冲突：{0}")]
    Conflict(String),

    #[error("导入解析失败：{0}")]
    Import(String),

    #[error("文件受 DRM 保护，无法导入：{0}")]
    ImportDrmProtected(String),

    #[error("任务已取消：{0}")]
    Cancelled(String),

    #[error("AI 模型调用失败：{0}")]
    Provider(String),

    #[error("AI 模型鉴权失败：{0}")]
    ProviderAuth(String),

    #[error("AI 模型触发限流：{0}")]
    ProviderRateLimit(String),

    #[error("AI 结构化输出校验失败：{0}")]
    ProviderSchema(String),

    #[error("数据库错误：{0}")]
    Database(String),

    #[error("数据库迁移失败：{0}")]
    Migration(String),

    #[error("文件系统错误：{0}")]
    Io(String),

    #[error("内部错误：{0}")]
    Internal(String),
}

impl ManjuError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Validation(_) => "VALIDATION_ERROR",
            Self::Security(_) => "SECURITY_POLICY_VIOLATION",
            Self::NotFound(_) => "RESOURCE_NOT_FOUND",
            Self::Conflict(_) => "CONFLICT_ERROR",
            Self::Import(_) => "IMPORT_PARSE_ERROR",
            Self::ImportDrmProtected(_) => "IMPORT_DRM_PROTECTED",
            Self::Cancelled(_) => "JOB_CANCELLED",
            Self::Provider(_) => "PROVIDER_ERROR",
            Self::ProviderAuth(_) => "PROVIDER_AUTH_FAILED",
            Self::ProviderRateLimit(_) => "PROVIDER_RATE_LIMITED",
            Self::ProviderSchema(_) => "PROVIDER_SCHEMA_INVALID",
            Self::Database(_) => "DB_ERROR",
            Self::Migration(_) => "DB_MIGRATION_ERROR",
            Self::Io(_) => "IO_ERROR",
            Self::Internal(_) => "INTERNAL_ERROR",
        }
    }

    pub fn retryable(&self) -> bool {
        matches!(
            self,
            Self::Database(_) | Self::Io(_) | Self::Provider(_) | Self::ProviderRateLimit(_)
        )
    }

    pub fn to_dto(&self) -> AppErrorDto {
        AppErrorDto {
            code: self.code().to_string(),
            message: self.to_string(),
            retryable: self.retryable(),
            details: None,
        }
    }
}

impl From<sqlx::Error> for ManjuError {
    fn from(err: sqlx::Error) -> Self {
        Self::Database(err.to_string())
    }
}

impl From<sqlx::migrate::MigrateError> for ManjuError {
    fn from(err: sqlx::migrate::MigrateError) -> Self {
        Self::Migration(err.to_string())
    }
}

impl From<std::io::Error> for ManjuError {
    fn from(err: std::io::Error) -> Self {
        Self::Io(err.to_string())
    }
}

pub type ManjuResult<T> = Result<T, ManjuError>;
