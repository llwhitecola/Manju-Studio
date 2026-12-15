use std::io::Read;
use std::path::Path;

use zip::ZipArchive;

use crate::error::{ManjuError, ManjuResult};

pub const MAX_ZIP_ENTRIES: usize = 4096;
pub const MAX_SINGLE_ENTRY_BYTES: u64 = 32 * 1024 * 1024; // 32 MB
pub const MAX_TOTAL_UNCOMPRESSED_BYTES: u64 = 128 * 1024 * 1024; // 128 MB
pub const MAX_COMPRESSION_RATIO: f64 = 120.0;

pub fn validate_zip_archive<R: Read + std::io::Seek>(
    archive: &mut ZipArchive<R>,
) -> ManjuResult<()> {
    if archive.len() > MAX_ZIP_ENTRIES {
        return Err(ManjuError::Import(format!(
            "压缩包条目数（{}）超出安全上限（{}）",
            archive.len(),
            MAX_ZIP_ENTRIES
        )));
    }

    let mut total_uncompressed: u64 = 0;

    for i in 0..archive.len() {
        let entry = archive
            .by_index(i)
            .map_err(|e| ManjuError::Import(format!("读取压缩包条目失败: {e}")))?;

        let name = entry.name();
        validate_zip_entry_path(name)?;

        let uncompressed = entry.size();
        let compressed = entry.compressed_size();

        if uncompressed > MAX_SINGLE_ENTRY_BYTES {
            return Err(ManjuError::Import(format!(
                "压缩包单文件 {} 大小超限（{} 字节）",
                name, uncompressed
            )));
        }

        total_uncompressed = total_uncompressed.saturating_add(uncompressed);
        if total_uncompressed > MAX_TOTAL_UNCOMPRESSED_BYTES {
            return Err(ManjuError::Import(
                "压缩包解压总大小超出安全上限（128 MB），已拒绝导入".to_string(),
            ));
        }

        if compressed > 0 && uncompressed > 16 * 1024 * 1024 {
            let ratio = uncompressed as f64 / compressed as f64;
            if ratio > MAX_COMPRESSION_RATIO {
                return Err(ManjuError::Import(format!(
                    "压缩包条目 {} 压缩比异常（{:.1}x），疑似压缩炸弹，已拒绝导入",
                    name, ratio
                )));
            }
        }
    }

    Ok(())
}

pub fn validate_zip_entry_path(name: &str) -> ManjuResult<()> {
    if name.starts_with('/') || name.starts_with('\\') || name.contains(':') {
        return Err(ManjuError::Security(format!(
            "压缩包包含非法绝对路径条目: {name}"
        )));
    }
    let normalized = name.replace('\\', "/");
    for part in normalized.split('/') {
        if part == ".." {
            return Err(ManjuError::Security(format!(
                "压缩包包含路径穿越条目: {name}"
            )));
        }
    }
    if Path::new(name).is_absolute() {
        return Err(ManjuError::Security(format!(
            "压缩包包含绝对路径条目: {name}"
        )));
    }
    Ok(())
}

pub fn read_zip_entry_to_string<R: Read + std::io::Seek>(
    archive: &mut ZipArchive<R>,
    entry_name: &str,
) -> ManjuResult<String> {
    let bytes = read_zip_entry_bytes(archive, entry_name)?;
    String::from_utf8(bytes)
        .map_err(|e| ManjuError::Import(format!("压缩包条目 {entry_name} 非合法 UTF-8: {e}")))
}

pub fn read_zip_entry_bytes<R: Read + std::io::Seek>(
    archive: &mut ZipArchive<R>,
    entry_name: &str,
) -> ManjuResult<Vec<u8>> {
    validate_zip_entry_path(entry_name)?;
    let entry = archive
        .by_name(entry_name)
        .map_err(|e| ManjuError::Import(format!("未找到压缩包条目 {entry_name}: {e}")))?;

    let mut limited = entry.take(MAX_SINGLE_ENTRY_BYTES + 1);
    let mut buf = Vec::new();
    limited.read_to_end(&mut buf)?;
    if buf.len() as u64 > MAX_SINGLE_ENTRY_BYTES {
        return Err(ManjuError::Import(format!(
            "压缩包条目 {entry_name} 解压体积超出安全限制"
        )));
    }
    Ok(buf)
}
