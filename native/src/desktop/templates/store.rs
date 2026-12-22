use super::*;
use std::path::{Path, PathBuf};
const LABEL: &str = "full-config-templates-v1";
fn isolated() -> bool {
    cfg!(test)
        || matches!(
            std::env::args().nth(1).as_deref(),
            Some("--ui-smoke" | "--demo")
        )
}
fn path() -> Result<PathBuf> {
    Ok(
        PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("找不到本機設定目錄")?)
            .join("v2rayN-rs")
            .join("templates.dpapi"),
    )
}
pub(super) fn load() -> Result<[Template; 2]> {
    if !cfg!(windows) || isolated() {
        return Ok(Default::default());
    }
    let file = path()?;
    if !file.try_exists().map_err(|_| "範本檔無法存取")? {
        return Ok(Default::default());
    }
    read(&file)
}
fn read(file: &Path) -> Result<[Template; 2]> {
    let mut rows =
        crate::vault::load(file).map_err(|_| "無法解密配置範本，請檢查 templates.dpapi")?;
    if rows.len() != 1 || rows[0].kind != 0 || rows[0].name != LABEL {
        return Err("配置範本版本不符");
    }
    serde_json::from_value(rows.remove(0).extra).map_err(|_| "配置範本格式錯誤")
}
pub(super) fn save(items: &[Template; 2]) -> Result<()> {
    if isolated() {
        return Err("示範模式不寫入範本");
    }
    write(&path()?, items)
}
fn write(path: &Path, items: &[Template; 2]) -> Result<()> {
    let parent = path.parent().ok_or("找不到設定目錄")?;
    std::fs::create_dir_all(parent).map_err(|_| "無法建立設定目錄")?;
    let tmp = tempfile::tempdir_in(parent).map_err(|_| "無法暫存範本")?;
    let file = tmp.path().join("templates.dpapi");
    let mut row = Profile::demo(0);
    row.name = LABEL.into();
    row.extra = json!(items);
    crate::vault::save(&file, &[row])?;
    std::fs::rename(file, path).map_err(|_| "無法更新配置範本")
}
#[cfg(windows)]
#[test]
fn encrypted_replacement() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("templates.dpapi");
    let mut items: [Template; 2] = Default::default();
    items[0].data[1] = r#"{"sensitive":"synthetic-secret"}"#.into();
    write(&path, &items).unwrap();
    assert!(!String::from_utf8_lossy(&std::fs::read(&path).unwrap()).contains("synthetic-secret"));
    assert!(read(&path).unwrap() == items);
    items[1].via = "test".into();
    write(&path, &items).unwrap();
    assert!(read(&path).unwrap() == items);
    std::fs::write(&path, "broken").unwrap();
    assert!(read(&path).is_err());
}
