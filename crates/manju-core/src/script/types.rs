use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActionItem {
    pub text: String,
    #[serde(default = "default_action_secs")]
    pub duration_secs: f64,
}

fn default_action_secs() -> f64 {
    2.5
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DialogueItem {
    pub character: String,
    pub line: String,
    #[serde(default)]
    pub emotion: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SceneCharacterRef {
    pub character_id: String,
    pub character_name: String,
    #[serde(default)]
    pub look_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SceneItem {
    pub scene_number: i64,
    pub location: String,
    pub time_description: String,
    #[serde(default)]
    pub characters: Vec<String>,
    #[serde(default)]
    pub character_refs: Vec<SceneCharacterRef>,
    pub scene_description: String,
    #[serde(default)]
    pub actions: Vec<ActionItem>,
    #[serde(default)]
    pub expressions: Vec<String>,
    #[serde(default)]
    pub dialogues: Vec<DialogueItem>,
    #[serde(default)]
    pub narration: Vec<String>,
    #[serde(default)]
    pub inner_monologue: Vec<DialogueItem>,
    #[serde(default)]
    pub emotion_cues: Vec<String>,
    #[serde(default)]
    pub sound_effects: Vec<String>,
    #[serde(default)]
    pub transition: String,
    #[serde(default = "default_transition_secs")]
    pub transition_secs: f64,
    #[serde(default = "default_pause_secs")]
    pub pause_secs: f64,
    #[serde(default)]
    pub estimated_duration_secs: i64,
}

fn default_transition_secs() -> f64 {
    1.0
}

fn default_pause_secs() -> f64 {
    1.5
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DurationReport {
    pub total_secs: i64,
    pub dialogue_secs: f64,
    pub narration_secs: f64,
    pub action_secs: f64,
    pub transition_secs: f64,
    pub pause_secs: f64,
    pub status: String, // ok | too_short | too_long
    pub warnings: Vec<String>,
    pub trim_candidate_scenes: Vec<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScriptContentPayload {
    pub title: String,
    pub synopsis: String,
    pub ending_hook: String,
    pub scenes: Vec<SceneItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScriptVersionDto {
    pub id: String,
    pub episode_id: String,
    pub version_number: i64,
    pub content: ScriptContentPayload,
    pub duration_report: DurationReport,
    pub provider_id: Option<String>,
    pub model_id: Option<String>,
    pub revision_note: Option<String>,
    pub is_approved: bool,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GenerateScriptInput {
    pub project_id: String,
    pub episode_id: String,
    pub user_instructions: Option<String>,
    pub chars_per_minute: Option<f64>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegenerateSceneInput {
    pub project_id: String,
    pub episode_id: String,
    pub base_version_id: String,
    pub scene_number: i64,
    pub user_instructions: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveScriptDraftInput {
    pub project_id: String,
    pub episode_id: String,
    pub version_id: Option<String>,
    pub content: ScriptContentPayload,
    pub revision_note: Option<String>,
    pub chars_per_minute: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScriptDiffItem {
    pub scene_number: i64,
    pub status: String, // added | removed | modified | unchanged
    pub summary_a: String,
    pub summary_b: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScriptDiffDto {
    pub version_a: i64,
    pub version_b: i64,
    pub duration_delta_secs: i64,
    pub items: Vec<ScriptDiffItem>,
}

#[derive(Debug, Clone)]
pub struct ContextPack {
    pub max_allowed_chapter_number: i64,
    pub system_prompt: String,
    pub user_prompt: String,
}
