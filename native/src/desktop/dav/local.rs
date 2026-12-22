//! Framed CurrentUser DPAPI archive. Never extract user-supplied paths.
use super::*;
use sha2::{Digest, Sha256};
use std::{
    collections::HashSet,
    fs::{self, File},
    path::PathBuf,
};
const CHUNK: usize = 2 * 1024 * 1024;
const LIMIT: u64 = 768 * 1024 * 1024;
const TAG: &str = "workspace-backup-v1";
const FILES: &[&str] = &[
    "options.json",
    "sources.v2vault",
    "routes.json",
    "active-route.json",
    "appearance.json",
    "updates.json",
    "messages.json",
    "clash-ui.json",
    "split.json",
    "templates.dpapi",
    "templates-original.dpapi",
    "original.dpapi",
    "original-dns.dpapi",
    "subscription-workflow.json",
    "hotkeys.json",
];
const IO: &str = "無法讀寫備份或檔案已變更";
const BAD: &str = "備份損壞、版本不符或包含不支援的路徑";
const TOO_BIG: &str = "備份超過大小或數量上限";

#[derive(serde::Serialize, serde::Deserialize)]
struct Entry {
    name: String,
    size: u64,
    hash: [u8; 32],
}
#[derive(serde::Serialize, serde::Deserialize)]
struct Manifest {
    nodes: usize,
    entries: Vec<Entry>,
}
pub(super) enum Pending {
    Native(Encrypted),
    Original(File),
}
pub(super) struct Encrypted {
    file: File,
    info: Manifest,
}
fn srs(name: &str) -> bool {
    name.len() <= 128
        && (name.starts_with("geoip-") || name.starts_with("geosite-"))
        && name.ends_with(".srs")
        && name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.'))
}
fn validate(m: &Manifest) -> Result<()> {
    let mut names = HashSet::new();
    let mut total = 0;
    if m.entries.len() > FILES.len() + 513 || m.nodes > 100000 {
        return Err(TOO_BIG);
    }
    for e in &m.entries {
        if !(e.name == FILE
            || FILES.contains(&e.name.as_str())
            || e.name.strip_prefix("srss/").is_some_and(srs))
            || !names.insert(e.name.to_ascii_lowercase())
        {
            return Err(BAD);
        }
        if e.size > 128 * 1024 * 1024 {
            return Err(TOO_BIG);
        }
        total += e.size;
    }
    if !names.contains(FILE) || total > LIMIT {
        return Err(BAD);
    }
    Ok(())
}
fn frame(out: &mut File, data: &[u8]) -> Result<()> {
    let dir = tempfile::tempdir().map_err(|_| IO)?;
    let path = dir.path().join("frame");
    let mut p = Profile::demo(-1);
    p.name = TAG.into();
    p.password = STANDARD.encode(data);
    crate::vault::save(&path, &[p])?;
    let bytes = fs::read(path).map_err(|_| IO)?;
    out.write_all(&(bytes.len() as u32).to_le_bytes())
        .and_then(|_| out.write_all(&bytes))
        .map_err(|_| IO)
}
fn unframe(input: &mut File) -> Result<Vec<u8>> {
    let mut size = [0u8; 4];
    input.read_exact(&mut size).map_err(|_| BAD)?;
    let len = u32::from_le_bytes(size) as usize;
    if len == 0 || len > CHUNK * 2 {
        return Err(BAD);
    }
    let mut bytes = vec![0; len];
    input.read_exact(&mut bytes).map_err(|_| BAD)?;
    let dir = tempfile::tempdir().map_err(|_| IO)?;
    let path = dir.path().join("frame");
    fs::write(&path, bytes).map_err(|_| IO)?;
    let rows = crate::vault::load(&path)?;
    if rows.len() != 1 || rows[0].kind != -1 || rows[0].name != TAG {
        return Err(BAD);
    }
    STANDARD.decode(&rows[0].password).map_err(|_| BAD)
}
fn regular(path: &Path) -> Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(m) if m.is_file() && !m.is_symlink() => Ok(true),
        Ok(_) => Err("不允許連結或非一般檔案"),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(_) => Err(IO),
    }
}
// Reject unreadable settings before publishing an archive that cannot be restored.
fn check_settings(name: &str, path: &Path) -> Result<()> {
    if name == "sources.v2vault" {
        crate::vault::load(path)?;
    } else if name.ends_with(".json") {
        serde_json::from_reader::<_, serde_json::Value>(File::open(path).map_err(|_| IO)?)
            .map_err(|_| BAD)?;
    }
    Ok(())
}
type State = (Vec<Profile>, u8, Engine, Option<usize>);
fn backup(root: &Path, out: &Path, (rows, layout, engine, selected): State) -> Result<usize> {
    let tmp = tempfile::tempdir().map_err(|_| IO)?;
    let live = tmp.path().join(FILE);
    workspace::write(&live, &rows, layout, engine, selected)?;
    let mut paths = vec![(FILE.to_string(), live)];
    for &name in FILES {
        let mut path = root.join(name);
        if name == "hotkeys.json" && regular(&root.join("hotkeys-enabled.json"))? {
            path = root.join("hotkeys-enabled.json");
        }
        if regular(&path)? {
            paths.push((name.into(), path));
        }
    }
    let srss = root.join("srss");
    if srss.try_exists().map_err(|_| IO)? {
        if srss.is_symlink() || !srss.is_dir() {
            return Err(BAD);
        }
        for item in fs::read_dir(&srss).map_err(|_| IO)? {
            let entry = item.map_err(|_| IO)?;
            let name = entry.file_name();
            let Some(name) = name.to_str() else { continue };
            if srs(name) && regular(&entry.path())? {
                paths.push((format!("srss/{name}"), entry.path()));
            }
            if paths.len() > FILES.len() + 513 {
                return Err(TOO_BIG);
            }
        }
    }
    let mut info = Manifest {
        nodes: rows.len(),
        entries: vec![],
    };
    for (name, path) in &paths {
        let mut h = Sha256::new();
        let size = std::io::copy(
            &mut File::open(path)
                .map_err(|_| IO)?
                .take(128 * 1024 * 1024 + 1),
            &mut h,
        )
        .map_err(|_| IO)?;
        if size > 128 * 1024 * 1024 {
            return Err(TOO_BIG);
        }
        check_settings(name, path)?;
        info.entries.push(Entry {
            name: name.clone(),
            size,
            hash: h.finalize().into(),
        });
    }
    validate(&info)?;
    let mut file = tempfile::NamedTempFile::new_in(out.parent().ok_or(IO)?).map_err(|_| IO)?;
    frame(
        file.as_file_mut(),
        &serde_json::to_vec(&info).map_err(|_| BAD)?,
    )?;
    for (e, (_, path)) in info.entries.iter().zip(paths) {
        let mut src = File::open(path).map_err(|_| IO)?;
        let mut hash = Sha256::new();
        let mut remaining = e.size;
        while remaining > 0 {
            let mut buf = vec![0; CHUNK.min(remaining as usize)];
            src.read_exact(&mut buf).map_err(|_| IO)?;
            hash.update(&buf);
            frame(file.as_file_mut(), &buf)?;
            remaining -= buf.len() as u64;
        }
        if src.read(&mut [0]).map_err(|_| IO)? != 0 || hash.finalize()[..] != e.hash {
            return Err(IO);
        }
    }
    file.as_file().sync_all().map_err(|_| IO)?;
    file.persist_noclobber(out)
        .map_err(|_| "檔案已存在或無法寫入，請選擇新檔名")?;
    Ok(info.entries.len())
}
fn preview(path: &Path) -> Result<Encrypted> {
    let mut file = File::open(path).map_err(|_| IO)?;
    let info = serde_json::from_slice(&unframe(&mut file)?).map_err(|_| BAD)?;
    validate(&info)?;
    Ok(Encrypted { file, info })
}
fn restore(mut pending: Encrypted, parent: &Path) -> Result<PathBuf> {
    fs::create_dir_all(parent).map_err(|_| IO)?;
    let tmp = tempfile::Builder::new()
        .prefix("restored-")
        .tempdir_in(parent)
        .map_err(|_| IO)?;
    let dir = tmp.path().join("v2rayN-rs");
    fs::create_dir_all(dir.join("srss")).map_err(|_| IO)?;
    for e in pending.info.entries {
        let path = dir.join(&e.name);
        let mut dst = File::create_new(&path).map_err(|_| IO)?;
        let mut hash = Sha256::new();
        let mut remaining = e.size;
        while remaining > 0 {
            let data = unframe(&mut pending.file)?;
            if data.len() != CHUNK.min(remaining as usize) {
                return Err(BAD);
            }
            dst.write_all(&data).map_err(|_| IO)?;
            hash.update(&data);
            remaining -= data.len() as u64;
        }
        if hash.finalize()[..] != e.hash {
            return Err(BAD);
        }
        drop(dst);
        if e.name == FILE && workspace::read(&path)?.0.len() != pending.info.nodes {
            return Err(BAD);
        }
        check_settings(&e.name, &path)?;
    }
    if pending.file.read(&mut [0]).map_err(|_| IO)? != 0 {
        return Err(BAD);
    }
    File::create_new(dir.join("restored-workspace")).map_err(|_| IO)?;
    Ok(tmp.keep())
}
fn parent() -> Result<PathBuf> {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .ok_or("需要 Windows 工作區")
}
pub(super) fn action(p: &mut Panel, key: &str, cx: &mut Context<Panel>) -> Result<()> {
    let dialog = || rfd::FileDialog::new().add_filter("加密工作區備份", &["v2backup"]);
    let task = match key {
        "local-save" => {
            let Some(out) = dialog().set_file_name("workspace.v2backup").save_file() else {
                return Ok(());
            };
            let state = (p.rows.clone(), p.layout, p.engine, p.active.or(p.selected));
            let dir = parent()?.join("v2rayN-rs");
            cx.background_executor().spawn(async move {
                backup(&dir, &out, state).map(|n| format!("已加密備份 {n} 個檔案"))
            })
        }
        "local-open" => {
            let Some(path) = dialog()
                .add_filter("原版 v2rayN 備份", &["zip"])
                .pick_file()
            else {
                return Ok(());
            };
            if path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("zip"))
            {
                let file = File::open(&path).map_err(|_| IO)?;
                p.dav.local = Some(Pending::Original(file));
                p.dav.message="原版 ZIP 將只匯入 guiConfigs 的設定與節點資料庫，建立獨立工作區。請確認來源可信。".into();
                return Ok(());
            }
            let pending = preview(&path)?;
            p.dav.message = format!(
                "備份清單包含 {} 筆節點及 {} 個檔案。確認後檢查所有檔案，並建立獨立工作區。",
                pending.info.nodes,
                pending.info.entries.len()
            );
            p.dav.local = Some(Pending::Native(pending));
            return Ok(());
        }
        "local-apply" => {
            let pending = p.dav.local.take().ok_or(BAD)?;
            let dest = parent()?.join("v2rayN-rs-imports");
            cx.background_executor().spawn(async move {
                let root = match pending {
                    Pending::Native(pending) => restore(pending, &dest)?,
                    Pending::Original(file) => {
                        let root = dest.join(format!("restored-{}", uuid::Uuid::new_v4()));
                        super::super::migration::import_zip(file, &root, false)?;
                        root
                    }
                };
                let started = std::env::current_exe()
                    .and_then(|exe| Command::new(exe).env("LOCALAPPDATA", &root).spawn())
                    .is_ok();
                Ok(format!(
                    "已還原至 {} · {}",
                    root.display(),
                    if started {
                        "已開啟獨立視窗"
                    } else {
                        "視窗啟動失敗"
                    }
                ))
            })
        }
        _ => return Err(BAD),
    };
    p.dav.busy = true;
    p.dav.message = "正在處理本機工作區…".into();
    cx.spawn(async move |this, cx| {
        let result = task.await;
        let _ = this.update(cx, |p, cx| {
            p.dav.busy = false;
            p.dav.message = result.unwrap_or_else(String::from);
            cx.notify()
        });
    })
    .detach();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reject_unapproved_and_duplicate_paths() {
        let entry = |name: &str| Entry {
            name: name.into(),
            size: 1,
            hash: [0; 32],
        };
        for bad in [
            "../options.json",
            "srss/geoip-../x.srs",
            "srss/geoip-x.srs:abc",
            "srss/geosite-test.SRS",
            "hotkeys-enabled.json",
            "core.exe",
            FILE,
        ] {
            assert!(
                validate(&Manifest {
                    nodes: 1,
                    entries: vec![entry(FILE), entry(bad)]
                })
                .is_err()
            );
        }
    }
    #[cfg(windows)]
    #[test]
    fn unreadable_settings_do_not_publish_an_archive() {
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("backup.v2backup");
        for name in ["options.json", "sources.v2vault"] {
            let path = dir.path().join(name);
            fs::write(&path, b"{invalid").unwrap();
            assert!(backup(dir.path(), &out, (vec![], 0, Engine::Xray, None)).is_err());
            assert!(!out.exists());
            fs::remove_file(path).unwrap();
        }
        backup(dir.path(), &out, (vec![], 0, Engine::Xray, None)).unwrap();
    }
    #[cfg(windows)]
    #[test]
    fn encrypted_archive_roundtrip_to_new_directory() {
        let d = tempfile::tempdir().unwrap();
        let src = d.path().join("in");
        let dest = d.path().join("out");
        fs::create_dir_all(src.join("srss")).unwrap();
        fs::write(src.join("srss/geoip-test.srs"), vec![23; CHUNK + 1]).unwrap();
        fs::write(
            src.join("options.json"),
            r#"{"synthetic":"private-demo-option"}"#,
        )
        .unwrap();
        fs::write(src.join("routes.json"), "[]").unwrap();
        fs::write(src.join("hotkeys-enabled.json"), "[]").unwrap();
        fs::write(src.join("skip.txt"), "not part of a backup").unwrap();
        let mut item = Profile::demo(1);
        item.password = "private-demo-secret".into();
        crate::vault::save(&src.join("sources.v2vault"), &[item.clone()]).unwrap();
        let out = d.path().join("backup.v2backup");
        assert_eq!(
            backup(&src, &out, (vec![item], 1, Engine::Sing, Some(0))).unwrap(),
            6
        );
        let bytes = fs::read(&out).unwrap();
        assert!(!bytes.windows(13).any(|s| s == b"private-demo-"));
        let pending = preview(&out).unwrap();
        assert_eq!(pending.info.nodes, 1);
        assert!(!dest.exists());
        let root = restore(pending, &dest).unwrap().join("v2rayN-rs");
        let (rows, layout, engine, selected) = workspace::read(&root.join(FILE)).unwrap();
        assert_eq!(rows[0].password, "private-demo-secret");
        assert_eq!((layout, engine.name(), selected), (1, "sing-box", Some(0)));
        for name in [
            "options.json",
            "routes.json",
            "sources.v2vault",
            "srss/geoip-test.srs",
        ] {
            assert_eq!(
                fs::read(src.join(name)).unwrap(),
                fs::read(root.join(name)).unwrap()
            );
        }
        assert!(!root.join("skip.txt").exists());
        assert!(root.join("restored-workspace").exists());
        assert!(root.join("hotkeys.json").exists());
        assert!(!root.join("hotkeys-enabled.json").exists());
        assert!(
            backup(
                &d.path().join("empty"),
                &out,
                (vec![], 0, Engine::Xray, None)
            )
            .is_err()
        );
        assert_eq!(fs::read(&out).unwrap(), bytes);
        fs::write(&out, &bytes[..bytes.len() - 1]).unwrap();
        assert!(restore(preview(&out).unwrap(), &dest).is_err());
        assert_eq!(fs::read_dir(dest).unwrap().count(), 1);
    }
}
