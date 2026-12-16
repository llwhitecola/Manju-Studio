use serde::{Deserialize, Serialize};

pub const PROJECT_SUBDIRS: [&str; 8] = [
    "source",
    "analysis",
    "bible",
    "adaptation",
    "scripts",
    "exports",
    "cache",
    "backups",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProjectStatus {
    Active,
    Archived,
}

impl ProjectStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Archived => "archived",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "active" => Some(Self::Active),
            "archived" => Some(Self::Archived),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FidelityLevel {
    Faithful,
    Balanced,
    Creative,
}

impl FidelityLevel {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Faithful => "faithful",
            Self::Balanced => "balanced",
            Self::Creative => "creative",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "faithful" => Some(Self::Faithful),
            "balanced" => Some(Self::Balanced),
            "creative" => Some(Self::Creative),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PrivacyMode {
    LocalOnly,
    Hybrid,
    CloudFirst,
}

impl PrivacyMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::LocalOnly => "local_only",
            Self::Hybrid => "hybrid",
            Self::CloudFirst => "cloud_first",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "local_only" => Some(Self::LocalOnly),
            "hybrid" => Some(Self::Hybrid),
            "cloud_first" => Some(Self::CloudFirst),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectSummary {
    pub id: String,
    pub name: String,
    pub description: String,
    pub source_title: String,
    pub root_path: String,
    pub adaptation_type: String,
    pub target_episode_duration: i64,
    pub fidelity_level: FidelityLevel,
    pub status: ProjectStatus,
    pub last_opened_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectDirectoryHealth {
    pub root_exists: bool,
    pub project_db_exists: bool,
    pub existing_subdirs: Vec<String>,
    pub missing_subdirs: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectDetail {
    pub id: String,
    pub name: String,
    pub description: String,
    pub cover_path: Option<String>,
    pub source_title: String,
    pub root_path: String,
    pub adaptation_type: String,
    pub target_episode_duration: i64,
    pub min_episode_duration: i64,
    pub max_episode_duration: i64,
    pub fidelity_level: FidelityLevel,
    pub narrative_style: String,
    pub pacing: String,
    pub language: String,
    pub status: ProjectStatus,
    pub created_at: String,
    pub updated_at: String,
    pub directory_health: ProjectDirectoryHealth,
    pub chapter_count: i64,
    pub character_count: i64,
    pub episode_count: i64,
    pub job_count: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateProjectInput {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub source_title: String,
    pub adaptation_type: Option<String>,
    pub target_episode_duration: Option<i64>,
    pub fidelity_level: Option<FidelityLevel>,
    pub narrative_style: Option<String>,
    pub pacing: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateProjectInput {
    pub id: String,
    pub name: Option<String>,
    pub description: Option<String>,
    pub source_title: Option<String>,
    pub adaptation_type: Option<String>,
    pub target_episode_duration: Option<i64>,
    pub min_episode_duration: Option<i64>,
    pub max_episode_duration: Option<i64>,
    pub fidelity_level: Option<FidelityLevel>,
    pub narrative_style: Option<String>,
    pub pacing: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListProjectsQuery {
    pub search: Option<String>,
    pub status: Option<ProjectStatus>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeleteProjectInput {
    pub id: String,
    pub confirm_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelProfileSummary {
    pub id: String,
    pub name: String,
    pub provider_type: String,
    pub base_url: String,
    pub model_name: String,
    pub is_local: bool,
    pub is_default: bool,
    pub enabled: bool,
    pub has_api_key: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JobSummary {
    pub id: String,
    pub project_id: String,
    pub task_type: String,
    pub status: String,
    pub progress: f64,
    pub current_step: Option<String>,
    pub last_error: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppBootstrapInfo {
    pub app_version: String,
    pub data_root: String,
    pub app_db_path: String,
    pub logs_dir: String,
    pub privacy_mode: PrivacyMode,
    pub fts5_trigram_ready: bool,
    pub active_project_count: i64,
    pub archived_project_count: i64,
    pub model_profile_count: i64,
    pub onboarding_completed: bool,
}
