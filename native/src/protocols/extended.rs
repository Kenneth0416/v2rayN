use super::{Engine, Profile, Value, json};
use base64::engine::general_purpose::STANDARD;
use std::net::IpAddr;

pub fn wg(p: &Profile, xray: bool) -> Result<Value, &'static str> {
    if !xray {
        return Err("WireGuard 僅支援 Xray");
    }
    let get = |k: &str| p.extra[k].as_str().unwrap_or_default();
    if !matches!(p.security.as_str(), "" | "none")
        || !matches!(p.network.as_str(), "" | "tcp" | "raw")
        || !p.sni.is_empty()
    {
        return Err("WireGuard 不支援額外的 TLS 或傳輸設定");
    }
    for k in [&p.password[..], get("publickey"), get("presharedkey")] {
        if !k.is_empty() && STANDARD.decode(k).map_or(true, |v| v.len() != 32) {
            return Err("WireGuard 金鑰需為 32 位元組 Base64");
        }
    }
    if get("publickey").is_empty() {
        return Err("請輸入對端公鑰");
    }
    let ep = if p.host.contains(':') {
        format!("[{}]:{}", p.host, p.port)
    } else {
        format!("{}:{}", p.host, p.port)
    };
    let mut peer = json!({"publicKey":get("publickey"),"endpoint":ep});
    if !get("presharedkey").is_empty() {
        peer["preSharedKey"] = json!(get("presharedkey"))
    }
    let mut addresses = vec![];
    for addr in get("address").split(',').map(str::trim) {
        let (ip, prefix) = addr.split_once('/').ok_or("需提供 CIDR 介面位址")?;
        let ip = ip.parse::<IpAddr>().map_err(|_| "無效介面 IP")?;
        if prefix
            .parse::<u8>()
            .map_or(true, |n| n > if ip.is_ipv4() { 32 } else { 128 })
        {
            return Err("無效的 CIDR 長度");
        }
        addresses.push(addr);
    }
    let mtu = if get("mtu").is_empty() {
        1420
    } else {
        get("mtu")
            .parse::<u16>()
            .ok()
            .filter(|n| *n >= 576)
            .ok_or("MTU 無效")?
    };
    let mut s = json!({"secretKey":p.password,"peers":[peer],"address":addresses,"mtu":mtu});
    if !get("reserved").is_empty() {
        let bytes = get("reserved")
            .split(',')
            .map(|s| s.trim().parse::<u8>())
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| "保留位需為三個位元組")?;
        if bytes.len() != 3 {
            return Err("保留位需為三個位元組");
        }
        s["reserved"] = json!(bytes);
    }
    if !get("dns").is_empty() {
        let dns = get("dns").split(',').map(str::trim).collect::<Vec<_>>();
        if dns.iter().any(|ip| ip.parse::<IpAddr>().is_err()) {
            return Err("WireGuard DNS 必須為 IP");
        }
        s["remoteDNS"] = json!(dns);
    }
    Ok(json!({"protocol":"wireguard","settings":s}))
}
fn range(s: &str, minimum: u16) -> Result<(u16, u16), &'static str> {
    let (a, b) = s.split_once([':', '-']).unwrap_or((s, s));
    let num = |s: &str| {
        s.trim()
            .parse::<u16>()
            .ok()
            .filter(|n| *n >= minimum)
            .ok_or("跳埠區間或時間無效")
    };
    let (a, b) = (num(a)?, num(b)?);
    if a > b {
        return Err("區間順序顛倒");
    }
    Ok((a, b))
}
pub fn hy(p: &Profile, mut out: Value, xray: bool) -> Result<Value, &'static str> {
    let get = |k: &str| p.extra[k].as_str().unwrap_or_default();
    let mut masks = vec![];
    let mut quic = json!({"congestion":"bbr"});
    for (key, sg, xr) in [
        ("up", "up_mbps", "brutalUp"),
        ("down", "down_mbps", "brutalDown"),
    ] {
        if !get(key).is_empty() {
            let n = get(key).parse::<u32>().map_err(|_| "上下行須為整數 Mbps")?;
            if n > 0 {
                out[sg] = json!(n);
                quic["congestion"] = json!("brutal");
                quic[xr] = json!(format!("{n}mbps"))
            }
        }
    }
    if !get("obfs").is_empty() {
        let pass = get("obfs-password");
        if pass.is_empty() || !matches!(get("obfs"), "salamander" | "gecko") {
            return Err("無效混淆設定");
        }
        let mut mask = json!({"type":"salamander","settings":{"password":pass}});
        out["obfs"] = json!({"type":get("obfs"),"password":pass});
        if get("obfs") == "gecko" {
            let min = get("minPacketSize")
                .parse::<u16>()
                .map_err(|_| "Gecko 最小值無效")?;
            let max = get("maxPacketSize")
                .parse::<u16>()
                .map_err(|_| "Gecko 最大值無效")?;
            if min == 0 || min > max {
                return Err("Gecko 區間無效");
            }
            mask["settings"]["packetSize"] = json!(format!("{min}-{max}"));
            out["obfs"]["min_packet_size"] = json!(min);
            out["obfs"]["max_packet_size"] = json!(max);
        }
        masks.push(mask);
    } else if !get("obfs-password").is_empty() {
        return Err("缺少混淆種類");
    }
    if !get("mport").is_empty() {
        let ports = get("mport")
            .split(',')
            .map(|s| range(s, 1))
            .collect::<Result<Vec<_>, _>>()?;
        let (a, b) = if get("hop").is_empty() {
            (30, 30)
        } else {
            range(get("hop"), 5)?
        };
        out.as_object_mut().unwrap().remove("server_port");
        out["server_ports"] = json!(
            ports
                .iter()
                .map(|(a, b)| format!("{a}:{b}"))
                .collect::<Vec<_>>()
        );
        out["hop_interval"] = json!(format!("{a}s"));
        if b > a {
            out["hop_interval_max"] = json!(format!("{b}s"))
        }
        let remote = ports
            .iter()
            .map(|(a, b)| format!("{a}-{b}"))
            .collect::<Vec<_>>()
            .join(",");
        let interval = if a == b {
            a.to_string()
        } else {
            format!("{a}-{b}")
        };
        masks.push(json!({"type":"udphop","settings":{"mode":"intervallocal,intervalremote","remotePorts":remote,"interval":interval}}));
    } else if !get("hop").is_empty() {
        return Err("跳埠時間需要埠範圍");
    }
    if !xray {
        out["type"] = json!("hysteria2");
        return Ok(out);
    }
    let mut tls = json!({"serverName":out["tls"]["server_name"]});
    if out["tls"]["alpn"].is_array() {
        tls["alpn"] = out["tls"]["alpn"].clone()
    }
    Ok(
        json!({"protocol":"hysteria","settings":{"address":p.host,"port":p.port,"version":2},"streamSettings":{"network":"hysteria","security":"tls","tlsSettings":tls,"hysteriaSettings":{"version":2,"auth":p.password},"finalmask":{"udp":masks,"quicParams":quic}}}),
    )
}
pub fn samples() -> Vec<(Profile, bool)> {
    let mut reality = super::samples().remove(0);
    reality.extra["spx"] = json!("/abc");
    reality.extra["pqv"] = json!(super::URL_SAFE_NO_PAD.encode([5; 1952]));
    let mut w = Profile::demo(9);
    w.password = STANDARD.encode([33; 32]);
    w.extra = json!({"publickey":STANDARD.encode([44;32]),"address":"10.1.2.3/32","reserved":"1,2,3","dns":"1.1.1.1"});
    let mut hy = super::sing_samples().remove(0);
    hy.extra["mport"] = json!("2048-2060,3030");
    hy.extra["hop"] = json!("8-12");
    hy.extra["up"] = json!("10");
    hy.extra["down"] = json!("20");
    let mut gecko = hy.clone();
    gecko.extra["obfs"] = json!("gecko");
    gecko.extra["minPacketSize"] = json!("64");
    gecko.extra["maxPacketSize"] = json!("128");
    vec![
        (reality, true),
        (gecko.clone(), true),
        (gecko, false),
        (w, true),
        (hy.clone(), true),
        (hy, false),
    ]
}

#[test]
fn validate_parameters() {
    let mut p = samples().into_iter().find(|(p, _)| p.kind == 9).unwrap().0;
    for key in [
        "reserved",
        "address",
        "mtu",
        "publickey",
        "presharedkey",
        "dns",
    ] {
        let prev = p.extra[key].take();
        p.extra[key] = json!("bad");
        assert!(wg(&p, true).is_err());
        p.extra[key] = prev;
    }
    assert!(range("0-2", 1).is_err());
    assert!(range("60:5", 5).is_err());
    let h = super::parse("hy2://test@example.invalid?obfs=gecko&obfs-password=password")
        .pop()
        .unwrap();
    assert_eq!(h.extra["minPacketSize"], "512");
    assert_eq!(h.extra["maxPacketSize"], "1200");
}
