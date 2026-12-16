use std::path::{Component, Path, PathBuf};

use crate::error::{ManjuError, ManjuResult};

/// Reject Windows UNC (`\\server\share`), VerbatimUNC (`\\?\UNC\...`), and DeviceNS (`\\.\...`) prefixes
/// to prevent outbound SMB/NTLM leaks or device path abuse even in `local_only` mode.
pub fn reject_unc_or_device_path(path: &Path) -> ManjuResult<()> {
    let raw = path.to_string_lossy();
    if raw.starts_with(r"\\") || raw.starts_with("//") {
        return Err(ManjuError::Security(
            "安全策略已拦截网络 UNC 路径或 Windows 设备路径，仅允许本地磁盘路径".to_string(),
        ));
    }
    for comp in path.components() {
        if let Component::Prefix(prefix) = comp {
            use std::path::Prefix;
            match prefix.kind() {
                Prefix::Disk(_) | Prefix::VerbatimDisk(_) => {}
                _ => {
                    return Err(ManjuError::Security(
                        "安全策略已拦截非本地盘符路径前缀（禁止 UNC / 设备路径）".to_string(),
                    ));
                }
            }
        }
    }
    Ok(())
}

/// Check if an existing path is a symlink or Windows NTFS reparse point (junction/symlink).
pub fn is_symlink_or_reparse_point(path: &Path) -> bool {
    let Ok(meta) = std::fs::symlink_metadata(path) else {
        return false;
    };
    if meta.file_type().is_symlink() {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
        if (meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT) != 0 {
            return true;
        }
    }
    false
}

/// Validate an external user-selected input file path (e.g. novel import or backup restore).
pub fn validate_safe_input_path(raw_path: &str, allowed_exts: &[&str]) -> ManjuResult<PathBuf> {
    let trimmed = raw_path.trim();
    if trimmed.is_empty() {
        return Err(ManjuError::Validation("文件路径不能为空".to_string()));
    }
    let path = PathBuf::from(trimmed);
    reject_unc_or_device_path(&path)?;

    if is_symlink_or_reparse_point(&path) {
        return Err(ManjuError::Security(
            "安全策略拒绝读取符号链接或 NTFS 重解析点文件".to_string(),
        ));
    }
    if !path.is_file() {
        return Err(ManjuError::Validation(format!(
            "所选文件不存在或不是普通文件: {trimmed}"
        )));
    }
    if !allowed_exts.is_empty() {
        let ext = path
            .extension()
            .and_then(|s| s.to_str())
            .map(|s| s.to_ascii_lowercase())
            .unwrap_or_default();
        if !allowed_exts.iter().any(|e| *e == ext) {
            return Err(ManjuError::Validation(format!(
                "不支持的文件扩展名「.{ext}」，仅允许: {}",
                allowed_exts.join(", ")
            )));
        }
    }
    let canonical = dunce::canonicalize(&path)?;
    reject_unc_or_device_path(&canonical)?;
    Ok(canonical)
}

/// Validate a user-supplied export/backup output path:
/// - Rejects UNC/device paths, `..` traversal, and symlink/reparse point targets
/// - Prevents overwriting protected `data_root` internals (`Config/`, `Logs/`, `project.db`, etc.)
///   unless writing inside the project's own `exports/` or `backups/` directory.
pub fn validate_safe_output_path(
    raw_path: &str,
    data_root: &Path,
    allowed_project_subdir: &Path,
    expected_ext: &str,
) -> ManjuResult<PathBuf> {
    let trimmed = raw_path.trim();
    if trimmed.is_empty() {
        return Err(ManjuError::Validation("输出文件路径不能为空".to_string()));
    }
    let path = PathBuf::from(trimmed);
    reject_unc_or_device_path(&path)?;

    if path.components().any(|c| matches!(c, Component::ParentDir)) {
        return Err(ManjuError::Security(
            "输出路径不允许包含上级目录穿越（..）".to_string(),
        ));
    }

    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    if ext != expected_ext.to_ascii_lowercase() {
        return Err(ManjuError::Validation(format!(
            "输出文件扩展名必须为 .{expected_ext}"
        )));
    }

    if path.exists() && is_symlink_or_reparse_point(&path) {
        return Err(ManjuError::Security(
            "安全策略拒绝向符号链接或重解析点写入文件".to_string(),
        ));
    }

    // Check ancestor containment if targeting inside data_root
    if let (Ok(canon_data), Ok(canon_allowed)) = (
        dunce::canonicalize(data_root),
        dunce::canonicalize(allowed_project_subdir),
    ) {
        // Resolve the deepest existing ancestor of target path
        let mut check_dir = path.parent();
        while let Some(d) = check_dir {
            if d.exists() {
                if is_symlink_or_reparse_point(d) {
                    return Err(ManjuError::Security(
                        "输出路径包含符号链接或 NTFS 重解析点目录".to_string(),
                    ));
                }
                if let Ok(canon_dir) = dunce::canonicalize(d)
                    && canon_dir.starts_with(&canon_data)
                    && !canon_dir.starts_with(&canon_allowed)
                {
                    return Err(ManjuError::Security(
                        "禁止向 Manju Studio 内部配置或数据库目录写入导出/备份文件".to_string(),
                    ));
                }
                break;
            }
            check_dir = d.parent();
        }
    }

    Ok(path)
}
