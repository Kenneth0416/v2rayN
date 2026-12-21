use rusqlite::{Connection, OpenFlags};
use std::path::Path;

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Profile {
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
    let mut query=db.prepare("SELECT Remarks, ConfigType, Address, Port, Username, Password, Network, StreamSecurity, Sni,
 coalesce(PreSocksPort,0)<>0 OR coalesce(HeaderType,'') NOT IN ('','none') OR coalesce(Alpn,'')<>'' OR coalesce(Cert,'')<>'' OR coalesce(CertSha,'')<>'' OR coalesce(EchConfigList,'')<>'' OR coalesce(VerifyPeerCertByName,'')<>'' OR coalesce(Finalmask,'')<>'', ProtoExtra,TransportExtra,Flow,PublicKey,ShortId,Fingerprint
 FROM ProfileItem ORDER BY rowid")?;
    query
        .query_map([], |r| {
            let s = |i: usize| r.get::<_, Option<String>>(i).map(Option::unwrap_or_default);
            let mut p = Profile {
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
            if matches!(p.kind, 1 | 3 | 5 | 6) {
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
    Connection::open(&p).unwrap().execute_batch(r#"CREATE TABLE ProfileItem(Remarks,ConfigType,Address,Port,Username,Password,Network,StreamSecurity,Sni,PreSocksPort,HeaderType,Alpn,Fingerprint,Cert,CertSha,EchConfigList,VerifyPeerCertByName,Finalmask,TransportExtra,Flow,ProtoExtra,PublicKey,ShortId);
 INSERT INTO ProfileItem(Remarks,ConfigType) VALUES ('測試',999),('第二',4); INSERT INTO ProfileItem(Remarks,ConfigType,Address,Port,Network,Password,ProtoExtra) VALUES ('SS',3,'example.invalid',443,'tcp','test','{"SsMethod":"aes-256-gcm"}')"#).unwrap();
    let before = std::fs::read(&p).unwrap();
    let rows = load(&p).unwrap();
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[2].extra["method"], "aes-256-gcm");
    assert_eq!(rows[0].protocol(), "未知 (999)");
    assert_eq!(before, std::fs::read(&p).unwrap());
}
