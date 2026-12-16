use serde_json::{Value, json};

use crate::providers::ChatMessage;

pub fn adaptation_plan_schema() -> Value {
    json!({
        "type": "object",
        "required": ["title", "summary", "main_conflict", "main_storyline", "seasons"],
        "properties": {
            "title": { "type": "string" },
            "summary": { "type": "string" },
            "theme": { "type": "string" },
            "main_conflict": { "type": "string" },
            "protagonist_goal": { "type": "string" },
            "main_antagonist": { "type": "string" },
            "main_storyline": { "type": "string" },
            "subplot_plan": { "type": "string" },
            "turning_points": { "type": "array", "items": { "type": "string" } },
            "climax_design": { "type": "string" },
            "ending_plan": { "type": "string" },
            "changes": {
                "type": "array",
                "items": {
                    "type": "object",
                    "required": ["change_type", "description", "rationale"],
                    "properties": {
                        "change_type": { "type": "string", "enum": ["keep", "adjust", "merge", "remove"] },
                        "description": { "type": "string" },
                        "rationale": { "type": "string" },
                        "source_chapters": { "type": "array", "items": { "type": "integer" } }
                    }
                }
            },
            "seasons": {
                "type": "array",
                "items": {
                    "type": "object",
                    "required": ["season_number", "title", "synopsis", "episode_count"],
                    "properties": {
                        "season_number": { "type": "integer" },
                        "title": { "type": "string" },
                        "synopsis": { "type": "string" },
                        "core_conflict": { "type": "string" },
                        "episode_count": { "type": "integer" },
                        "climax": { "type": "string" },
                        "ending_hook": { "type": "string" },
                        "bridge_to_next": { "type": "string" }
                    }
                }
            }
        }
    })
}

pub fn episode_outlines_schema() -> Value {
    json!({
        "type": "object",
        "required": ["episodes"],
        "properties": {
            "episodes": {
                "type": "array",
                "items": {
                    "type": "object",
                    "required": ["episode_number", "title", "synopsis", "core_conflict", "ending_hook"],
                    "properties": {
                        "episode_number": { "type": "integer" },
                        "title": { "type": "string" },
                        "synopsis": { "type": "string" },
                        "core_conflict": { "type": "string" },
                        "climax": { "type": "string" },
                        "ending_hook": { "type": "string" },
                        "next_episode_impact": { "type": "string" },
                        "estimated_duration": { "type": "integer" },
                        "beats": {
                            "type": "array",
                            "items": {
                                "type": "object",
                                "required": ["beat_type", "description"],
                                "properties": {
                                    "beat_type": { "type": "string" },
                                    "description": { "type": "string" },
                                    "source_chapter_number": { "type": "integer" }
                                }
                            }
                        }
                    }
                }
            }
        }
    })
}

#[allow(clippy::too_many_arguments)]
pub fn build_adaptation_plan_messages(
    mode_label: &str,
    target_episodes: i64,
    target_duration: i64,
    pacing: &str,
    bible_context: &str,
    book_summary: &str,
    chapters_digest: &str,
    user_instructions: &str,
) -> Vec<ChatMessage> {
    let system = "你是资深 AI 漫剧影视化改编总编剧。请严格输出符合 JSON Schema 的改编总纲与季度规划。\n\
硬性红线：\n\
1. 不得擅自篡改下方【已确认小说圣经】中的人物身份、世界观规则和核心主线。\n\
2. 所有重大保留/调整/合并/删减决定必须写入 changes 数组，写明理由与对应原著章节号。\n\
3. 不要为了凑集数强行注水拆分剧情；单集时长目标 60~180 秒。";

    let user = format!(
        "改编模式：{mode_label}\n目标总集数：约 {target_episodes} 集\n单集目标时长：{target_duration} 秒\n叙事节奏：{pacing}\n用户特别要求：{user_instructions}\n\n\
【已确认小说圣经】\n{bible_context}\n\n\
【全书分析概览】\n{book_summary}\n\n\
【原著章节摘要】\n{chapters_digest}"
    );

    vec![
        ChatMessage {
            role: "system".to_string(),
            content: system.to_string(),
        },
        ChatMessage {
            role: "user".to_string(),
            content: user,
        },
    ]
}

pub fn build_episode_outlines_messages(
    season_title: &str,
    season_synopsis: &str,
    episode_count: i64,
    target_duration: i64,
    bible_context: &str,
    chapters_digest: &str,
    user_instructions: &str,
) -> Vec<ChatMessage> {
    let system = "你是连续短篇 AI 漫剧分集编剧。请严格以 JSON 输出本季分集大纲（episodes 数组）。\n\
要求：\n\
1. 每集目标时长 60~180 秒（默认 120 秒），节奏紧凑、每集必须有核心冲突、高潮与强结尾悬念（ending_hook）。\n\
2. 每集必须包含 beats（剧情节点）并尽量标注对应原著章节号 source_chapter_number。\n\
3. 严禁违背已确认小说圣经设定。";

    let user = format!(
        "季度标题：{season_title}\n季度概要：{season_synopsis}\n生成集数：{episode_count} 集\n单集目标时长：{target_duration} 秒\n用户指令：{user_instructions}\n\n\
【小说圣经】\n{bible_context}\n\n\
【原著章节摘要】\n{chapters_digest}"
    );

    vec![
        ChatMessage {
            role: "system".to_string(),
            content: system.to_string(),
        },
        ChatMessage {
            role: "user".to_string(),
            content: user,
        },
    ]
}
