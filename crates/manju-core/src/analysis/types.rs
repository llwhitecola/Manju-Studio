use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalStatus {
    Pending,
    Approved,
    Modified,
    Rejected,
    Conflict,
}

impl ApprovalStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Approved => "approved",
            Self::Modified => "modified",
            Self::Rejected => "rejected",
            Self::Conflict => "conflict",
        }
    }

    pub fn parse(raw: &str) -> Self {
        match raw {
            "approved" => Self::Approved,
            "modified" => Self::Modified,
            "rejected" => Self::Rejected,
            "conflict" => Self::Conflict,
            _ => Self::Pending,
        }
    }

    pub fn is_protected(&self) -> bool {
        matches!(self, Self::Approved | Self::Modified)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EvidenceItemDto {
    pub id: String,
    pub target_type: String,
    pub target_id: String,
    pub evidence_type: String,
    pub quote: String,
    pub chapter_id: String,
    pub chapter_number: i64,
    pub chapter_title: String,
    pub segment_id: String,
    pub segment_index: i64,
    pub is_verified: bool,
    pub confidence: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChapterAnalysisDetailDto {
    pub id: String,
    pub chapter_id: String,
    pub chapter_number: i64,
    pub chapter_title: String,
    pub summary: String,
    pub events: Value,
    pub characters: Value,
    pub locations: Value,
    pub foreshadowing: Value,
    pub world_info: Value,
    pub props: Value,
    pub model_id: Option<String>,
    pub analysis_version: i64,
    pub status: ApprovalStatus,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BookAnalysisDto {
    pub id: String,
    pub project_id: String,
    pub synopsis: String,
    pub core_theme: String,
    pub main_storyline: String,
    pub subplots: Value,
    pub character_arcs: Value,
    pub world_overview: String,
    pub faction_dynamics: String,
    pub turning_points: Value,
    pub climax_analysis: String,
    pub ending_analysis: String,
    pub foreshadowing_overview: Value,
    pub model_id: Option<String>,
    pub analysis_version: i64,
    pub approval_status: ApprovalStatus,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnalysisDashboardDto {
    pub total_chapters: i64,
    pub analyzed_chapters: i64,
    pub failed_chapters: i64,
    pub pending_chapters: i64,
    pub character_count: i64,
    pub relationship_count: i64,
    pub world_rule_count: i64,
    pub faction_count: i64,
    pub timeline_count: i64,
    pub foreshadowing_count: i64,
    pub has_book_analysis: bool,
    pub recent_jobs: Vec<crate::domain::JobSummary>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JobStepDto {
    pub id: String,
    pub job_id: String,
    pub step_no: i64,
    pub step_type: String,
    pub target_ref: Option<String>,
    pub status: String,
    pub attempt: i64,
    pub last_error: Option<String>,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CharacterDto {
    pub id: String,
    pub name: String,
    pub aliases: Vec<String>,
    pub gender: Option<String>,
    pub age: Option<String>,
    pub identity: Option<String>,
    pub description: String,
    pub personality: String,
    pub background: String,
    pub abilities: String,
    pub faction_id: Option<String>,
    pub motivation: String,
    pub goal: String,
    pub growth_arc: String,
    pub appearance: String,
    pub current_status: String,
    pub first_chapter_id: Option<String>,
    pub last_chapter_id: Option<String>,
    pub approval_status: ApprovalStatus,
    pub updated_at: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpsertCharacterInput {
    pub project_id: String,
    pub id: Option<String>,
    pub name: String,
    #[serde(default)]
    pub aliases: Vec<String>,
    pub gender: Option<String>,
    pub age: Option<String>,
    pub identity: Option<String>,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub personality: String,
    #[serde(default)]
    pub background: String,
    #[serde(default)]
    pub abilities: String,
    #[serde(default)]
    pub motivation: String,
    #[serde(default)]
    pub goal: String,
    #[serde(default)]
    pub growth_arc: String,
    #[serde(default)]
    pub appearance: String,
    #[serde(default)]
    pub current_status: String,
    pub approval_status: Option<ApprovalStatus>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RelationshipDto {
    pub id: String,
    pub source_character_id: String,
    pub source_character_name: String,
    pub target_character_id: String,
    pub target_character_name: String,
    pub relationship_type: String,
    pub description: String,
    pub valid_from_chapter: Option<i64>,
    pub valid_to_chapter: Option<i64>,
    pub approval_status: ApprovalStatus,
    pub updated_at: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpsertRelationshipInput {
    pub project_id: String,
    pub id: Option<String>,
    pub source_character_id: String,
    pub target_character_id: String,
    pub relationship_type: String,
    #[serde(default)]
    pub description: String,
    pub valid_from_chapter: Option<i64>,
    pub valid_to_chapter: Option<i64>,
    pub approval_status: Option<ApprovalStatus>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorldRuleDto {
    pub id: String,
    pub category: String,
    pub title: String,
    pub description: String,
    pub scope: String,
    pub limitations: String,
    pub source_chapter_id: Option<String>,
    pub approval_status: ApprovalStatus,
    pub updated_at: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpsertWorldRuleInput {
    pub project_id: String,
    pub id: Option<String>,
    pub category: String,
    pub title: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub scope: String,
    #[serde(default)]
    pub limitations: String,
    pub approval_status: Option<ApprovalStatus>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FactionDto {
    pub id: String,
    pub name: String,
    pub description: String,
    pub source_chapter_id: Option<String>,
    pub approval_status: ApprovalStatus,
    pub updated_at: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpsertFactionInput {
    pub project_id: String,
    pub id: Option<String>,
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub approval_status: Option<ApprovalStatus>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimelineEventDto {
    pub id: String,
    pub title: String,
    pub description: String,
    pub story_time: Option<String>,
    pub narrative_order: i64,
    pub source_chapter_id: Option<String>,
    pub is_time_uncertain: bool,
    pub confidence: f64,
    pub approval_status: ApprovalStatus,
    pub updated_at: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpsertTimelineEventInput {
    pub project_id: String,
    pub id: Option<String>,
    pub title: String,
    #[serde(default)]
    pub description: String,
    pub story_time: Option<String>,
    pub narrative_order: i64,
    #[serde(default)]
    pub is_time_uncertain: bool,
    pub approval_status: Option<ApprovalStatus>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForeshadowingDto {
    pub id: String,
    pub title: String,
    pub description: String,
    pub first_chapter_id: Option<String>,
    pub expected_payoff_chapter_id: Option<String>,
    pub payoff_chapter_id: Option<String>,
    pub status: String,
    pub approval_status: ApprovalStatus,
    pub updated_at: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpsertForeshadowingInput {
    pub project_id: String,
    pub id: Option<String>,
    pub title: String,
    #[serde(default)]
    pub description: String,
    pub first_chapter_id: Option<String>,
    pub payoff_chapter_id: Option<String>,
    #[serde(default = "default_open")]
    pub status: String,
    pub approval_status: Option<ApprovalStatus>,
}

fn default_open() -> String {
    "open".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiRunRawOutputDto {
    pub run_id: String,
    pub task_type: String,
    pub model_id: String,
    pub status: String,
    pub input_tokens: i64,
    pub output_tokens: i64,
    pub duration_ms: i64,
    pub raw_output: String,
    pub created_at: String,
}
