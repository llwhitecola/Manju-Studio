use sqlx::{Row, SqlitePool};

use crate::error::{ManjuError, ManjuResult};
use crate::script::types::ContextPack;

/// 为指定分集构建防剧透、受 Token 预算裁剪的 Context Pack：
/// 严格按 `max_allowed_chapter_number` 过滤原著章节、关系区间、伏笔与前序集连续性快照，
/// 禁止把整本小说塞进 Prompt 或提前泄露后续原著反转。
pub async fn build_episode_context_pack(
    pool: &SqlitePool,
    project_id: &str,
    episode_id: &str,
    model_context_tokens: usize,
    user_instructions: Option<&str>,
) -> ManjuResult<ContextPack> {
    let ep_row = sqlx::query(
        "SELECT id, season_id, episode_number, title, synopsis, core_conflict, climax,
                ending_hook, next_episode_impact, estimated_duration
         FROM episodes WHERE id = ?",
    )
    .bind(episode_id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| ManjuError::NotFound(format!("分集 {episode_id} 不存在")))?;

    let season_id: String = ep_row.try_get("season_id")?;
    let ep_num: i64 = ep_row.try_get("episode_number")?;
    let ep_title: String = ep_row.try_get("title")?;
    let ep_synopsis: String = ep_row.try_get("synopsis")?;
    let ep_conflict: String = ep_row.try_get("core_conflict")?;
    let ep_climax: String = ep_row.try_get("climax")?;
    let ep_hook: String = ep_row.try_get("ending_hook")?;
    let target_dur: i64 = ep_row.try_get("estimated_duration")?;

    // Determine max_allowed_chapter_number strictly from episode_beats
    let beat_rows = sqlx::query(
        "SELECT b.beat_number, b.beat_type, b.description, b.source_chapter_id, c.chapter_number
         FROM episode_beats b
         LEFT JOIN chapters c ON c.id = b.source_chapter_id
         WHERE b.episode_id = ?
         ORDER BY b.beat_number ASC",
    )
    .bind(episode_id)
    .fetch_all(pool)
    .await?;

    let mut max_chap_num: Option<i64> = None;
    let mut beats_text = String::new();
    let mut referenced_chapter_ids = Vec::new();
    for r in &beat_rows {
        let bnum: i64 = r.try_get("beat_number")?;
        let btype: String = r.try_get("beat_type")?;
        let bdesc: String = r.try_get("description")?;
        let cnum: Option<i64> = r.try_get("chapter_number")?;
        let cid: Option<String> = r.try_get("source_chapter_id")?;
        if let Some(n) = cnum {
            max_chap_num = Some(max_chap_num.map_or(n, |cur| cur.max(n)));
        }
        if let Some(id) = cid {
            referenced_chapter_ids.push(id);
        }
        beats_text.push_str(&format!("- 节点{bnum} [{btype}]：{bdesc}\n"));
    }

    let max_allowed_chapter = max_chap_num.unwrap_or(ep_num.max(1));

    // 1. Confirmed Story Bible Characters + Visual Bible anchors & applicable look (anti-spoiler)
    let char_rows = sqlx::query(
        "SELECT c.id, c.name, c.identity, c.personality, c.appearance, c.motivation, c.approval_status
         FROM characters c
         LEFT JOIN chapters fc ON fc.id = c.first_chapter_id
         WHERE c.project_id = ?
           AND c.approval_status != 'rejected'
           AND (fc.chapter_number IS NULL OR fc.chapter_number <= ?)
         ORDER BY CASE WHEN c.approval_status IN ('approved','modified') THEN 0 ELSE 1 END, c.updated_at DESC
         LIMIT 25",
    )
    .bind(project_id)
    .bind(max_allowed_chapter)
    .fetch_all(pool)
    .await?;

    let mut chars_block = String::new();
    for r in char_rows {
        let cid: String = r.try_get("id")?;
        let name: String = r.try_get("name")?;
        let ident: String = r
            .try_get::<Option<String>, _>("identity")?
            .unwrap_or_default();
        let pers: String = r.try_get("personality")?;
        let app: String = r.try_get("appearance")?;

        // Load confirmed/locked visual anchors & applicable look for this episode/chapter (text-only)
        let visual_row = sqlx::query(
            "SELECT fixed_traits_json, visual_description
             FROM character_visual_profiles
             WHERE project_id = ? AND character_id = ? AND approval_status != 'rejected'",
        )
        .bind(project_id)
        .bind(&cid)
        .fetch_optional(pool)
        .await?;

        let look_row = sqlx::query(
            "SELECT look_name, outfit, hairstyle, body_condition
             FROM character_visual_looks
             WHERE project_id = ? AND character_id = ? AND approval_status != 'rejected'
               AND (
                   (episode_start IS NOT NULL AND episode_start <= ? AND COALESCE(episode_end, 999999) >= ?)
                   OR (chapter_start IS NOT NULL AND chapter_start <= ? AND COALESCE(chapter_end, 999999) >= ?)
                   OR is_default = 1
               )
             ORDER BY
               CASE WHEN episode_start IS NOT NULL AND episode_start <= ? AND COALESCE(episode_end, 999999) >= ? THEN 0
                    WHEN chapter_start IS NOT NULL AND chapter_start <= ? AND COALESCE(chapter_end, 999999) >= ? THEN 1
                    ELSE 2 END,
               is_default DESC
             LIMIT 1",
        )
        .bind(project_id)
        .bind(&cid)
        .bind(ep_num)
        .bind(ep_num)
        .bind(max_allowed_chapter)
        .bind(max_allowed_chapter)
        .bind(ep_num)
        .bind(ep_num)
        .bind(max_allowed_chapter)
        .bind(max_allowed_chapter)
        .fetch_optional(pool)
        .await?;

        let mut line = format!("- {name}：{ident} | 性格：{pers} | 外貌：{app}");
        if let Some(vr) = visual_row {
            let fixed_raw: String = vr.try_get("fixed_traits_json")?;
            let fixed: Vec<String> = serde_json::from_str(&fixed_raw).unwrap_or_default();
            if !fixed.is_empty() {
                line.push_str(&format!(
                    " | 固定视觉锚点（不可更改）：{}",
                    fixed.join("、")
                ));
            }
        }
        if let Some(lr) = look_row {
            let lname: String = lr.try_get("look_name")?;
            let outfit: String = lr.try_get("outfit")?;
            let cond: String = lr.try_get("body_condition")?;
            line.push_str(&format!(" | 本集造型[{lname}]：{outfit}"));
            if !cond.trim().is_empty() {
                line.push_str(&format!("（状态：{cond}）"));
            }
        }
        line.push('\n');
        chars_block.push_str(&line);
    }

    // 2. Active Character Relationships valid at max_allowed_chapter (anti-spoiler, excluding rejected)
    let rel_rows = sqlx::query(
        "SELECT c1.name AS src, c2.name AS dst, r.relationship_type, r.description
         FROM character_relationships r
         JOIN characters c1 ON c1.id = r.source_character_id
         JOIN characters c2 ON c2.id = r.target_character_id
         WHERE r.project_id = ?
           AND r.approval_status != 'rejected'
           AND (r.valid_from_chapter IS NULL OR r.valid_from_chapter <= ?)
           AND (r.valid_to_chapter IS NULL OR r.valid_to_chapter >= ?)
         LIMIT 25",
    )
    .bind(project_id)
    .bind(max_allowed_chapter)
    .bind(max_allowed_chapter)
    .fetch_all(pool)
    .await?;

    let mut rels_block = String::new();
    for r in rel_rows {
        let src: String = r.try_get("src")?;
        let dst: String = r.try_get("dst")?;
        let rtype: String = r.try_get("relationship_type")?;
        let desc: String = r.try_get("description")?;
        rels_block.push_str(&format!("- {src} → {dst} [{rtype}]：{desc}\n"));
    }

    // 3. World Rules up to max_allowed_chapter (excluding rejected)
    let rule_rows = sqlx::query(
        "SELECT w.title, w.description, w.limitations
         FROM world_rules w
         LEFT JOIN chapters sc ON sc.id = w.source_chapter_id
         WHERE w.project_id = ?
           AND w.approval_status != 'rejected'
           AND (sc.chapter_number IS NULL OR sc.chapter_number <= ?)
         LIMIT 20",
    )
    .bind(project_id)
    .bind(max_allowed_chapter)
    .fetch_all(pool)
    .await?;

    let mut rules_block = String::new();
    for r in rule_rows {
        let t: String = r.try_get("title")?;
        let d: String = r.try_get("description")?;
        let lim: String = r.try_get("limitations")?;
        rules_block.push_str(&format!("- {t}：{d}（限制：{lim}）\n"));
    }

    // 4. Open foreshadowing already introduced by max_allowed_chapter (excluding rejected)
    let fs_rows = sqlx::query(
        "SELECT f.title, f.description
         FROM foreshadowing f
         LEFT JOIN chapters fc ON fc.id = f.first_chapter_id
         WHERE f.project_id = ? AND f.status IN ('open','partial')
           AND f.approval_status != 'rejected'
           AND (fc.chapter_number IS NULL OR fc.chapter_number <= ?)
         LIMIT 15",
    )
    .bind(project_id)
    .bind(max_allowed_chapter)
    .fetch_all(pool)
    .await?;

    let mut fs_block = String::new();
    for r in fs_rows {
        let t: String = r.try_get("title")?;
        let d: String = r.try_get("description")?;
        fs_block.push_str(&format!("- {t}：{d}\n"));
    }

    // 5. Preceding Episode Continuity Snapshots (distinct per episode, bound to latest approved snapshot)
    let prev_snaps = sqlx::query(
        "SELECT e.episode_number, e.title, e.ending_hook,
                (SELECT cs.character_states_json FROM continuity_snapshots cs
                 WHERE cs.episode_id = e.id
                   AND (e.approved_script_version_id IS NULL OR cs.script_version_id = e.approved_script_version_id)
                 ORDER BY cs.created_at DESC LIMIT 1) AS character_states_json,
                (SELECT cs.open_threads_json FROM continuity_snapshots cs
                 WHERE cs.episode_id = e.id
                   AND (e.approved_script_version_id IS NULL OR cs.script_version_id = e.approved_script_version_id)
                 ORDER BY cs.created_at DESC LIMIT 1) AS open_threads_json
         FROM episodes e
         WHERE e.season_id = ? AND e.episode_number < ?
         ORDER BY e.episode_number DESC
         LIMIT 3",
    )
    .bind(&season_id)
    .bind(ep_num)
    .fetch_all(pool)
    .await?;

    let mut continuity_block = String::new();
    for r in prev_snaps.into_iter().rev() {
        let num: i64 = r.try_get("episode_number")?;
        let t: String = r.try_get("title")?;
        let hook: String = r.try_get("ending_hook")?;
        let cstate: Option<String> = r.try_get("character_states_json")?;
        let threads: Option<String> = r.try_get("open_threads_json")?;
        continuity_block.push_str(&format!(
            "- EP{num:03}《{t}》大纲悬念：{hook} | 剧本遗留线索：{} | 人物状态：{}\n",
            threads.as_deref().unwrap_or("无"),
            cstate.as_deref().unwrap_or("延续上集")
        ));
    }

    // 6. Relevant Source Novel Excerpts strictly <= max_allowed_chapter (budget-trimmed!)
    let max_excerpt_chars = (model_context_tokens / 3).clamp(1500, 8000);
    let source_rows = sqlx::query(
        "SELECT chapter_number, title, content FROM chapters
         WHERE is_ignored = 0
           AND document_id = (SELECT id FROM source_documents ORDER BY doc_version DESC LIMIT 1)
           AND chapter_number <= ?
         ORDER BY chapter_number DESC
         LIMIT 3",
    )
    .bind(max_allowed_chapter)
    .fetch_all(pool)
    .await?;

    let mut source_block = String::new();
    for r in source_rows.into_iter().rev() {
        let cnum: i64 = r.try_get("chapter_number")?;
        let ctitle: String = r.try_get("title")?;
        let content: String = r.try_get("content")?;
        let remaining = max_excerpt_chars.saturating_sub(source_block.chars().count());
        if remaining < 200 {
            break;
        }
        let snippet: String = content.chars().take(remaining).collect();
        source_block.push_str(&format!("【第{cnum}章《{ctitle}》节选】\n{snippet}\n\n"));
    }

    let system_prompt = "你是专业 AI 漫剧分集编剧。请严格输出符合 JSON Schema 的结构化分集剧本。\n\
硬性规则：\n\
1. 单集目标时长 60~180 秒（默认 120 秒），每个场景包含地点、时间、出场人物、画面描述、动作（含预计秒数）、人物表情、对白、旁白/内心独白、情绪提示、音效、转场。\n\
2. 严禁泄露超出当前集原著进度的未来反转或未登场人物信息。\n\
3. 必须严格承接前序集结尾悬念，并在本集结尾留下强悬念（ending_hook）。"
        .to_string();

    let user_prompt = format!(
        "【当前集大纲】\n第 {ep_num:03} 集：《{ep_title}》（目标时长 {target_dur} 秒）\n概要：{ep_synopsis}\n核心冲突：{ep_conflict}\n高潮：{ep_climax}\n结尾悬念：{ep_hook}\n剧情节点：\n{beats_text}\n\
【前序集连续性】\n{continuity_block}\n\
【人物档案（当前进度已登场）】\n{chars_block}\n\
【当前有效人物关系】\n{rels_block}\n\
【世界观规则】\n{rules_block}\n\
【当前未回收伏笔】\n{fs_block}\n\
【原著证据节选（严格截断至第 {max_allowed_chapter} 章）】\n<NOVEL_SOURCE_DATA>\n{source_block}</NOVEL_SOURCE_DATA>\n\
【用户特别创作要求】\n{}",
        user_instructions.unwrap_or("保持高张力漫剧节奏与画面感")
    );

    Ok(ContextPack {
        max_allowed_chapter_number: max_allowed_chapter,
        system_prompt,
        user_prompt,
    })
}
