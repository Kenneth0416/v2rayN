#[cfg(test)]
mod fixtures;
mod inner;
#[cfg(feature = "desktop")]
pub use inner::inner_uri;
pub mod certificates;
mod extended;
mod native_import;
mod realm;
pub use extended::header_json;
mod transport;
pub use transport::{advanced_samples, xray_only};
pub mod database;
mod links;
pub use links::{share, sing_samples};
fn sing_only(kind: i64) -> bool {
    matches!(kind, 8 | 11 | 12)
}
pub(crate) fn supported(p: &Profile) -> bool {
    p.kind == 4
        || (xray_only(p) && outbound(p, true).is_ok())
        || (outbound(p, false).is_ok() && (sing_only(p.kind) || outbound(p, true).is_ok()))
}
use crate::profile::Profile;
use base64::{
    Engine,
    engine::general_purpose::{STANDARD_NO_PAD, URL_SAFE_NO_PAD},
};
use percent_encoding::percent_decode_str;
use serde_json::{Value, json};
use url::Url;

fn decode64(text: &str) -> Option<Vec<u8>> {
    let raw = text.trim_end_matches('=');
    STANDARD_NO_PAD
        .decode(raw)
        .or_else(|_| URL_SAFE_NO_PAD.decode(raw))
        .ok()
}
pub(crate) fn plain(text: &str) -> Option<String> {
    String::from_utf8(decode64(text)?).ok()
}
fn unescape(text: &str) -> Option<String> {
    Some(percent_decode_str(text).decode_utf8().ok()?.into_owned())
}

pub(crate) const MAX_PROFILES: usize = 20_000;
pub(super) const TOO_MANY: &str = "訂閱節點過多";

/// Accept one link, newline-separated links, or a base64 subscription.
/// Deliberately skip unrecognized formats and unsupported options.
pub fn parse(text: &str) -> Vec<Profile> {
    parse_checked(text).unwrap_or_default()
}

fn bounded(rows: Vec<Profile>) -> Result<Vec<Profile>, &'static str> {
    if rows.len() > MAX_PROFILES {
        Err(TOO_MANY)
    } else {
        Ok(rows)
    }
}

pub(crate) fn parse_checked(text: &str) -> Result<Vec<Profile>, &'static str> {
    if text.len() > 8 * 1024 * 1024 {
        return Err("訂閱內容超過 8 MiB");
    }
    let input = text.trim().trim_start_matches('\u{feff}');
    if let Some(profiles) = native_import::parse(input.trim()) {
        return bounded(profiles);
    }
    let decoded;
    let links = if input.contains("://") {
        input
    } else {
        let compact: String = input.split_ascii_whitespace().collect();
        let Some(raw) = plain(&compact) else {
            return Ok(vec![]);
        };
        if let Some(profiles) =
            native_import::parse(raw.trim().trim_start_matches('\u{feff}').trim())
        {
            return bounded(profiles);
        }
        decoded = raw;
        &decoded
    };
    if links.lines().any(|line| {
        line.trim()
            .get(..9)
            .is_some_and(|s| s.eq_ignore_ascii_case("v2rayn://"))
    }) {
        return inner::parse(links);
    }
    bounded(
        links
            .lines()
            .map(str::trim)
            .filter(|l| l.len() <= 65536)
            .filter_map(link)
            .filter(supported)
            .take(MAX_PROFILES + 1)
            .collect(),
    )
}

#[test]
fn oversized_subscriptions_never_return_a_partial_list() {
    let link = "socks://example.org:1080\n";
    let mut text = link.repeat(MAX_PROFILES);
    assert_eq!(parse_checked(&text).unwrap().len(), MAX_PROFILES);
    text.push_str(link);
    assert_eq!(parse_checked(&text).err(), Some(TOO_MANY));
    assert_eq!(
        parse_checked(&STANDARD_NO_PAD.encode(&text)).err(),
        Some(TOO_MANY)
    );
    assert_eq!(
        parse_checked(&format!("v2rayn://bad\n{text}")).err(),
        Some(TOO_MANY)
    );
}

fn link(line: &str) -> Option<Profile> {
    let (scheme, rest) = line.split_once("://")?;
    if matches!(scheme, "hysteria2+realm" | "hysteria2+realm+http") {
        return realm::parse(line);
    }
    if scheme == "vmess" && !rest.contains('@') {
        return vmess(rest);
    }
    let kind = match scheme {
        "vmess" => 1,
        "vless" => 5,
        "trojan" => 6,
        "ss" => 3,
        "socks" | "socks4" | "socks5" => 4,
        "hysteria2" | "hy2" => 7,
        "tuic" => 8,
        "wireguard" => 9,
        "anytls" => 11,
        "naive+https" | "naive+quic" | "naive" => 12,
        _ => return None,
    };
    let mut legacy = None;
    let url = if matches!(kind, 3 | 4)
        && !rest.split('#').next()?.contains(':')
        && !rest.split('#').next()?.contains('@')
    {
        let (encoded, label) = rest.split_once('#').unwrap_or((rest, ""));
        let raw = plain(encoded.trim_end_matches('/'))?;
        let (auth, host) = raw.rsplit_once('@')?;
        legacy = Some(auth.to_owned());
        Url::parse(&format!("ss://{host}#{label}")).ok()?
    } else {
        Url::parse(line).ok()?
    };
    if !matches!(url.path(), "" | "/") {
        return None;
    }
    let mut args = json!({});
    for (k, v) in url.query_pairs() {
        if v.is_empty() {
            continue;
        }
        match k.as_ref() {
            "pcs" | "ech" | "vcn" if matches!(kind, 1 | 5..=7) => {}
            "pinSHA256" if kind == 7 => {}
            "uot" if matches!(kind, 3 | 12) && v == "1" => {}
            "publickey" | "presharedkey" | "reserved" | "address" | "mtu" | "dns" if kind == 9 => {}
            "spx" | "pqv" if kind == 5 => {}
            "mport" | "hop" | "up" | "down" | "minPacketSize" | "maxPacketSize" if kind == 7 => {}
            "type" | "security" | "sni" | "flow" | "fp" | "pbk" | "sid" | "host" | "path"
            | "alpn" => {}
            "authority" | "serviceName" | "mode" | "seed" | "mtu" | "headerType"
                if matches!(kind, 1 | 5 | 6) => {}
            "encryption" if kind == 1 => {}
            "encryption" | "headerType" if v == "none" => continue,
            "encryption" if kind == 5 => {}
            "insecure-concurrency" if kind == 12 => {}
            "congestion_control" if matches!(kind, 8 | 12) => {}
            "obfs" | "obfs-password" if kind == 7 => {}
            "insecure" | "allow_insecure" | "allowInsecure" if v == "0" || v == "false" => continue,
            "spx" if v == "/" => continue,
            _ => return None,
        }
        let key = match k.as_ref() {
            "encryption" if kind == 1 => "method",
            "pcs" | "pinSHA256" => "pin",
            "vcn" => "verify",
            other => other,
        };
        if !args[key].is_null() {
            return None;
        }
        args[key] = Value::String(v.into_owned());
    }
    if kind == 1 {
        args["aid"] = json!("0");
    }
    if kind == 7 && args["obfs"] == "gecko" {
        if args["minPacketSize"].is_null() {
            args["minPacketSize"] = json!("512")
        }
        if args["maxPacketSize"].is_null() {
            args["maxPacketSize"] = json!("1200")
        }
    }
    let mut p = Profile::demo(kind);
    p.host = url.host_str()?.trim_matches(['[', ']']).to_string();
    p.port = url
        .port()
        .or_else(|| matches!(kind, 7 | 11 | 12).then_some(443))?
        .into();
    p.name = unescape(url.fragment().unwrap_or(&p.host))?;
    p.network = args["type"].as_str().unwrap_or("tcp").to_owned();
    p.security = args["security"]
        .as_str()
        .unwrap_or(if matches!(kind, 6 | 7) || sing_only(kind) {
            "tls"
        } else {
            "none"
        })
        .to_owned();
    p.sni = args["sni"].as_str().unwrap_or_default().to_owned();
    let user = unescape(url.username())?;
    if kind == 12 {
        if scheme == "naive+quic" {
            args["quic"] = json!("1");
        }
        if let Some(pass) = url.password() {
            p.user = user;
            p.password = unescape(pass)?;
        } else {
            p.password = user
        }
    } else if kind == 8 {
        if let Some(pass) = url.password() {
            p.user = user;
            p.password = unescape(pass)?;
        } else {
            let (uuid, pass) = user.split_once(':')?;
            p.user = uuid.into();
            p.password = pass.into();
        }
    } else if kind == 3 || kind == 4 {
        let auth = if let Some(pair) = legacy {
            pair
        } else if let Some(pass) = url.password() {
            format!("{user}:{}", unescape(pass)?)
        } else if kind == 4 && user.is_empty() {
            ":".into()
        } else if user.contains(':') {
            user
        } else {
            plain(&user)?
        };
        let (method, pass) = auth.split_once(':')?;
        if kind == 4 {
            if !args.as_object()?.is_empty() || method.is_empty() != pass.is_empty() || p.port == 0
            {
                return None;
            }
            p.user = method.to_owned();
            p.password = pass.to_owned();
            return Some(p);
        }
        args["method"] = json!(method);
        p.password = pass.to_owned();
    } else {
        if url.password().is_some() {
            return None;
        }
        p.password = user;
    }

    p.extra = args;
    Some(p)
}

fn vmess(raw: &str) -> Option<Profile> {
    let v: Value = serde_json::from_str(&plain(raw)?).ok()?;
    // Reject malformed security fields instead of interpreting them as plaintext.
    for key in [
        "net", "tls", "sni", "fp", "alpn", "type", "host", "path", "scy", "pcs", "vcn",
    ] {
        if !v[key].is_null() && !v[key].is_string() {
            return None;
        }
    }
    let get = |key: &str| v[key].as_str().unwrap_or_default();
    if !matches!(
        get("type"),
        "" | "none"
            | "gun"
            | "multi"
            | "auto"
            | "packet-up"
            | "stream-up"
            | "stream-one"
            | "http"
            | "srtp"
            | "utp"
            | "wechat-video"
            | "dtls"
            | "dns"
            | "wireguard"
    ) {
        return None;
    }
    let mut p = Profile::demo(1);
    p.host = v["add"].as_str()?.to_owned();
    p.name = v["ps"].as_str().unwrap_or(&p.host).to_owned();
    p.port = v["port"].as_i64().or_else(|| get("port").parse().ok())?;
    p.password = get("id").to_owned();
    p.network = get("net").to_owned();
    p.security = get("tls").to_owned();
    p.sni = get("sni").to_owned();
    p.extra = json!({"method":get("scy"),"host":get("host"),"path":get("path"),"alpn":get("alpn"),"fp":get("fp")});
    if !v["insecure"].is_null()
        && !matches!(v["insecure"].as_str(), Some("" | "0" | "false"))
        && v["insecure"] != 0
        && v["insecure"] != false
    {
        return None;
    }
    for (key, field) in [("pcs", "pin"), ("vcn", "verify")] {
        if !get(key).is_empty() {
            p.extra[field] = json!(get(key));
        }
    }
    if !v["aid"].is_null() && v["aid"] != "" {
        let aid = v["aid"].as_u64().or_else(|| get("aid").parse().ok())?;
        p.extra["aid"] = json!(aid.to_string());
    }
    match p.network.as_str() {
        "grpc" => {
            p.extra["authority"] = json!(get("host"));
            p.extra["serviceName"] = json!(get("path"));
            p.extra["path"] = Value::Null;
            p.extra["host"] = Value::Null;
        }
        "kcp" => {
            p.extra["seed"] = json!(get("path"));
            p.extra["path"] = Value::Null;
        }
        _ => {}
    }
    if !matches!(get("type"), "" | "none") {
        p.extra[if matches!(p.network.as_str(), "grpc" | "xhttp") {
            "mode"
        } else {
            "headerType"
        }] = json!(get("type"));
    }
    Some(p)
}

pub fn outbound(p: &Profile, xray: bool) -> Result<Value, &'static str> {
    let get = |key: &str| p.extra[key].as_str().unwrap_or_default();
    if p.advanced
        || !p.extra.is_object()
        || p.sni.chars().any(|c| c.is_whitespace() || c.is_control())
        || p.host.is_empty()
        || p.host.chars().any(|c| c.is_whitespace() || c.is_control())
        || !(1..=65535).contains(&p.port)
        || (!matches!(p.kind, 10 | 14) && p.password.is_empty())
    {
        return Err("無效節點");
    }
    if matches!(p.kind, 1 | 5) && uuid::Uuid::parse_str(&p.password).is_err() {
        return Err("無效 UUID");
    }
    if p.extra["reviewTls"] == true {
        return Err("原節點停用了 TLS 驗證，請先編輯並確認驗證方式");
    }
    let custom_tls = ["cert", "pin", "verify", "ech"]
        .iter()
        .any(|k| !get(k).is_empty());
    if custom_tls && (!xray || !matches!(p.kind, 1 | 5..=7) || p.security != "tls") {
        return Err("自訂憑證、ECH 需要 Xray TLS");
    }
    if p.kind == 10 {
        return extended::http(p, xray);
    }
    if p.kind == 14 {
        return extended::masque(p, xray);
    }
    if p.kind == 9 {
        return extended::wg(p, xray);
    }
    if p.kind == 7 || sing_only(p.kind) {
        return links::outbound_sing(p, xray);
    }
    let ws = p.network == "ws";
    if !matches!(
        p.network.as_str(),
        "" | "tcp" | "raw" | "ws" | "httpupgrade" | "grpc" | "xhttp" | "kcp" | "xdrive"
    ) {
        return Err("不支援此傳輸方式");
    }
    let tls = match p.security.as_str() {
        "tls" => true,
        "reality" if p.kind == 5 => true,
        "none" | "" if p.kind != 6 => false,
        _ => return Err("不支援此安全設定"),
    };
    let reality = p.security == "reality";
    let flow = get("flow");
    if !flow.is_empty()
        && !(matches!(flow, "xtls-rprx-vision" | "xtls-rprx-vision-udp443")
            && p.kind == 5
            && tls
            && matches!(p.network.as_str(), "" | "tcp" | "raw"))
    {
        return Err("Vision 需要 VLESS TCP + TLS 或 Reality");
    }
    if !reality
        && (!get("spx").is_empty()
            || !get("pqv").is_empty()
            || !get("pbk").is_empty()
            || !get("sid").is_empty())
    {
        return Err("Reality 參數不完整");
    }
    if !tls && (!p.sni.is_empty() || !get("fp").is_empty() || !get("alpn").is_empty()) {
        return Err("指紋或 ALPN 需要 TLS");
    }
    let (protocol, mut user) = match p.kind {
        1 => {
            let cipher = match get("method") {
                "" => "auto",
                s @ ("auto" | "aes-128-gcm" | "chacha20-poly1305" | "none" | "zero") => s,
                _ => return Err("VMess 加密方式不支援"),
            };
            let mut creds = json!({"id":p.password,"security":cipher});
            if !get("aid").is_empty() {
                let aid = get("aid")
                    .parse::<u16>()
                    .map_err(|_| "Alter ID 必須為 0 到 65535")?;
                creds[if xray { "alterId" } else { "alter_id" }] = json!(aid);
            }
            ("vmess", creds)
        }
        3 => {
            if tls
                || !matches!(p.network.as_str(), "" | "tcp" | "raw")
                || !matches!(
                    get("method"),
                    "aes-128-gcm" | "aes-256-gcm" | "chacha20-ietf-poly1305"
                )
            {
                return Err("只支援基本 Shadowsocks AEAD");
            }
            (
                "shadowsocks",
                json!({"method":get("method"),"password":p.password}),
            )
        }
        5 => ("vless", json!({"id":p.password})),
        6 => ("trojan", json!({"password":p.password})),
        _ => return Err("不支援此協定"),
    };
    if !flow.is_empty() {
        user["flow"] = json!(if xray { flow } else { "xtls-rprx-vision" })
    }
    let mut out = if xray {
        let settings = if matches!(p.kind, 1 | 5) {
            if p.kind == 5 {
                let enc = get("encryption");
                if !matches!(enc, "" | "none")
                    && (!enc.starts_with("mlkem768x25519plus.")
                        || enc.split('.').count() < 4
                        || enc.chars().any(|c| c.is_whitespace() || c.is_control()))
                {
                    return Err("VLESS Encryption 格式無效");
                }
                user["encryption"] = json!(if enc.is_empty() { "none" } else { enc })
            }
            json!({"vnext":[{"address":p.host,"port":p.port,"users":[user]}]})
        } else if p.kind == 3 {
            user["address"] = json!(p.host);
            user["port"] = json!(p.port);
            if get("uot") == "1" {
                user["uot"] = json!(true)
            }
            user
        } else {
            user["address"] = json!(p.host);
            user["port"] = json!(p.port);
            json!({"servers":[user]})
        };
        json!({"protocol":protocol,"settings":settings,"streamSettings":{"network":if ws{"ws"}else{"tcp"}}})
    } else {
        if matches!(p.kind, 1 | 5) {
            user.as_object_mut().unwrap().remove("id");
            user["uuid"] = json!(p.password)
        }
        if p.kind == 3 && get("uot") == "1" {
            user["udp_over_tcp"] = json!(true)
        }
        user["type"] = json!(protocol);
        user["server"] = json!(p.host);
        user["server_port"] = json!(p.port);
        user
    };
    if ws {
        let path = get("path");
        let host = get("host");
        if (!path.is_empty() && !path.starts_with('/'))
            || path.chars().chain(host.chars()).any(char::is_control)
        {
            return Err("無效 WS 參數");
        }
        let mut transport = json!({"path":if path.is_empty(){"/"}else{path}});
        if !host.is_empty() {
            transport["headers"] = json!({"Host":host})
        }
        if xray {
            out["streamSettings"]["wsSettings"] = transport
        } else {
            transport["type"] = json!("ws");
            out["transport"] = transport
        }
    }
    if tls {
        if reality && p.sni.is_empty() {
            return Err("Reality 需要 SNI");
        }
        let server = if !p.sni.is_empty() {
            &p.sni
        } else if ws && !get("host").is_empty() {
            get("host")
        } else {
            &p.host
        };
        let mut security = if xray {
            json!({"serverName":server})
        } else {
            json!({"enabled":true,"server_name":server})
        };
        let fp = match get("fp") {
            "" if reality => "chrome",
            value => value,
        };
        if !fp.is_empty() {
            if xray {
                security["fingerprint"] = json!(fp)
            } else {
                security["utls"] = json!({"enabled":true,"fingerprint":fp})
            }
        }
        if !get("alpn").is_empty() {
            security["alpn"] = json!(get("alpn").split(',').collect::<Vec<_>>())
        }
        if custom_tls {
            certificates::configure(p, &mut security)?;
        }
        if reality {
            let key = get("pbk");
            let sid = get("sid");
            if URL_SAFE_NO_PAD.decode(key).map_or(true, |k| k.len() != 32)
                || sid.len() > 16
                || !sid.len().is_multiple_of(2)
                || !sid.bytes().all(|b| b.is_ascii_hexdigit())
            {
                return Err("Reality 公鑰或 Short ID 無效");
            }
            if xray {
                security["publicKey"] = json!(key);
                if !get("spx").is_empty() {
                    security["spiderX"] = json!(get("spx"))
                }
                if !get("pqv").is_empty() {
                    security["mldsa65Verify"] = json!(get("pqv"))
                }
                security["shortId"] = json!(sid)
            } else {
                security["reality"] = json!({"enabled":true,"public_key":key,"short_id":sid})
            }
        }
        if xray {
            out["streamSettings"]["security"] = json!(p.security);
            out["streamSettings"][if reality {
                "realitySettings"
            } else {
                "tlsSettings"
            }] = security;
        } else {
            out["tls"] = security
        }
    }
    transport::apply(&mut out, p, xray)?;
    Ok(out)
}

pub fn samples() -> Vec<Profile> {
    let uuid = "829023ea-7265-4d26-8bcd-4da848ac5b93";
    let pbk = URL_SAFE_NO_PAD.encode([17_u8; 32]);
    let vm=STANDARD_NO_PAD.encode(json!({"v":"2","ps":"VMess","add":"example.invalid","port":"443","id":uuid,"aid":"0","scy":"auto","net":"ws","tls":"tls","host":"example.invalid","path":"/test"}).to_string());
    let ss = URL_SAFE_NO_PAD.encode("aes-256-gcm:test-password");
    parse(&format!(
        "vless://{uuid}@example.invalid:443?security=reality&flow=xtls-rprx-vision&sni=example.invalid&pbk={pbk}&sid=00aa&fp=chrome#Reality\nvmess://{vm}\nss://{ss}@example.invalid:443#SS\ntrojan://test@example.invalid:443?security=tls&type=ws&path=%2Fa#Trojan"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn common_outbounds() {
        let profiles = samples();
        assert_eq!(profiles.len(), 4);
        let reality = outbound(&profiles[0], true).unwrap();
        assert_eq!(
            reality["settings"]["vnext"][0]["users"][0]["flow"],
            "xtls-rprx-vision"
        );
        assert_eq!(
            reality["streamSettings"]["realitySettings"]["shortId"],
            "00aa"
        );
        let vm = outbound(&profiles[1], false).unwrap();
        assert_eq!(vm["transport"]["path"], "/test");
        assert_eq!(vm["transport"]["headers"]["Host"], "example.invalid");
        assert_eq!(vm["tls"]["enabled"], true);
        assert_eq!(
            outbound(&profiles[2], false).unwrap()["method"],
            "aes-256-gcm"
        );
        assert_eq!(
            outbound(&profiles[3], true).unwrap()["streamSettings"]["wsSettings"]["path"],
            "/a"
        );
    }
    #[test]
    fn mixed_subscription() {
        let ss = STANDARD_NO_PAD.encode("aes-128-gcm:p:a@127.0.0.1:443");
        let text = format!("ss://{ss}#A%20B\r\nnot-a-link\ntrojan://p%40ss@[::1]:443#節點");
        for input in [
            STANDARD_NO_PAD.encode(&text),
            URL_SAFE_NO_PAD.encode(&text),
            text,
        ] {
            let rows = parse(&input);
            assert_eq!(rows.len(), 2);
            assert_eq!(rows[0].name, "A B");
            assert_eq!(rows[0].password, "p:a");
            assert_eq!(rows[1].name, "節點");
            assert_eq!(rows[1].password, "p@ss");
            assert_eq!(rows[1].host, "::1");
        }
    }
    #[test]
    fn reject_unsupported_security_and_partial_links() {
        assert_eq!(parse("trojan://p@x:443?type=grpc").len(), 1);
        for value in [
            "vmess://bad",
            "trojan://password@x:443?allowInsecure=1",
            "trojan://p@x:443?security=none",
            "ss://aes-128-gcm:p@x:80?plugin=opaque",
            "vless://829023ea-7265-4d26-8bcd-4da848ac5b93@x:443?security=reality&sni=x&pbk=bad",
            "trojan://p@x:443?type=unknown",
            "trojan://p@x:443?type=ws&path=%2Fa%0A",
        ] {
            assert!(parse(value).is_empty())
        }
    }
}

#[test]
fn standard_vmess_uri_and_certificate_roundtrip() {
    let id = "829023ea-7265-4d26-8bcd-4da848ac5b93";
    let pin = "ab".repeat(32);
    let uri = format!(
        "vmess://{id}@example.invalid:443?security=tls&type=ws&path=%2Fa&encryption=aes-128-gcm&pcs={pin}&vcn=example.invalid#A%20B"
    );
    let node = parse(&uri).pop().unwrap();
    assert_eq!(node.name, "A B");
    assert_eq!(node.extra["method"], "aes-128-gcm");
    assert_eq!(node.extra["pin"], pin);
    assert_eq!(node.extra["verify"], "example.invalid");
    assert_eq!(node.extra["path"], "/a");
    let link = share(&node).unwrap();
    let copy = parse(&link).pop().unwrap();
    assert_eq!(outbound(&node, true), outbound(&copy, true));
    let mut vm: Value = serde_json::from_str(&plain(&link[8..]).unwrap()).unwrap();
    vm["insecure"] = json!("1");
    assert!(
        parse(&format!(
            "vmess://{}",
            STANDARD_NO_PAD.encode(vm.to_string())
        ))
        .is_empty()
    );
    assert!(
        parse(&format!(
            "vmess://{id}@example.invalid:443?encryption=none&encryption=auto"
        ))
        .is_empty()
    );
}

#[test]
fn socks4_alias_like_upstream_socks_fmt() {
    let p = parse("socks4://u:p@example.invalid:1080#Test")
        .pop()
        .unwrap();
    assert_eq!(p.kind, 4);
    assert_eq!(p.user, "u");
    assert_eq!(p.password, "p");
}
