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
        rusqlite::Connection::open(&input).unwrap().execute_batch(r#"
            CREATE TABLE DNSItem(CoreType INTEGER,NormalDNS TEXT,TunDNS TEXT,DomainDNSAddress TEXT);
            INSERT INTO DNSItem VALUES(2,'{"servers":["192.0.2.19"]}',NULL,'192.0.2.19');
            CREATE TABLE FullConfigTemplateItem(CoreType INTEGER,Enabled INTEGER,Config TEXT, TunConfig TEXT,AddProxyOnly INTEGER,ProxyDetour TEXT);
            INSERT INTO FullConfigTemplateItem VALUES(2,1,'{"tag":"template-private-token"}',NULL,0,NULL);
            INSERT INTO FullConfigTemplateItem VALUES(24,0,NULL,'{"route":{}}',1,'local');
        "#).unwrap();
        let before = std::fs::read(&input).unwrap();
        std::fs::write(
            src.join("guiNConfig.json"),
            br#"{"IndexId":"selected",
            "GlobalHotkeys":[{"EGlobalHotkey":0,"KeyCode":65,"Alt":true}],
            "ClashUIItem":{"ProxiesSorting":2,"ConnectionsRefreshInterval":9},
            "UiItem":{"MainGirdOrientation":0,"MainGirdHeight1":900,"MainGirdHeight2":300},
            "Inbound":[{"LocalPort":10808}],"WebDavItem":{"Password":"secret-only"}}"#,
        )
        .unwrap();
        use std::io::Write;
        for prefix in [
            "guiConfigs",
            "v2rayN_20261222010101/guiConfigs",
            "../guiConfigs",
        ] {
            let archive = dir.path().join("backup.zip");
            let mut zip = zip::ZipWriter::new(std::fs::File::create(&archive).unwrap());
            for name in ["guiNConfig.json", "guiNDB.db"] {
                zip.start_file(
                    format!("{prefix}/{name}"),
                    zip::write::SimpleFileOptions::default(),
                )
                .unwrap();
                zip.write_all(&std::fs::read(src.join(name)).unwrap())
                    .unwrap();
            }
            drop(zip.finish().unwrap());
            let out = dir.path().join(format!("zip-{}", prefix.len()));
            let import = || {
                Command::new(exe)
                    .arg("--import-config")
                    .arg(&archive)
                    .arg(&out)
                    .output()
                    .unwrap()
            };
            let ok = !prefix.starts_with("..");
            let result = import();
            assert_eq!(
                result.status.success(),
                ok,
                "{}",
                String::from_utf8_lossy(&result.stderr)
            );
            assert_eq!(out.join("v2rayN-rs/workspace.v2vault").exists(), ok);
            assert!(!import().status.success());
        }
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
        let summary = String::from_utf8(result.stdout).unwrap();
        assert!(summary.contains("profiles=1 selected=true subscriptions=1"));
        assert!(summary.contains("templates_pending=2 templates_skipped=0"));
        assert!(summary.contains("hotkeys_pending=1 hotkeys_skipped=0"));
        assert!(!summary.contains("template-private-token"));
        assert!(!run().status.success());
        assert_eq!(std::fs::read(input).unwrap(), before);
        let root = dest.join("v2rayN-rs");
        let json = |name: &str| {
            serde_json::from_slice::<serde_json::Value>(&std::fs::read(root.join(name)).unwrap())
                .unwrap()
        };
        assert_eq!(json("hotkeys.json")[0], "Alt+V");
        assert_eq!(json("split.json")["ratio"][1], 0.25);
        assert_eq!(json("clash-ui.json")["connection_interval"], 9);
        assert!(!root.join("hotkeys-enabled.json").exists());
        assert!(!root.join("templates.dpapi").exists());
        for file in [
            "templates-original.dpapi",
            "original-dns.dpapi",
            "hotkeys.json",
            "split.json",
            "clash-ui.json",
            "options.json",
            "workspace.v2vault",
            "original.dpapi",
            "sources.v2vault",
        ] {
            let bytes = std::fs::read(root.join(file)).unwrap();
            let text = String::from_utf8_lossy(&bytes);
            assert!(
                !text.contains("secret-only")
                    && !text.contains("192.0.2.19")
                    && !text.contains("template-private-token")
                    && !text.contains("feed.invalid")
                    && !text.contains("example.invalid")
            );
        }
    }
}
