//! Portable storage is intentionally unavailable without CurrentUser DPAPI.
use crate::Profile;
use std::path::Path;

#[cfg(windows)]
mod local {
    use super::*;
    use std::{
        io::{Read, Write},
        ptr::{null, null_mut},
    };
    use windows_sys::Win32::{
        Foundation::LocalFree,
        Security::Cryptography::{
            CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
        },
    };
    const HEADER: &[u8] = b"V2RN-DPAPI\x01";
    const MAX: usize = 32 * 1024 * 1024;

    fn wipe(bytes: &mut [u8]) {
        for byte in bytes {
            // SAFETY: exclusive reference to an initialized byte, valid for this write.
            unsafe { std::ptr::write_volatile(byte, 0) }
        }
    }

    fn transform(input: &mut [u8], encrypt: bool) -> Result<Vec<u8>, &'static str> {
        if input.is_empty() || input.len() > MAX {
            return Err("節點檔大小無效");
        }
        let data = CRYPT_INTEGER_BLOB {
            cbData: input.len() as u32,
            pbData: input.as_mut_ptr(),
        };
        let mut context = HEADER.to_vec();
        let entropy = CRYPT_INTEGER_BLOB {
            cbData: context.len() as u32,
            pbData: context.as_mut_ptr(),
        };
        let mut out = CRYPT_INTEGER_BLOB::default();
        // SAFETY: both blobs borrow live byte arrays for this synchronous call.
        // Only UI_FORBIDDEN is set, never LOCAL_MACHINE.
        let ok = unsafe {
            if encrypt {
                CryptProtectData(
                    &data,
                    null(),
                    &entropy,
                    null(),
                    null(),
                    CRYPTPROTECT_UI_FORBIDDEN,
                    &mut out,
                )
            } else {
                CryptUnprotectData(
                    &data,
                    null_mut(),
                    &entropy,
                    null(),
                    null(),
                    CRYPTPROTECT_UI_FORBIDDEN,
                    &mut out,
                )
            }
        };
        if ok == 0 || out.pbData.is_null() {
            return Err("DPAPI 失敗，請確認檔案完整且使用原 Windows 帳號");
        }
        // SAFETY: DPAPI success transfers ownership of cbData initialized bytes.
        // Copy before freeing the allocation exactly once with LocalFree.
        unsafe {
            let bytes = std::slice::from_raw_parts_mut(out.pbData, out.cbData as usize);
            let owned = bytes.to_vec();
            wipe(bytes);
            LocalFree(out.pbData.cast());
            Ok(owned)
        }
    }

    pub fn save(path: &Path, rows: &[Profile]) -> Result<(), &'static str> {
        let mut raw = serde_json::to_vec(rows).map_err(|_| "無法編碼節點")?;
        let protected = transform(&mut raw, true);
        wipe(&mut raw);
        let encrypted = protected?;
        if encrypted.len() + HEADER.len() > MAX {
            return Err("節點檔過大");
        }
        let parent = path
            .parent()
            .filter(|d| !d.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let mut file = tempfile::NamedTempFile::new_in(parent).map_err(|_| "無法建立加密暫存檔")?;
        file.write_all(HEADER)
            .and_then(|_| file.write_all(&encrypted))
            .and_then(|_| file.as_file().sync_all())
            .map_err(|_| "加密檔寫入失敗")?;
        file.persist_noclobber(path)
            .map_err(|_| "檔案已存在或無法儲存，請另選新檔名")?;
        Ok(())
    }

    pub fn load(path: &Path) -> Result<Vec<Profile>, &'static str> {
        let mut file = Vec::new();
        std::fs::File::open(path)
            .and_then(|f| f.take(MAX as u64 + 1).read_to_end(&mut file))
            .map_err(|_| "讀取加密檔失敗")?;
        if file.len() > MAX || !file.starts_with(HEADER) {
            return Err("檔案過大或版本不符");
        }
        let mut raw = transform(&mut file[HEADER.len()..], false)?;
        let profiles = serde_json::from_slice(&raw).map_err(|_| "節點格式無效");
        wipe(&mut raw);
        profiles
    }

    #[test]
    fn encrypted_roundtrip() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("test.vault");
        let mut p = Profile::demo(6);
        p.password = "test-secret-never-in-file".into();
        save(&path, &[p]).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        assert!(!String::from_utf8_lossy(&bytes).contains("test-secret"));
        assert!(save(&path, &[]).is_err());
        assert_eq!(
            load(&path).unwrap()[0].password,
            "test-secret-never-in-file"
        );
        let mut damaged = bytes;
        let i = damaged.len() / 2;
        damaged[i] ^= 1;
        std::fs::write(&path, &damaged).unwrap();
        assert!(load(&path).is_err());
        damaged[0] = 0;
        std::fs::write(&path, damaged).unwrap();
        assert!(load(&path).is_err());
    }
}

#[cfg(windows)]
pub use local::{load, save};
#[cfg(not(windows))]
pub fn load(_: &Path) -> Result<Vec<Profile>, &'static str> {
    Err("此功能需要 Windows DPAPI")
}
#[cfg(not(windows))]
pub fn save(_: &Path, _: &[Profile]) -> Result<(), &'static str> {
    Err("此功能需要 Windows DPAPI")
}
