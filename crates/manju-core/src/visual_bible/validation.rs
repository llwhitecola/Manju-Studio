use crate::error::{ManjuError, ManjuResult};
use crate::visual_bible::types::{
    CharacterVisualLookDto, CharacterVisualProfileDto, ColorSwatch, VisualColorPalette,
};

pub const VALID_ASSET_TYPES: &[&str] = &[
    "portrait",
    "face_reference",
    "full_body_front",
    "full_body_side",
    "full_body_back",
    "turnaround",
    "expression",
    "costume",
    "detail",
    "color_reference",
    "pose_reference",
    "other",
];

pub const VALID_APPROVAL_STATUSES: &[&str] =
    &["pending", "approved", "modified", "rejected", "conflict"];

pub fn validate_asset_type(asset_type: &str) -> ManjuResult<()> {
    if VALID_ASSET_TYPES.contains(&asset_type) {
        Ok(())
    } else {
        Err(ManjuError::Validation(format!(
            "不支持的参考图片类型：{asset_type}"
        )))
    }
}

pub fn validate_approval_status(status: &str) -> ManjuResult<()> {
    if VALID_APPROVAL_STATUSES.contains(&status) {
        Ok(())
    } else {
        Err(ManjuError::Validation(format!(
            "不支持的审核状态：{status}"
        )))
    }
}

pub fn validate_hex_color(hex: &str, field_label: &str) -> ManjuResult<()> {
    let trimmed = hex.trim();
    if trimmed.is_empty() {
        return Ok(());
    }
    let valid = trimmed.starts_with('#')
        && (trimmed.len() == 4 || trimmed.len() == 7)
        && trimmed[1..].bytes().all(|b| b.is_ascii_hexdigit());
    if valid {
        Ok(())
    } else {
        Err(ManjuError::Validation(format!(
            "{field_label} HEX 色值格式无效（应如 #20242C）：{trimmed}"
        )))
    }
}

pub fn validate_color_swatch(swatch: &ColorSwatch, label: &str) -> ManjuResult<()> {
    validate_hex_color(&swatch.hex, label)
}

pub fn validate_color_palette(palette: &VisualColorPalette) -> ManjuResult<()> {
    validate_color_swatch(&palette.primary, "主色")?;
    validate_color_swatch(&palette.secondary, "辅助色")?;
    validate_color_swatch(&palette.accent, "强调色")?;
    validate_color_swatch(&palette.eye_color, "瞳孔颜色")?;
    validate_color_swatch(&palette.hair_color, "发色")?;
    validate_color_swatch(&palette.skin_color, "肤色")?;
    validate_color_swatch(&palette.outfit_primary, "服装主色")?;
    Ok(())
}

pub fn validate_range(start: Option<i64>, end: Option<i64>, label: &str) -> ManjuResult<()> {
    if let Some(s) = start
        && s <= 0
    {
        return Err(ManjuError::Validation(format!("{label}起始值必须大于 0")));
    }
    if let Some(e) = end
        && e <= 0
    {
        return Err(ManjuError::Validation(format!("{label}结束值必须大于 0")));
    }
    if let (Some(s), Some(e)) = (start, end)
        && s > e
    {
        return Err(ManjuError::Validation(format!(
            "{label}起始值（{s}）不能大于结束值（{e}）"
        )));
    }
    Ok(())
}

pub fn ranges_overlap(a: (Option<i64>, Option<i64>), b: (Option<i64>, Option<i64>)) -> bool {
    let (Some(a_start), Some(a_end)) = (a.0, a.1.or(a.0)) else {
        return false;
    };
    let (Some(b_start), Some(b_end)) = (b.0, b.1.or(b.0)) else {
        return false;
    };
    a_start <= b_end && b_start <= a_end
}

pub fn detect_look_range_overlaps(
    target: &CharacterVisualLookDto,
    peers: &[CharacterVisualLookDto],
) -> Vec<String> {
    let mut warnings = Vec::new();
    for other in peers {
        if other.id == target.id {
            continue;
        }
        if ranges_overlap(
            (target.chapter_start, target.chapter_end),
            (other.chapter_start, other.chapter_end),
        ) {
            warnings.push(format!(
                "与造型「{}」的适用章节范围重叠，请确认默认或场景指定优先级",
                other.look_name
            ));
        }
        if ranges_overlap(
            (target.episode_start, target.episode_end),
            (other.episode_start, other.episode_end),
        ) {
            warnings.push(format!(
                "与造型「{}」的适用集数范围重叠，请确认场景指定造型",
                other.look_name
            ));
        }
    }
    warnings
}

pub fn compute_completion_percent(profile: &CharacterVisualProfileDto) -> i64 {
    let checks = [
        !profile.apparent_age.trim().is_empty(),
        !profile.height.trim().is_empty(),
        !profile.body_type.trim().is_empty(),
        !profile.face_shape.trim().is_empty(),
        !profile.eyes.pupil_color.trim().is_empty() || !profile.eyes.shape.trim().is_empty(),
        !profile.hair.style.trim().is_empty() || !profile.hair.color.trim().is_empty(),
        !profile.skin_tone.trim().is_empty(),
        !profile.color_palette.primary.name.trim().is_empty()
            || !profile.color_palette.primary.hex.trim().is_empty(),
        !profile.fixed_traits.is_empty(),
        !profile.visual_description.trim().is_empty() || !profile.positive_prompt.trim().is_empty(),
    ];
    let filled = checks.iter().filter(|&&v| v).count();
    ((filled * 100) / checks.len()) as i64
}

/// 将结构化人物基础视觉设定（及可选造型）自动整理为规范可读的提示词文本。
/// 本方法为纯文本整理，绝不修改任何结构化属性。
pub fn compose_visual_prompt_text(
    profile: &CharacterVisualProfileDto,
    look: Option<&CharacterVisualLookDto>,
) -> String {
    let mut lines = Vec::new();
    lines.push(format!("Character: {}", profile.character_name));
    if let Some(l) = look {
        lines.push(format!("Look: {} ({})", l.look_name, l.look_type));
        if !l.age_stage.trim().is_empty() {
            lines.push(format!("Age Stage: {}", l.age_stage.trim()));
        }
    }
    lines.push(String::new());

    if !profile.gender_expression.trim().is_empty() {
        lines.push(format!("Gender: {}", profile.gender_expression.trim()));
    } else if let Some(g) = &profile.gender
        && !g.trim().is_empty()
    {
        lines.push(format!("Gender: {}", g.trim()));
    }
    if !profile.apparent_age.trim().is_empty() {
        lines.push(format!("Apparent Age: {}", profile.apparent_age.trim()));
    }
    if !profile.height.trim().is_empty() {
        lines.push(format!("Height: {}", profile.height.trim()));
    }
    if !profile.body_type.trim().is_empty() {
        lines.push(format!("Body Type: {}", profile.body_type.trim()));
    }
    if !profile.body_proportions.trim().is_empty() {
        lines.push(format!("Proportions: {}", profile.body_proportions.trim()));
    }
    if !profile.visual_style.trim().is_empty() {
        lines.push(format!("Visual Style: {}", profile.visual_style.trim()));
    }

    let mut face_parts = Vec::new();
    if !profile.face_shape.trim().is_empty() {
        face_parts.push(format!("Face shape: {}", profile.face_shape.trim()));
    }
    if !profile.eyes.shape.trim().is_empty() || !profile.eyes.pupil_color.trim().is_empty() {
        face_parts.push(format!(
            "Eyes: {} {}",
            profile.eyes.shape.trim(),
            profile.eyes.pupil_color.trim()
        ));
    }
    if !profile.skin_tone.trim().is_empty() {
        face_parts.push(format!("Skin tone: {}", profile.skin_tone.trim()));
    }
    if !profile.facial_features.special_marks.trim().is_empty() {
        face_parts.push(format!(
            "Facial marks: {}",
            profile.facial_features.special_marks.trim()
        ));
    }
    if !face_parts.is_empty() {
        lines.push(String::new());
        lines.push("Face:".to_string());
        for p in face_parts {
            lines.push(format!("- {}", p.trim()));
        }
    }

    let hair_style = look
        .filter(|l| !l.hairstyle.trim().is_empty())
        .map(|l| l.hairstyle.trim())
        .unwrap_or(profile.hair.style.trim());
    if !hair_style.is_empty() || !profile.hair.color.trim().is_empty() {
        lines.push(String::new());
        lines.push("Hair:".to_string());
        if !hair_style.is_empty() {
            lines.push(format!("- Style: {hair_style}"));
        }
        if !profile.hair.color.trim().is_empty() {
            lines.push(format!("- Color: {}", profile.hair.color.trim()));
        }
        if !profile.hair.length.trim().is_empty() {
            lines.push(format!("- Length: {}", profile.hair.length.trim()));
        }
    }

    if !profile.fixed_traits.is_empty() {
        lines.push(String::new());
        lines.push("Identity Anchors (DO NOT CHANGE):".to_string());
        for t in &profile.fixed_traits {
            if !t.trim().is_empty() {
                lines.push(format!("- {}", t.trim()));
            }
        }
    }

    if let Some(l) = look {
        let mut costume_parts = Vec::new();
        if !l.outfit.trim().is_empty() {
            costume_parts.push(format!("Outfit: {}", l.outfit.trim()));
        }
        if !l.footwear.trim().is_empty() {
            costume_parts.push(format!("Footwear: {}", l.footwear.trim()));
        }
        if !l.accessories.is_empty() {
            costume_parts.push(format!("Accessories: {}", l.accessories.join(", ")));
        }
        if !l.body_condition.trim().is_empty() {
            costume_parts.push(format!("Condition: {}", l.body_condition.trim()));
        }
        if !costume_parts.is_empty() {
            lines.push(String::new());
            lines.push("Costume & Look Overrides:".to_string());
            for c in costume_parts {
                lines.push(format!("- {c}"));
            }
        }
    }

    let palette = look
        .filter(|l| {
            !l.color_palette.primary.hex.trim().is_empty()
                || !l.color_palette.primary.name.trim().is_empty()
        })
        .map(|l| &l.color_palette)
        .unwrap_or(&profile.color_palette);

    let mut palette_lines = Vec::new();
    for (label, sw) in [
        ("Primary", &palette.primary),
        ("Secondary", &palette.secondary),
        ("Accent", &palette.accent),
        ("Outfit", &palette.outfit_primary),
    ] {
        if !sw.name.trim().is_empty() || !sw.hex.trim().is_empty() {
            palette_lines.push(format!("- {label}: {} {}", sw.name.trim(), sw.hex.trim()));
        }
    }
    if !palette_lines.is_empty() {
        lines.push(String::new());
        lines.push("Color Palette:".to_string());
        for pl in palette_lines {
            lines.push(pl.trim_end().to_string());
        }
    }

    let neg = look
        .filter(|l| !l.negative_prompt.trim().is_empty())
        .map(|l| l.negative_prompt.trim())
        .unwrap_or(profile.negative_prompt.trim());
    if !neg.is_empty() || !profile.other_traits.forbidden_changes.is_empty() {
        lines.push(String::new());
        lines.push("Visual Constraints:".to_string());
        for f in &profile.other_traits.forbidden_changes {
            if !f.trim().is_empty() {
                lines.push(format!("- Do not change: {}", f.trim()));
            }
        }
        if !neg.is_empty() {
            lines.push(format!("- Negative: {neg}"));
        }
    }

    lines.join("\n").trim().to_string()
}
