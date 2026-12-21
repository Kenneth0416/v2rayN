use super::{Profile, Value, json};
pub fn xray_only(p: &Profile) -> bool {
    matches!(p.kind, 9 | 14)
        || ["spx", "pqv"]
            .iter()
            .any(|k| p.extra[*k].as_str().is_some_and(|s| !s.is_empty()))
        || matches!(p.network.as_str(), "xhttp" | "kcp")
        || p.extra["headerType"] == "http"
        || p.extra["mode"] == "multi"
        || p.extra["authority"].as_str().is_some_and(|s| !s.is_empty())
        || p.extra["mux"] == "1"
}
pub fn apply(out: &mut Value, p: &Profile, xray: bool) -> Result<(), &'static str> {
    if !xray && xray_only(p) {
        return Err("此傳輸或多工設定需要 Xray");
    }
    let get = |k: &str| p.extra[k].as_str().unwrap_or_default();
    let path = get("path");
    let host = get("host");
    let mode = get("mode");
    for k in ["path", "host", "serviceName", "authority", "seed"] {
        if get(k).chars().any(char::is_control) {
            return Err("傳輸參數含有控制字元");
        }
    }
    if get("mux") == "1" {
        if !get("flow").is_empty() {
            return Err("Vision 不支援多工");
        }
        out["mux"] = json!({"enabled":true,"concurrency":8})
    }
    let net = p.network.as_str();
    if !matches!(net, "tcp" | "raw" | "") && xray {
        out["streamSettings"]["network"] = json!(net)
    }
    if !matches!(net, "kcp" | "tcp" | "raw" | "") && !matches!(get("headerType"), "" | "none") {
        return Err("不支援此封包標頭");
    }
    if !matches!(net, "xhttp" | "grpc") && !mode.is_empty() {
        return Err("傳輸模式無效");
    }
    if !matches!(net, "grpc") && (!get("authority").is_empty() || !get("serviceName").is_empty()) {
        return Err("需要 gRPC");
    }
    if net != "kcp" && (!get("seed").is_empty() || !get("mtu").is_empty()) {
        return Err("需要 KCP");
    }
    if !path.is_empty() && !path.starts_with('/') {
        return Err("路徑必須以 / 開頭");
    }
    match net {
        "httpupgrade" => {
            if xray {
                out["streamSettings"]["httpupgradeSettings"] = json!({"path":path,"host":host})
            } else {
                out["transport"] = json!({"type":net,"path":path,"host":host})
            }
        }
        "grpc" => {
            if !matches!(mode, "" | "gun" | "multi") || !path.is_empty() || !host.is_empty() {
                return Err("gRPC 參數錯誤");
            }
            if xray {
                out["streamSettings"]["grpcSettings"] = json!({"serviceName":get("serviceName"),"authority":get("authority"),"multiMode":mode=="multi"})
            } else {
                out["transport"] = json!({"type":"grpc","service_name":get("serviceName")})
            }
        }
        "xhttp" => {
            if !matches!(mode, "" | "auto" | "packet-up" | "stream-up" | "stream-one") {
                return Err("XHTTP 模式無效");
            }
            out["streamSettings"]["xhttpSettings"] =
                json!({"host":host,"path":path,"mode":if mode.is_empty(){"auto"}else{mode}});
        }
        "kcp" => {
            if !host.is_empty() || !path.is_empty() {
                return Err("KCP 不支援 Host 或 Path");
            }
            let mtu = if get("mtu").is_empty() {
                1350
            } else {
                get("mtu").parse::<u16>().map_err(|_| "MTU 無效")?
            };
            if !(576..=1460).contains(&mtu) {
                return Err("MTU 需介於 576 到 1460");
            }
            let mut masks = vec![json!({"type":"mkcp-legacy","settings":{"value":get("seed")}})];
            let header = match get("headerType") {
                "" | "none" => "",
                "wechat-video" => "wechat",
                v @ ("srtp" | "utp" | "dtls" | "wireguard" | "dns") => v,
                _ => return Err("KCP 標頭無效"),
            };
            if !header.is_empty() {
                masks.push(json!({"type":"mkcp-legacy","settings":{"header":header}}))
            }
            out["streamSettings"]["kcpSettings"] = json!({"mtu":mtu});
            out["streamSettings"]["finalmask"] = json!({"udp":masks});
        }
        "" | "tcp" | "raw" => match get("headerType") {
            "http" => {
                let mut request = json!({});
                if !path.is_empty() {
                    request["path"] = json!([path])
                }
                if !host.is_empty() {
                    request["headers"] = json!({"Host":host.split(',').collect::<Vec<_>>()})
                }
                out["streamSettings"]["tcpSettings"] =
                    json!({"header":{"type":"http","request":request}})
            }
            "none" | "" if path.is_empty() && host.is_empty() => {}
            _ => return Err("TCP 需選擇 HTTP 標頭或清空 Host、Path"),
        },
        _ => {}
    }
    Ok(())
}

pub fn advanced_samples() -> Vec<(Profile, bool)> {
    let mut rows = Vec::new();
    for (network, extra) in [
        ("grpc", json!({"serviceName":"sample"})),
        (
            "grpc",
            json!({"serviceName":"sample","mode":"multi","authority":"example.invalid"}),
        ),
        (
            "httpupgrade",
            json!({"host":"example.invalid","path":"/abc"}),
        ),
        (
            "xhttp",
            json!({"host":"example.invalid","path":"/abc","mode":"packet-up"}),
        ),
        (
            "kcp",
            json!({"seed":"test","headerType":"srtp","mtu":"1300"}),
        ),
        (
            "tcp",
            json!({"headerType":"http","host":"example.invalid","path":"/abc"}),
        ),
        ("tcp", json!({"mux":"1"})),
    ] {
        let mut p = Profile::demo(5);
        p.extra = extra;
        p.network = network.into();
        if !xray_only(&p) {
            rows.push((p.clone(), false))
        }
        rows.push((p, true));
    }
    rows.extend(super::extended::samples());
    rows
}
#[test]
fn transport_roundtrip() {
    for (p, xray) in advanced_samples() {
        let generated = super::outbound(&p, xray).unwrap();
        if xray_only(&p) {
            assert!(super::outbound(&p, false).is_err());
        }
        if p.kind == 14 || p.extra["mux"] == "1" {
            assert!(super::share(&p).is_err());
            continue;
        }
        let link = super::share(&p).unwrap();
        let rows = super::parse(&link);
        assert_eq!(rows.len(), 1, "{}", p.network);
        assert_eq!(generated, super::outbound(&rows[0], xray).unwrap());
    }
}
#[test]
fn disallow_bad_network_options() {
    let mut p = Profile::demo(5);
    p.network = "kcp".into();
    p.extra = json!({"mtu":"0"});
    assert!(super::outbound(&p, true).is_err());
    p.network = "grpc".into();
    p.extra = json!({"mode":"other"});
    assert!(super::outbound(&p, true).is_err());
}
