use std::path::{Path, PathBuf};

use chrono::Utc;
use serde_json::json;
use sha2::{Digest, Sha256};
use sqlx::Row;
use uuid::Uuid;

use crate::error::{ManjuError, ManjuResult};
use crate::security::validate_safe_input_path;
use crate::service::ManjuCore;
use crate::visual_bible::types::{
    CharacterVisualAssetDto, ImportCharacterVisualAssetInput, UpdateCharacterVisualAssetInput,
};
use crate::visual_bible::validation::validate_asset_type;

const MAX_IMAGE_BYTES: u64 = 50 * 1024 * 1024;

#[derive(Debug, Clone)]
pub struct InspectedImage {
    pub extension: &'static str,
    pub mime_type: &'static str,
    pub width: u32,
    pub height: u32,
}

/// 校验真实图片文件魔数并解析像素宽高（支持 PNG / JPEG / WEBP / BMP）。
/// 严禁仅依赖文件扩展名，防止伪装文件或非法二进制进入项目目录。
pub fn inspect_image_bytes(bytes: &[u8]) -> ManjuResult<InspectedImage> {
    if bytes.len() < 12 {
        return Err(ManjuError::Validation(
            "图片文件损坏或体积过小，无法识别格式".to_string(),
        ));
    }

    // 1. PNG: 89 50 4E 47 0D 0A 1A 0A + IHDR at offset 16..24
    if bytes.len() >= 24 && &bytes[0..8] == b"\x89PNG\r\n\x1a\n" && &bytes[12..16] == b"IHDR" {
        let width = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
        let height = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
        if width == 0 || height == 0 {
            return Err(ManjuError::Validation("PNG 图片尺寸无效".to_string()));
        }
        return Ok(InspectedImage {
            extension: "png",
            mime_type: "image/png",
            width,
            height,
        });
    }

    // 2. JPEG: FF D8 ... SOF0/1/2/3/5/6/7/9/10/11/13/14/15
    if bytes.len() >= 4 && bytes[0] == 0xFF && bytes[1] == 0xD8 {
        let (width, height) = parse_jpeg_dimensions(bytes)?;
        return Ok(InspectedImage {
            extension: "jpg",
            mime_type: "image/jpeg",
            width,
            height,
        });
    }

    // 3. WEBP: RIFF....WEBP + VP8 / VP8L / VP8X
    if bytes.len() >= 30 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        let (width, height) = parse_webp_dimensions(bytes)?;
        return Ok(InspectedImage {
            extension: "webp",
            mime_type: "image/webp",
            width,
            height,
        });
    }

    // 4. BMP: BM + DIB header at offset 18..26
    if bytes.len() >= 26 && &bytes[0..2] == b"BM" {
        let width = i32::from_le_bytes([bytes[18], bytes[19], bytes[20], bytes[21]]).unsigned_abs();
        let height =
            i32::from_le_bytes([bytes[22], bytes[23], bytes[24], bytes[25]]).unsigned_abs();
        if width == 0 || height == 0 {
            return Err(ManjuError::Validation("BMP 图片尺寸无效".to_string()));
        }
        return Ok(InspectedImage {
            extension: "bmp",
            mime_type: "image/bmp",
            width,
            height,
        });
    }

    Err(ManjuError::Validation(
        "不支持的图片格式（仅支持 PNG、JPG/JPEG、WEBP、BMP 真实图片文件）".to_string(),
    ))
}

fn parse_jpeg_dimensions(bytes: &[u8]) -> ManjuResult<(u32, u32)> {
    let mut i = 2_usize;
    while i + 4 <= bytes.len() {
        if bytes[i] != 0xFF {
            i += 1;
            continue;
        }
        while i < bytes.len() && bytes[i] == 0xFF {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        let marker = bytes[i];
        i += 1;
        if marker == 0xD9 || marker == 0xDA {
            break;
        }
        if (0xD0..=0xD8).contains(&marker) || marker == 0x01 {
            continue;
        }
        if i + 2 > bytes.len() {
            break;
        }
        let seg_len = u16::from_be_bytes([bytes[i], bytes[i + 1]]) as usize;
        if seg_len < 2 || i + seg_len > bytes.len() {
            break;
        }
        let is_sof = matches!(
            marker,
            0xC0 | 0xC1
                | 0xC2
                | 0xC3
                | 0xC5
                | 0xC6
                | 0xC7
                | 0xC9
                | 0xCA
                | 0xCB
                | 0xCD
                | 0xCE
                | 0xCF
        );
        if is_sof && seg_len >= 7 && i + 7 <= bytes.len() {
            let height = u16::from_be_bytes([bytes[i + 3], bytes[i + 4]]) as u32;
            let width = u16::from_be_bytes([bytes[i + 5], bytes[i + 6]]) as u32;
            if width > 0 && height > 0 {
                return Ok((width, height));
            }
        }
        i += seg_len;
    }
    Err(ManjuError::Validation(
        "无法解析 JPEG 图片尺寸（文件可能已损坏）".to_string(),
    ))
}

fn parse_webp_dimensions(bytes: &[u8]) -> ManjuResult<(u32, u32)> {
    let chunk = &bytes[12..16];
    if chunk == b"VP8X" && bytes.len() >= 30 {
        let w = 1 + (bytes[24] as u32 | ((bytes[25] as u32) << 8) | ((bytes[26] as u32) << 16));
        let h = 1 + (bytes[27] as u32 | ((bytes[28] as u32) << 8) | ((bytes[29] as u32) << 16));
        return Ok((w, h));
    }
    if chunk == b"VP8L" && bytes.len() >= 25 && bytes[20] == 0x2F {
        let b0 = bytes[21] as u32;
        let b1 = bytes[22] as u32;
        let b2 = bytes[23] as u32;
        let b3 = bytes[24] as u32;
        let w = 1 + (b0 | ((b1 & 0x3F) << 8));
        let h = 1 + (((b1 & 0xC0) >> 6) | (b2 << 2) | ((b3 & 0x0F) << 10));
        return Ok((w, h));
    }
    if chunk == b"VP8 " && bytes.len() >= 30 && &bytes[23..26] == b"\x9d\x01\x2a" {
        let w = (u16::from_le_bytes([bytes[26], bytes[27]]) & 0x3FFF) as u32;
        let h = (u16::from_le_bytes([bytes[28], bytes[29]]) & 0x3FFF) as u32;
        if w > 0 && h > 0 {
            return Ok((w, h));
        }
    }
    Err(ManjuError::Validation(
        "无法解析 WEBP 图片尺寸（文件可能已损坏）".to_string(),
    ))
}

pub fn safe_filename_stem(raw: &str) -> String {
    let stem = Path::new(raw)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("asset");
    let cleaned: String = stem
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .take(48)
        .collect();
    let trimmed = cleaned.trim_matches('_');
    if trimmed.is_empty() {
        "asset".to_string()
    } else {
        trimmed.to_string()
    }
}

pub fn resolve_visual_asset_abs_path(
    project_root: &Path,
    relative_path: &str,
) -> ManjuResult<PathBuf> {
    let norm = relative_path.replace('\\', "/");
    if !norm.starts_with("bible/visual/characters/")
        || norm.contains("..")
        || norm.contains(':')
        || norm.starts_with('/')
    {
        return Err(ManjuError::Security(format!(
            "非法视觉资产相对路径：{relative_path}"
        )));
    }
    let visual_base = project_root.join("bible").join("visual").join("characters");
    std::fs::create_dir_all(&visual_base)?;
    let canon_base = dunce::canonicalize(&visual_base)?;
    let candidate = project_root.join(&norm);
    if candidate.exists() {
        let canon = dunce::canonicalize(&candidate)?;
        if !canon.starts_with(&canon_base) {
            return Err(ManjuError::Security("视觉资产路径越界".to_string()));
        }
        Ok(canon)
    } else {
        Ok(candidate)
    }
}

pub fn encode_base64(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((n >> 6) & 63) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(n & 63) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

impl ManjuCore {
    pub async fn import_character_visual_asset(
        &self,
        input: ImportCharacterVisualAssetInput,
    ) -> ManjuResult<CharacterVisualAssetDto> {
        validate_asset_type(&input.asset_type)?;
        let project = self.get_project(&input.project_id).await?;
        let pool = self.get_project_pool_for_id(&input.project_id).await?;
        let project_root = Path::new(&project.root_path);

        // Verify character belongs to this project
        let char_exists: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM characters WHERE id = ? AND project_id = ?)",
        )
        .bind(&input.character_id)
        .bind(&input.project_id)
        .fetch_one(&pool)
        .await?;
        if !char_exists {
            return Err(ManjuError::NotFound(format!(
                "人物 {} 不存在",
                input.character_id
            )));
        }

        // Verify look belongs to the same character if provided
        let look_id = input
            .look_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string);
        if let Some(ref lid) = look_id {
            let look_ok: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM character_visual_looks WHERE id = ? AND project_id = ? AND character_id = ?)",
            )
            .bind(lid)
            .bind(&input.project_id)
            .bind(&input.character_id)
            .fetch_one(&pool)
            .await?;
            if !look_ok {
                return Err(ManjuError::Validation(
                    "关联造型不存在或不属于当前人物".to_string(),
                ));
            }
        }

        let safe_src = validate_safe_input_path(
            &input.source_file_path,
            &["png", "jpg", "jpeg", "webp", "bmp"],
        )?;
        let meta = std::fs::metadata(&safe_src)?;
        if meta.len() == 0 || meta.len() > MAX_IMAGE_BYTES {
            return Err(ManjuError::Validation(format!(
                "图片文件大小必须在 1 字节至 {} MiB 之间",
                MAX_IMAGE_BYTES / 1024 / 1024
            )));
        }

        let bytes = std::fs::read(&safe_src)?;
        let inspected = inspect_image_bytes(&bytes)?;
        let sha256 = hex::encode(Sha256::digest(&bytes));

        let asset_id = Uuid::new_v4().to_string();
        let orig_name = safe_src
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("image");
        let stem = safe_filename_stem(orig_name);
        let short_id = &asset_id[..8];
        let stored_file_name = format!(
            "{}_{}_{}.{}",
            input.asset_type, stem, short_id, inspected.extension
        );

        let relative_path = if let Some(ref lid) = look_id {
            format!(
                "bible/visual/characters/{}/looks/{}/{}",
                input.character_id, lid, stored_file_name
            )
        } else {
            format!(
                "bible/visual/characters/{}/assets/{}",
                input.character_id, stored_file_name
            )
        };

        let dest_abs = resolve_visual_asset_abs_path(project_root, &relative_path)?;
        if let Some(parent) = dest_abs.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&dest_abs, &bytes)?;

        let now = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
        let next_order: i64 = sqlx::query_scalar(
            "SELECT COALESCE(MAX(sort_order), -1) + 1 FROM character_visual_assets WHERE character_id = ?",
        )
        .bind(&input.character_id)
        .fetch_one(&pool)
        .await?;

        let tags_json =
            serde_json::to_string(&input.tags).map_err(|e| ManjuError::Internal(e.to_string()))?;

        sqlx::query(
            "INSERT INTO character_visual_assets (
                id, project_id, character_id, look_id, asset_type, file_name, relative_path,
                mime_type, file_size, width, height, sha256, description, tags_json, sort_order,
                is_locked, created_at, updated_at
             ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 0, ?, ?)",
        )
        .bind(&asset_id)
        .bind(&input.project_id)
        .bind(&input.character_id)
        .bind(&look_id)
        .bind(&input.asset_type)
        .bind(orig_name)
        .bind(&relative_path)
        .bind(inspected.mime_type)
        .bind(bytes.len() as i64)
        .bind(inspected.width as i64)
        .bind(inspected.height as i64)
        .bind(&sha256)
        .bind(input.description.trim())
        .bind(&tags_json)
        .bind(next_order)
        .bind(&now)
        .bind(&now)
        .execute(&pool)
        .await?;

        let _ = self
            .refresh_character_visual_manifest(&input.project_id, &input.character_id)
            .await;

        let all = self
            .list_character_visual_assets(&input.project_id, &input.character_id, None)
            .await?;
        all.into_iter()
            .find(|a| a.id == asset_id)
            .ok_or_else(|| ManjuError::Internal("导入图片后未能读取记录".to_string()))
    }

    pub async fn list_character_visual_assets(
        &self,
        project_id: &str,
        character_id: &str,
        look_id: Option<&str>,
    ) -> ManjuResult<Vec<CharacterVisualAssetDto>> {
        let project = self.get_project(project_id).await?;
        let pool = self.get_project_pool_for_id(project_id).await?;
        let project_root = Path::new(&project.root_path);

        let rows = if let Some(lid) = look_id {
            sqlx::query(
                "SELECT id, project_id, character_id, look_id, asset_type, file_name, relative_path,
                        mime_type, file_size, width, height, sha256, description, tags_json,
                        sort_order, is_locked, created_at, updated_at
                 FROM character_visual_assets
                 WHERE project_id = ? AND character_id = ? AND look_id = ?
                 ORDER BY sort_order ASC, created_at ASC",
            )
            .bind(project_id)
            .bind(character_id)
            .bind(lid)
            .fetch_all(&pool)
            .await?
        } else {
            sqlx::query(
                "SELECT id, project_id, character_id, look_id, asset_type, file_name, relative_path,
                        mime_type, file_size, width, height, sha256, description, tags_json,
                        sort_order, is_locked, created_at, updated_at
                 FROM character_visual_assets
                 WHERE project_id = ? AND character_id = ?
                 ORDER BY sort_order ASC, created_at ASC",
            )
            .bind(project_id)
            .bind(character_id)
            .fetch_all(&pool)
            .await?
        };

        let mut sha_counts: std::collections::HashMap<String, usize> =
            std::collections::HashMap::new();
        for r in &rows {
            let h: String = r.try_get("sha256")?;
            *sha_counts.entry(h).or_insert(0) += 1;
        }

        let mut list = Vec::with_capacity(rows.len());
        for r in rows {
            let rel: String = r.try_get("relative_path")?;
            let file_exists = resolve_visual_asset_abs_path(project_root, &rel)
                .map(|p| p.exists())
                .unwrap_or(false);
            let sha: String = r.try_get("sha256")?;
            let tags_raw: String = r.try_get("tags_json")?;
            list.push(CharacterVisualAssetDto {
                id: r.try_get("id")?,
                project_id: r.try_get("project_id")?,
                character_id: r.try_get("character_id")?,
                look_id: r.try_get("look_id")?,
                asset_type: r.try_get("asset_type")?,
                file_name: r.try_get("file_name")?,
                relative_path: rel,
                mime_type: r.try_get("mime_type")?,
                file_size: r.try_get("file_size")?,
                width: r.try_get("width")?,
                height: r.try_get("height")?,
                is_duplicate_hash: sha_counts.get(&sha).copied().unwrap_or(0) > 1,
                sha256: sha,
                description: r.try_get("description")?,
                tags: serde_json::from_str(&tags_raw).unwrap_or_default(),
                sort_order: r.try_get("sort_order")?,
                is_locked: r.try_get::<i64, _>("is_locked")? != 0,
                file_exists,
                created_at: r.try_get("created_at")?,
                updated_at: r.try_get("updated_at")?,
            });
        }

        Ok(list)
    }

    pub async fn update_character_visual_asset(
        &self,
        input: UpdateCharacterVisualAssetInput,
    ) -> ManjuResult<CharacterVisualAssetDto> {
        let pool = self.get_project_pool_for_id(&input.project_id).await?;
        let row = sqlx::query(
            "SELECT character_id, look_id, asset_type, file_name, description, tags_json, sort_order, is_locked
             FROM character_visual_assets WHERE id = ? AND project_id = ?",
        )
        .bind(&input.asset_id)
        .bind(&input.project_id)
        .fetch_optional(&pool)
        .await?
        .ok_or_else(|| ManjuError::NotFound(format!("参考图片 {} 不存在", input.asset_id)))?;

        let character_id: String = row.try_get("character_id")?;
        let mut look_id: Option<String> = row.try_get("look_id")?;
        if input.clear_look_id {
            look_id = None;
        } else if let Some(ref lid) = input.look_id {
            let trimmed = lid.trim();
            if trimmed.is_empty() {
                look_id = None;
            } else {
                let ok: bool = sqlx::query_scalar(
                    "SELECT EXISTS(SELECT 1 FROM character_visual_looks WHERE id = ? AND project_id = ? AND character_id = ?)",
                )
                .bind(trimmed)
                .bind(&input.project_id)
                .bind(&character_id)
                .fetch_one(&pool)
                .await?;
                if !ok {
                    return Err(ManjuError::Validation(
                        "目标造型不存在或不属于当前人物".to_string(),
                    ));
                }
                look_id = Some(trimmed.to_string());
            }
        }

        let asset_type = match &input.asset_type {
            Some(at) => {
                validate_asset_type(at)?;
                at.clone()
            }
            None => row.try_get("asset_type")?,
        };
        let file_name = match &input.file_name {
            Some(name) if !name.trim().is_empty() => name.trim().to_string(),
            _ => row.try_get("file_name")?,
        };
        let description = match &input.description {
            Some(d) => d.trim().to_string(),
            None => row.try_get("description")?,
        };
        let tags_json = match &input.tags {
            Some(t) => serde_json::to_string(t).map_err(|e| ManjuError::Internal(e.to_string()))?,
            None => row.try_get("tags_json")?,
        };
        let sort_order = input.sort_order.unwrap_or(row.try_get("sort_order")?);
        let is_locked = input
            .is_locked
            .map(|b| if b { 1_i64 } else { 0_i64 })
            .unwrap_or(row.try_get("is_locked")?);
        let now = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);

        sqlx::query(
            "UPDATE character_visual_assets
             SET look_id = ?, asset_type = ?, file_name = ?, description = ?, tags_json = ?,
                 sort_order = ?, is_locked = ?, updated_at = ?
             WHERE id = ? AND project_id = ?",
        )
        .bind(&look_id)
        .bind(&asset_type)
        .bind(&file_name)
        .bind(&description)
        .bind(&tags_json)
        .bind(sort_order)
        .bind(is_locked)
        .bind(&now)
        .bind(&input.asset_id)
        .bind(&input.project_id)
        .execute(&pool)
        .await?;

        let _ = self
            .refresh_character_visual_manifest(&input.project_id, &character_id)
            .await;

        let all = self
            .list_character_visual_assets(&input.project_id, &character_id, None)
            .await?;
        all.into_iter()
            .find(|a| a.id == input.asset_id)
            .ok_or_else(|| ManjuError::NotFound("更新后未找到图片记录".to_string()))
    }

    pub async fn delete_character_visual_asset(
        &self,
        project_id: &str,
        asset_id: &str,
    ) -> ManjuResult<()> {
        let project = self.get_project(project_id).await?;
        let pool = self.get_project_pool_for_id(project_id).await?;
        let row = sqlx::query(
            "SELECT character_id, relative_path, is_locked FROM character_visual_assets
             WHERE id = ? AND project_id = ?",
        )
        .bind(asset_id)
        .bind(project_id)
        .fetch_optional(&pool)
        .await?
        .ok_or_else(|| ManjuError::NotFound(format!("参考图片 {asset_id} 不存在")))?;

        let is_locked: i64 = row.try_get("is_locked")?;
        if is_locked != 0 {
            return Err(ManjuError::Conflict(
                "该参考图片已锁定，请先解锁后再删除".to_string(),
            ));
        }

        let character_id: String = row.try_get("character_id")?;
        let rel_path: String = row.try_get("relative_path")?;

        sqlx::query("DELETE FROM character_visual_assets WHERE id = ? AND project_id = ?")
            .bind(asset_id)
            .bind(project_id)
            .execute(&pool)
            .await?;

        if let Ok(abs) = resolve_visual_asset_abs_path(Path::new(&project.root_path), &rel_path)
            && abs.exists()
        {
            let _ = std::fs::remove_file(abs);
        }

        let _ = self
            .refresh_character_visual_manifest(project_id, &character_id)
            .await;
        Ok(())
    }

    pub async fn read_character_visual_asset_data_url(
        &self,
        project_id: &str,
        asset_id: &str,
    ) -> ManjuResult<String> {
        let project = self.get_project(project_id).await?;
        let pool = self.get_project_pool_for_id(project_id).await?;
        let row = sqlx::query(
            "SELECT relative_path, mime_type FROM character_visual_assets
             WHERE id = ? AND project_id = ?",
        )
        .bind(asset_id)
        .bind(project_id)
        .fetch_optional(&pool)
        .await?
        .ok_or_else(|| ManjuError::NotFound(format!("参考图片 {asset_id} 不存在")))?;

        let rel_path: String = row.try_get("relative_path")?;
        let mime_type: String = row.try_get("mime_type")?;
        let abs = resolve_visual_asset_abs_path(Path::new(&project.root_path), &rel_path)?;
        if !abs.exists() {
            return Err(ManjuError::NotFound(format!(
                "参考图片文件已丢失：{rel_path}"
            )));
        }
        let bytes = std::fs::read(&abs)?;
        Ok(format!("data:{mime_type};base64,{}", encode_base64(&bytes)))
    }

    pub async fn refresh_character_visual_manifest(
        &self,
        project_id: &str,
        character_id: &str,
    ) -> ManjuResult<()> {
        let project = self.get_project(project_id).await?;
        let assets = self
            .list_character_visual_assets(project_id, character_id, None)
            .await?;
        let char_dir = Path::new(&project.root_path)
            .join("bible")
            .join("visual")
            .join("characters")
            .join(character_id);
        std::fs::create_dir_all(&char_dir)?;
        let manifest = json!({
            "schemaVersion": "1.0",
            "projectId": project_id,
            "characterId": character_id,
            "updatedAt": Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
            "assets": assets,
        });
        std::fs::write(
            char_dir.join("manifest.json"),
            serde_json::to_string_pretty(&manifest)
                .map_err(|e| ManjuError::Internal(e.to_string()))?,
        )?;
        Ok(())
    }
}
