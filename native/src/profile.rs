use rusqlite::{Connection, OpenFlags};
use std::path::Path;

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Profile {
    #[serde(default)]
    pub manual: bool,
    #[serde(default)]
    pub group: usize,
    #[serde(default)]
    pub group_name: String,
    pub extra: serde_json::Value,
    pub name: String,
    pub kind: i64,
    pub host: String,
    pub port: i64,
    pub user: String,
    pub password: String,
    pub network: String,
    pub security: String,
    pub sni: String,
    pub advanced: bool,
}
impl Profile {
    pub fn protocol(&self) -> String {
        match self.kind {
            1 => "VMess",
            2 => "Custom",
            3 => "Shadowsocks",
            4 => "SOCKS",
            5 => "VLESS",
            6 => "Trojan",
            7 => "Hysteria2",
            8 => "TUIC",
            9 => "WireGuard",
            10 => "HTTP",
            11 => "AnyTLS",
            12 => "Naive",
            13 => "Outbound",
            14 => "MASQUE",
            101 => "PolicyGroup",
            102 => "ProxyChain",
            n => return format!("未知 ({n})"),
        }
        .into()
    }
    pub fn demo(kind: i64) -> Self {
        Self {
            manual: false,
            group: 0,
            group_name: String::new(),
            extra: serde_json::Value::Null,
            name: "相容性測試".into(),
            kind,
            host: "example.invalid".into(),
            port: 443,
            user: String::new(),
            password: if kind == 5 {
                "829023ea-7265-4d26-8bcd-4da848ac5b93".into()
            } else if kind == 6 {
                "test-only".into()
            } else {
                String::new()
            },
            network: "tcp".into(),
            security: if matches!(kind, 5 | 6) {
                "tls".into()
            } else {
                String::new()
            },
            sni: String::new(),
            advanced: false,
        }
    }
}
pub fn load(path: &Path) -> rusqlite::Result<Vec<Profile>> {
    let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    db.execute_batch("PRAGMA trusted_schema=OFF;PRAGMA query_only=ON;")?;
    let has_group = db.prepare("SELECT Subid FROM ProfileItem LIMIT 0").is_ok();
    let mut groups = std::collections::HashMap::new();
    if has_group && let Ok(mut q) = db.prepare("SELECT Id,Remarks FROM SubItem ORDER BY rowid") {
        for pair in q.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, Option<String>>(1)?.unwrap_or_default(),
            ))
        })? {
            let (id, label) = pair?;
            if !id.is_empty() {
                groups.insert(id, (100001 + groups.len(), label));
            }
        }
    }
    let spider = if db
        .prepare("SELECT SpiderX FROM ProfileItem LIMIT 0")
        .is_ok()
    {
        "SpiderX"
    } else {
        "''"
    };
    let verify = if db
        .prepare("SELECT Mldsa65Verify FROM ProfileItem LIMIT 0")
        .is_ok()
    {
        "Mldsa65Verify"
    } else {
        "''"
    };
    let optional_bool = |name: &str| {
        if db
            .prepare(&format!("SELECT {name} FROM ProfileItem LIMIT 0"))
            .is_ok()
        {
            format!("lower(trim(cast(coalesce({name},0) as text))) IN ('true','1')")
        } else {
            "0".into()
        }
    };
    let insecure = optional_bool("AllowInsecure");
    let mux = optional_bool("MuxEnabled");
    let manual = if db.prepare("SELECT IsSub FROM ProfileItem LIMIT 0").is_ok() {
        "lower(trim(cast(IsSub as text))) IN ('false','0')"
    } else {
        "0"
    };
    let core = if db
        .prepare("SELECT CoreType FROM ProfileItem LIMIT 0")
        .is_ok()
    {
        "lower(trim(cast(CoreType as text)))"
    } else {
        "NULL"
    };
    let sub = if has_group { "Subid" } else { "''" };
    let sql=format!("SELECT Remarks, ConfigType, Address, Port, Username, Password, Network, StreamSecurity, Sni,
 coalesce(PreSocksPort,0)<>0 OR coalesce(HeaderType,'') NOT IN ('','none'), ProtoExtra,TransportExtra,Flow,PublicKey,ShortId,Fingerprint,Alpn,{sub},{spider},{verify},Finalmask,Cert,CertSha,EchConfigList,VerifyPeerCertByName,{insecure},{mux},{manual},{core}
 FROM ProfileItem ORDER BY rowid");
    let mut query = db.prepare(&sql)?;
    query
        .query_map([], |r| {
            let s = |i: usize| r.get::<_, Option<String>>(i).map(Option::unwrap_or_default);
            let mut p = Profile {
                manual: r.get::<_, Option<bool>>(27)?.unwrap_or_default(),
                group: 0,
                group_name: String::new(),
                extra: serde_json::Value::Null,
                name: s(0)?,
                kind: r.get(1)?,
                host: s(2)?,
                port: r.get::<_, Option<i64>>(3)?.unwrap_or_default(),
                user: s(4)?,
                password: s(5)?,
                network: s(6)?,
                security: s(7)?,
                sni: s(8)?,
                advanced: r.get(9)?,
            };
            let id = s(17)?;
            if !id.is_empty() {
                let n = groups.len() + 100001;
                let (i, name) = groups.entry(id).or_insert((n, String::new()));
                p.group = *i;
                p.group_name = if name.is_empty() {
                    format!("群組 {}", *i - 100000)
                } else {
                    name.clone()
                };
            }
            if matches!(p.kind, 1 | 3 | 5 | 6 | 7 | 8 | 9 | 10 | 11 | 12 | 14) {
                if !crate::protocols::database::upgrade(
                    &mut p,
                    &s(10)?,
                    &s(11)?,
                    &s(12)?,
                    &s(13)?,
                    &s(14)?,
                    &s(15)?,
                ) {
                    p.advanced = true;
                }
            } else if !matches!(s(11)?.trim(), "" | "{}" | "null")
                || !matches!(s(10)?.trim(), "" | "{}" | "null")
                || !s(15)?.is_empty()
            {
                p.advanced = true;
            }
            if !s(16)?.is_empty() {
                if p.extra.is_object() {
                    p.extra["alpn"] = serde_json::json!(s(16)?)
                } else {
                    p.advanced = true
                }
            }
            if p.kind == 5 && p.extra.is_object() {
                for (col, key) in [(18, "spx"), (19, "pqv")] {
                    let val = s(col)?;
                    if !val.is_empty() {
                        p.extra[key] = serde_json::json!(val)
                    }
                }
            }
            for (column, key) in [(21, "cert"), (22, "pin"), (23, "ech"), (24, "verify")] {
                let value = s(column)?;
                if value.is_empty() {
                    continue;
                }
                if p.extra.is_object() && matches!(p.kind, 1 | 5 | 6 | 7) && p.security == "tls" {
                    p.extra[key] = serde_json::json!(value);
                } else {
                    p.advanced = true
                }
            }
            if r.get::<_, bool>(26)? && matches!(p.kind, 1 | 3 | 5 | 6) && p.extra.is_object() {
                p.extra["mux"] = serde_json::json!("1")
            }
            if p.extra.is_object() && !p.advanced {
                p.advanced = !crate::protocols::supported(&p)
            }
            let mask = s(20)?;
            if !mask.is_empty() {
                if matches!(p.kind, 1 | 3 | 5 | 6) && p.extra.is_object() {
                    p.extra["fm"] = serde_json::json!(mask);
                    p.advanced |= !crate::protocols::supported(&p)
                } else {
                    p.advanced = true
                }
            }
            if matches!(p.kind, 1 | 3 | 5 | 6 | 7 | 9 | 10)
                && p.extra.is_object()
                && !crate::protocols::xray_only(&p)
            {
                match s(28)?.as_str() {
                    "2" | "xray" => p.extra["engine"] = serde_json::json!("Xray"),
                    "24" | "sing-box" | "sing_box" => {
                        p.extra["engine"] = serde_json::json!("sing-box")
                    }
                    _ => {}
                }
            }
            if r.get::<_, bool>(25)?
                && (p.security == "tls" || matches!(p.kind, 7 | 8 | 11 | 12 | 14))
                && p.extra.is_object()
            {
                p.extra["reviewTls"] = serde_json::json!(true)
            }
            Ok(p)
        })?
        .collect()
}
#[test]
fn readonly() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("test.db");
    assert!(load(&p).is_err());
    assert!(!p.exists());
    Connection::open(&p).unwrap().execute_batch(r#"CREATE TABLE ProfileItem(Remarks,ConfigType,Address,Port,Username,Password,Network,StreamSecurity,Sni,PreSocksPort,HeaderType,Alpn,Fingerprint,Cert,CertSha,EchConfigList,VerifyPeerCertByName,Finalmask,TransportExtra,Flow,ProtoExtra,PublicKey,ShortId,Subid);CREATE TABLE SubItem(Id,Remarks);INSERT INTO SubItem VALUES ('abc','測試群組');
 INSERT INTO ProfileItem(Remarks,ConfigType) VALUES ('測試',999),('第二',4); UPDATE ProfileItem SET Subid='abc' WHERE ConfigType=4;INSERT INTO ProfileItem(Remarks,ConfigType,Address,Port,Network,Password,ProtoExtra) VALUES ('SS',3,'example.invalid',443,'tcp','test','{"SsMethod":"aes-256-gcm"}')"#).unwrap();
    let before = std::fs::read(&p).unwrap();
    let rows = load(&p).unwrap();
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[1].group_name, "測試群組");
    assert_eq!(rows[2].extra["method"], "aes-256-gcm");
    assert_eq!(rows[0].protocol(), "未知 (999)");
    assert_eq!(before, std::fs::read(&p).unwrap());
    Connection::open(&p).unwrap().execute_batch("ALTER TABLE ProfileItem ADD COLUMN CoreType;UPDATE ProfileItem SET CoreType=24 WHERE ConfigType=3").unwrap();
    assert_eq!(load(&p).unwrap()[2].extra["engine"], "sing-box");
}

#[test]
fn imported_tls_requires_approval() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("legacy.db");
    Connection::open(&path).unwrap().execute_batch(r#"CREATE TABLE ProfileItem(Remarks,ConfigType,Address,Port,Username,Password,Network,StreamSecurity,Sni,PreSocksPort,HeaderType,Alpn,Fingerprint,Cert,CertSha,EchConfigList,VerifyPeerCertByName,Finalmask,TransportExtra,Flow,ProtoExtra,PublicKey,ShortId,Subid,AllowInsecure,MuxEnabled,IsSub);
 INSERT INTO ProfileItem(Remarks,ConfigType,Address,Port,Password,StreamSecurity,AllowInsecure,MuxEnabled,IsSub)
 VALUES('A',6,'example.invalid',443,'test','tls','True',1,0),('B',6,'example.invalid',443,'test','tls',0,0,1)"#).unwrap();
    let profiles = load(&path).unwrap();
    assert!(profiles[0].manual);
    assert!(!profiles[1].manual);
    assert_eq!(profiles[0].extra["reviewTls"], true);
    assert_eq!(profiles[0].extra["mux"], "1");
    assert!(!profiles[0].advanced);
    assert!(crate::Engine::Xray.outbound(&profiles[0]).is_err());
    assert!(crate::Engine::Xray.outbound(&profiles[1]).is_ok());
}
