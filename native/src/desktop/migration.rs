use super::*;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use rusqlite::{Connection, OpenFlags};
use std::{fs, path::Path};
type Result<T> = std::result::Result<T, &'static str>;

fn sources(db: &Connection, dir: &Path, rows: &mut [Profile]) -> Result<usize> {
    if !db
        .table_exists(None, "SubItem")
        .map_err(|_| "無法檢查訂閱")?
    {
        return Ok(0);
    }
    let mut query = db
        .prepare("SELECT * FROM SubItem ORDER BY rowid")
        .map_err(|_| "無法開啟訂閱")?;
    let mut cursor = query.query([]).map_err(|_| "無法讀取訂閱")?;
    let mut urls = Vec::new();
    let mut prefs = HashMap::new();
    let mut groups = HashMap::new();
    while let Some(r) = cursor.next().map_err(|_| "無法讀取訂閱")? {
        let field = |k: &str| r.get::<_, String>(k).unwrap_or_default();
        let id = field("Id");
        if id.is_empty() {
            continue;
        }
        let group = 100001 + groups.len();
        groups.insert(id, group);
        let Some((url, pref)) = tools::feeds::original_source(r, urls.len() + 1) else {
            continue;
        };
        if prefs.contains_key(&url) {
            continue;
        }
        prefs.insert(url.clone(), pref);
        urls.push(url);
        for row in rows.iter_mut().filter(|r| r.group == group) {
            row.group = urls.len()
        }
    }
    if !urls.is_empty() {
        tools::persist_sources(&dir.join("sources.v2vault"), &urls, &prefs)?
    }
    Ok(urls.len())
}

// Only copy bounded, local binary rule sets from the standard sibling directory.
// Never follow locations in imported database fields.
fn copy_srs(src: &Path, dir: &Path) -> Result<usize> {
    let Some(parent) = src.parent() else {
        return Ok(0);
    };
    let bin = parent.join("bin");
    let source = bin.join("srss");
    if !source.is_dir() || bin.is_symlink() || source.is_symlink() {
        return Ok(0);
    }
    let target = dir.join("srss");
    let mut total = 0;
    let mut count = 0;
    for entry in fs::read_dir(source)
        .map_err(|_| "無法開啟規則目錄")?
        .flatten()
    {
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        if name.len() > 128
            || !name.ends_with(".srs")
            || !name.starts_with("geoip-") && !name.starts_with("geosite-")
            || !name.bytes().all(|c| {
                c.is_ascii_alphanumeric()
                    || matches!(c, b'-' | b'_' | b'.')
                    || (name.starts_with("geosite-") && matches!(c, b'!' | b'@'))
            })
            || !entry.file_type().is_ok_and(|t| t.is_file())
        {
            continue;
        }
        let size = entry.metadata().map_err(|_| "無法讀取規則資訊")?.len();
        if size > 128 * 1024 * 1024 || total + size > 512 * 1024 * 1024 || count >= 512 {
            return Err("規則檔過大");
        }
        fs::create_dir_all(&target).map_err(|_| "無法建立規則目錄")?;
        fs::copy(entry.path(), target.join(name)).map_err(|_| "無法複製本機規則")?;
        total += size;
        count += 1;
    }
    Ok(count)
}

pub(crate) fn run(src: &Path, dest: &Path, check: bool) -> Result<String> {
    if src.is_file()
        && src
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("zip"))
    {
        return import_zip(
            fs::File::open(src).map_err(|_| "無法讀取備份")?,
            dest,
            check,
        );
    }
    import_dir(src, dest, check)
}
pub(super) fn import_zip(file: fs::File, dest: &Path, check: bool) -> Result<String> {
    const BAD: &str = "需要原版 ZIP 中的 guiConfigs/guiNConfig.json 和 guiNDB.db";
    const MB: u64 = 1024 * 1024;
    if file.metadata().map_err(|_| BAD)?.len() > 512 * MB {
        return Err("備份過大");
    }
    let mut archive = zip::ZipArchive::new(file).map_err(|_| BAD)?;
    if archive.len() > 8192 {
        return Err("備份檔案過多");
    }
    let tmp = tempfile::tempdir().map_err(|_| BAD)?;
    let src = tmp.path().join("guiConfigs");
    fs::create_dir(&src).map_err(|_| BAD)?;
    let mut prefix = None;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|_| BAD)?;
        if !entry.is_file() {
            continue;
        }
        let path = entry.name().replace('\\', "/");
        let Some((base, name)) = path.rsplit_once('/') else {
            continue;
        };
        let limit = match name {
            "guiNConfig.json" => 16 * MB,
            "guiNDB.db" | "guiNDB.db-wal" => 128 * MB,
            _ => continue,
        };
        if !(base == "guiConfigs"
            || base
                .strip_suffix("/guiConfigs")
                .is_some_and(|p| !p.contains('/') && p.starts_with("v2rayN_")))
        {
            continue;
        }
        if prefix.get_or_insert_with(|| base.to_owned()) != base
            || entry.size() > limit
            || entry.is_symlink()
        {
            return Err(BAD);
        }
        // Only fixed allowlisted filenames are used on disk.
        let mut out = fs::File::create_new(src.join(name)).map_err(|_| BAD)?;
        let len = entry.size();
        let copied = std::io::copy(&mut std::io::Read::take(&mut entry, limit + 1), &mut out)
            .map_err(|_| BAD)?;
        if copied != len {
            return Err(BAD);
        }
    }
    if !src.join("guiNConfig.json").is_file() || !src.join("guiNDB.db").is_file() {
        return Err(BAD);
    }
    import_dir(&src, dest, check)
}
fn import_dir(src: &Path, dest: &Path, check: bool) -> Result<String> {
    if dest.exists() {
        return Err("請指定不存在的新目錄");
    }
    let bytes = fs::read(src.join("guiNConfig.json")).map_err(|_| "無法讀取 guiNConfig.json")?;
    let settings =
        options::Settings::from_v2rayn(&bytes).map_err(|_| "無法轉換 guiNConfig.json")?;
    let json: serde_json::Value =
        serde_json::from_slice(bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes))
            .map_err(|_| "設定格式錯誤")?;
    let parent = dest
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(parent).map_err(|_| "無法建立匯入目錄")?;
    let stage = tempfile::tempdir_in(parent).map_err(|_| "無法建立暫存目錄")?;
    let dir = stage.path().join("v2rayN-rs");
    fs::create_dir(&dir).map_err(|_| "無法建立工作區")?;
    super::logs::stage_import(&json, &dir)?;
    super::theme::stage_import(&json, &dir)?;
    super::updates::stage_import(&json, &dir)?;
    let open = |p: &Path| {
        Connection::open_with_flags(p, OpenFlags::SQLITE_OPEN_READ_ONLY)
            .map_err(|_| "無法開啟資料庫")
    };
    let snapshot = stage.path().join("snapshot.db");
    open(&src.join("guiNDB.db"))?
        .backup("main", &snapshot, None)
        .map_err(|_| "無法建立 SQLite 快照")?;
    let mut rows = profile::load(&snapshot).map_err(|_| "節點格式不相容")?;
    let db = open(&snapshot)?;
    db.execute_batch("PRAGMA trusted_schema=OFF; PRAGMA query_only=ON;")
        .map_err(|_| "無法設定唯讀模式")?;
    let selected = json["IndexId"]
        .as_str()
        .or_else(|| json["indexId"].as_str())
        .filter(|s| !s.is_empty())
        .and_then(|id| {
            db.query_row(
                "SELECT (SELECT COUNT(*) FROM ProfileItem p WHERE p.rowid < chosen.rowid)
             FROM ProfileItem chosen WHERE chosen.IndexId=?1 LIMIT 1",
                [id],
                |r| r.get::<_, usize>(0),
            )
            .ok()
        })
        .filter(|i| *i < rows.len());
    let n = sources(&db, &dir, &mut rows)?;
    let routes = rules::import_original(&db, &dir)?;
    let (templates_pending, templates_skipped) = templates::stage_original(&db, &dir)?;
    drop(db);
    let srs = if routes > 0 { copy_srs(src, &dir)? } else { 0 };
    let mut raw = Profile::demo(-2);
    raw.name = "guiConfigs-1".into();
    raw.password = STANDARD.encode(&bytes);
    raw.user = STANDARD.encode(fs::read(&snapshot).map_err(|_| "快照讀取失敗")?);
    let archive = dir.join("original.dpapi");
    crate::vault::save(&archive, std::slice::from_ref(&raw))?;
    if !crate::vault::load(&archive)?
        .first()
        .is_some_and(|p| p.user == raw.user && p.password == raw.password)
    {
        return Err("原始快照驗證失敗");
    }
    fs::remove_file(snapshot).map_err(|_| "快照清理失敗")?;
    settings
        .save_import(&dir.join("options.json"))
        .map_err(|_| "設定儲存失敗")?;
    clash::preferences::import(&json, &dir).map_err(|_| "代理與連線頁設定儲存失敗")?;
    view::Split::import(&json, settings.import_layout(), &dir)?;
    let (draft_keys, skipped_keys) = hotkeys::stage_import(&json, &dir)?;
    let path = dir.join("workspace.v2vault");
    let engine = selected.map_or(Engine::Xray, |i| {
        settings.preferred(rows[i].kind, Engine::Xray)
    });
    workspace::write(&path, &rows, settings.import_layout(), engine, selected)?;
    let restored = workspace::read(&path)?;
    if restored.3 != selected
        || restored.1 != settings.import_layout()
        || serde_json::to_value(&rows).ok() != serde_json::to_value(&restored.0).ok()
    {
        return Err("匯入驗證失敗");
    }
    let mut report = format!(
        "profiles={} selected={} subscriptions={n} routes={routes} srs={srs} hotkeys_pending={draft_keys} hotkeys_skipped={skipped_keys} templates_pending={templates_pending} templates_skipped={templates_skipped}",
        rows.len(),
        selected.is_some()
    );
    if check {
        if let (Some(i), Some(policy)) = (selected, rules::original_policy(&dir)?) {
            for e in [Engine::Xray, Engine::Sing] {
                let routed = settings.check_policy(&restored.0[i], e, &policy).is_ok();
                let count = restored
                    .0
                    .iter()
                    .filter(|p| settings.check_policy(p, e, &policy).is_ok())
                    .count();
                report += &format!(" routed_{}={count}", e.name());
                report += &format!(" selected_route_{}={routed}", e.name());
            }
        }
        let mut ok = [0; 3];
        let (mut review, mut strict_x, mut strict_s) = (0, 0, 0);
        for row in &restored.0 {
            let x = settings.check_import(row, Engine::Xray).is_ok();
            if row.extra["reviewTls"] == true {
                review += 1;
                let mut strict = row.clone();
                strict.extra["reviewTls"] = serde_json::Value::Null;
                strict_x += usize::from(settings.check_import(&strict, Engine::Xray).is_ok());
                strict_s += usize::from(settings.check_import(&strict, Engine::Sing).is_ok());
            }
            let s = settings.check_import(row, Engine::Sing).is_ok();
            ok[0] += usize::from(x);
            ok[1] += usize::from(s);
            ok[2] += usize::from(x || s);
        }
        report += &format!(
            " Xray={} sing-box={} either={} tls_review={review} strict_preview_xray={strict_x} strict_preview_sing={strict_s}",
            ok[0], ok[1], ok[2]
        );
    }
    fs::rename(stage.path(), dest).map_err(|_| "無法儲存新目錄")?;
    Ok(report)
}

pub(super) fn choose(panel: &mut Panel) {
    let Some(src) = rfd::FileDialog::new()
        .set_title("選擇原版 guiConfigs 目錄")
        .pick_folder()
    else {
        return;
    };
    let Some(root) = std::env::var_os("LOCALAPPDATA") else {
        return;
    };
    let dest = Path::new(&root)
        .join("v2rayN-rs-imports")
        .join(uuid::Uuid::new_v4().simple().to_string());
    panel.status = match run(&src, &dest, false) {
        Err(e) => e.into(),
        Ok(summary) => {
            let result = std::env::current_exe().and_then(|p| {
                std::process::Command::new(p)
                    .env("LOCALAPPDATA", &dest)
                    .spawn()
            });
            format!(
                "{} · {} · {}",
                if result.is_ok() {
                    "已匯入，未啟動代理"
                } else {
                    "已匯入，無法開啟視窗"
                },
                summary,
                dest.display()
            )
        }
    }
}
