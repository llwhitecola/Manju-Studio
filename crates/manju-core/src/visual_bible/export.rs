use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};

use chrono::Utc;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

use crate::error::{ManjuError, ManjuResult};
use crate::security::validate_safe_output_path;
use crate::service::ManjuCore;
use crate::visual_bible::assets::resolve_visual_asset_abs_path;
use crate::visual_bible::types::{
    CharacterVisualAssetDto, CharacterVisualLookDto, CharacterVisualProfileDto,
    VisualExportRequest, VisualExportResultDto,
};
use crate::visual_bible::validation::compose_visual_prompt_text;

struct ExportedCharacterBundle {
    profile: CharacterVisualProfileDto,
    looks: Vec<CharacterVisualLookDto>,
    assets: Vec<CharacterVisualAssetDto>,
}

impl ManjuCore {
    pub async fn export_character_visual_pack(
        &self,
        req: VisualExportRequest,
    ) -> ManjuResult<VisualExportResultDto> {
        let format = req.format.trim().to_ascii_lowercase();
        if !matches!(format.as_str(), "json" | "markdown" | "txt" | "zip") {
            return Err(ManjuError::Validation(format!(
                "不支持的视觉导出格式：{format}（支持 json / markdown / txt / zip）"
            )));
        }

        let project = self.get_project(&req.project_id).await?;
        let project_root = Path::new(&project.root_path);
        let overview = self.list_character_visual_profiles(&req.project_id).await?;

        let selected_ids: Vec<String> = match &req.character_ids {
            Some(ids) if !ids.is_empty() => ids.clone(),
            _ => overview
                .iter()
                .filter(|c| c.has_visual_profile)
                .map(|c| c.character_id.clone())
                .collect(),
        };

        if selected_ids.is_empty() {
            return Err(ManjuError::Validation(
                "没有可导出的人物视觉档案，请先至少为一个人物建立视觉档案".to_string(),
            ));
        }

        let mut bundles = Vec::new();
        let mut warnings = Vec::new();
        let mut total_looks = 0_usize;
        let mut total_assets = 0_usize;

        for cid in &selected_ids {
            let Some(profile) = self
                .get_character_visual_profile(&req.project_id, cid)
                .await?
            else {
                warnings.push(format!("人物 {cid} 尚未建立视觉档案，已跳过"));
                continue;
            };
            let looks = self
                .list_character_visual_looks(&req.project_id, cid)
                .await?;
            let assets = self
                .list_character_visual_assets(&req.project_id, cid, None)
                .await?;

            for asset in &assets {
                if !asset.file_exists {
                    warnings.push(format!(
                        "人物「{}」的参考图片「{}」文件缺失（{}）",
                        profile.character_name, asset.file_name, asset.relative_path
                    ));
                }
            }

            total_looks += looks.len();
            total_assets += assets.len();
            bundles.push(ExportedCharacterBundle {
                profile,
                looks,
                assets,
            });
        }

        if bundles.is_empty() {
            return Err(ManjuError::Validation(
                "所选人物均未建立视觉档案，无法导出".to_string(),
            ));
        }

        let now = Utc::now();
        let ts = now.format("%Y%m%d_%H%M%S");
        let ext = match format.as_str() {
            "json" => "json",
            "markdown" => "md",
            "txt" => "txt",
            "zip" => "zip",
            _ => unreachable!(),
        };

        let exports_dir = project_root.join("exports");
        std::fs::create_dir_all(&exports_dir)?;
        let out_path: PathBuf = match &req.output_path {
            Some(p) if !p.trim().is_empty() => {
                validate_safe_output_path(p, self.data_root(), &exports_dir, ext)?
            }
            _ => exports_dir.join(format!("Character_Visual_Pack_{ts}.{ext}")),
        };
        if let Some(parent) = out_path.parent() {
            std::fs::create_dir_all(parent)?;
        }

        let created_at = now.to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
        let bytes_written = match format.as_str() {
            "json" => {
                let doc = build_pack_json(&project.id, &project.name, &created_at, &bundles);
                let content = serde_json::to_string_pretty(&doc)
                    .map_err(|e| ManjuError::Internal(e.to_string()))?;
                std::fs::write(&out_path, content.as_bytes())?;
                content.len() as u64
            }
            "markdown" => {
                let content = build_pack_markdown(&project.name, &created_at, &bundles);
                std::fs::write(&out_path, content.as_bytes())?;
                content.len() as u64
            }
            "txt" => {
                let content = build_pack_txt(&project.name, &created_at, &bundles);
                std::fs::write(&out_path, content.as_bytes())?;
                content.len() as u64
            }
            "zip" => write_visual_pack_zip(
                &out_path,
                project_root,
                &project.id,
                &project.name,
                &created_at,
                &bundles,
                req.include_assets,
                &mut warnings,
            )?,
            _ => unreachable!(),
        };

        Ok(VisualExportResultDto {
            output_path: out_path.to_string_lossy().to_string(),
            format,
            character_count: bundles.len(),
            look_count: total_looks,
            asset_count: if req.include_assets { total_assets } else { 0 },
            bytes_written,
            warnings,
            created_at,
        })
    }
}

fn export_asset_rel_path(asset: &CharacterVisualAssetDto) -> String {
    let fname = Path::new(&asset.relative_path)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(&asset.file_name);
    format!("references/{fname}")
}

fn build_character_json(bundle: &ExportedCharacterBundle) -> Value {
    let p = &bundle.profile;
    let looks_json: Vec<Value> = bundle
        .looks
        .iter()
        .map(|l| {
            let ref_assets: Vec<String> = bundle
                .assets
                .iter()
                .filter(|a| a.look_id.as_deref() == Some(l.id.as_str()))
                .map(export_asset_rel_path)
                .collect();
            json!({
                "lookId": l.id,
                "lookName": l.look_name,
                "lookType": l.look_type,
                "ageStage": l.age_stage,
                "chapterStart": l.chapter_start,
                "chapterEnd": l.chapter_end,
                "episodeStart": l.episode_start,
                "episodeEnd": l.episode_end,
                "storyStage": l.story_stage,
                "outfit": l.outfit,
                "hairstyle": l.hairstyle,
                "accessories": l.accessories,
                "footwear": l.footwear,
                "bodyCondition": l.body_condition,
                "colorPalette": l.color_palette,
                "visualDescription": l.visual_description,
                "positivePrompt": l.positive_prompt,
                "negativePrompt": l.negative_prompt,
                "isDefault": l.is_default,
                "approvalStatus": l.approval_status,
                "version": l.version,
                "referenceAssets": ref_assets,
            })
        })
        .collect();

    let assets_json: Vec<Value> = bundle
        .assets
        .iter()
        .map(|a| {
            json!({
                "assetId": a.id,
                "lookId": a.look_id,
                "assetType": a.asset_type,
                "fileName": a.file_name,
                "relativePath": export_asset_rel_path(a),
                "mimeType": a.mime_type,
                "width": a.width,
                "height": a.height,
                "sha256": a.sha256,
                "description": a.description,
                "tags": a.tags,
            })
        })
        .collect();

    json!({
        "schemaVersion": "1.0",
        "projectId": p.project_id,
        "character": {
            "characterId": p.character_id,
            "name": p.character_name,
            "aliases": p.aliases,
            "gender": p.gender,
            "originalAge": p.original_age,
            "identity": p.identity,
            "approvalStatus": p.approval_status,
            "isLocked": p.is_locked,
            "version": p.version,
            "visualProfile": {
                "apparentAge": p.apparent_age,
                "genderExpression": p.gender_expression,
                "height": p.height,
                "bodyType": p.body_type,
                "bodyProportions": p.body_proportions,
                "temperament": p.temperament,
                "silhouette": p.silhouette,
                "faceShape": p.face_shape,
                "facialFeatures": p.facial_features,
                "eyes": p.eyes,
                "hair": p.hair,
                "bodyDetails": p.body_details,
                "skinTone": p.skin_tone,
                "distinctiveFeatures": p.distinctive_features,
                "colorPalette": p.color_palette,
                "fixedTraits": p.fixed_traits,
                "variableTraits": p.variable_traits,
                "otherTraits": p.other_traits,
                "visualStyle": p.visual_style,
                "visualDescription": p.visual_description,
                "positivePrompt": p.positive_prompt,
                "negativePrompt": p.negative_prompt,
                "evidence": p.evidence,
            },
            "looks": looks_json,
            "referenceAssets": assets_json,
        }
    })
}

fn build_pack_json(
    project_id: &str,
    project_name: &str,
    created_at: &str,
    bundles: &[ExportedCharacterBundle],
) -> Value {
    json!({
        "schemaVersion": "1.0",
        "appVersion": env!("CARGO_PKG_VERSION"),
        "projectId": project_id,
        "projectName": project_name,
        "exportedAt": created_at,
        "characters": bundles.iter().map(build_character_json).collect::<Vec<_>>(),
    })
}

fn build_character_markdown(bundle: &ExportedCharacterBundle) -> String {
    let p = &bundle.profile;
    let mut md = String::new();
    md.push_str(&format!("# {} — 人物视觉设定\n\n", p.character_name));
    md.push_str(&format!(
        "- 人物 ID：`{}`\n- 审核状态：`{}`（v{}）\n- 身份：{}\n- 外观年龄：{}\n- 身高 / 体型：{} / {}\n- 视觉风格：{}\n\n",
        p.character_id,
        p.approval_status,
        p.version,
        p.identity.as_deref().unwrap_or("—"),
        if p.apparent_age.is_empty() { "—" } else { &p.apparent_age },
        if p.height.is_empty() { "—" } else { &p.height },
        if p.body_type.is_empty() { "—" } else { &p.body_type },
        if p.visual_style.is_empty() { "—" } else { &p.visual_style },
    ));
    if !p.fixed_traits.is_empty() {
        md.push_str("## 固定视觉特征（Identity Anchors）\n");
        for t in &p.fixed_traits {
            md.push_str(&format!("- {t}\n"));
        }
        md.push('\n');
    }
    if !p.visual_description.is_empty() {
        md.push_str("## 基础视觉描述\n");
        md.push_str(&p.visual_description);
        md.push_str("\n\n");
    }
    if !bundle.looks.is_empty() {
        md.push_str("## 人物造型列表\n");
        for l in &bundle.looks {
            md.push_str(&format!(
                "### {}（{}）{}\n",
                l.look_name,
                l.look_type,
                if l.is_default { " [默认]" } else { "" }
            ));
            if !l.outfit.is_empty() {
                md.push_str(&format!("- 服装：{}\n", l.outfit));
            }
            if !l.hairstyle.is_empty() {
                md.push_str(&format!("- 发型变化：{}\n", l.hairstyle));
            }
            if !l.body_condition.is_empty() {
                md.push_str(&format!("- 身体状态：{}\n", l.body_condition));
            }
            if !l.visual_description.is_empty() {
                md.push_str(&format!("- 造型描述：{}\n", l.visual_description));
            }
            md.push('\n');
        }
    }
    if !bundle.assets.is_empty() {
        md.push_str("## 参考图片索引\n");
        for a in &bundle.assets {
            md.push_str(&format!(
                "- `{}`（{}，{}x{}，SHA-256: `{}`）\n",
                export_asset_rel_path(a),
                a.asset_type,
                a.width,
                a.height,
                &a.sha256[..12.min(a.sha256.len())]
            ));
        }
        md.push('\n');
    }
    md
}

fn build_pack_markdown(
    project_name: &str,
    created_at: &str,
    bundles: &[ExportedCharacterBundle],
) -> String {
    let mut out = format!(
        "# {project_name} — 人物视觉设定库（Character Visual Bible）\n\n导出时间：{created_at}\n\n---\n\n"
    );
    for b in bundles {
        out.push_str(&build_character_markdown(b));
        out.push_str("---\n\n");
    }
    out
}

fn build_character_prompts_txt(bundle: &ExportedCharacterBundle) -> String {
    let mut out = String::new();
    out.push_str("========================================\n");
    out.push_str(&compose_visual_prompt_text(&bundle.profile, None));
    out.push_str("\n\n");
    if !bundle.profile.positive_prompt.trim().is_empty() {
        out.push_str("[Positive Prompt]\n");
        out.push_str(bundle.profile.positive_prompt.trim());
        out.push_str("\n\n");
    }
    for look in &bundle.looks {
        out.push_str("----------------------------------------\n");
        out.push_str(&compose_visual_prompt_text(&bundle.profile, Some(look)));
        out.push_str("\n\n");
    }
    out
}

fn build_pack_txt(
    project_name: &str,
    created_at: &str,
    bundles: &[ExportedCharacterBundle],
) -> String {
    let mut out = format!("{project_name} - Character Visual Bible\nExported: {created_at}\n\n");
    for b in bundles {
        out.push_str(&build_character_prompts_txt(b));
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn write_visual_pack_zip(
    out_path: &Path,
    project_root: &Path,
    project_id: &str,
    project_name: &str,
    created_at: &str,
    bundles: &[ExportedCharacterBundle],
    include_assets: bool,
    warnings: &mut Vec<String>,
) -> ManjuResult<u64> {
    let file = File::create(out_path)?;
    let mut zip = ZipWriter::new(file);
    let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);

    let mut checksums: std::collections::BTreeMap<String, String> =
        std::collections::BTreeMap::new();
    let mut write_entry = |name: &str, data: &[u8]| -> ManjuResult<()> {
        zip.start_file(name, opts)
            .map_err(|e| ManjuError::Internal(format!("写入 ZIP 条目 {name} 失败: {e}")))?;
        zip.write_all(data)?;
        checksums.insert(name.to_string(), hex::encode(Sha256::digest(data)));
        Ok(())
    };

    let mut index_entries = Vec::new();
    let mut mapping_entries = Vec::new();

    for bundle in bundles {
        let cid = &bundle.profile.character_id;
        let char_prefix = format!("characters/{cid}");

        let profile_json = serde_json::to_string_pretty(&build_character_json(bundle))
            .map_err(|e| ManjuError::Internal(e.to_string()))?;
        write_entry(
            &format!("{char_prefix}/profile.json"),
            profile_json.as_bytes(),
        )?;

        let md = build_character_markdown(bundle);
        write_entry(
            &format!("{char_prefix}/visual_description.md"),
            md.as_bytes(),
        )?;

        let prompts = build_character_prompts_txt(bundle);
        write_entry(&format!("{char_prefix}/prompts.txt"), prompts.as_bytes())?;

        for look in &bundle.looks {
            let look_json = serde_json::to_string_pretty(look)
                .map_err(|e| ManjuError::Internal(e.to_string()))?;
            write_entry(
                &format!("{char_prefix}/looks/{}.json", look.id),
                look_json.as_bytes(),
            )?;
        }

        if include_assets {
            for asset in &bundle.assets {
                let rel_in_char = export_asset_rel_path(asset);
                let zip_entry = format!("{char_prefix}/{rel_in_char}");
                match resolve_visual_asset_abs_path(project_root, &asset.relative_path) {
                    Ok(abs) if abs.exists() => {
                        let bytes = std::fs::read(&abs)?;
                        let actual_hash = hex::encode(Sha256::digest(&bytes));
                        if actual_hash != asset.sha256 {
                            warnings.push(format!(
                                "图片「{}」磁盘哈希与记录不一致，已按当前文件导出",
                                asset.file_name
                            ));
                        }
                        write_entry(&zip_entry, &bytes)?;
                    }
                    _ => {
                        warnings.push(format!(
                            "跳过缺失图片：{}（{}）",
                            asset.file_name, asset.relative_path
                        ));
                    }
                }
            }
        }

        index_entries.push(json!({
            "characterId": cid,
            "name": bundle.profile.character_name,
            "approvalStatus": bundle.profile.approval_status,
            "version": bundle.profile.version,
            "profilePath": format!("{char_prefix}/profile.json"),
            "lookCount": bundle.looks.len(),
            "assetCount": bundle.assets.len(),
        }));
        mapping_entries.push(json!({
            "characterId": cid,
            "name": bundle.profile.character_name,
            "aliases": bundle.profile.aliases,
            "looks": bundle.looks.iter().map(|l| json!({
                "lookId": l.id,
                "lookName": l.look_name,
                "isDefault": l.is_default,
            })).collect::<Vec<_>>(),
        }));
    }

    let index_json = serde_json::to_string_pretty(&json!({
        "schemaVersion": "1.0",
        "projectId": project_id,
        "projectName": project_name,
        "characters": index_entries,
    }))
    .map_err(|e| ManjuError::Internal(e.to_string()))?;
    write_entry("character_index.json", index_json.as_bytes())?;

    let mapping_json = serde_json::to_string_pretty(&mapping_entries)
        .map_err(|e| ManjuError::Internal(e.to_string()))?;
    write_entry("metadata/character_mapping.json", mapping_json.as_bytes())?;

    let export_info = serde_json::to_string_pretty(&json!({
        "schemaVersion": "1.0",
        "appVersion": env!("CARGO_PKG_VERSION"),
        "projectId": project_id,
        "projectName": project_name,
        "includeAssets": include_assets,
        "exportedAt": created_at,
        "warnings": warnings,
    }))
    .map_err(|e| ManjuError::Internal(e.to_string()))?;
    write_entry("metadata/export_info.json", export_info.as_bytes())?;

    let readme = format!(
        "# {project_name} — Character Visual Pack\n\n\
         本素材包由 Manju Studio V{} 导出，不依赖主程序即可独立读取。\n\
         - `manifest.json`：全包文件清单与 SHA-256 校验和\n\
         - `character_index.json`：人物视觉档案索引\n\
         - `characters/<characterId>/`：单个人物结构化 JSON、Markdown 设定、提示词文本、造型与参考图片\n\
         - `metadata/character_mapping.json`：人物 ID、别名与造型 ID 映射表\n",
        env!("CARGO_PKG_VERSION")
    );
    write_entry("README.md", readme.as_bytes())?;

    let manifest = serde_json::to_string_pretty(&json!({
        "schemaVersion": "1.0",
        "appVersion": env!("CARGO_PKG_VERSION"),
        "projectId": project_id,
        "projectName": project_name,
        "exportedAt": created_at,
        "fileCount": checksums.len(),
        "checksums": checksums,
    }))
    .map_err(|e| ManjuError::Internal(e.to_string()))?;
    zip.start_file("manifest.json", opts)
        .map_err(|e| ManjuError::Internal(format!("写入 manifest.json 失败: {e}")))?;
    zip.write_all(manifest.as_bytes())?;

    let finished = zip
        .finish()
        .map_err(|e| ManjuError::Internal(format!("完成视觉素材包 ZIP 写入失败: {e}")))?;
    Ok(finished.metadata()?.len())
}
