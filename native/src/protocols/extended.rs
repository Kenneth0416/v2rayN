use super::{Engine, Profile, Value, json};
use base64::engine::general_purpose::STANDARD;
use std::net::IpAddr;

pub fn wg(p: &Profile, xray: bool) -> Result<Value, &'static str> {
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
    let interface = match get("address").trim() {
        "" => "172.16.0.2/32",
        value => value,
    };
    for addr in interface.split(',').map(str::trim) {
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
    let mtu = if matches!(get("mtu").trim(), "" | "0") {
        1280
    } else {
        get("mtu")
            .trim()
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
    if !xray {
        if !get("dns").is_empty() {
            return Err("WireGuard 的遠端 DNS 欄位需要 Xray");
        }
        let mut peer = json!({"public_key":get("publickey"),"address":p.host,"port":p.port,"allowed_ips":["0.0.0.0/0","::/0"]});
        if !get("presharedkey").is_empty() {
            peer["pre_shared_key"] = json!(get("presharedkey"))
        }
        if s["reserved"].is_array() {
            peer["reserved"] = s["reserved"].take()
        }
        return Ok(
            json!({"type":"wireguard","private_key":p.password,"address":addresses,"mtu":mtu,"peers":[peer]}),
        );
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
    if !get("realm").is_empty() {
        if !get("mport").is_empty() || !get("hop").is_empty() {
            return Err("Realm 與跳埠無法同時使用");
        }
        super::realm::apply(p, &mut out, &mut masks)?;
    } else if !get("mport").is_empty() {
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
    super::certificates::configure(p, &mut tls)?;
    if out["tls"]["alpn"].is_array() {
        tls["alpn"] = out["tls"]["alpn"].clone()
    }
    Ok(
        json!({"protocol":"hysteria","settings":{"address":p.host,"port":p.port,"version":2},"streamSettings":{"network":"hysteria","security":"tls","tlsSettings":tls,"hysteriaSettings":{"version":2,"auth":p.password},"finalmask":{"udp":masks,"quicParams":quic}}}),
    )
}
pub fn samples() -> Vec<(Profile, bool)> {
    let mut h = Profile::demo(10);
    h.user = "name".into();
    h.password = "test".into();
    h.extra = json!({"httpHeaders":r#"{"X-Example":["abc","def"],"X-Demo":"ok"}"#});
    let mut vm = super::samples().remove(1);
    vm.extra["aid"] = json!("2");
    let mut naive = Profile::demo(12);
    naive.user = "demo".into();
    naive.password = "abc".into();
    naive.security = "tls".into();
    naive.extra = json!({});
    let mut quic = naive.clone();
    quic.extra =
        json!({"quic":"1","congestion_control":"bbr","uot":"1","insecure-concurrency":"3"});
    let mut m = Profile::demo(14);
    m.security = "tls".into();
    m.user = "user".into();
    m.password = "test".into();
    m.extra = json!({"masquePath":"/test","masqueHeaders":r#"{"X-Test":"ok"}"#});
    let mut ss = super::samples().remove(2);
    ss.extra["uot"] = json!("1");
    let mut mux = ss.clone();
    mux.extra = json!({"method":"aes-256-gcm","mux":"1"});
    let mut reality = super::samples().remove(0);
    reality.extra["spx"] = json!("/abc");
    reality.extra["pqv"] = json!(super::URL_SAFE_NO_PAD.encode([5; 1952]));
    let mut w = Profile::demo(9);
    w.password = STANDARD.encode([33; 32]);
    w.extra = json!({"publickey":STANDARD.encode([44;32]),"address":"10.1.2.3/32","reserved":"1,2,3","dns":"1.1.1.1"});
    let mut endpoint = w.clone();
    endpoint.extra["dns"] = Value::Null;
    endpoint.extra["presharedkey"] = json!(STANDARD.encode([77; 32]));
    endpoint.extra["mtu"] = json!("1350");
    let mut hy = super::sing_samples().remove(0);
    let mut pinned = hy.clone();
    pinned.extra["pin"] = json!("cb".repeat(32));
    pinned.extra["verify"] = json!("example.invalid");
    let mut realm = hy.clone();
    realm.extra["realm"] = json!("realm://public@example.invalid/test?stun=stun.invalid:3478");
    hy.extra["mport"] = json!("2048-2060,3030");
    hy.extra["hop"] = json!("8-12");
    hy.extra["up"] = json!("10");
    hy.extra["down"] = json!("20");
    let mut gecko = hy.clone();
    gecko.extra["obfs"] = json!("gecko");
    gecko.extra["minPacketSize"] = json!("64");
    gecko.extra["maxPacketSize"] = json!("128");
    vec![
        (h.clone(), true),
        (h, false),
        (vm.clone(), true),
        (vm, false),
        (naive, false),
        (quic, false),
        (m, true),
        (ss.clone(), true),
        (ss, false),
        (mux, true),
        (reality, true),
        (pinned, true),
        (realm.clone(), true),
        (realm, false),
        (gecko.clone(), true),
        (gecko, false),
        (w, true),
        (endpoint.clone(), true),
        (endpoint, false),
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

pub fn masque(p: &Profile, xray: bool) -> Result<Value, &'static str> {
    if !xray {
        return Err("此 MASQUE 設定僅支援 Xray");
    }
    if !matches!(p.security.as_str(), "" | "tls")
        || !matches!(p.network.as_str(), "" | "raw" | "tcp")
    {
        return Err("MASQUE 固定使用 QUIC 與 TLS");
    }
    let get = |k: &str| p.extra[k].as_str().unwrap_or_default();
    let mut options = json!({});
    let path = get("masquePath");
    if !path.is_empty() {
        if !path.starts_with('/') || path.chars().any(char::is_control) {
            return Err("無效 MASQUE 路徑");
        }
        options["path"] = json!(path);
    }
    let mut headers = serde_json::Map::new();
    if !get("masqueHeaders").is_empty() {
        let h = serde_json::from_str::<Value>(&header_json(get("masqueHeaders"))?)
            .map_err(|_| "請填寫 JSON 標頭")?;
        for (name, value) in h.as_object().ok_or("標頭必須是 JSON 物件")? {
            let val = value.as_str().ok_or("標頭值必須是字串")?;
            if name.is_empty()
                || !name
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&c))
                || val.chars().any(char::is_control)
            {
                return Err("無效 HTTP 標頭");
            }
            if headers
                .insert(name.to_ascii_lowercase(), json!(val))
                .is_some()
            {
                return Err("請合併重複的標頭");
            }
        }
    }
    if !headers.contains_key("authorization") && !(p.user.is_empty() && p.password.is_empty()) {
        let basic = STANDARD.encode(format!("{}:{}", p.user, p.password));
        headers.insert("Authorization".into(), json!(format!("Basic {basic}")));
    }
    if !headers.is_empty() {
        options["headers"] = Value::Object(headers)
    }
    let (private, public, addr) = (
        get("warpPrivateKey"),
        get("warpPublicKey"),
        get("warpAddress"),
    );
    if !private.is_empty() || !public.is_empty() || !addr.is_empty() {
        if [private, public]
            .iter()
            .any(|s| s.is_empty() || STANDARD.decode(s).is_err())
        {
            return Err("WARP 需要 Base64 私鑰和公鑰");
        }
        let addresses = addr.split(',').map(str::trim).collect::<Vec<_>>();
        for entry in &addresses {
            let (ip, prefix) = entry.split_once('/').ok_or("請填 WARP CIDR")?;
            let ip = ip.parse::<IpAddr>().map_err(|_| "WARP 位址無效")?;
            if prefix
                .parse::<u8>()
                .map_or(true, |n| n > if ip.is_ipv4() { 32 } else { 128 })
            {
                return Err("WARP CIDR 前綴錯誤");
            }
        }
        options["warp"] = json!({"publicKey":public,"privateKey":private,"address":addresses});
    }
    let mut tls = json!({"serverName":if p.sni.is_empty(){&p.host}else{&p.sni}});
    if !get("alpn").is_empty() {
        tls["alpn"] = json!(get("alpn").split(',').collect::<Vec<_>>())
    }
    Ok(
        json!({"protocol":"masque","settings":{"address":p.host,"port":p.port},"streamSettings":{"network":"masque","security":"tls","tlsSettings":tls,"masqueSettings":options}}),
    )
}

#[test]
fn masque_headers() {
    let mut m = Profile::demo(14);
    m.extra = json!({"masqueHeaders":r#"{"x-test":"demo"}"#});
    m.user = "guest".into();
    let out = masque(&m, true).unwrap();
    let h = &out["streamSettings"]["masqueSettings"]["headers"];
    assert!(h["Authorization"].is_string());
    assert_eq!(h["x-test"], "demo");
    for bad in [r#"{"X":"a","x":"b"}"#, r#"{"X":"a\rb"}"#, "[]"] {
        m.extra["masqueHeaders"] = json!(bad);
        assert!(masque(&m, true).is_err());
    }
}

pub fn header_json(text: &str) -> Result<String, &'static str> {
    if text.trim_start().starts_with('{') {
        return Ok(text.to_owned());
    }
    let mut headers = serde_json::Map::new();
    for line in text.lines().filter(|s| !s.trim().is_empty()) {
        let (k, v) = line
            .split_once(':')
            .ok_or("標頭請使用名稱: 值或 JSON 物件")?;
        let name = k.trim().to_ascii_lowercase();
        let val = if let Some(prev) = headers.get(&name).and_then(Value::as_str) {
            format!("{prev}, {}", v.trim())
        } else {
            v.trim().to_owned()
        };
        headers.insert(name, json!(val));
    }
    Ok(Value::Object(headers).to_string())
}

pub fn http(p: &Profile, xray: bool) -> Result<Value, &'static str> {
    if !matches!(p.network.as_str(), "" | "tcp" | "raw")
        || !matches!(p.security.as_str(), "" | "none")
        || !p.sni.is_empty()
        || p.user.is_empty() != p.password.is_empty()
    {
        return Err("HTTP 需要完整帳密與 TCP 連線");
    }
    let mut config = if xray {
        json!({"address":p.host,"port":p.port})
    } else {
        json!({"type":"http","server":p.host,"server_port":p.port})
    };
    if !p.user.is_empty() {
        config[if xray { "user" } else { "username" }] = json!(p.user);
        config[if xray { "pass" } else { "password" }] = json!(p.password);
    }
    if let Some(raw) = p.extra["httpHeaders"].as_str().filter(|s| !s.is_empty()) {
        let parsed = serde_json::from_str::<Value>(raw).map_err(|_| "請輸入有效 HTTP 標頭 JSON")?;
        let mut names = std::collections::HashSet::new();
        for (name, v) in parsed.as_object().ok_or("HTTP 標頭必須是 JSON 物件")? {
            let values = v
                .as_array()
                .map_or_else(|| std::slice::from_ref(v), Vec::as_slice);
            if name.is_empty()
                || !name
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&c))
                || !names.insert(name.to_ascii_lowercase())
                || values.is_empty()
                || values.iter().any(|value| {
                    value
                        .as_str()
                        .is_none_or(|s| s.chars().any(char::is_control))
                })
            {
                return Err("HTTP 標頭名稱不可重複，值限字串或字串陣列");
            }
        }
        // Xray accepts one value per name. Keep the original array for sing-box.
        config["headers"] = parsed;
        if xray {
            for value in config["headers"].as_object_mut().unwrap().values_mut() {
                if let Some(values) = value.as_array() {
                    *value = json!(
                        values
                            .iter()
                            .filter_map(Value::as_str)
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                }
            }
        }
    }
    Ok(if xray {
        json!({"protocol":"http","settings":config})
    } else {
        config
    })
}
#[test]
fn http_header_format() {
    let mut p = Profile::demo(10);
    for h in [
        r#"{"Bad":"a\r"}"#,
        r#"{"Bad":[0]}"#,
        r#"{"a":"one","A":"two"}"#,
        "[]",
    ] {
        p.extra = json!({"httpHeaders":h});
        assert!(http(&p, true).is_err());
    }
}
