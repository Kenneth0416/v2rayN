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
    #[cfg(feature = "desktop")]
    {
        let src = dir.path().join("guiConfigs");
        std::fs::create_dir(&src).unwrap();
        let input = src.join("guiNDB.db");
        std::fs::copy(&db, &input).unwrap();
        rusqlite::Connection::open(&input).unwrap().execute_batch("ALTER TABLE ProfileItem ADD IndexId TEXT;UPDATE ProfileItem SET IndexId='selected'; ALTER TABLE ProfileItem ADD Subid TEXT; UPDATE ProfileItem SET Subid='sub'; CREATE TABLE SubItem(Id,Remarks,Url);INSERT INTO SubItem VALUES('sub','feed','https://feed.invalid/test');").unwrap();
        let before = std::fs::read(&input).unwrap();
        std::fs::write(src.join("guiNConfig.json"),br#"{"IndexId":"selected","Inbound":[{"LocalPort":10808}],"WebDavItem":{"Password":"secret-only"}}"#).unwrap();
        let dest = dir.path().join("private copy");
        let run = || {
            Command::new(exe)
                .arg("--import-config")
                .arg(&src)
                .arg(&dest)
                .output()
                .unwrap()
        };
        let result = run();
        assert!(result.status.success());
        assert!(
            String::from_utf8(result.stdout)
                .unwrap()
                .contains("profiles=1 selected=true subscriptions=1")
        );
        assert!(!run().status.success());
        assert_eq!(std::fs::read(input).unwrap(), before);
        let root = dest.join("v2rayN-rs");
        for file in [
            "options.json",
            "workspace.v2vault",
            "original.dpapi",
            "sources.v2vault",
        ] {
            let bytes = std::fs::read(root.join(file)).unwrap();
            let text = String::from_utf8_lossy(&bytes);
            assert!(
                !text.contains("secret-only")
                    && !text.contains("feed.invalid")
                    && !text.contains("example.invalid")
            );
        }
    }
}
