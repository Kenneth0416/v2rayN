use super::*;
use serde_json::{Value, json};
use std::{
    net::{SocketAddr, TcpListener, TcpStream},
    time::Instant,
};

fn configs(
    p: &Profile,
    settings: &Settings,
    policy: &Value,
    xray: &Path,
    port: u16,
) -> Result<(Value, Value), &'static str> {
    if policy["tun"] != true || !settings.legacy || !settings.auto_route {
        return Err("相容橋接需啟用 TUN 與自動路由");
    }
    if !matches!(p.kind, 1 | 3..=7 | 9 | 10 | 14) {
        return Err("相容橋接僅支援一般 Xray 節點");
    }
    let username = "bridge";
    let secret = uuid::Uuid::new_v4().simple().to_string();
    let mut inner = Engine::Xray.configured(p, port, &Value::Null)?;
    apply_saved(settings, &mut inner, Engine::Xray)?;
    inner["inbounds"][0]["settings"] = json!({"auth":"password","accounts":[{"user":username,"pass":secret}],"udp":true,"ip":"127.0.0.1"});
    let mut socks = Profile::demo(4);
    socks.host = "127.0.0.1".into();
    socks.port = port.into();
    socks.user = username.into();
    socks.password = secret;
    socks.sni.clear();
    socks.network = "tcp".into();
    socks.security.clear();
    socks.extra = Value::Null;
    socks.advanced = false;
    let mut opts = policy.clone();
    opts.as_object_mut()
        .ok_or("遺失 TUN 設定")?
        .remove("tun_engine");
    let mut outer = Engine::Sing.configured(&socks, settings.port, &opts)?;
    let local = Settings {
        send: String::new(),
        interface: String::new(),
        fragment: Default::default(),
        ..settings.clone()
    };
    apply_saved(&local, &mut outer, Engine::Sing)?;
    second_local(&local, &mut outer, Engine::Sing)?;
    let tun = outer["inbounds"]
        .as_array_mut()
        .and_then(|items| items.iter_mut().find(|v| v["type"] == "tun"))
        .ok_or("遺失 TUN 入口")?;
    if tun["tag"].is_null() {
        tun["tag"] = json!("bridge-tun");
    }
    let tun_tag = tun["tag"].clone();
    let exe = xray.to_str().ok_or("Xray 路徑無效")?;
    let exe = exe.strip_prefix(r"\\?\").unwrap_or(exe);
    let outs = outer["outbounds"].as_array_mut().ok_or("遺失出站設定")?;
    if outs.iter().any(|v| v["tag"] == "bridge-xray-direct") {
        return Err("橋接出站標記重複");
    }
    outs.push(json!({"tag":"bridge-xray-direct","type":"direct"}));
    let rules = outer["route"]["rules"]
        .as_array_mut()
        .ok_or("遺失 TUN 路由規則")?;
    rules.insert(0,json!({"inbound":[tun_tag],"process_path":[exe],"action":"route","outbound":"bridge-xray-direct"}));
    Ok((inner, outer))
}

pub(in crate::desktop) fn start_legacy(
    p: &mut Panel,
    profile: &Profile,
) -> Result<Session, &'static str> {
    let reservation = TcpListener::bind("127.0.0.1:0").map_err(|_| "無法選取橋接連接埠")?;
    let addr = reservation.local_addr().map_err(|_| "無法取得橋接位址")?;
    let xray = Engine::Xray
        .binary()?
        .canonicalize()
        .map_err(|_| "無法取得 Xray 位置")?;
    let (mut inner, mut outer) =
        configs(profile, &p.options.saved, &p.policy(), &xray, addr.port())?;
    p.options.apply_lan(&mut outer, Engine::Sing)?;
    p.options
        .traffic
        .configure(&mut inner, Engine::Xray, profile)?;
    Engine::Xray.validate(&inner)?;
    Engine::Sing.validate(&outer)?;
    drop(reservation);
    let mut companion = Engine::Xray.spawn(&inner, false)?;
    wait_until_ready(addr, &mut companion)?;
    Ok(Engine::Sing.spawn(&outer, false)?.with_companion(companion))
}
fn wait_until_ready(addr: SocketAddr, session: &mut Session) -> Result<(), &'static str> {
    let deadline = Instant::now() + Duration::from_secs(4);
    while session.alive() && Instant::now() < deadline {
        if TcpStream::connect_timeout(&addr, Duration::from_millis(80)).is_ok() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(25))
    }
    Err("Xray 橋接未就緒")
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn authenticated_loopback_bridge() {
        let policy = json!({"tun":true,"dns":"1.1.1.1","tun_engine":"xray"});
        let settings = Settings {
            legacy: true,
            ..Default::default()
        };
        let exe = Path::new("xray.exe");
        let (x, s) = configs(&Profile::demo(6), &settings, &policy, exe, 18000).unwrap();
        assert_eq!(x["inbounds"][0]["settings"]["auth"], "password");
        assert_eq!(x["inbounds"][0]["listen"], "127.0.0.1");
        assert_eq!(s["outbounds"][0]["server_port"], 18000);
        assert_eq!(
            s["outbounds"][0]["password"],
            x["inbounds"][0]["settings"]["accounts"][0]["pass"]
        );
        assert_eq!(s["route"]["rules"][0]["process_path"][0], "xray.exe");
        assert_eq!(
            s["route"]["rules"][0]["inbound"][0],
            s["inbounds"][1]["tag"]
        );
        assert!(configs(&Profile::demo(6), &Settings::default(), &policy, exe, 18000).is_err());
    }
}
