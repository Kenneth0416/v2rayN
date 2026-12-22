#[cfg(feature = "desktop")]
mod desktop;
mod engine;
mod groups;
#[cfg(windows)]
mod job;
mod network;
mod profile;
mod protocols;
mod smoke;
mod vault;
use engine::Engine;
use profile::Profile;
use serde_json::Value;
static OPTIONS: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
fn checks() -> Result<(), &'static str> {
    for (p, xray) in protocols::advanced_samples() {
        let e = if xray { Engine::Xray } else { Engine::Sing };
        println!("{} / {} / {}", e.name(), p.protocol(), p.network);
        e.validate(&e.configured(&p, 17808, &Value::Null)?)?;
    }
    let samples = protocols::samples();
    if samples.len() < 4 {
        return Err("缺少協定樣本");
    }
    for e in [Engine::Xray, Engine::Sing] {
        for (kind, mode) in [(102, "chain"), (101, "selector"), (101, "urltest")] {
            if kind == 101 && matches!(e, Engine::Xray) {
                continue;
            }
            let p = groups::create("test", kind, mode, &[Profile::demo(4), Profile::demo(6)])?;
            println!("{} / {}", e.name(), mode);
            e.validate(&e.configured(&p, 17808, &Value::Null)?)?;
        }
        for p in [4, 5, 6, 10]
            .into_iter()
            .map(|k| {
                let mut p = Profile::demo(k);
                if matches!(k, 4 | 10) {
                    p.user = "test".into();
                    p.password = "test".into();
                }
                p
            })
            .chain(samples.iter().cloned())
        {
            println!(
                "{} / {} / {} / {}",
                e.name(),
                p.protocol(),
                p.network,
                p.security
            );
            e.validate(&e.configured(&p, 17808, &Value::Null)?)?;
        }
        println!("{} / network policy", e.name());
        let mut sample = network::sample();
        e.validate(&e.configured(&Profile::demo(6), 17808, &sample)?)?;
        if matches!(e, Engine::Sing) {
            let extra = protocols::sing_samples();
            if extra.len() != 3 {
                return Err("協定樣本不完整");
            }
            for p in extra {
                println!("sing-box / {}", p.protocol());
                e.validate(&e.configured(&p, 17808, &Value::Null)?)?;
            }
            println!("sing-box / TUN validation only");
            sample["tun"] = Value::Bool(true);
            sample["fake_ip"] = Value::Bool(true);
            sample["fake_ipv6"] = Value::Bool(true);
            sample["dns_strategy"] = serde_json::json!("auto");
            e.validate(&e.configured(&Profile::demo(6), 17808, &sample)?)?;
        }
    }
    Ok(())
}
fn run() -> Result<(), &'static str> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        #[cfg(all(windows, feature = "desktop"))]
        Some("--stage-xray-handoff") if args.len() == 2 => {
            return desktop::handoff::stage(std::path::Path::new(&args[1]));
        }
        #[cfg(all(windows, feature = "desktop"))]
        Some("--start-selected") if args.len() == 1 => {}
        #[cfg(all(windows, feature = "desktop"))]
        Some("--import-config") if args.len() == 3 => {
            return desktop::migration::run(
                std::path::Path::new(&args[1]),
                std::path::Path::new(&args[2]),
                true,
            )
            .map(|s| println!("{s}"));
        }
        Some("--smoke") => {
            smoke::run();
            return Ok(());
        }
        Some("--check-cores") => return checks(),
        Some("--inspect-vault") if args.len() == 2 => {
            let profiles = vault::load(std::path::Path::new(&args[1]))?;
            if profiles.is_empty() {
                return Err("空白清單");
            }
            println!("{} supported profiles", profiles.len());
            return Ok(());
        }
        Some("--check-links") | Some("--save-links") => {
            let mut s = String::new();
            use std::io::Read;
            std::io::stdin()
                .take(8388609)
                .read_to_string(&mut s)
                .map_err(|_| "請使用 UTF-8")?;
            let rows = protocols::parse(&s);
            if args[0] == "--save-links" {
                if rows.is_empty() || args.len() != 2 {
                    return Err("請提供有效訂閱與輸出路徑");
                }
                vault::save(std::path::Path::new(&args[1]), &rows)?;
            }
            println!("{} supported profiles", rows.len());
            return if rows.is_empty() {
                Err("沒有可用節點")
            } else {
                Ok(())
            };
        }
        Some("--migrate") if args.len() == 3 => {
            let rows =
                profile::load(std::path::Path::new(&args[1])).map_err(|_| "資料庫無法讀取")?;
            let path = std::path::Path::new(&args[2]);
            if path.extension().is_none_or(|s| s != "v2vault") {
                return Err("請使用 .v2vault 副檔名");
            }
            vault::save(path, &rows)?;
            let restored = vault::load(path)?;
            if rows.len() != restored.len() {
                return Err("遷移驗證失敗");
            }
            println!("{} profiles saved and verified", rows.len());
            return Ok(());
        }
        Some("--benchmark") => {
            let line = "trojan://test@example.invalid:443?security=tls&type=ws&path=%2Fa#Test\n";
            let data = line.repeat(10000);
            let start = std::time::Instant::now();
            let rows = protocols::parse(&data);
            if rows.len() != 10000 {
                return Err("benchmark failed");
            }
            println!(
                "{} synthetic links parsed and mapped to both cores in {:?}",
                rows.len(),
                start.elapsed()
            );
            return Ok(());
        }
        Some("--inspect-db") if args.len() == 2 => {
            let rows =
                profile::load(std::path::Path::new(&args[1])).map_err(|_| "資料庫無法讀取")?;
            let supported = rows
                .iter()
                .filter(|p| {
                    [Engine::Sing, Engine::Xray]
                        .into_iter()
                        .all(|e| e.configured(p, 17808, &Value::Null).is_ok())
                })
                .count();
            println!("{} profiles / {supported} convertible", rows.len());
            return Ok(());
        }
        Some("--network") if args.len() == 2 || args.len() == 3 => {
            let bytes = std::fs::read(&args[1]).map_err(|_| "網路設定無法讀取")?;
            let options: Value = serde_json::from_slice(&bytes).map_err(|_| "網路設定格式錯誤")?;
            if options["tun"] == true && args.get(2).map(String::as_str) != Some("--allow-tun") {
                return Err("TUN 需顯式加上 --allow-tun");
            }
            let engine = if options["tun"] == true && options["tun_engine"] == "xray" {
                Engine::Xray
            } else {
                Engine::Sing
            };
            engine.configured(&Profile::demo(6), 17808, &options)?;
            OPTIONS.set(options).map_err(|_| "重複設定")?;
        }
        Some("--demo") | Some("--ui-smoke") | None => {}
        _ => {
            return Err(
                "Options: --import-config guiConfigs NEW_DIRECTORY | --network FILE [--allow-tun] | --check-cores | --smoke | --ui-smoke | --inspect-db FILE | --migrate DB FILE.v2vault | --benchmark | --check-links",
            );
        }
    }
    #[cfg(feature = "desktop")]
    {
        desktop::run();
        Ok(())
    }
    #[cfg(not(feature = "desktop"))]
    Err("Build with desktop feature")
}
fn main() {
    if let Err(msg) = run() {
        eprintln!("{msg}");
        std::process::exit(1)
    }
}
