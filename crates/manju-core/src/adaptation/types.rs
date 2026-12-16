use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::analysis::types::ApprovalStatus;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GenerateAdaptationPlanInput {
    pub project_id: String,
    pub adaptation_mode: String, // faithful | balanced | creative
    pub target_episode_count: i64,
    pub target_episode_duration: i64,
    pub pacing: Option<String>,
    pub subplot_ratio: Option<String>,
    pub user_instructions: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdaptationChangeDto {
    pub id: String,
    pub adaptation_plan_id: String,
    pub change_type: String,
    pub description: String,
    pub rationale: String,
    pub source_chapter_ids: Vec<String>,
    pub approval_status: ApprovalStatus,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdaptationPlanDto {
    pub id: String,
    pub project_id: String,
    pub title: String,
    pub adaptation_mode: String,
    pub summary: String,
    pub theme: String,
    pub main_conflict: String,
    pub protagonist_goal: String,
    pub main_antagonist: String,
    pub main_storyline: String,
    pub subplot_plan: String,
    pub turning_points: Value,
    pub climax_design: String,
    pub ending_plan: String,
    pub revision: i64,
    pub approval_status: ApprovalStatus,
    pub changes: Vec<AdaptationChangeDto>,
    pub updated_at: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateAdaptationPlanInput {
    pub project_id: String,
    pub id: String,
    pub title: String,
    pub summary: String,
    pub theme: String,
    pub main_conflict: String,
    pub protagonist_goal: String,
    pub main_antagonist: String,
    pub main_storyline: String,
    pub subplot_plan: String,
    pub climax_design: String,
    pub ending_plan: String,
    pub approval_status: Option<ApprovalStatus>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SeasonDto {
    pub id: String,
    pub project_id: String,
    pub adaptation_plan_id: String,
    pub season_number: i64,
    pub title: String,
    pub synopsis: String,
    pub core_conflict: String,
    pub episode_count: i64,
    pub climax: String,
    pub ending_hook: String,
    pub bridge_to_next: String,
    pub approval_status: ApprovalStatus,
    pub updated_at: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpsertSeasonInput {
    pub project_id: String,
    pub adaptation_plan_id: String,
    pub id: Option<String>,
    pub season_number: i64,
    pub title: String,
    #[serde(default)]
    pub synopsis: String,
    #[serde(default)]
    pub core_conflict: String,
    pub episode_count: i64,
    #[serde(default)]
    pub climax: String,
    #[serde(default)]
    pub ending_hook: String,
    #[serde(default)]
    pub bridge_to_next: String,
    pub approval_status: Option<ApprovalStatus>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EpisodeBeatDto {
    pub id: String,
    pub episode_id: String,
    pub beat_number: i64,
    pub beat_type: String,
    pub description: String,
    pub source_chapter_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EpisodeOutlineDto {
    pub id: String,
    pub project_id: String,
    pub season_id: String,
    pub episode_number: i64,
    pub title: String,
    pub synopsis: String,
    pub core_conflict: String,
    pub climax: String,
    pub ending_hook: String,
    pub next_episode_impact: String,
    pub estimated_duration: i64,
    pub current_script_version_id: Option<String>,
    pub approved_script_version_id: Option<String>,
    pub needs_revalidation: bool,
    pub status: String,
    pub beats: Vec<EpisodeBeatDto>,
    pub updated_at: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpsertEpisodeOutlineInput {
    pub project_id: String,
    pub season_id: String,
    pub id: Option<String>,
    pub episode_number: i64,
    pub title: String,
    #[serde(default)]
    pub synopsis: String,
    #[serde(default)]
    pub core_conflict: String,
    #[serde(default)]
    pub climax: String,
    #[serde(default)]
    pub ending_hook: String,
    #[serde(default)]
    pub next_episode_impact: String,
    pub estimated_duration: i64,
    pub status: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GenerateEpisodesInput {
    pub project_id: String,
    pub season_id: String,
    pub episode_count: i64,
    pub target_episode_duration: i64,
    pub user_instructions: Option<String>,
}
