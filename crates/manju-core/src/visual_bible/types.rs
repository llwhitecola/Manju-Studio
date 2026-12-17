use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ColorSwatch {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub hex: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct VisualColorPalette {
    #[serde(default)]
    pub primary: ColorSwatch,
    #[serde(default)]
    pub secondary: ColorSwatch,
    #[serde(default)]
    pub accent: ColorSwatch,
    #[serde(default)]
    pub eye_color: ColorSwatch,
    #[serde(default)]
    pub hair_color: ColorSwatch,
    #[serde(default)]
    pub skin_color: ColorSwatch,
    #[serde(default)]
    pub outfit_primary: ColorSwatch,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct FacialFeatures {
    #[serde(default)]
    pub forehead: String,
    #[serde(default)]
    pub eyebrows: String,
    #[serde(default)]
    pub nose: String,
    #[serde(default)]
    pub lips: String,
    #[serde(default)]
    pub jawline: String,
    #[serde(default)]
    pub special_marks: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct EyeFeatures {
    #[serde(default)]
    pub shape: String,
    #[serde(default)]
    pub pupil_color: String,
    #[serde(default)]
    pub pupil_hex: String,
    #[serde(default)]
    pub gaze: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct HairFeatures {
    #[serde(default)]
    pub style: String,
    #[serde(default)]
    pub color: String,
    #[serde(default)]
    pub color_hex: String,
    #[serde(default)]
    pub length: String,
    #[serde(default)]
    pub bangs: String,
    #[serde(default)]
    pub texture: String,
    #[serde(default)]
    pub accessories: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct BodyDetails {
    #[serde(default)]
    pub shoulder_width: String,
    #[serde(default)]
    pub waist_ratio: String,
    #[serde(default)]
    pub limb_ratio: String,
    #[serde(default)]
    pub muscle_tone: String,
    #[serde(default)]
    pub scars: String,
    #[serde(default)]
    pub birthmarks: String,
    #[serde(default)]
    pub tattoos: String,
    #[serde(default)]
    pub other_marks: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct OtherVisualTraits {
    #[serde(default)]
    pub accessories: String,
    #[serde(default)]
    pub signature_props: String,
    #[serde(default)]
    pub costume_details: String,
    #[serde(default)]
    pub signature_features: String,
    #[serde(default)]
    pub forbidden_changes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct VisualLockedSections {
    #[serde(default)]
    pub base: bool,
    #[serde(default)]
    pub face: bool,
    #[serde(default)]
    pub hair: bool,
    #[serde(default)]
    pub body: bool,
    #[serde(default)]
    pub colors: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VisualAttributeEvidence {
    pub field: String,
    pub value: String,
    /// `novel_explicit` | `ai_inferred` | `user_defined` | `confirmed`
    pub source: String,
    #[serde(default)]
    pub chapter_number: Option<i64>,
    #[serde(default)]
    pub quote: String,
    #[serde(default)]
    pub confidence: f64,
    #[serde(default)]
    pub approval_status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CharacterVisualOverviewItem {
    pub character_id: String,
    pub name: String,
    pub aliases: Vec<String>,
    pub gender: Option<String>,
    pub age: Option<String>,
    pub identity: Option<String>,
    pub first_chapter_id: Option<String>,
    pub first_chapter_number: Option<i64>,
    pub last_chapter_id: Option<String>,
    pub has_visual_profile: bool,
    pub apparent_age: String,
    pub default_look_id: Option<String>,
    pub default_look_name: Option<String>,
    pub portrait_asset_id: Option<String>,
    pub portrait_relative_path: Option<String>,
    pub look_count: i64,
    pub asset_count: i64,
    /// `not_created` | `incomplete` | `pending` | `approved` | `modified` | `rejected` | `conflict`
    pub visual_status: String,
    pub completion_percent: i64,
    pub is_locked: bool,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CharacterVisualProfileDto {
    pub id: String,
    pub project_id: String,
    pub character_id: String,
    pub character_name: String,
    pub aliases: Vec<String>,
    pub gender: Option<String>,
    pub original_age: Option<String>,
    pub identity: Option<String>,
    pub original_appearance: String,
    pub first_chapter_number: Option<i64>,
    pub last_chapter_number: Option<i64>,
    pub apparent_age: String,
    pub gender_expression: String,
    pub height: String,
    pub body_type: String,
    pub body_proportions: String,
    pub temperament: String,
    pub silhouette: String,
    pub face_shape: String,
    pub facial_features: FacialFeatures,
    pub eyes: EyeFeatures,
    pub hair: HairFeatures,
    pub body_details: BodyDetails,
    pub skin_tone: String,
    pub distinctive_features: Vec<String>,
    pub color_palette: VisualColorPalette,
    pub fixed_traits: Vec<String>,
    pub variable_traits: Vec<String>,
    pub other_traits: OtherVisualTraits,
    pub visual_style: String,
    pub visual_description: String,
    pub positive_prompt: String,
    pub negative_prompt: String,
    pub evidence: Vec<VisualAttributeEvidence>,
    pub locked_sections: VisualLockedSections,
    pub approval_status: String,
    pub is_locked: bool,
    pub version: i64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpsertCharacterVisualProfileInput {
    pub project_id: String,
    pub character_id: String,
    #[serde(default)]
    pub apparent_age: String,
    #[serde(default)]
    pub gender_expression: String,
    #[serde(default)]
    pub height: String,
    #[serde(default)]
    pub body_type: String,
    #[serde(default)]
    pub body_proportions: String,
    #[serde(default)]
    pub temperament: String,
    #[serde(default)]
    pub silhouette: String,
    #[serde(default)]
    pub face_shape: String,
    #[serde(default)]
    pub facial_features: FacialFeatures,
    #[serde(default)]
    pub eyes: EyeFeatures,
    #[serde(default)]
    pub hair: HairFeatures,
    #[serde(default)]
    pub body_details: BodyDetails,
    #[serde(default)]
    pub skin_tone: String,
    #[serde(default)]
    pub distinctive_features: Vec<String>,
    #[serde(default)]
    pub color_palette: VisualColorPalette,
    #[serde(default)]
    pub fixed_traits: Vec<String>,
    #[serde(default)]
    pub variable_traits: Vec<String>,
    #[serde(default)]
    pub other_traits: OtherVisualTraits,
    #[serde(default)]
    pub visual_style: String,
    #[serde(default)]
    pub visual_description: String,
    #[serde(default)]
    pub positive_prompt: String,
    #[serde(default)]
    pub negative_prompt: String,
    #[serde(default)]
    pub evidence: Vec<VisualAttributeEvidence>,
    #[serde(default)]
    pub change_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CharacterVisualLookDto {
    pub id: String,
    pub project_id: String,
    pub character_id: String,
    pub look_name: String,
    pub look_type: String,
    pub age_stage: String,
    pub chapter_start: Option<i64>,
    pub chapter_end: Option<i64>,
    pub episode_start: Option<i64>,
    pub episode_end: Option<i64>,
    pub story_stage: String,
    pub outfit: String,
    pub hairstyle: String,
    pub accessories: Vec<String>,
    pub footwear: String,
    pub body_condition: String,
    pub color_palette: VisualColorPalette,
    pub visual_description: String,
    pub positive_prompt: String,
    pub negative_prompt: String,
    pub is_default: bool,
    pub sort_order: i64,
    pub approval_status: String,
    pub is_locked: bool,
    pub version: i64,
    pub range_overlap_warnings: Vec<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpsertCharacterVisualLookInput {
    #[serde(default)]
    pub id: Option<String>,
    pub project_id: String,
    pub character_id: String,
    pub look_name: String,
    #[serde(default = "default_look_type")]
    pub look_type: String,
    #[serde(default)]
    pub age_stage: String,
    #[serde(default)]
    pub chapter_start: Option<i64>,
    #[serde(default)]
    pub chapter_end: Option<i64>,
    #[serde(default)]
    pub episode_start: Option<i64>,
    #[serde(default)]
    pub episode_end: Option<i64>,
    #[serde(default)]
    pub story_stage: String,
    #[serde(default)]
    pub outfit: String,
    #[serde(default)]
    pub hairstyle: String,
    #[serde(default)]
    pub accessories: Vec<String>,
    #[serde(default)]
    pub footwear: String,
    #[serde(default)]
    pub body_condition: String,
    #[serde(default)]
    pub color_palette: VisualColorPalette,
    #[serde(default)]
    pub visual_description: String,
    #[serde(default)]
    pub positive_prompt: String,
    #[serde(default)]
    pub negative_prompt: String,
    #[serde(default)]
    pub is_default: bool,
    #[serde(default)]
    pub sort_order: Option<i64>,
    #[serde(default)]
    pub change_reason: Option<String>,
}

fn default_look_type() -> String {
    "default".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CharacterVisualAssetDto {
    pub id: String,
    pub project_id: String,
    pub character_id: String,
    pub look_id: Option<String>,
    pub asset_type: String,
    pub file_name: String,
    pub relative_path: String,
    pub mime_type: String,
    pub file_size: i64,
    pub width: i64,
    pub height: i64,
    pub sha256: String,
    pub description: String,
    pub tags: Vec<String>,
    pub sort_order: i64,
    pub is_locked: bool,
    pub file_exists: bool,
    pub is_duplicate_hash: bool,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportCharacterVisualAssetInput {
    pub project_id: String,
    pub character_id: String,
    #[serde(default)]
    pub look_id: Option<String>,
    pub source_file_path: String,
    #[serde(default = "default_asset_type")]
    pub asset_type: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub tags: Vec<String>,
}

fn default_asset_type() -> String {
    "other".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCharacterVisualAssetInput {
    pub project_id: String,
    pub asset_id: String,
    #[serde(default)]
    pub look_id: Option<String>,
    #[serde(default)]
    pub clear_look_id: bool,
    #[serde(default)]
    pub asset_type: Option<String>,
    #[serde(default)]
    pub file_name: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub tags: Option<Vec<String>>,
    #[serde(default)]
    pub sort_order: Option<i64>,
    #[serde(default)]
    pub is_locked: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CharacterVisualRevisionDto {
    pub id: String,
    pub project_id: String,
    pub character_id: String,
    pub look_id: Option<String>,
    pub revision_number: i64,
    pub snapshot: Value,
    pub change_source: String,
    pub change_reason: String,
    pub approval_status: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VisualExportRequest {
    pub project_id: String,
    #[serde(default)]
    pub character_ids: Option<Vec<String>>,
    /// `json` | `markdown` | `txt` | `zip`
    pub format: String,
    #[serde(default = "default_true")]
    pub include_assets: bool,
    #[serde(default)]
    pub output_path: Option<String>,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VisualExportResultDto {
    pub output_path: String,
    pub format: String,
    pub character_count: usize,
    pub look_count: usize,
    pub asset_count: usize,
    pub bytes_written: u64,
    pub warnings: Vec<String>,
    pub created_at: String,
}
