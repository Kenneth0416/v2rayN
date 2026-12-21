use super::*;
use serde_json::Value;
use std::{
    collections::BTreeSet,
    process::{Command, Stdio},
    sync::mpsc,
    time::Instant,
};
pub(super) const GEO: [&str; 3] = ["Loyalsoldier", "runetfreedom", "FDeghy"];
pub(super) const SRS: [&str; 3] = ["2dust", "runetfreedom", "chocolate4u"];
pub(super) const TEMPLATE: [&str; 3] = ["內建白名單", "runetfreedom", "FDeghy"];
pub(super) const HOURS: [u64; 6] = [0, 1, 6, 12, 24, 168];
const LIMIT: u64 = 64 * 1024 * 1024;
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Sources {
    pub via: bool,
    pub geo: usize,
    pub srs: usize,
    pub rules: usize,
    pub interval: usize,
}
impl Sources {
    pub fn valid(self) -> bool {
        self.geo < GEO.len()
            && self.srs < SRS.len()
            && self.rules < TEMPLATE.len()
            && self.interval < HOURS.len()
    }
    fn geo_url(self, name: &str) -> String {
        let repo = match self.geo {
            1 => "runetfreedom/russia-v2ray-rules-dat",
            2 => "FDeghy/Iran-v2ray-rules",
            _ => "Loyalsoldier/v2ray-rules-dat",
        };
        format!("https://github.com/{repo}/releases/latest/download/{name}.dat")
    }
    fn srs_url(self, kind: &str, name: &str) -> String {
        let root = match self.srs {
            1 => format!("runetfreedom/russia-v2ray-rules-dat/release/sing-box/rule-set-{kind}"),
            2 => "chocolate4u/Iran-sing-box-rules/rule-set".into(),
            _ => format!("2dust/sing-box-rules/rule-set-{kind}"),
        };
        format!("https://raw.githubusercontent.com/{root}/{kind}-{name}.srs")
    }
    fn template(self) -> Option<&'static str> {
        match self.rules {
            1 => Some(
                "https://raw.githubusercontent.com/runetfreedom/russia-v2ray-custom-routing-list/main/v2rayN/template.json",
            ),
            2 => Some(
                "https://raw.githubusercontent.com/FDeghy/Iran-v2ray-rules/main/v2rayN/template.json",
            ),
            _ => None,
        }
    }
}
fn tags(policy: &Value) -> BTreeSet<(String, String)> {
    let mut tags = BTreeSet::new();
    for rule in policy["rules"].as_array().into_iter().flatten() {
        for (field, kind) in [("ip", "geoip"), ("domain", "geosite")] {
            for name in rule[field]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|v| v.as_str()?.strip_prefix(&format!("{kind}:")))
            {
                if !name.is_empty()
                    && name.len() <= 80
                    && name
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || b"-_".contains(&c))
                {
                    tags.insert((kind.to_owned(), name.to_ascii_lowercase()));
                }
            }
        }
    }
    tags
}
fn valid_file(name: &str, bytes: &[u8]) -> bool {
    if name.ends_with(".srs") {
        return bytes.len() > 8 && bytes.starts_with(b"SRS");
    }
    if name.ends_with(".dat") {
        // GeoIPList and GeoSiteList are repeated length-delimited messages (field 1).
        let mut data = bytes;
        if data.is_empty() {
            return false;
        }
        while !data.is_empty() {
            if data[0] != 10 {
                return false;
            }
            data = &data[1..];
            let mut size = 0usize;
            let mut shift = 0;
            loop {
                let Some((&b, rest)) = data.split_first() else {
                    return false;
                };
                data = rest;
                size |= usize::from(b & 0x7f) << shift;
                if b < 128 {
                    break;
                }
                shift += 7;
                if shift >= 28 {
                    return false;
                }
            }
            if size == 0 || size > data.len() {
                return false;
            }
            data = &data[size..]
        }
        return true;
    }
    name == "template.json"
        && bytes.len() <= 8 * 1024 * 1024
        && serde_json::from_slice::<Value>(bytes).is_ok_and(|v| v.is_array() || v.is_object())
}
fn download(
    url: &str,
    output: &tempfile::NamedTempFile,
    proxy: Option<u16>,
) -> Result<(), &'static str> {
    #[cfg(windows)]
    let mut cmd = {
        use std::os::windows::process::CommandExt;
        let mut c = Command::new(
            PathBuf::from(std::env::var_os("SystemRoot").ok_or("找不到系統目錄")?)
                .join("System32/curl.exe"),
        );
        c.creation_flags(0x08000000);
        c
    };
    #[cfg(not(windows))]
    let mut cmd = Command::new("curl");
    cmd.args([
        "-q",
        "--silent",
        "--fail",
        "--location",
        "--max-redirs",
        "4",
        "--proto",
        "=https",
        "--proto-redir",
        "=https",
        "--connect-timeout",
        "10",
        "--max-time",
        "75",
        "--max-filesize",
        &LIMIT.to_string(),
    ]);
    if let Some(port) = proxy {
        cmd.args([
            "--noproxy",
            "",
            "--proxy",
            &format!("socks5h://127.0.0.1:{port}"),
        ]);
    } else {
        cmd.args(["--noproxy", "*"]);
    }
    let file = output.reopen().map_err(|_| "無法開啟暫存檔")?;
    if cmd
        .arg(url)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(file)
        .status()
        .is_ok_and(|s| s.success())
    {
        Ok(())
    } else {
        Err("下載失敗，請檢查來源及連線")
    }
}
fn update(
    root: &Path,
    source: Sources,
    regions: BTreeSet<(String, String)>,
    proxy: Option<u16>,
) -> Result<String, &'static str> {
    use std::io::Write;
    if !source.valid() {
        return Err("來源設定無效");
    }
    if regions.len() > 32 {
        return Err("單次更新最多支援 32 組 SRS 區域");
    }
    std::fs::create_dir_all(root).map_err(|_| "無法建立規則目錄")?;
    let mut jobs = vec![(
        "template.json".to_owned(),
        source.template().map(str::to_owned),
    )];
    for kind in ["geoip", "geosite"] {
        jobs.push((format!("{kind}.dat"), Some(source.geo_url(kind))))
    }
    for (kind, name) in regions {
        jobs.push((
            format!("{kind}-{name}.srs"),
            Some(source.srs_url(&kind, &name)),
        ))
    }
    let mut accepted = 0;
    let count = jobs.len();
    let mut total = 0;
    for (name, url) in jobs {
        let mut file = tempfile::NamedTempFile::new_in(root).map_err(|_| "建立暫存檔失敗")?;
        if let Some(url) = url {
            if download(&url, &file, proxy).is_err() {
                continue;
            }
        } else {
            file.write_all(include_bytes!(
                "../../../../v2rayN/ServiceLib/Sample/custom_routing_white"
            ))
            .map_err(|_| "無法儲存內建規則")?;
        }
        let len = file
            .as_file()
            .metadata()
            .map_err(|_| "無法讀取暫存檔")?
            .len();
        total += len;
        if len > LIMIT || total > 4 * LIMIT {
            return Err("單次下載超過限制");
        }
        let bytes = std::fs::read(file.path()).map_err(|_| "讀取規則失敗")?;
        if !valid_file(&name, &bytes) {
            continue;
        }
        file.as_file().sync_all().map_err(|_| "同步規則失敗")?;
        file.persist(root.join(name)).map_err(|_| "儲存規則失敗")?;
        accepted += 1;
    }
    Ok(format!(
        "已更新 {accepted}/{count} 個規則檔，未通過檢查的檔案保留原版 · {}",
        root.display()
    ))
}
pub(super) struct Job {
    pub rx: Option<mpsc::Receiver<Result<String, &'static str>>>,
    pub last: Instant,
}
impl Default for Job {
    fn default() -> Self {
        Self {
            rx: None,
            last: Instant::now(),
        }
    }
}
pub(super) fn start(p: &mut Panel) {
    if p.options.job.rx.is_some() {
        return;
    }
    p.options.job.last = Instant::now();
    let Some(root) = path().map(|v| v.with_file_name("rule-downloads")) else {
        p.status = "找不到設定目錄".into();
        return;
    };
    let s = p.options.saved.sources;
    let regions = tags(&p.policy());
    let proxy = if s.via {
        if p.session.is_none() {
            p.status = "規則更新需要已啟用的代理".into();
            return;
        }
        Some(p.options.port())
    } else {
        None
    };
    let (tx, rx) = mpsc::channel();
    p.options.job.rx = Some(rx);
    p.status = "正在下載規則，完成後需手動選用".into();
    std::thread::spawn(move || {
        let _ = tx.send(update(&root, s, regions, proxy));
    });
}
pub(in crate::desktop) fn poll(p: &mut Panel) -> bool {
    let o = &mut p.options;
    if let Some(rx) = o.job.rx.as_ref() {
        match rx.try_recv() {
            Ok(Ok(status)) => p.status = status,
            Ok(Err(e)) => p.status = e.into(),
            Err(mpsc::TryRecvError::Disconnected) => p.status = "規則更新中斷".into(),
            Err(mpsc::TryRecvError::Empty) => return false,
        }
        o.job.rx = None;
        return true;
    }
    let hours = HOURS[o.saved.sources.interval];
    if hours > 0 && o.job.last.elapsed() >= Duration::from_secs(hours * 3600) {
        start(p);
        return true;
    }
    false
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn validate_downloads() {
        assert!(valid_file("geoip.dat", &[10, 1, 1, 10, 2, 2, 3]));
        assert!(!valid_file("geoip.dat", &[10, 3, 0]));
        assert!(!valid_file("geosite.dat", b"<html>oops</html>"));
        assert!(valid_file("geoip-cn.srs", b"SRS0000000"));
        assert!(!valid_file("geoip-cn.srs", b"Bad"));
        assert!(valid_file(
            "template.json",
            include_bytes!("../../../../v2rayN/ServiceLib/Sample/custom_routing_white")
        ));
    }
    #[test]
    fn safe_names() {
        let p = serde_json::json!({"rules":[{"domain":["geosite:CN","geosite:cn","geosite:../bad","private.example"],"ip":["geoip:private","geoip:"]}]});
        let t = tags(&p);
        assert_eq!(t.len(), 2);
        assert!(t.contains(&("geosite".into(), "cn".into())));
        let source = Sources::default();
        assert_eq!(
            source.srs_url("geoip", "cn"),
            "https://raw.githubusercontent.com/2dust/sing-box-rules/rule-set-geoip/geoip-cn.srs"
        );
        assert!(source.template().is_none());
    }
}
