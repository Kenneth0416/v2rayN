use super::{Result, Value};
use sha2::{Digest, Sha256};
use std::{
    io::Read,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::OnceLock,
};
pub fn manifest() -> &'static Value {
    static LOCK: OnceLock<Value> = OnceLock::new();
    LOCK.get_or_init(|| {
        serde_json::from_str(include_str!("regions.json")).expect("regional asset lock")
    })
}
fn root(region: &str) -> Result<PathBuf> {
    if !matches!(region, "default" | "ru" | "ir") {
        return Err("未知區域");
    }
    Ok(
        PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("需要 Windows")?)
            .join("v2rayN-rs/regions")
            .join(region),
    )
}
fn verify(path: &Path, item: &Value) -> Result<()> {
    let size = item["size"]
        .as_u64()
        .filter(|n| *n > 0 && *n <= 128 * 1024 * 1024)
        .ok_or("區域資料大小無效")?;
    let mut file = std::fs::File::open(path)
        .map_err(|_| "缺少區域資料，請重新下載")?
        .take(size + 1);
    let mut digest = Sha256::new();
    if std::io::copy(&mut file, &mut digest).map_err(|_| "區域資源讀取失敗")? != size
        || item["sha256"] != format!("{:x}", digest.finalize())
    {
        return Err("區域資料雜湊檢查失敗");
    }
    Ok(())
}
pub fn fetch(region: &str, x: bool) -> Result<()> {
    let dir = root(region)?;
    let items = manifest()[region]["assets"]
        .as_object()
        .ok_or("區域資料版本無效")?;
    for (name, item) in items {
        if name.ends_with(".dat") != x {
            continue;
        }
        if !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
            || name.contains("..")
        {
            return Err("區域檔名無效");
        }
        let path = dir.join(name);
        if verify(&path, item).is_ok() {
            continue;
        }
        std::fs::create_dir_all(&dir).map_err(|_| "無法建立區域目錄")?;
        let tmp = tempfile::NamedTempFile::new_in(&dir).map_err(|_| "無法暫存區域資料")?;
        let url = item["url"]
            .as_str()
            .filter(|url| {
                url.starts_with("https://raw.githubusercontent.com/")
                    || url.starts_with("https://github.com/")
            })
            .ok_or("無效的地區來源")?;
        #[cfg(windows)]
        let mut cmd = {
            use std::os::windows::process::CommandExt;
            let root = std::env::var_os("SystemRoot").ok_or("無法取得系統目錄")?;
            let mut c = Command::new(PathBuf::from(root).join("System32/curl.exe"));
            c.creation_flags(0x08000000);
            c
        };
        #[cfg(not(windows))]
        let mut cmd = Command::new("curl");
        let ok = cmd
            .args([
                "-q",
                "--silent",
                "--fail",
                "--globoff",
                "--proto",
                "=https",
                "--proto-redir",
                "=https",
                "--location",
                "--max-redirs",
                "3",
                "--noproxy",
                "*",
                "--max-time",
                "90",
                "--max-filesize",
                &item["size"].to_string(),
                "--url",
                url,
                "--output",
            ])
            .arg(tmp.path())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success());
        if !ok {
            return Err("無法下載區域資料");
        }
        verify(tmp.path(), item)?;
        tmp.persist(path).map_err(|_| "無法儲存區域資料")?;
    }
    Ok(())
}
pub fn prepare(cfg: &Value, cmd: &mut Command, x: bool) -> Result<Value> {
    let region = cfg["__region_assets"].as_str().ok_or("無效的區域代碼")?;
    let dir = root(region)?;
    let mut copy = cfg.clone();
    copy.as_object_mut().unwrap().remove("__region_assets");
    let items = &manifest()[region]["assets"];
    if x {
        if region != "default" {
            for name in ["geoip.dat", "geosite.dat"] {
                verify(&dir.join(name), &items[name])?
            }
            cmd.env("XRAY_LOCATION_ASSET", &dir);
        }
    } else if let Some(files) = copy
        .pointer_mut("/route/rule_set")
        .and_then(Value::as_array_mut)
    {
        for file in files {
            let name = file["path"].as_str().ok_or("需要地區規則檔案")?;
            let entry = items
                .get(name)
                .filter(|_| name.ends_with(".srs"))
                .ok_or("該區域沒有對應規則集")?;
            let path = dir.join(name);
            verify(&path, entry)?;
            file["path"] = serde_json::json!(path);
        }
    }
    Ok(copy)
}
#[test]
fn integrity() {
    let file = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(file.path(), b"abc").unwrap();
    let entry = serde_json::json!({"size":3,"sha256":"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"});
    verify(file.path(), &entry).unwrap();
    std::fs::write(file.path(), b"xyz").unwrap();
    assert!(verify(file.path(), &entry).is_err());
    assert!(root("../ru").is_err());
}
