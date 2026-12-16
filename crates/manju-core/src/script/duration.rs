use crate::script::types::{DurationReport, SceneItem};

pub const DEFAULT_CHARS_PER_MINUTE: f64 = 240.0;
pub const MIN_EPISODE_SECS: i64 = 60;
pub const MAX_EPISODE_SECS: i64 = 180;

/// 精细时长估算：
/// 总时长 = 对白时长 + 旁白/内心独白时长 + 动作时长 + 转场时长 + 情绪停顿时长
pub fn estimate_script_duration(
    scenes: &mut [SceneItem],
    chars_per_minute: Option<f64>,
) -> DurationReport {
    let cpm = chars_per_minute
        .unwrap_or(DEFAULT_CHARS_PER_MINUTE)
        .clamp(120.0, 420.0);
    let cps = cpm / 60.0;

    let mut dialogue_secs = 0.0_f64;
    let mut narration_secs = 0.0_f64;
    let mut action_secs = 0.0_f64;
    let mut transition_secs = 0.0_f64;
    let mut pause_secs = 0.0_f64;

    let mut scene_durations: Vec<(i64, f64)> = Vec::with_capacity(scenes.len());

    for scene in scenes.iter_mut() {
        let dlg_chars: usize = scene
            .dialogues
            .iter()
            .map(|d| count_spoken_chars(&d.line))
            .sum();
        let nar_chars: usize = scene
            .narration
            .iter()
            .map(|n| count_spoken_chars(n))
            .sum::<usize>()
            + scene
                .inner_monologue
                .iter()
                .map(|m| count_spoken_chars(&m.line))
                .sum::<usize>();

        let s_dlg = dlg_chars as f64 / cps;
        let s_nar = nar_chars as f64 / cps;
        let s_act: f64 = scene
            .actions
            .iter()
            .map(|a| a.duration_secs.clamp(0.5, 30.0))
            .sum();
        let s_trans = scene.transition_secs.clamp(0.0, 10.0);
        let s_pause = scene.pause_secs.clamp(0.0, 15.0);

        let scene_total = s_dlg + s_nar + s_act + s_trans + s_pause;
        scene.estimated_duration_secs = scene_total.round() as i64;

        dialogue_secs += s_dlg;
        narration_secs += s_nar;
        action_secs += s_act;
        transition_secs += s_trans;
        pause_secs += s_pause;
        scene_durations.push((scene.scene_number, scene_total));
    }

    let total_secs = (dialogue_secs + narration_secs + action_secs + transition_secs + pause_secs)
        .round() as i64;

    let mut warnings = Vec::new();
    let mut trim_candidate_scenes = Vec::new();

    let status = if total_secs > MAX_EPISODE_SECS {
        warnings.push(format!(
            "当前预计时长 {total_secs} 秒，超出 180 秒上限；建议精简较长过渡场景或拆分为两集（系统不会自动删除关键剧情）。"
        ));
        scene_durations.sort_by(|a, b| b.1.total_cmp(&a.1));
        for (sn, dur) in scene_durations.into_iter().take(2) {
            if dur >= 25.0 {
                trim_candidate_scenes.push(sn);
            }
        }
        "too_long".to_string()
    } else if total_secs < MIN_EPISODE_SECS {
        warnings.push(format!(
            "当前预计时长 {total_secs} 秒，低于 60 秒下限；建议补充必要动作/对白冲突或保持短集，禁止无意义注水。"
        ));
        "too_short".to_string()
    } else {
        "ok".to_string()
    };

    DurationReport {
        total_secs,
        dialogue_secs: round1(dialogue_secs),
        narration_secs: round1(narration_secs),
        action_secs: round1(action_secs),
        transition_secs: round1(transition_secs),
        pause_secs: round1(pause_secs),
        status,
        warnings,
        trim_candidate_scenes,
    }
}

fn count_spoken_chars(text: &str) -> usize {
    text.chars()
        .filter(|c| !c.is_whitespace() && !matches!(c, '（' | '）' | '(' | ')' | '【' | '】'))
        .count()
}

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}
