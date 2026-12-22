//! Import only supported resolver objects into an isolated, inactive draft.
use super::*;
use std::path::Path;

const FILE: &str = "original-dns.dpapi";
const LABEL: &str = "original-dns-v1";

#[derive(Default, serde::Serialize, serde::Deserialize)]
pub(super) struct Source {
    pub normal: Option<Value>,
    pub tun: Option<Value>,
    pub system: bool,
    pub address: Option<String>,
    pub strategy: Option<String>,
    pub skipped: usize,
}

fn decode(raw: &str, ray: bool, skipped: &mut usize) -> Option<Value> {
    if raw.trim().is_empty() {
        return None;
    }
    if raw.len() <= 262144
        && let Ok(v) = serde_json::from_str(raw.trim_start_matches('\u{feff}'))
        && crate::network::check_custom_dns(&v, ray).is_ok()
    {
        return Some(v);
    }
    *skipped += 1;
    None
}

fn extract(db: &rusqlite::Connection) -> Result<[Option<Source>; 2]> {
    let mut result = [None, None];
    if !db
        .table_exists(None, "DNSItem")
        .map_err(|_| "無法查詢 DNS 表")?
    {
        return Ok(result);
    }
    let mut query = db
        .prepare("SELECT * FROM DNSItem LIMIT 65")
        .map_err(|_| "無法讀取 DNS 表")?;
    let mut rows = query.query([]).map_err(|_| "無法查詢 DNS 表")?;
    while let Some(r) = rows.next().map_err(|_| "無法讀取 DNS 記錄")? {
        let text = |key: &str| {
            r.get_ref(key)
                .ok()
                .and_then(|v| v.as_str().ok())
                .unwrap_or("")
                .trim()
        };
        let idx = match r.get::<_, i64>("CoreType").ok() {
            Some(2) => 0,
            Some(24) => 1,
            _ => match text("CoreType").to_ascii_lowercase().as_str() {
                "xray" | "2" => 0,
                "sing_box" | "sing-box" | "24" => 1,
                _ => continue,
            },
        };
        if result[idx].is_some() {
            continue;
        }
        let mut skipped = 0;
        let normal = decode(text("NormalDNS"), idx == 0, &mut skipped);
        let tun = decode(text("TunDNS"), idx == 0, &mut skipped);
        let address = match text("DomainDNSAddress") {
            "" => None,
            ip if ip.parse::<std::net::IpAddr>().is_ok() => Some(ip.to_owned()),
            _ => {
                skipped += 1;
                None
            }
        };
        let strategy = match text("DomainStrategy4Freedom").to_ascii_lowercase().as_str() {
            "useip" | "asis" | "auto" => Some("auto".into()),
            "useipv4" | "ipv4_only" => Some("ipv4".into()),
            "useipv6" | "ipv6_only" => Some("ipv6".into()),
            "" => None,
            _ => {
                skipped += 1;
                None
            }
        };
        result[idx] = Some(Source {
            normal,
            tun,
            system: r.get::<_, bool>("UseSystemHosts").unwrap_or(false),
            address,
            strategy,
            skipped,
        });
    }
    Ok(result)
}

pub(super) fn import(db: &rusqlite::Connection, dir: &Path) -> Result<()> {
    let items = extract(db)?;
    if items.iter().all(Option::is_none) {
        return Ok(());
    }
    let mut row = crate::Profile::demo(0);
    row.name = LABEL.into();
    row.extra = json!(items);
    crate::vault::save(&dir.join(FILE), &[row])
}
fn read(path: &Path, index: usize) -> Result<Source> {
    let mut rows =
        crate::vault::load(path).map_err(|_| "找不到可讀取的原版 DNS 草稿，請先匯入 guiConfigs")?;
    if rows.len() != 1 || rows[0].name != LABEL || rows[0].kind != 0 {
        return Err("DNS 草稿格式無效");
    }
    let mut items: [Option<Source>; 2] =
        serde_json::from_value(rows.remove(0).extra).map_err(|_| "DNS 草稿格式錯誤")?;
    items[index].take().ok_or("原版未提供此核心的 DNS 設定")
}
pub(super) fn load(index: usize) -> Result<Source> {
    if matches!(
        std::env::args().nth(1).as_deref(),
        Some("--ui-smoke" | "--demo")
    ) {
        return Err("示範模式不載入使用者草稿");
    }
    read(&library::location()?.with_file_name(FILE), index)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> rusqlite::Connection {
        let db = rusqlite::Connection::open_in_memory().unwrap();
        db.execute_batch(r#"CREATE TABLE DNSItem(CoreType, NormalDNS, TunDNS, DomainDNSAddress, DomainStrategy4Freedom, UseSystemHosts, Enabled);
            INSERT INTO DNSItem VALUES(2,'{"servers":["1.1.1.1"]}','{"servers":["8.8.8.8"]}','119.29.29.29','UseIPv4',1,1);
            INSERT INTO DNSItem VALUES('sing_box','{"servers":[{"tag":"resolver","type":"udp","server":"9.9.9.9"}],"final":"resolver"}','invalid','localhost','ipv6_only',0,1);"#).unwrap();
        db
    }
    #[test]
    fn compatible_rows_only() {
        let [a, b] = extract(&sample()).unwrap();
        let x = a.unwrap();
        assert_eq!(x.strategy.as_deref(), Some("ipv4"));
        assert!(x.system);
        assert_eq!(x.tun.unwrap()["servers"][0], "8.8.8.8");
        let sing = b.unwrap();
        assert!(sing.normal.is_some() && sing.tun.is_none());
        assert_eq!(sing.skipped, 2);
    }
    #[cfg(windows)]
    #[test]
    fn encrypted_draft_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        import(&sample(), dir.path()).unwrap();
        let path = dir.path().join(FILE);
        assert!(!String::from_utf8_lossy(&std::fs::read(&path).unwrap()).contains("119.29.29.29"));
        assert_eq!(read(&path, 1).unwrap().strategy.as_deref(), Some("ipv6"));
        assert_eq!(
            read(&path, 0).unwrap().address.as_deref(),
            Some("119.29.29.29")
        );
    }
}
