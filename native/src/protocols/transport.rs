use super::{Profile, Value, json};
pub fn xray_only(p: &Profile) -> bool {
    p.kind == 14
        || (p.kind == 9 && p.extra["dns"].as_str().is_some_and(|v| !v.is_empty()))
        || p.extra["encryption"]
            .as_str()
            .is_some_and(|s| !matches!(s, "" | "none"))
        || ["spx", "pqv", "fm", "cert", "pin", "verify", "ech"]
            .iter()
            .any(|k| p.extra[*k].as_str().is_some_and(|s| !s.is_empty()))
        || matches!(p.network.as_str(), "xhttp" | "kcp" | "xdrive")
        || p.extra["headerType"] == "http"
        || p.extra["mode"] == "multi"
        || p.extra["authority"].as_str().is_some_and(|s| !s.is_empty())
        || (p.extra["mux"] == "1" && p.extra["uot"] == "1")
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
        if xray {
            out["mux"] = json!({"enabled":true,"concurrency":8})
        } else {
            out["multiplex"] = json!({"enabled":true,"protocol":"smux"})
        }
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
                out["streamSettings"]["grpcSettings"] = json!({"serviceName":get("serviceName"),"authority":get("authority"),"multiMode":mode=="multi","idle_timeout":60,"health_check_timeout":20,"permit_without_stream":false,"initial_windows_size":0})
            } else {
                out["transport"] = json!({"type":"grpc","service_name":get("serviceName")})
            }
        }
        "xdrive" => out["streamSettings"]["xdriveSettings"] = drive(p)?,
        "xhttp" => {
            if !matches!(mode, "" | "auto" | "packet-up" | "stream-up" | "stream-one") {
                return Err("XHTTP 模式無效");
            }
            out["streamSettings"]["xhttpSettings"] =
                json!({"host":host,"path":path,"mode":if mode.is_empty(){"auto"}else{mode}});
            if !get("extra").is_empty() {
                out["streamSettings"]["xhttpSettings"]["extra"] = object(get("extra"))?
            }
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
            let mut masks = vec![json!({"type":"mkcp-legacy"})];
            if !get("seed").is_empty() {
                masks[0]["settings"] = json!({"value":get("seed")});
            }
            let header = match get("headerType") {
                "" | "none" => "",
                "wechat-video" => "wechat",
                v @ ("srtp" | "utp" | "dtls" | "wireguard" | "dns") => v,
                _ => return Err("KCP 標頭無效"),
            };
            if !header.is_empty() {
                masks.push(json!({"type":"mkcp-legacy","settings":{"header":header}}))
            }
            out["streamSettings"]["kcpSettings"] = json!({"mtu":mtu,"tti":50,"uplinkCapacity":12,"downlinkCapacity":100,"cwndMultiplier":1,"maxSendingWindow":2097152});
            out["streamSettings"]["finalmask"] = json!({"udp":masks});
        }
        "" | "tcp" | "raw" => match get("headerType") {
            "http" => {
                let paths = if path.is_empty() {
                    vec!["/"]
                } else {
                    path.split(',').map(str::trim).collect::<Vec<_>>()
                };
                if paths.iter().any(|v| !v.starts_with('/')) {
                    return Err("每個 HTTP 路徑必須以 / 開頭");
                }
                let hosts = host.split(',').map(str::trim).collect::<Vec<_>>();
                let request = json!({"method":"GET","version":"1.1","path":paths,"headers":{"Host":hosts,"User-Agent":[""],"Accept-Encoding":["gzip, deflate"],"Connection":["keep-alive"],"Pragma":["no-cache"]}});
                out["streamSettings"]["network"] = json!("raw");
                out["streamSettings"]["rawSettings"] =
                    json!({"header":{"type":"http","request":request}});
            }
            "none" | "" if path.is_empty() && host.is_empty() => {}
            _ => return Err("TCP 需選擇 HTTP 標頭或清空 Host、Path"),
        },
        _ => {}
    }
    if !get("fm").is_empty() {
        out["streamSettings"]["finalmask"] = object(get("fm"))?
    }
    Ok(())
}
fn object(text: &str) -> Result<Value, &'static str> {
    serde_json::from_str::<Value>(text)
        .ok()
        .filter(Value::is_object)
        .ok_or("進階設定必須是 JSON 物件")
}
fn drive(p: &Profile) -> Result<Value, &'static str> {
    let get = |k: &str| p.extra[k].as_str().unwrap_or_default();
    if p.kind != 5 || matches!(get("encryption"), "" | "none") || get("mux") != "1" {
        return Err("Xdrive 需要 VLESS Encryption 和 Mux");
    }
    let service = get("driveService");
    let mut options = json!({"service":service,"remoteFolder":get("driveFolder")});
    if !get("driveSecrets").is_empty() {
        options["secrets"] = json!(
            get("driveSecrets")
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
        )
    }
    match service {
        "google-drive" => {
            for (key, n) in [
                ("segmentBytes", 524288),
                ("flushIntervalMs", 10),
                ("pollIntervalMs", 50),
                ("maxPollIntervalMs", 200),
                ("eagerWindowMs", 10000),
                ("concurrency", 64),
            ] {
                options[key] = json!(n)
            }
        }
        "s3" => {
            if get("bucket").is_empty() {
                return Err("請填寫 S3 Bucket");
            }
            options["s3"] = json!({"endpoint":get("endpoint"),"bucket":get("bucket"),"region":get("region"),"pathStyle":get("pathStyle")=="1"});
        }
        "local" if !get("driveFolder").is_empty() => {}
        _ => return Err("請選擇 Xdrive 服務並設定資料夾"),
    }
    if !get("driveExtra").is_empty() {
        for (k, v) in object(get("driveExtra"))?.as_object().unwrap() {
            if !matches!(
                k.as_str(),
                "segmentBytes"
                    | "flushIntervalMs"
                    | "pollIntervalMs"
                    | "maxPollIntervalMs"
                    | "eagerWindowMs"
                    | "concurrency"
            ) {
                return Err("Xdrive 只接受已知的非負整數參數");
            }
            let number = v
                .as_u64()
                .or_else(|| v.as_str()?.trim().parse::<u64>().ok())
                .filter(|n| *n <= i32::MAX as u64)
                .ok_or("Xdrive 參數需為非負 32 位元整數")?;
            options[k] = json!(number)
        }
    }
    Ok(options)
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
    let mut xd = Profile::demo(5);
    let enc = format!(
        "mlkem768x25519plus.native.0rtt.{}",
        base64::Engine::encode(&super::URL_SAFE_NO_PAD, [22; 32])
    );
    xd.extra = json!({"encryption":enc});
    rows.push((xd.clone(), true));
    xd.network = "xdrive".into();
    xd.extra = json!({"encryption":enc,"mux":"1","driveService":"s3","driveFolder":"demo","driveSecrets":"sample,value","bucket":"example","region":"us-east-1","endpoint":"https://example.invalid","pathStyle":"1","driveExtra":r#"{"concurrency":4}"#});
    rows.push((xd, true));
    let mut extra = Profile::demo(5);
    extra.network = "xhttp".into();
    extra.extra = json!({"extra":r#"{"xPaddingBytes":"100-300"}"#,"fm":r#"{"tcp":[]}"#});
    rows.push((extra, true));
    let mut cert = Profile::demo(5);
    cert.extra = json!({"verify":"example.invalid","pin":"ab".repeat(32),"ech":"https://example.invalid/dns-query"});
    rows.push((cert, true));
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
        if matches!(p.kind, 10 | 14)
            || p.extra["mux"] == "1"
            || p.extra["fm"].is_string()
            || p.extra["extra"].is_string()
        {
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

#[test]
fn raw_paths_and_defaults() {
    let mut p = Profile::demo(5);
    p.extra = json!({"headerType":"http","host":"one.invalid, two.invalid","path":"/a, /b"});
    let out = super::outbound(&p, true).unwrap();
    let request = &out["streamSettings"]["rawSettings"]["header"]["request"];
    assert_eq!(request["path"], json!(["/a", "/b"]));
    assert_eq!(
        request["headers"]["Host"],
        json!(["one.invalid", "two.invalid"])
    );
    p.extra["path"] = json!("/a,b");
    assert!(super::outbound(&p, true).is_err());
    p.network = "kcp".into();
    p.extra = json!({"headerType":"wechat-video"});
    let out = super::outbound(&p, true).unwrap();
    assert_eq!(out["streamSettings"]["kcpSettings"]["tti"], 50);
    assert!(out["streamSettings"]["finalmask"]["udp"][0]["settings"].is_null());
    assert_eq!(
        out["streamSettings"]["finalmask"]["udp"][1]["settings"]["header"],
        "wechat"
    );
}
#[test]
fn drive_extra_numbers() {
    let mut p = advanced_samples()
        .into_iter()
        .find(|(p, _)| p.network == "xdrive")
        .unwrap()
        .0;
    p.extra["driveExtra"] = json!(r#"{"concurrency":"8"}"#);
    assert_eq!(drive(&p).unwrap()["concurrency"], 8);
    p.extra["driveExtra"] = json!(r#"{"concurrency":4294967296}"#);
    assert!(drive(&p).is_err());
}
