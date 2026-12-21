use super::*;
use serde_json::{Value, json};
use std::{
    net::SocketAddr,
    process::{Command, Stdio},
};

pub(super) fn configure(cfg: &mut Value, addr: SocketAddr) -> Result<(), &'static str> {
    if !cfg["api"].is_null() {
        return Err("目前設定已有 API，請停用 Xray 統計");
    }
    let out = cfg["outbounds"]
        .as_array_mut()
        .and_then(|v| v.first_mut())
        .ok_or("找不到統計出站")?;
    if out["tag"].is_null() {
        out["tag"] = json!("proxy")
    }
    cfg["api"] = json!({"tag":"local-stats","listen":addr.to_string(),"services":["StatsService"]});
    if cfg["stats"].is_null() {
        cfg["stats"] = json!({})
    }
    cfg["policy"]["system"]["statsOutboundUplink"] = json!(true);
    cfg["policy"]["system"]["statsOutboundDownlink"] = json!(true);
    Ok(())
}

pub(super) fn sample(addr: SocketAddr) -> Option<(Totals, Totals)> {
    let mut c = Command::new(Engine::Xray.binary().ok()?);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x08000000);
    }
    let res = c
        .args([
            "api",
            "statsquery",
            &format!("--server={addr}"),
            "-pattern",
            "outbound>>>",
            "-timeout",
            "1",
        ])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !res.status.success() {
        return None;
    }
    parse(&serde_json::from_slice(&res.stdout).ok()?)
}
fn parse(response: &Value) -> Option<(Totals, Totals)> {
    let mut proxy = Totals::default();
    let mut direct = Totals::default();
    for v in response["stat"].as_array()? {
        let mut parts = v["name"].as_str()?.split(">>>");
        if parts.next() != Some("outbound") {
            continue;
        }
        let target = match parts.next() {
            Some("proxy") => &mut proxy,
            Some("direct") => &mut direct,
            _ => continue,
        };
        if parts.next() != Some("traffic") {
            continue;
        }
        let value = v["value"]
            .as_u64()
            .or_else(|| v["value"].as_str()?.parse().ok())
            .unwrap_or_default();
        match parts.next() {
            Some("uplink") => target.upload_total = value,
            Some("downlink") => target.download_total = value,
            _ => {}
        }
    }
    Some((proxy, direct))
}
pub(super) fn label(proxy: Totals, direct: Totals, per_sec: bool) -> String {
    let unit = if per_sec { "/s" } else { "" };
    format!(
        "代理 {}{unit} · 直連 {}{unit}",
        describe(proxy, None),
        describe(direct, None)
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_outbound_stats() {
        let mut cfg = json!({"outbounds":[{"protocol":"trojan"}]});
        configure(&mut cfg, "127.0.0.1:1111".parse().unwrap()).unwrap();
        assert_eq!(cfg["api"]["services"], json!(["StatsService"]));
        assert_eq!(cfg["outbounds"][0]["tag"], "proxy");
        assert!(configure(&mut cfg, "127.0.0.1:2222".parse().unwrap()).is_err());
        let (p,d)=parse(&json!({"stat":[{"name":"outbound>>>proxy>>>traffic>>>uplink","value":"200"},{"name":"outbound>>>direct>>>traffic>>>downlink","value":20},{"name":"outbound>>>proxy>>>traffic>>>downlink"},{"name":"outbound>>>fragment-proxy>>>traffic>>>uplink","value":200}]})).unwrap();
        assert_eq!(p.upload_total, 200);
        assert_eq!(p.download_total, 0);
        assert_eq!(d.download_total, 20);
    }
}
