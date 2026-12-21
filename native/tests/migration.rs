#![cfg(windows)]
use std::process::Command;
#[test]
fn migration_preserves_source_and_rejects_overwrite() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("synthetic profiles.db");
    let out = dir.path().join("local copy.v2vault");
    rusqlite::Connection::open(&db).unwrap().execute_batch("CREATE TABLE ProfileItem(Remarks,ConfigType,Address,Port,Username,Password,Network,StreamSecurity,Sni,PreSocksPort,HeaderType,Alpn,Fingerprint,Cert,CertSha,EchConfigList,VerifyPeerCertByName,Finalmask,TransportExtra,Flow,ProtoExtra,PublicKey,ShortId);
 INSERT INTO ProfileItem(Remarks,ConfigType,Address,Port,Password,StreamSecurity) VALUES ('測試',6,'example.invalid',443,'test-only','tls')").unwrap();
    let original = std::fs::read(&db).unwrap();
    let exe = env!("CARGO_BIN_EXE_v2rayn-rs");
    let migrate = || {
        Command::new(exe)
            .arg("--migrate")
            .arg(&db)
            .arg(&out)
            .output()
            .unwrap()
    };
    assert!(migrate().status.success());
    assert!(!migrate().status.success());
    let check = Command::new(exe)
        .arg("--inspect-vault")
        .arg(&out)
        .output()
        .unwrap();
    assert!(check.status.success());
    assert_eq!(
        String::from_utf8(check.stdout).unwrap().trim(),
        "1 supported profiles"
    );
    assert_eq!(original, std::fs::read(&db).unwrap());
}
