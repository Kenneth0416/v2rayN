//! Only reserved names and synthetic keys. No local profile directory is read.
//! The optional live test runs the installed cores in configuration-check mode.
use super::{Engine as _, Profile, STANDARD_NO_PAD, Value, inner::inner_uri, parse, share};
use crate::Engine;

fn cases() -> Vec<(String, i64, &'static [Engine])> {
    use Engine::{Sing, Xray};
    let vm=STANDARD_NO_PAD.encode(r#"{"v":"2","ps":"演示","add":"demo.invalid","port":443,"id":"829023ea-7265-4d26-8bcd-4da848ac5b93","aid":0,"scy":"auto","net":"ws","tls":"tls","host":"demo.invalid","path":"/demo"}"#);
    vec![
        (format!("vmess://{vm}"),1,&[Xray,Sing]),
        ("ss://YWVzLTI1Ni1nY206dGVzdA@demo.invalid:8388#SS".into(),3,&[Xray,Sing]),
        ("socks://tester:sample@127.0.0.1:1080#local".into(),4,&[Xray,Sing]),
        ("vless://829023ea-7265-4d26-8bcd-4da848ac5b93@demo.invalid:443?security=tls&sni=demo.invalid&type=grpc&serviceName=demo#grpc".into(),5,&[Xray,Sing]),
        ("trojan://p%3A%40ss@demo.invalid:443?type=ws&path=%2Fdemo&security=tls#WS".into(),6,&[Xray,Sing]),
        ("hy2://test@demo.invalid?obfs=gecko&obfs-password=demo&mport=3000-3010&hop=15#QUIC".into(),7,&[Xray,Sing]),
        ("tuic://829023ea-7265-4d26-8bcd-4da848ac5b93:sample@demo.invalid:8443?congestion_control=bbr&alpn=h3#TUIC".into(),8,&[Sing]),
        ("wireguard://ISEhISEhISEhISEhISEhISEhISEhISEhISEhISEhISE%3D@192.0.2.5:51820?address=10.0.0.2%2F32&publickey=LCwsLCwsLCwsLCwsLCwsLCwsLCwsLCwsLCwsLCwsLCw%3D&reserved=1%2C2%2C3#WG".into(),9,&[Xray,Sing]),
        ("anytls://password@demo.invalid?sni=demo.invalid#AnyTLS".into(),11,&[Sing]),
        ("naive+quic://name:sample@demo.invalid?insecure-concurrency=2&congestion_control=bbr#Naive".into(),12,&[Sing]),
    ]
}

fn single(text: &str, kind: i64) -> Profile {
    let mut rows = parse(text);
    assert_eq!(rows.len(), 1, "kind {kind}");
    let p = rows.pop().unwrap();
    assert_eq!(p.kind, kind);
    p
}

fn check(live: bool) {
    let cases = cases();
    let source = cases
        .iter()
        .map(|r| r.0.as_str())
        .collect::<Vec<_>>()
        .join("\r\n");
    let batch = parse(&STANDARD_NO_PAD.encode(source));
    assert_eq!(batch.len(), cases.len());
    for ((link, kind, engines), node) in cases.iter().zip(batch) {
        let direct = single(link, *kind);
        let standard = single(&share(&node).unwrap(), *kind);
        let internal = single(&inner_uri(&node).unwrap(), *kind);
        for e in engines.iter().copied() {
            let cfg = e.configured(&direct, 17808, &Value::Null).unwrap();
            for p in [&node, &standard, &internal] {
                assert_eq!(p.name, direct.name);
                let restored = e.configured(p, 17808, &Value::Null).unwrap();
                assert!(cfg == restored, "{} kind {kind} payload changed", e.name());
            }
            if live {
                assert!(
                    e.validate(&cfg).is_ok(),
                    "{} kind {kind} failed validation",
                    e.name()
                );
            }
        }
    }
}

#[test]
fn synthetic_share_and_internal_links() {
    check(false)
}

#[test]
#[ignore = "requires V2RAYN_TEST_CORES pointing to the installed cores directory"]
fn synthetic_live_protocols() {
    check(true)
}

fn migration(live: bool) {
    use rusqlite::{Connection, params};
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("synthetic.db");
    let db = Connection::open(&path).unwrap();
    db.execute_batch("CREATE TABLE ProfileItem(Remarks,ConfigType,Address,Port,Username,Password,Network,StreamSecurity,Sni,PreSocksPort,HeaderType,Alpn,Fingerprint,Cert,CertSha,EchConfigList,VerifyPeerCertByName,Finalmask,TransportExtra,Flow,ProtoExtra,PublicKey,ShortId,Subid,SpiderX,Mldsa65Verify,AllowInsecure,MuxEnabled);CREATE TABLE SubItem(Id,Remarks);INSERT INTO SubItem VALUES('fake','匿名測試');").unwrap();
    let mut expected = Vec::new();
    for (url, kind, cores) in cases() {
        let p = single(&url, kind);
        expected.push((p, cores))
    }
    for (p, xray) in super::advanced_samples() {
        if matches!(p.kind, 10 | 14) {
            expected.push((
                p,
                if xray {
                    &[Engine::Xray]
                } else {
                    &[Engine::Sing]
                },
            ))
        }
    }
    for (p, _) in &expected {
        let uri = inner_uri(p).unwrap();
        let data = super::decode64(uri.rsplit('/').next().unwrap()).unwrap();
        let obj: Value = serde_json::from_slice(&data).unwrap();
        let text = |k: &str| obj[k].as_str().unwrap_or_default();
        let extra = |k: &str| obj[k].as_object().map(|_| obj[k].to_string());
        db.execute("INSERT INTO ProfileItem(Remarks,ConfigType,Address,Port,Username,Password,Network,StreamSecurity,Sni,Alpn,Fingerprint,TransportExtra,ProtoExtra,PublicKey,ShortId,Subid) VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,'fake')",
    params![p.name,p.kind,p.host,p.port,p.user,p.password,p.network,p.security,p.sni,text("Alpn"),text("Fingerprint"),extra("TransportExtraObj"),extra("ProtoExtraObj"),text("PublicKey"),text("ShortId")]).unwrap();
    }
    drop(db);
    let original = std::fs::read(&path).unwrap();
    let rows = crate::profile::load(&path).unwrap();
    assert_eq!(rows.len(), expected.len());
    assert!(original == std::fs::read(&path).unwrap());
    for (migrated, (p, cores)) in rows.iter().zip(&expected) {
        assert_eq!(migrated.group_name, "匿名測試");
        assert!(!migrated.advanced, "kind {} not migrated", p.kind);
        for e in cores.iter().copied() {
            let a = e.configured(p, 17808, &Value::Null).unwrap();
            let b = e.configured(migrated, 17808, &Value::Null).unwrap();
            assert!(
                a == b,
                "{} kind {} migration changed configuration",
                e.name(),
                p.kind
            );
            if live {
                assert!(
                    e.validate(&b).is_ok(),
                    "{} kind {} migration check failed",
                    e.name(),
                    p.kind
                )
            }
        }
    }
}

#[test]
fn synthetic_migration() {
    migration(false)
}

#[test]
#[ignore = "requires V2RAYN_TEST_CORES pointing to the installed cores directory"]
fn synthetic_live_migration() {
    migration(true)
}
