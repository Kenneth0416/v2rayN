use super::*;
use std::path::PathBuf;
const LABEL: &str = "dav-settings-v1";
fn path() -> Result<PathBuf> {
    if !cfg!(windows)
        || cfg!(test)
        || std::env::args().any(|a| matches!(a.as_str(), "--demo" | "--ui-smoke"))
    {
        return Err("測試模式不讀寫 WebDAV 帳密");
    }
    Ok(
        PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("無法開啟工作區")?)
            .join("v2rayN-rs/dav-credentials.dpapi"),
    )
}
pub(super) fn load() -> Result<[String; 4]> {
    read(&path()?)
}
pub(super) fn save(fields: &[String; 4]) -> Result<()> {
    write(&path()?, fields)
}
pub(super) fn forget() -> Result<()> {
    match std::fs::remove_file(path()?) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(_) => Err("無法移除 WebDAV 設定"),
    }
}
fn write(path: &Path, fields: &[String; 4]) -> Result<()> {
    Request::new(fields, Method::Check)?;
    let parent = path.parent().ok_or("無法開啟工作區")?;
    std::fs::create_dir_all(parent).map_err(|_| "無法建立本機目錄")?;
    let tmp = tempfile::tempdir_in(parent).map_err(|_| "無法建立暫存檔")?;
    let file = tmp.path().join("dav.dpapi");
    let mut p = Profile::demo(0);
    p.name = LABEL.into();
    p.extra = serde_json::json!(fields);
    crate::vault::save(&file, &[p])?;
    if read(&file)? != *fields {
        return Err("帳密回讀不符");
    }
    std::fs::rename(file, path).map_err(|_| "更新本機 WebDAV 設定失敗")
}
fn read(path: &Path) -> Result<[String; 4]> {
    let mut rows = crate::vault::load(path).map_err(|_| "沒有可解密的 WebDAV 設定")?;
    if rows.len() != 1 || rows[0].kind != 0 || rows[0].name != LABEL {
        return Err("帳密格式不相容");
    }
    let fields = serde_json::from_value(rows.remove(0).extra).map_err(|_| "帳密格式不相容")?;
    Request::new(&fields, Method::Check)?;
    Ok(fields)
}
#[cfg(windows)]
#[test]
fn encrypted_roundtrip_without_network() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("dav.dpapi");
    let mut fields = [
        "https://example.invalid/",
        "demo",
        "test-local-only",
        "subfolder",
    ]
    .map(String::from);
    write(&file, &fields).unwrap();
    assert_eq!(read(&file).unwrap(), fields);
    assert!(!String::from_utf8_lossy(&std::fs::read(&file).unwrap()).contains("test-local-only"));
    fields[0] = "http://example.invalid".into();
    assert!(write(&file, &fields).is_err());
    assert_eq!(read(&file).unwrap()[0], "https://example.invalid/");
    fields[0] = "https://example.invalid/2".into();
    write(&file, &fields).unwrap();
    assert_eq!(read(&file).unwrap(), fields);
}
