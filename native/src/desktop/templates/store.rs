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
const IMPORTED: &str = "templates-original.dpapi";
pub(super) fn pending() -> Result<Option<[Template; 2]>> {
    if isolated() || !cfg!(windows) {
        return Ok(None);
    }
    pending_at(&path()?)
}
fn pending_at(file: &Path) -> Result<Option<[Template; 2]>> {
    let imported = file.with_file_name(IMPORTED);
    if file.try_exists().map_err(|_| "無法檢查已儲存範本")?
        || !imported.try_exists().map_err(|_| "無法檢查原版草稿")?
    {
        return Ok(None);
    }
    read(&imported)
        .map(Some)
        .map_err(|_| "無法讀取加密的原版配置草稿")
}

#[cfg(windows)]
pub(in crate::desktop) fn stage_original(
    db: &rusqlite::Connection,
    dir: &Path,
) -> Result<(usize, usize)> {
    if !db
        .table_exists(None, "FullConfigTemplateItem")
        .map_err(|_| "無法檢查原版範本")?
    {
        return Ok((0, 0));
    }
    let mut stmt = db
        .prepare("SELECT * FROM FullConfigTemplateItem ORDER BY rowid")
        .map_err(|_| "無法開啟原版範本")?;
    let mut rows = stmt.query([]).map_err(|_| "無法載入原版範本")?;
    let mut seen = [false; 2];
    let mut items: [Template; 2] = Default::default();
    let (mut count, mut skipped) = (0, 0);
    while let Some(row) = rows.next().map_err(|_| "無法讀取原版範本")? {
        let core = match row.get::<_, i64>("CoreType") {
            Ok(2) => 0,
            Ok(24) => 1,
            _ => match row
                .get::<_, String>("CoreType")
                .unwrap_or_default()
                .to_ascii_lowercase()
                .as_str()
            {
                "xray" | "2" => 0,
                "sing_box" | "sing-box" | "24" => 1,
                _ => {
                    skipped += 1;
                    continue;
                }
            },
        };
        if std::mem::replace(&mut seen[core], true) {
            skipped += 1;
            continue;
        }
        let text = |name: &str| row.get::<_, String>(name).unwrap_or_default();
        let entry = Template {
            data: [text("Config"), text("TunConfig")],
            only: row.get("AddProxyOnly").unwrap_or_default(),
            enabled: row.get("Enabled").unwrap_or_default(),
            via: text("ProxyDetour"),
        };
        if entry == Template::default() {
            continue;
        }
        if entry.via.len() > 256 || entry.data.iter().any(|data| data.len() > 2_000_000) {
            skipped += 1;
            continue;
        }
        items[core] = entry;
        count += 1;
    }
    if count > 0 {
        let file = dir.join(IMPORTED);
        write(&file, &items)?;
        if read(&file)? != items {
            return Err("範本草稿回讀失敗");
        }
    }
    Ok((count, skipped))
}

#[cfg(windows)]
#[test]
fn imported_template_never_activates_before_confirmation() {
    let db = rusqlite::Connection::open_in_memory().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let active = dir.path().join("templates.dpapi");
    assert_eq!(stage_original(&db, dir.path()).unwrap(), (0, 0));
    db.execute_batch(r#"CREATE TABLE FullConfigTemplateItem(CoreType INTEGER,Config TEXT,TunConfig TEXT,Enabled INTEGER,AddProxyOnly INTEGER,ProxyDetour TEXT);
    INSERT INTO FullConfigTemplateItem VALUES (2,'{"outbounds":[]}',NULL,1,1,'test-proxy'),(24,NULL,'{"route":{}}',0,NULL,NULL),(2,'duplicate',NULL,1,1,NULL),(99,'n/a',NULL,1,1,NULL);"#).unwrap();
    assert_eq!(stage_original(&db, dir.path()).unwrap(), (2, 2));
    assert!(!active.exists());
    let items = pending_at(&active).unwrap().unwrap();
    assert!(items[0].enabled && items[0].only && !items[1].enabled);
    assert_eq!(items[0].via, "test-proxy");
    assert_eq!(items[1].data[1], r#"{"route":{}}"#);
    write(&active, &Default::default()).unwrap();
    assert!(pending_at(&active).unwrap().is_none());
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
