pub mod backup;

use std::fs::File;
use std::path::Path;

use chrono::Utc;
use docx_rs::{BreakType, Docx, Paragraph, Run, RunFonts};
use serde::{Deserialize, Serialize};
use serde_json::json;
use tracing::info;

use crate::error::{ManjuError, ManjuResult};
use crate::script::ScriptVersionDto;
use crate::service::ManjuCore;

pub use backup::BackupResultDto;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ExportFormat {
    Txt,
    Markdown,
    Docx,
    Json,
}

impl ExportFormat {
    pub fn extension(&self) -> &'static str {
        match self {
            Self::Txt => "txt",
            Self::Markdown => "md",
            Self::Docx => "docx",
            Self::Json => "json",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExportScope {
    SingleEpisode,
    MultiEpisode,
    FullSeason,
    StoryBible,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportRequest {
    pub project_id: String,
    pub scope: ExportScope,
    pub format: ExportFormat,
    pub season_id: Option<String>,
    pub episode_ids: Option<Vec<String>>,
    pub output_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportResultDto {
    pub output_path: String,
    pub format: ExportFormat,
    pub scope: ExportScope,
    pub bytes_written: u64,
    pub item_count: usize,
}

struct ExportEpisodeBundle {
    episode_number: i64,
    episode_title: String,
    version: ScriptVersionDto,
}

impl ManjuCore {
    pub async fn export_project_content(&self, req: ExportRequest) -> ManjuResult<ExportResultDto> {
        let project = self.get_project(&req.project_id).await?;
        let stamp = Utc::now().format("%Y%m%d_%H%M%S").to_string();
        let default_name =
            format!("manju_{:?}_{stamp}.{}", req.scope, req.format.extension()).to_lowercase();
        let default_exports_dir = Path::new(&project.root_path).join("exports");
        let out_path = match req
            .output_path
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            Some(custom) => crate::security::validate_safe_output_path(
                custom,
                self.data_root(),
                &default_exports_dir,
                req.format.extension(),
            )?,
            None => default_exports_dir.join(default_name),
        };

        if let Some(parent) = out_path.parent() {
            std::fs::create_dir_all(parent)?;
        }

        if req.scope == ExportScope::StoryBible {
            let chars = self.list_characters(&req.project_id).await?;
            let rels = self.list_relationships(&req.project_id).await?;
            let rules = self.list_world_rules(&req.project_id).await?;
            let factions = self.list_factions(&req.project_id).await?;
            let timeline = self.list_timeline_events(&req.project_id).await?;
            let foreshadowing = self.list_foreshadowing(&req.project_id).await?;
            let plans = self.list_adaptation_plans(&req.project_id).await?;
            let issues = self.list_review_issues(&req.project_id, None).await?;
            let book = self.get_latest_book_analysis(&req.project_id).await?;

            let item_count = chars.len() + rules.len() + timeline.len() + foreshadowing.len();
            match req.format {
                ExportFormat::Json => {
                    let payload = json!({
                        "project": project.name,
                        "bookAnalysis": book,
                        "characters": chars,
                        "relationships": rels,
                        "worldRules": rules,
                        "factions": factions,
                        "timeline": timeline,
                        "foreshadowing": foreshadowing,
                        "adaptationPlans": plans,
                        "reviewIssues": issues,
                    });
                    let json_bytes = serde_json::to_vec_pretty(&payload)
                        .map_err(|e| ManjuError::Internal(e.to_string()))?;
                    std::fs::write(&out_path, json_bytes)?;
                }
                ExportFormat::Txt | ExportFormat::Markdown => {
                    let mut text = format!("# {} — 小说圣经与审核总表\n\n", project.name);
                    if let Some(b) = &book {
                        text.push_str(&format!(
                            "## 全书总览\n{}\n\n主线：{}\n\n",
                            b.synopsis, b.main_storyline
                        ));
                    }
                    text.push_str("## 人物档案\n");
                    for c in &chars {
                        text.push_str(&format!(
                            "- **{}**（{}）：{}\n",
                            c.name,
                            c.identity.as_deref().unwrap_or("—"),
                            c.personality
                        ));
                    }
                    text.push_str("\n## 世界观规则\n");
                    for w in &rules {
                        text.push_str(&format!(
                            "- [{}] **{}**：{}\n",
                            w.category, w.title, w.description
                        ));
                    }
                    text.push_str("\n## 时间线\n");
                    for t in &timeline {
                        text.push_str(&format!(
                            "- #{} {}（{}）：{}\n",
                            t.narrative_order,
                            t.title,
                            t.story_time.as_deref().unwrap_or("不确定"),
                            t.description
                        ));
                    }
                    text.push_str("\n## 伏笔档案\n");
                    for f in &foreshadowing {
                        text.push_str(&format!(
                            "- **{}** [{}]：{}\n",
                            f.title, f.status, f.description
                        ));
                    }
                    text.push_str("\n## 质量审核报告\n");
                    for iss in &issues {
                        text.push_str(&format!(
                            "- [{} / {}] {} -> 建议：{}\n",
                            iss.severity, iss.issue_type, iss.description, iss.suggestion
                        ));
                    }
                    std::fs::write(&out_path, text.as_bytes())?;
                }
                ExportFormat::Docx => {
                    let out_clone = out_path.clone();
                    let proj_name = project.name.clone();
                    tokio::task::spawn_blocking(move || -> ManjuResult<()> {
                        let mut docx = Docx::new();
                        docx =
                            docx.add_paragraph(cjk_heading(&format!("{proj_name} — 小说圣经"), 36));
                        docx = docx.add_paragraph(cjk_heading("一、人物档案", 28));
                        for c in &chars {
                            docx = docx.add_paragraph(cjk_para(&format!(
                                "{}（{}）：{} {}",
                                c.name,
                                c.identity.as_deref().unwrap_or("—"),
                                c.personality,
                                c.description
                            )));
                        }
                        docx = docx.add_paragraph(cjk_heading("二、世界观规则", 28));
                        for w in &rules {
                            docx = docx.add_paragraph(cjk_para(&format!(
                                "[{}] {}：{}",
                                w.category, w.title, w.description
                            )));
                        }
                        docx = docx.add_paragraph(cjk_heading("三、伏笔档案", 28));
                        for f in &foreshadowing {
                            docx = docx.add_paragraph(cjk_para(&format!(
                                "{} [{}]：{}",
                                f.title, f.status, f.description
                            )));
                        }
                        let file = File::create(&out_clone)?;
                        docx.build()
                            .pack(file)
                            .map_err(|e| ManjuError::Io(format!("生成 DOCX 失败: {e}")))?;
                        Ok(())
                    })
                    .await
                    .map_err(|e| ManjuError::Internal(e.to_string()))??;
                }
            }

            let bytes_written = std::fs::metadata(&out_path)?.len();
            return Ok(ExportResultDto {
                output_path: out_path.to_string_lossy().to_string(),
                format: req.format,
                scope: req.scope,
                bytes_written,
                item_count,
            });
        }

        // Script Export (Single / Multi / FullSeason)
        let bundles = self.collect_episode_bundles(&req).await?;
        if bundles.is_empty() {
            return Err(ManjuError::Validation(
                "所选范围内没有已生成的分集剧本，请先生成至少一集剧本".to_string(),
            ));
        }

        let item_count = bundles.len();
        let proj_name = project.name.clone();

        match req.format {
            ExportFormat::Json => {
                let data: Vec<_> = bundles
                    .iter()
                    .map(|b| {
                        json!({
                            "episodeNumber": b.episode_number,
                            "episodeTitle": b.episode_title,
                            "version": b.version,
                        })
                    })
                    .collect();
                let payload = json!({ "project": proj_name, "episodes": data });
                let json_bytes = serde_json::to_vec_pretty(&payload)
                    .map_err(|e| ManjuError::Internal(e.to_string()))?;
                std::fs::write(&out_path, json_bytes)?;
            }
            ExportFormat::Txt => {
                let txt = render_scripts_txt(&proj_name, &bundles);
                std::fs::write(&out_path, txt.as_bytes())?;
            }
            ExportFormat::Markdown => {
                let md = render_scripts_markdown(&proj_name, &bundles);
                std::fs::write(&out_path, md.as_bytes())?;
            }
            ExportFormat::Docx => {
                let out_clone = out_path.clone();
                tokio::task::spawn_blocking(move || -> ManjuResult<()> {
                    write_scripts_docx(&out_clone, &proj_name, &bundles)
                })
                .await
                .map_err(|e| ManjuError::Internal(e.to_string()))??;
            }
        }

        let bytes_written = std::fs::metadata(&out_path)?.len();
        info!(
            project_id = %req.project_id,
            output = %out_path.display(),
            bytes = bytes_written,
            "Exported script bundle"
        );

        Ok(ExportResultDto {
            output_path: out_path.to_string_lossy().to_string(),
            format: req.format,
            scope: req.scope,
            bytes_written,
            item_count,
        })
    }

    async fn collect_episode_bundles(
        &self,
        req: &ExportRequest,
    ) -> ManjuResult<Vec<ExportEpisodeBundle>> {
        let mut target_episodes = Vec::new();
        match req.scope {
            ExportScope::FullSeason => {
                let sid = req.season_id.as_deref().ok_or_else(|| {
                    ManjuError::Validation("全季导出必须指定 season_id".to_string())
                })?;
                target_episodes = self.list_episodes(&req.project_id, sid).await?;
            }
            ExportScope::SingleEpisode | ExportScope::MultiEpisode => {
                let ids = req
                    .episode_ids
                    .as_ref()
                    .filter(|v| !v.is_empty())
                    .ok_or_else(|| {
                        ManjuError::Validation("请选择至少一个要导出的分集".to_string())
                    })?;
                let seasons = self.list_seasons(&req.project_id, None).await?;
                for s in seasons {
                    let eps = self.list_episodes(&req.project_id, &s.id).await?;
                    for ep in eps {
                        if ids.contains(&ep.id) {
                            target_episodes.push(ep);
                        }
                    }
                }
            }
            ExportScope::StoryBible => {}
        }

        let mut bundles = Vec::new();
        for ep in target_episodes {
            // Prefer approved version, fallback to latest version
            let chosen_id = if let Some(aid) = ep.approved_script_version_id {
                Some(aid)
            } else {
                let vers = self.list_script_versions(&req.project_id, &ep.id).await?;
                vers.first().map(|v| v.id.clone())
            };
            if let Some(vid) = chosen_id {
                let ver = self.get_script_version(&req.project_id, &vid, None).await?;
                bundles.push(ExportEpisodeBundle {
                    episode_number: ep.episode_number,
                    episode_title: ep.title,
                    version: ver,
                });
            }
        }
        Ok(bundles)
    }
}

fn render_scripts_txt(project_name: &str, bundles: &[ExportEpisodeBundle]) -> String {
    let mut out =
        format!("《{project_name}》AI 漫剧分集剧本\n========================================\n\n");
    for b in bundles {
        let c = &b.version.content;
        out.push_str(&format!(
            "第{:03}集：{}（v{} · 预计 {} 秒）\n概要：{}\n\n",
            b.episode_number,
            c.title,
            b.version.version_number,
            b.version.duration_report.total_secs,
            c.synopsis
        ));
        for s in &c.scenes {
            out.push_str(&format!(
                "场景 {:02}\n地点：{}\n时间：{}\n人物：{}\n\n【画面】\n{}\n\n",
                s.scene_number,
                s.location,
                s.time_description,
                s.characters.join("、"),
                s.scene_description
            ));
            if !s.actions.is_empty() {
                out.push_str("【动作】\n");
                for a in &s.actions {
                    out.push_str(&format!("- {}（约{}秒）\n", a.text, a.duration_secs));
                }
                out.push('\n');
            }
            if !s.dialogues.is_empty() {
                out.push_str("【对白】\n");
                for d in &s.dialogues {
                    let emo = if d.emotion.is_empty() {
                        String::new()
                    } else {
                        format!("（{}）", d.emotion)
                    };
                    out.push_str(&format!("{}{}：{}\n", d.character, emo, d.line));
                }
                out.push('\n');
            }
            if !s.narration.is_empty() {
                out.push_str(&format!("【旁白】\n{}\n\n", s.narration.join("\n")));
            }
            if !s.sound_effects.is_empty() {
                out.push_str(&format!("【音效】{}\n", s.sound_effects.join("、")));
            }
            if !s.transition.is_empty() {
                out.push_str(&format!("【转场】{}\n", s.transition));
            }
            out.push('\n');
        }
        if !c.ending_hook.is_empty() {
            out.push_str(&format!("【结尾悬念】\n{}\n", c.ending_hook));
        }
        out.push_str("\n----------------------------------------\n\n");
    }
    out
}

fn render_scripts_markdown(project_name: &str, bundles: &[ExportEpisodeBundle]) -> String {
    let mut out = format!("# 《{project_name}》AI 漫剧分集剧本\n\n");
    for b in bundles {
        let c = &b.version.content;
        out.push_str(&format!(
            "## 第{:03}集：{}\n\n> 版本 v{} · 预计时长 {} 秒 · {}\n\n",
            b.episode_number,
            c.title,
            b.version.version_number,
            b.version.duration_report.total_secs,
            c.synopsis
        ));
        for s in &c.scenes {
            out.push_str(&format!(
                "### 场景 {:02} · {}（{}）\n\n- **出场人物**：{}\n- **画面**：{}\n",
                s.scene_number,
                s.location,
                s.time_description,
                s.characters.join("、"),
                s.scene_description
            ));
            for a in &s.actions {
                out.push_str(&format!("- **动作**：{}（{}s）\n", a.text, a.duration_secs));
            }
            for d in &s.dialogues {
                out.push_str(&format!("- **{}**：{}\n", d.character, d.line));
            }
            if !s.sound_effects.is_empty() {
                out.push_str(&format!("- **音效**：{}\n", s.sound_effects.join("、")));
            }
            out.push('\n');
        }
        if !c.ending_hook.is_empty() {
            out.push_str(&format!("**【结尾悬念】** {}\n\n---\n\n", c.ending_hook));
        }
    }
    out
}

fn write_scripts_docx(
    out_path: &Path,
    project_name: &str,
    bundles: &[ExportEpisodeBundle],
) -> ManjuResult<()> {
    let mut docx = Docx::new();
    docx = docx.add_paragraph(cjk_heading(
        &format!("《{project_name}》AI 漫剧分集剧本"),
        36,
    ));

    for (idx, b) in bundles.iter().enumerate() {
        if idx > 0 {
            docx =
                docx.add_paragraph(Paragraph::new().add_run(Run::new().add_break(BreakType::Page)));
        }
        let c = &b.version.content;
        docx = docx.add_paragraph(cjk_heading(
            &format!(
                "第{:03}集：{}（v{} · 预计 {} 秒）",
                b.episode_number,
                c.title,
                b.version.version_number,
                b.version.duration_report.total_secs
            ),
            28,
        ));
        if !c.synopsis.is_empty() {
            docx = docx.add_paragraph(cjk_para(&format!("本集概要：{}", c.synopsis)));
        }

        for s in &c.scenes {
            docx = docx.add_paragraph(cjk_heading(
                &format!(
                    "场景 {:02} | {} · {}",
                    s.scene_number, s.location, s.time_description
                ),
                24,
            ));
            if !s.characters.is_empty() {
                docx =
                    docx.add_paragraph(cjk_para(&format!("出场人物：{}", s.characters.join("、"))));
            }
            docx = docx.add_paragraph(cjk_para(&format!("【画面】{}", s.scene_description)));
            for a in &s.actions {
                docx = docx.add_paragraph(cjk_para(&format!("【动作】{}", a.text)));
            }
            for d in &s.dialogues {
                docx = docx.add_paragraph(cjk_dialogue(&d.character, &d.line));
            }
            for n in &s.narration {
                docx = docx.add_paragraph(cjk_para(&format!("【旁白】{n}")));
            }
            if !s.sound_effects.is_empty() {
                docx = docx
                    .add_paragraph(cjk_para(&format!("【音效】{}", s.sound_effects.join("、"))));
            }
        }

        if !c.ending_hook.is_empty() {
            docx = docx.add_paragraph(cjk_para(&format!("【结尾悬念】{}", c.ending_hook)));
        }
    }

    let file = File::create(out_path)?;
    docx.build()
        .pack(file)
        .map_err(|e| ManjuError::Io(format!("生成 DOCX 失败: {e}")))?;
    Ok(())
}

fn cjk_fonts() -> RunFonts {
    RunFonts::new()
        .ascii("Microsoft YaHei")
        .hi_ansi("Microsoft YaHei")
        .east_asia("Microsoft YaHei")
}

fn cjk_heading(text: &str, size_half_pt: usize) -> Paragraph {
    Paragraph::new().add_run(
        Run::new()
            .add_text(text)
            .fonts(cjk_fonts())
            .bold()
            .size(size_half_pt),
    )
}

fn cjk_para(text: &str) -> Paragraph {
    Paragraph::new().add_run(Run::new().add_text(text).fonts(cjk_fonts()).size(21))
}

fn cjk_dialogue(speaker: &str, line: &str) -> Paragraph {
    Paragraph::new()
        .add_run(
            Run::new()
                .add_text(format!("{speaker}："))
                .fonts(cjk_fonts())
                .bold()
                .size(21),
        )
        .add_run(Run::new().add_text(line).fonts(cjk_fonts()).size(21))
}
