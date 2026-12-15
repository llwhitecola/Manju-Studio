use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderType {
    Ollama,
    LmStudio,
    OpenaiCompatible,
    Openai,
    Anthropic,
}

impl ProviderType {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Ollama => "ollama",
            Self::LmStudio => "lm_studio",
            Self::OpenaiCompatible => "openai_compatible",
            Self::Openai => "openai",
            Self::Anthropic => "anthropic",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "ollama" => Some(Self::Ollama),
            "lm_studio" => Some(Self::LmStudio),
            "openai_compatible" => Some(Self::OpenaiCompatible),
            "openai" => Some(Self::Openai),
            "anthropic" => Some(Self::Anthropic),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AiTaskType {
    ChapterSummary,
    CharacterExtraction,
    RelationshipExtraction,
    WorldbuildingAnalysis,
    TimelineAnalysis,
    ForeshadowingAnalysis,
    AdaptationOutline,
    EpisodeOutline,
    EpisodeScript,
    QualityReview,
}

impl AiTaskType {
    pub const ALL: [Self; 10] = [
        Self::ChapterSummary,
        Self::CharacterExtraction,
        Self::RelationshipExtraction,
        Self::WorldbuildingAnalysis,
        Self::TimelineAnalysis,
        Self::ForeshadowingAnalysis,
        Self::AdaptationOutline,
        Self::EpisodeOutline,
        Self::EpisodeScript,
        Self::QualityReview,
    ];

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::ChapterSummary => "chapter_summary",
            Self::CharacterExtraction => "character_extraction",
            Self::RelationshipExtraction => "relationship_extraction",
            Self::WorldbuildingAnalysis => "worldbuilding_analysis",
            Self::TimelineAnalysis => "timeline_analysis",
            Self::ForeshadowingAnalysis => "foreshadowing_analysis",
            Self::AdaptationOutline => "adaptation_outline",
            Self::EpisodeOutline => "episode_outline",
            Self::EpisodeScript => "episode_script",
            Self::QualityReview => "quality_review",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "chapter_summary" => Some(Self::ChapterSummary),
            "character_extraction" => Some(Self::CharacterExtraction),
            "relationship_extraction" => Some(Self::RelationshipExtraction),
            "worldbuilding_analysis" => Some(Self::WorldbuildingAnalysis),
            "timeline_analysis" => Some(Self::TimelineAnalysis),
            "foreshadowing_analysis" => Some(Self::ForeshadowingAnalysis),
            "adaptation_outline" => Some(Self::AdaptationOutline),
            "episode_outline" => Some(Self::EpisodeOutline),
            "episode_script" => Some(Self::EpisodeScript),
            "quality_review" => Some(Self::QualityReview),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderCapabilities {
    pub streaming: bool,
    pub structured_json_schema: bool,
    pub json_object_mode: bool,
    pub list_models: bool,
    pub token_usage: bool,
    pub max_context_tokens: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderHealth {
    pub ok: bool,
    pub latency_ms: u64,
    pub message: String,
    pub models_count: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelInfo {
    pub id: String,
    pub display_name: String,
    pub size_bytes: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}

#[derive(Debug, Clone)]
pub struct AiRequest {
    pub model: String,
    pub messages: Vec<ChatMessage>,
    pub temperature: Option<f32>,
    pub max_output_tokens: Option<u32>,
    pub json_schema: Option<Value>,
    pub stream: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiChunk {
    pub delta: String,
    pub done: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TokenUsage {
    pub input_tokens: u64,
    pub output_tokens: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiResponse {
    pub content: String,
    pub parsed_json: Option<Value>,
    pub usage: TokenUsage,
    pub duration_ms: u64,
    pub model: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelProfileDetail {
    pub id: String,
    pub name: String,
    pub provider_type: ProviderType,
    pub base_url: String,
    pub api_path: Option<String>,
    pub model_name: String,
    pub is_local: bool,
    pub context_length: i64,
    pub max_output_tokens: i64,
    pub temperature: f64,
    pub timeout_secs: i64,
    pub max_concurrency: i64,
    pub capabilities: ProviderCapabilities,
    pub is_default: bool,
    pub enabled: bool,
    pub has_api_key: bool,
    pub config_revision: i64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpsertModelProfileInput {
    pub id: Option<String>,
    pub name: String,
    pub provider_type: ProviderType,
    pub base_url: String,
    pub api_path: Option<String>,
    pub model_name: String,
    /// Write-only API Key: if Some(non-empty), encrypted via DPAPI and saved;
    /// if None, preserves existing key on edit.
    pub api_key: Option<String>,
    #[serde(default)]
    pub clear_api_key: bool,
    pub context_length: i64,
    pub max_output_tokens: i64,
    pub temperature: f64,
    pub timeout_secs: i64,
    pub max_concurrency: i64,
    #[serde(default)]
    pub is_default: bool,
    #[serde(default = "default_enabled")]
    pub enabled: bool,
}

fn default_enabled() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskRouteDto {
    pub task_type: AiTaskType,
    pub model_profile_id: Option<String>,
    pub model_profile_name: Option<String>,
    pub is_local: Option<bool>,
    pub config_revision: i64,
}
