use std::path::PathBuf;

use tauri::{AppHandle, Manager};

/// 解析 Manju Studio 数据根目录。
/// 优先使用 `MANJU_DATA_ROOT` 环境变量；其次优先使用 `D:\ManjuStudio`（避免占用 C 盘）；
/// 若不可用则回退到系统 AppLocalData 目录下的 `ManjuStudio`。
pub fn resolve_data_root(app: &AppHandle) -> Result<PathBuf, String> {
    if let Ok(custom) = std::env::var("MANJU_DATA_ROOT") {
        let trimmed = custom.trim();
        if !trimmed.is_empty() {
            return Ok(PathBuf::from(trimmed));
        }
    }

    #[cfg(target_os = "windows")]
    {
        let d_drive = PathBuf::from(r"D:\");
        if d_drive.exists() {
            return Ok(d_drive.join("ManjuStudio"));
        }
    }

    let app_local = app
        .path()
        .app_local_data_dir()
        .map_err(|e| format!("无法解析应用本地数据目录: {e}"))?;
    Ok(app_local.join("ManjuStudio"))
}
