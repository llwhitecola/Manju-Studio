use std::path::{Path, PathBuf};

use tauri::{AppHandle, Manager};

/// 校验数据目录可创建且具备写入权限，防止只读目录或非法路径导致静默失败。
fn verify_writable_dir(dir: &Path) -> Result<(), String> {
    if dir.exists() && !dir.is_dir() {
        return Err(format!(
            "数据根目录路径「{}」已存在但不是文件夹，请修改 MANJU_DATA_ROOT 后重试",
            dir.display()
        ));
    }
    std::fs::create_dir_all(dir).map_err(|e| {
        format!(
            "无法创建数据根目录「{}」（请检查磁盘权限或剩余空间）: {e}",
            dir.display()
        )
    })?;
    let probe = dir.join(".manju_write_probe");
    std::fs::write(&probe, b"ok").map_err(|e| {
        format!(
            "数据根目录「{}」不可写（请检查目录权限或磁盘空间）: {e}",
            dir.display()
        )
    })?;
    let _ = std::fs::remove_file(&probe);
    Ok(())
}

/// 解析 Manju Studio 数据根目录。
/// 优先使用 `MANJU_DATA_ROOT` 环境变量；其次优先使用 `D:\ManjuStudio`（避免占用 C 盘）；
/// 若不可用则回退到系统 AppLocalData 目录下的 `ManjuStudio`。
pub fn resolve_data_root(app: &AppHandle) -> Result<PathBuf, String> {
    if let Ok(custom) = std::env::var("MANJU_DATA_ROOT") {
        let trimmed = custom.trim();
        if !trimmed.is_empty() {
            let root = PathBuf::from(trimmed);
            verify_writable_dir(&root)?;
            return Ok(root);
        }
    }

    #[cfg(target_os = "windows")]
    {
        let d_drive = PathBuf::from(r"D:\");
        if d_drive.exists() {
            let d_root = d_drive.join("ManjuStudio");
            if verify_writable_dir(&d_root).is_ok() {
                return Ok(d_root);
            }
        }
    }

    let app_local = app
        .path()
        .app_local_data_dir()
        .map_err(|e| format!("无法解析应用本地数据目录: {e}"))?;
    let fallback = app_local.join("ManjuStudio");
    verify_writable_dir(&fallback)?;
    Ok(fallback)
}
