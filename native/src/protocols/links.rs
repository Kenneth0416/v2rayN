use super::{Engine, Profile, STANDARD_NO_PAD, URL_SAFE_NO_PAD, Url, Value, json, outbound, parse};
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};

pub(super) fn outbound_sing(p: &Profile, xray: bool) -> Result<Value, &'static str> {
    if xray && p.kind != 7 {
        return Err("此節點請切換至 sing-box");
    }
    let get = |k: &str| p.extra[k].as_str().unwrap_or_default();
    if !matches!(p.network.as_str(), "" | "tcp" | "raw")
        || !matches!(p.security.as_str(), "" | "tls")
        || ["flow", "pbk", "sid", "host", "path"]
            .iter()
            .any(|k| !get(k).is_empty())
    {
        return Err("不支援此協定的進階設定");
    }
    let mut tls = json!({"enabled":true,"server_name":if p.sni.is_empty(){&p.host}else{&p.sni}});
    if !get("alpn").is_empty() {
        tls["alpn"] = json!(get("alpn").split(',').collect::<Vec<_>>())
    }
    if !get("fp").is_empty() {
        if p.kind != 11 {
            return Err("QUIC 不支援 uTLS");
        }
        tls["utls"] = json!({"enabled":true,"fingerprint":get("fp")});
    }
    let mut out = json!({"server":p.host,"server_port":p.port,"password":p.password,"tls":tls});
    match p.kind {
        7 => return super::extended::hy(p, out, xray),
        8 => {
            uuid::Uuid::parse_str(&p.user).map_err(|_| "TUIC 需要 UUID")?;
            out["type"] = json!("tuic");
            out["uuid"] = json!(p.user);
            match get("congestion_control") {
                "" => {}
                c @ ("cubic" | "bbr" | "new_reno") => out["congestion_control"] = json!(c),
                _ => return Err("無效的 TUIC 擁塞控制"),
            }
        }
        11 => out["type"] = json!("anytls"),
        12 => {
            out["type"] = json!("naive");
            out["username"] = json!(p.user);
            if get("quic") == "1" {
                out["quic"] = json!(true);
                match get("congestion_control") {
                    "" => {}
                    v @ ("bbr" | "bbr2" | "cubic" | "reno") => {
                        out["quic_congestion_control"] = json!(v)
                    }
                    _ => return Err("無效 Naive 擁塞控制"),
                }
            } else if !get("congestion_control").is_empty() {
                return Err("Naive 擁塞控制需要 QUIC");
            }
            if get("uot") == "1" {
                out["udp_over_tcp"] = json!(true)
            }
            if !get("insecure-concurrency").is_empty() {
                let n = get("insecure-concurrency")
                    .parse::<u16>()
                    .map_err(|_| "連線數無效")?;
                if n > 0 {
                    out["insecure_concurrency"] = json!(n)
                }
            }
        }
        _ => return Err("不支援此協定"),
    }
    Ok(out)
}

fn encode(s: &str) -> String {
    utf8_percent_encode(s, NON_ALPHANUMERIC).to_string()
}

/// The resulting URI contains credentials. Export only on an explicit user action.
pub fn share(p: &Profile) -> Result<String, &'static str> {
    let mut source = p.clone();
    if source.extra.is_null() {
        source.extra = json!({})
    }
    if p.kind != 4 {
        if p.extra["cert"].as_str().is_some_and(|v| !v.is_empty())
            || (p.kind == 1 && p.extra["ech"].as_str().is_some_and(|s| !s.is_empty()))
            || !matches!(p.kind, 1 | 5..=7)
                && ["pin", "verify", "ech"]
                    .iter()
                    .any(|k| p.extra[*k].as_str().is_some_and(|s| !s.is_empty()))
        {
            return Err("此分享格式無法安全攜帶自訂憑證與 ECH");
        }
        if p.extra["extra"].is_string() || p.extra["fm"].is_string() || p.network == "xdrive" {
            return Err("進階 JSON 和 Xdrive 只能從本機編輯，無法匯出");
        }
        if p.extra["mux"] == "1" || (p.kind == 1 && p.extra["mtu"].is_string()) {
            return Err("分享格式無法保存多工或 VMess MTU");
        }
        outbound(&source, super::xray_only(p))?;
    }
    let get = |k: &str| source.extra[k].as_str().unwrap_or_default();
    if p.kind == 1 {
        let vm = json!({"v":"2","ps":p.name,"add":p.host,"port":p.port.to_string(),"id":p.password,"aid":if get("aid").is_empty(){"0"}else{get("aid")},"scy":get("method"),"net":p.network,"type":if !get("mode").is_empty(){get("mode")}else if !get("headerType").is_empty(){get("headerType")}else{"none"},"host":if p.network=="grpc"{get("authority")}else{get("host")},"path":match p.network.as_str(){"grpc"=>get("serviceName"),"kcp"=>get("seed"),_=>get("path")},"tls":p.security,"sni":p.sni,"alpn":get("alpn"),"fp":get("fp"),"pcs":get("pin"),"vcn":get("verify"),"insecure":"0"});
        return Ok(format!(
            "vmess://{}",
            STANDARD_NO_PAD.encode(vm.to_string())
        ));
    }
    let (scheme, auth) = match p.kind {
        3 => (
            "ss",
            URL_SAFE_NO_PAD.encode(format!("{}:{}", get("method"), p.password)),
        ),
        4 if !p.advanced
            && matches!(p.network.as_str(), "" | "tcp" | "raw")
            && matches!(p.security.as_str(), "" | "none")
            && !p.user.contains(':')
            && p.user.is_empty() == p.password.is_empty() =>
        {
            (
                "socks",
                URL_SAFE_NO_PAD.encode(format!("{}:{}", p.user, p.password)),
            )
        }
        5 => ("vless", p.password.clone()),
        6 => ("trojan", encode(&p.password)),
        9 => ("wireguard", encode(&p.password)),
        7 => ("hysteria2", encode(&p.password)),
        8 => ("tuic", format!("{}:{}", p.user, encode(&p.password))),
        11 => ("anytls", encode(&p.password)),
        12 => (
            if get("quic") == "1" {
                "naive+quic"
            } else {
                "naive+https"
            },
            if p.user.is_empty() {
                encode(&p.password)
            } else {
                format!("{}:{}", encode(&p.user), encode(&p.password))
            },
        ),
        _ => return Err("無法匯出此節點"),
    };
    let host = if p.host.contains(':') {
        format!("[{}]", p.host)
    } else {
        p.host.clone()
    };
    let mut url =
        Url::parse(&format!("{scheme}://{auth}@{host}:{}", p.port)).map_err(|_| "無效節點位址")?;
    if url.host_str() != Some(host.as_str())
        || url.port().map(i64::from) != Some(p.port)
        || p.port == 0
    {
        return Err("無效節點位址");
    }
    if p.kind == 5 {
        url.query_pairs_mut().append_pair(
            "encryption",
            if get("encryption").is_empty() {
                "none"
            } else {
                get("encryption")
            },
        );
    }
    if matches!(p.kind, 5 | 6) {
        url.query_pairs_mut()
            .append_pair(
                "security",
                if p.security.is_empty() {
                    "none"
                } else {
                    &p.security
                },
            )
            .append_pair(
                "type",
                if p.network.is_empty() {
                    "tcp"
                } else {
                    &p.network
                },
            );
    }
    for (k, name) in [
        ("pin", if p.kind == 7 { "pinSHA256" } else { "pcs" }),
        ("verify", "vcn"),
        ("ech", "ech"),
    ] {
        if !get(k).is_empty() {
            url.query_pairs_mut().append_pair(name, get(k));
        }
    }
    if !p.sni.is_empty() {
        url.query_pairs_mut().append_pair("sni", &p.sni);
    }
    for key in [
        "host",
        "path",
        "authority",
        "serviceName",
        "mode",
        "headerType",
        "mtu",
        "seed",
        "flow",
        "sid",
        "pbk",
        "fp",
        "alpn",
        "uot",
        "obfs",
        "obfs-password",
        "congestion_control",
        "insecure-concurrency",
        "publickey",
        "presharedkey",
        "reserved",
        "address",
        "dns",
        "spx",
        "pqv",
        "mport",
        "hop",
        "up",
        "down",
        "minPacketSize",
        "maxPacketSize",
    ] {
        if !get(key).is_empty() {
            url.query_pairs_mut().append_pair(key, get(key));
        }
    }
    if p.kind == 7 && !get("realm").is_empty() {
        url = super::realm::export(p, &url)?
    }
    url.set_fragment(Some(&encode(&p.name)));
    Ok(url.to_string())
}

pub fn sing_samples() -> Vec<Profile> {
    parse(
        "hy2://test%40pw@example.invalid?obfs=salamander&obfs-password=s%23a&sni=example.invalid#測試\ntuic://829023ea-7265-4d26-8bcd-4da848ac5b93:test@example.invalid:443?congestion_control=bbr&alpn=h3#TUIC\nanytls://pass%3Aword@example.invalid:443?sni=example.invalid#AnyTLS",
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn round_trip() {
        let profiles = sing_samples();
        assert_eq!(profiles.len(), 3);
        for p in profiles.iter().chain(super::super::samples().iter()) {
            let q = parse(&share(p).unwrap()).pop().unwrap();
            assert_eq!(outbound(p, false), outbound(&q, false));
            assert_eq!(p.name, q.name);
            if super::super::sing_only(p.kind) {
                assert!(outbound(p, true).is_err())
            }
        }
    }
    #[test]
    fn socks_roundtrip() {
        let mut p = Profile::demo(4);
        p.user = "test".into();
        p.password = "p:@".into();
        let q = parse(&share(&p).unwrap()).pop().unwrap();
        assert_eq!((q.user, q.password), (p.user, p.password));
    }
    #[test]
    fn reject_unsafe_links() {
        for line in [
            "tuic://bad:p@x:443",
            "anytls://pass@x:443?insecure=1",
            "hy2://pass@x:443?obfs=unsupported",
            "hy2://pass@x?obfs=salamander",
        ] {
            assert!(parse(line).is_empty())
        }
    }
}

#[test]
fn encoded_tuic_and_default_anytls_port() {
    let profiles =
        parse("tuic://829023ea-7265-4d26-8bcd-4da848ac5b93%3Aabc%3A123@x:443\nanytls://test@x");
    assert_eq!(profiles.len(), 2);
    assert_eq!(profiles[0].password, "abc:123");
    assert_eq!(profiles[1].port, 443);
}

#[test]
fn naive_credentials_and_default_port() {
    let p=parse("naive+quic://u%3A1:p%40ss@example.invalid?insecure-concurrency=3&congestion_control=bbr2&uot=1").pop().unwrap();
    assert_eq!(p.port, 443);
    assert_eq!(p.user, "u:1");
    assert_eq!(p.password, "p@ss");
    let out = outbound(&p, false).unwrap();
    assert_eq!(out["quic_congestion_control"], "bbr2");
    assert_eq!(out["insecure_concurrency"], 3);
    assert!(outbound(&p, true).is_err());
    for invalid in [
        "naive+https://test@example.invalid:0",
        "naive+https://test@example.invalid?congestion_control=bbr",
        "naive+quic://test@example.invalid?insecure-concurrency=-1",
    ] {
        assert!(parse(invalid).is_empty())
    }
}

#[test]
fn pin_roundtrips_and_duplicate_rejection() {
    let digest = "ab".repeat(32);
    for (prefix, key) in [
        ("trojan://test@example.invalid:443", "pcs"),
        ("hy2://test@example.invalid", "pinSHA256"),
    ] {
        let raw = format!("{prefix}?{key}={digest}&vcn=example.invalid");
        let p = parse(&raw).pop().unwrap();
        assert_eq!(p.extra["pin"], digest);
        let out = outbound(&p, true).unwrap();
        assert_eq!(
            out["streamSettings"]["tlsSettings"]["pinnedPeerCertSha256"],
            digest
        );
        assert!(outbound(&p, false).is_err());
        let link = share(&p).unwrap();
        assert!(link.contains(key));
        assert_eq!(outbound(&parse(&link)[0], true).unwrap(), out);
        assert!(parse(&format!("{raw}&pcs={digest}")).is_empty());
    }
    assert!(parse("hy2://test@example.invalid?pinSHA256=aa").is_empty());
}
