use std::path::{Path, PathBuf};

use uuid::Uuid;

use crate::error::{ManjuError, ManjuResult};

const DPAPI_ENTROPY: &[u8] = b"ManjuStudio::ApiKey::v1";

#[derive(Debug, Clone)]
pub struct SecretStore {
    secrets_dir: PathBuf,
}

impl SecretStore {
    pub fn new(secrets_dir: PathBuf) -> ManjuResult<Self> {
        std::fs::create_dir_all(&secrets_dir)?;
        Ok(Self { secrets_dir })
    }

    pub fn secrets_dir(&self) -> &Path {
        &self.secrets_dir
    }

    /// 加密并保存 API Key，返回用于写入 SQLite 的随机密钥引用 ID（UUID）。
    /// 若 DPAPI 加密失败，直接返回错误，严禁明文降级。
    pub fn store_secret(&self, plaintext: &str) -> ManjuResult<String> {
        let trimmed = plaintext.trim();
        if trimmed.is_empty() {
            return Err(ManjuError::Validation("API Key 不能为空".to_string()));
        }
        let ciphertext = protect_bytes(trimmed.as_bytes())?;
        let reference = Uuid::new_v4().to_string();
        let file_path = self.secret_path(&reference)?;
        std::fs::write(&file_path, &ciphertext)?;
        Ok(reference)
    }

    /// 覆盖更新已有引用的密钥；若原引用不存在则创建新引用。
    pub fn replace_secret(
        &self,
        existing_ref: Option<&str>,
        plaintext: &str,
    ) -> ManjuResult<String> {
        let new_ref = self.store_secret(plaintext)?;
        if let Some(old_ref) = existing_ref {
            let _ = self.delete_secret(old_ref);
        }
        Ok(new_ref)
    }

    /// 解密读取 API Key（仅限 Rust 后端发起模型请求时在内存中使用，严禁返回给前端）。
    pub fn load_secret(&self, reference: &str) -> ManjuResult<String> {
        let file_path = self.secret_path(reference)?;
        if !file_path.is_file() {
            return Err(ManjuError::Security(
                "未找到对应的加密密钥文件，请重新配置该模型的 API Key".to_string(),
            ));
        }
        let ciphertext = std::fs::read(&file_path)?;
        let plain_bytes = unprotect_bytes(&ciphertext)?;
        String::from_utf8(plain_bytes).map_err(|_| {
            ManjuError::Security("解密后的密钥内容格式无效，请重新保存 API Key".to_string())
        })
    }

    pub fn delete_secret(&self, reference: &str) -> ManjuResult<()> {
        let file_path = self.secret_path(reference)?;
        if file_path.is_file() {
            std::fs::remove_file(&file_path)?;
        }
        Ok(())
    }

    fn secret_path(&self, reference: &str) -> ManjuResult<PathBuf> {
        Uuid::parse_str(reference)
            .map_err(|_| ManjuError::Security("非法的密钥引用格式".to_string()))?;
        Ok(self.secrets_dir.join(format!("{reference}.bin")))
    }
}

#[cfg(windows)]
fn protect_bytes(plain: &[u8]) -> ManjuResult<Vec<u8>> {
    use std::ptr;
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{
        CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData,
    };

    let mut in_buf = plain.to_vec();
    let in_blob = CRYPT_INTEGER_BLOB {
        cbData: in_buf.len() as u32,
        pbData: in_buf.as_mut_ptr(),
    };

    let mut entropy_buf = DPAPI_ENTROPY.to_vec();
    let entropy_blob = CRYPT_INTEGER_BLOB {
        cbData: entropy_buf.len() as u32,
        pbData: entropy_buf.as_mut_ptr(),
    };

    let mut out_blob = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: ptr::null_mut(),
    };

    let ok = unsafe {
        CryptProtectData(
            &in_blob,
            ptr::null(),
            &entropy_blob,
            ptr::null_mut(),
            ptr::null_mut(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out_blob,
        )
    };

    if ok == 0 || out_blob.pbData.is_null() {
        return Err(ManjuError::Security(
            "Windows DPAPI 加密密钥失败，已阻止明文保存".to_string(),
        ));
    }

    let result = unsafe {
        let slice = std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize);
        let vec = slice.to_vec();
        LocalFree(out_blob.pbData as *mut core::ffi::c_void);
        vec
    };

    Ok(result)
}

#[cfg(windows)]
fn unprotect_bytes(cipher: &[u8]) -> ManjuResult<Vec<u8>> {
    use std::ptr;
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{
        CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptUnprotectData,
    };

    let mut in_buf = cipher.to_vec();
    let in_blob = CRYPT_INTEGER_BLOB {
        cbData: in_buf.len() as u32,
        pbData: in_buf.as_mut_ptr(),
    };

    let mut entropy_buf = DPAPI_ENTROPY.to_vec();
    let entropy_blob = CRYPT_INTEGER_BLOB {
        cbData: entropy_buf.len() as u32,
        pbData: entropy_buf.as_mut_ptr(),
    };

    let mut out_blob = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: ptr::null_mut(),
    };

    let ok = unsafe {
        CryptUnprotectData(
            &in_blob,
            ptr::null_mut(),
            &entropy_blob,
            ptr::null_mut(),
            ptr::null_mut(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out_blob,
        )
    };

    if ok == 0 || out_blob.pbData.is_null() {
        return Err(ManjuError::Security(
            "Windows DPAPI 解密密钥失败（可能更换了 Windows 用户或设备），请重新录入 API Key"
                .to_string(),
        ));
    }

    let result = unsafe {
        let slice = std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize);
        let vec = slice.to_vec();
        LocalFree(out_blob.pbData as *mut core::ffi::c_void);
        vec
    };

    Ok(result)
}

#[cfg(not(windows))]
fn protect_bytes(_plain: &[u8]) -> ManjuResult<Vec<u8>> {
    Err(ManjuError::Security(
        "当前平台不支持 Windows DPAPI，禁止降级明文存储 API Key".to_string(),
    ))
}

#[cfg(not(windows))]
fn unprotect_bytes(_cipher: &[u8]) -> ManjuResult<Vec<u8>> {
    Err(ManjuError::Security(
        "当前平台不支持 Windows DPAPI 解密".to_string(),
    ))
}
