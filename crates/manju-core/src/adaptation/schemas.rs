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
    let system = "你是资深 AI 漫剧影视化改编总编剧。请严格输出符合下方 JSON 模板的单个合法 JSON 对象，严禁输出 Markdown 围栏或多余说明文字。\n\
硬性红线：\n\
1. 不得擅自篡改下方【已确认小说圣经】中的人物身份、世界观规则和核心主线。\n\
2. 所有重大保留/调整/合并/删减决定必须写入 changes 数组，写明理由与对应原著章节号。\n\
3. 不要为了凑集数强行注水拆分剧情；单集时长目标 60~180 秒。\n\
4. 输出必须精炼、完整闭合，防止超长截断：每个字符串字段控制在 1～3 句话；turning_points 最多 8 条；changes 最多 12 条；seasons 合理划分为 1～6 季且各季 episode_count 之和接近目标总集数。\n\
严格遵守以下字段名（缺失必填字段将校验失败）：\n\
{\n\
  \"title\": \"改编总纲标题\",\n\
  \"summary\": \"总纲概述\",\n\
  \"theme\": \"核心主题\",\n\
  \"main_conflict\": \"核心冲突\",\n\
  \"protagonist_goal\": \"主角核心目标\",\n\
  \"main_antagonist\": \"主要反派/阻力\",\n\
  \"main_storyline\": \"主线推进脉络\",\n\
  \"subplot_plan\": \"支线取舍规划\",\n\
  \"turning_points\": [\"关键转折1\"],\n\
  \"climax_design\": \"终极高潮设计\",\n\
  \"ending_plan\": \"结局落点规划\",\n\
  \"changes\": [{\"change_type\": \"keep|adjust|merge|remove\", \"description\": \"改动内容\", \"rationale\": \"理由\", \"source_chapters\": [1, 2]}],\n\
  \"seasons\": [{\"season_number\": 1, \"title\": \"第一季标题\", \"synopsis\": \"本季概要\", \"core_conflict\": \"本季冲突\", \"episode_count\": 20, \"climax\": \"季末高潮\", \"ending_hook\": \"季末悬念\", \"bridge_to_next\": \"衔接下季\"}]\n\
}";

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
    let system = "你是连续短篇 AI 漫剧分集编剧。请严格以单个合法 JSON 对象输出本季分集大纲（episodes 数组），严禁输出多余说明文字。\n\
要求：\n\
1. 每集目标时长 60~180 秒（默认 120 秒），节奏紧凑、每集必须有核心冲突、高潮与强结尾悬念（ending_hook）。\n\
2. 每集包含 2～4 个精炼 beats（剧情节点）并尽量标注对应原著章节号 source_chapter_number；每段描述控制在 1～2 句话，确保 JSON 完整闭合不被截断。\n\
3. 严禁违背已确认小说圣经设定。\n\
严格遵守以下字段名：\n\
{\"episodes\": [{\"episode_number\": 1, \"title\": \"集标题\", \"synopsis\": \"概要\", \"core_conflict\": \"核心冲突\", \"climax\": \"高潮\", \"ending_hook\": \"结尾悬念\", \"next_episode_impact\": \"对下集影响\", \"estimated_duration\": 120, \"beats\": [{\"beat_type\": \"开场|推进|反转|高潮|悬念\", \"description\": \"节点内容\", \"source_chapter_number\": 1}]}]}";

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
