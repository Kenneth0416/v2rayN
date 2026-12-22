//! Version 4 v2rayN internal URI. Never export vault paths, subscription identifiers or local group IDs.
#[cfg(any(test, feature = "desktop"))]
use super::{Engine, URL_SAFE_NO_PAD};
use super::{Profile, Value, json};
type Result<T> = std::result::Result<T, &'static str>;

#[cfg(any(test, feature = "desktop"))]
pub fn inner_uri(p: &Profile) -> Result<String> {
    let mut links = vec![];
    if matches!(p.kind, 101 | 102) {
        let members = crate::groups::members(p)?;
        crate::groups::create(&p.name, p.kind, &p.network, &members)?;
        if p.network == "selector" {
            return Err("手動切換策略沒有對應的原版均衡演算法");
        }
        let mut ids = vec![];
        for member in members {
            let id = uuid::Uuid::new_v4().simple().to_string();
            links.push(one(&member, &id)?);
            ids.push(id);
        }
        let mut extra = json!({"ChildItems":ids.join(",")});
        if p.kind == 101 {
            extra["MultipleLoad"] = json!(match p.network.as_str() {
                "fallback" => 1,
                "random" => 2,
                "roundRobin" => 3,
                "leastLoad" => 4,
                _ => 0,
            })
        }
        let mut item = json!({"IndexId":uuid::Uuid::new_v4().simple().to_string(),"ConfigType":p.kind,"ConfigVersion":4,"Remarks":p.name,"ProtoExtraObj":extra});
        if p.extra["engine"].is_string() || p.network == "urltest" {
            item["CoreType"] = json!(
                if p.network == "urltest" || p.extra["engine"] == "sing-box" {
                    24
                } else {
                    2
                }
            );
        }
        links.push(encode(p, item));
    } else {
        links.push(one(p, &uuid::Uuid::new_v4().simple().to_string())?)
    }
    Ok(links.join("\n"))
}
#[cfg(any(test, feature = "desktop"))]
fn encode(p: &Profile, v: Value) -> String {
    format!(
        "v2rayn://{}/{}",
        p.protocol().to_ascii_lowercase(),
        URL_SAFE_NO_PAD.encode(v.to_string())
    )
}
#[cfg(any(test, feature = "desktop"))]
fn one(p: &Profile, id: &str) -> Result<String> {
    if p.advanced || p.extra["reviewTls"] == true || !matches!(p.kind, 1 | 3..=14) {
        return Err("原版內部 URI 不支援完整自訂設定或未知節點");
    }
    let mut obj = json!({"ConfigType":p.kind,"IndexId":id,"ConfigVersion":4,"Remarks":p.name});
    if p.kind == 13 {
        if !p.extra["snapshot"].is_object() || p.extra["trusted"] != true {
            return Err("未確認自訂出站");
        }
        obj["CustomOutboundObj"] = p.extra["snapshot"].clone();
        obj["CoreType"] = json!(if p.extra["engine"] == "sing-box" {
            24
        } else {
            2
        });
        if p.extra["endpoint"] == true {
            obj["ProtoExtraObj"] = json!({"IsSingboxEndpoint":true})
        }
        return Ok(encode(p, obj));
    }
    obj["Address"] = json!(p.host);
    obj["Port"] = json!(p.port);
    for (name, value) in [
        ("Username", &p.user),
        ("Password", &p.password),
        ("Network", &p.network),
        ("StreamSecurity", &p.security),
        ("Sni", &p.sni),
    ] {
        if !value.is_empty() {
            obj[name] = json!(value)
        }
    }
    if super::xray_only(p) || p.extra["engine"] == "Xray" {
        obj["CoreType"] = json!(2)
    } else if super::sing_only(p.kind) || p.extra["engine"] == "sing-box" {
        obj["CoreType"] = json!(24)
    }
    let read = |key: &str| p.extra[key].as_str().filter(|s| !s.is_empty());
    for (name, key) in [
        ("Alpn", "alpn"),
        ("Fingerprint", "fp"),
        ("PublicKey", "pbk"),
        ("ShortId", "sid"),
        ("SpiderX", "spx"),
        ("Mldsa65Verify", "pqv"),
        ("EchConfigList", "ech"),
        ("CertSha", "pin"),
        ("VerifyPeerCertByName", "verify"),
        ("Finalmask", "fm"),
    ] {
        if let Some(s) = read(key) {
            obj[name] = json!(s)
        }
    }
    if let Some(cert) = read("cert") {
        obj["Cert"] = json!(cert.replace("\\n", "\n"))
    }
    if read("mux") == Some("1") {
        obj["MuxEnabled"] = json!(true)
    }
    let mut proto = json!({});
    let mut transport = json!({});
    for (name, key) in [
        ("AlterId", "aid"),
        (
            if p.kind == 1 {
                "VmessSecurity"
            } else {
                "SsMethod"
            },
            "method",
        ),
        ("Flow", "flow"),
        ("VlessEncryption", "encryption"),
        ("CongestionControl", "congestion_control"),
        ("HttpHeaders", "httpHeaders"),
        ("WgPublicKey", "publickey"),
        ("WgPresharedKey", "presharedkey"),
        ("WgInterfaceAddress", "address"),
        ("WgReserved", "reserved"),
        ("WgDns", "dns"),
        ("SalamanderPass", "obfs-password"),
        ("GeckoMinPacketSize", "minPacketSize"),
        ("GeckoMaxPacketSize", "maxPacketSize"),
        ("Ports", "mport"),
        ("HopInterval", "hop"),
        ("Hy2RealmUrl", "realm"),
        ("MasquePath", "masquePath"),
        ("WarpAddress", "warpAddress"),
        ("WarpPublicKey", "warpPublicKey"),
        ("WarpPrivateKey", "warpPrivateKey"),
    ] {
        if let Some(s) = read(key) {
            proto[name] = json!(s)
        }
    }
    if let Some(s) = read("masqueHeaders") {
        let h = serde_json::from_str::<Value>(s).map_err(|_| "MASQUE 標頭無效")?;
        let rows = h
            .as_object()
            .ok_or("無效 MASQUE 標頭")?
            .iter()
            .map(|(k, v)| format!("{k}: {}", v.as_str().unwrap_or_default()))
            .collect::<Vec<_>>();
        proto["MasqueHeaders"] = json!(rows.join("\n"));
    }
    for (name, key) in [("NaiveQuic", "quic"), ("Uot", "uot")] {
        if read(key) == Some("1") {
            proto[name] = json!(true)
        }
    }
    for (name, key) in [
        ("UpMbps", "up"),
        ("DownMbps", "down"),
        ("InsecureConcurrency", "insecure-concurrency"),
    ] {
        if let Some(s) = read(key) {
            proto[name] = json!(s.parse::<i32>().map_err(|_| "數字超出原版範圍")?)
        }
    }
    if let Some(mtu) = read("mtu") {
        let n = mtu.parse::<u16>().map_err(|_| "無效 MTU")?;
        if p.kind == 9 {
            proto["WgMtu"] = json!(n)
        } else {
            transport["KcpMtu"] = json!(n)
        }
    }
    for (name, key) in [
        ("Host", "host"),
        ("Path", "path"),
        ("GrpcAuthority", "authority"),
        ("GrpcServiceName", "serviceName"),
        (
            if p.network == "grpc" {
                "GrpcMode"
            } else {
                "XhttpMode"
            },
            "mode",
        ),
        ("XhttpExtra", "extra"),
        ("KcpSeed", "seed"),
        (
            if p.network == "kcp" {
                "KcpHeaderType"
            } else {
                "RawHeaderType"
            },
            "headerType",
        ),
        ("XdriveService", "driveService"),
        ("XdriveRemoteFolder", "driveFolder"),
        ("XdriveSecrets", "driveSecrets"),
        ("XdriveS3Endpoint", "endpoint"),
        ("XdriveS3Bucket", "bucket"),
        ("XdriveS3Region", "region"),
        ("XdriveExtra", "driveExtra"),
    ] {
        if let Some(s) = read(key) {
            transport[name] = json!(s)
        }
    }
    if let Some(path) = read("pathStyle") {
        transport["XdriveS3PathStyle"] = json!(path == "1")
    }
    if proto != json!({}) {
        obj["ProtoExtraObj"] = proto
    }
    if transport != json!({}) {
        obj["TransportExtraObj"] = transport
    }
    Ok(encode(p, obj))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn payload(line: &str) -> Value {
        let data = URL_SAFE_NO_PAD
            .decode(line.rsplit('/').next().unwrap())
            .unwrap();
        serde_json::from_slice(&data).unwrap()
    }
    #[test]
    fn version_four_payload() {
        let mut rows = super::super::samples();
        for (p, _) in super::super::advanced_samples() {
            rows.push(p)
        }
        for p in &rows {
            let obj = payload(&inner_uri(p).unwrap());
            assert_eq!(obj["ConfigVersion"], 4);
            assert_eq!(obj["ConfigType"], p.kind);
            assert_eq!(obj["Password"], p.password);
            assert!(obj.get("Subid").is_none());
            assert!(obj.get("IsSub").is_none());
            assert!(obj.get("snapshot").is_none());
            if p.network == "kcp" {
                assert!(obj["TransportExtraObj"]["KcpMtu"].is_number())
            }
            if p.kind == 9 {
                assert_eq!(obj["ProtoExtraObj"]["WgPublicKey"], p.extra["publickey"])
            }
        }
        assert!(inner_uri(&Profile::demo(2)).is_err());
        let chain = crate::groups::create("chain", 102, "chain", &rows[..2]).unwrap();
        let links = inner_uri(&chain).unwrap();
        let values = links.lines().map(payload).collect::<Vec<_>>();
        assert_eq!(values.len(), 3);
        assert_eq!(
            values[2]["ProtoExtraObj"]["ChildItems"],
            format!(
                "{},{}",
                values[0]["IndexId"].as_str().unwrap(),
                values[1]["IndexId"].as_str().unwrap()
            )
        );
    }
}

fn get_object(value: &Value) -> Option<String> {
    if value.is_null() {
        Some(String::new())
    } else {
        value.as_object().map(|_| value.to_string())
    }
}
fn entry(obj: &Value, kind: i64) -> Option<Profile> {
    let text = |k: &str| obj[k].as_str().unwrap_or_default();
    if !matches!(kind, 1 | 3..=14)
        || !matches!(text("AllowInsecure"), "" | "false" | "0")
        || !matches!(
            &obj["AllowInsecure"],
            Value::Null | Value::Bool(false) | Value::String(_)
        )
    {
        return None;
    }
    // Remote links must never import executable paths, trust flags or file-based settings.
    if [
        "ProtoExtra",
        "TransportExtra",
        "Finalmask",
        "Cert",
        "Extra",
        "Path",
        "RequestHost",
    ]
    .iter()
    .any(|key| !obj[*key].is_null() && obj[*key] != "")
        || !matches!(text("HeaderType"), "" | "none")
        || text("Network") == "xdrive"
        || !obj["TransportExtraObj"]["XhttpExtra"].is_null()
    {
        return None;
    }
    let mut p = Profile::demo(kind);
    p.name = text("Remarks").to_owned();
    if kind == 13 {
        let body = &obj["CustomOutboundObj"];
        if !body.is_object() {
            return None;
        }
        p.advanced = true;
        p.host = "待確認出站".into();
        p.port = 0;
        p.extra = json!({"trusted":false,"engine":if obj["CoreType"]==24{"sing-box"}else{"Xray"},"endpoint":obj["ProtoExtraObj"]["IsSingboxEndpoint"]==true,"path":"","snapshot":body});
        return Some(p);
    }
    for key in [
        "Address",
        "Username",
        "Password",
        "Network",
        "StreamSecurity",
        "Sni",
        "Alpn",
        "Fingerprint",
        "PublicKey",
        "ShortId",
        "CertSha",
        "EchConfigList",
        "VerifyPeerCertByName",
        "SpiderX",
        "Mldsa65Verify",
    ] {
        if !obj[key].is_null() && !obj[key].is_string() {
            return None;
        }
    }
    p.host = text("Address").trim_matches(['[', ']']).to_owned();
    p.port = obj["Port"].as_i64()?;
    if p.name.is_empty() {
        p.name = p.host.clone()
    }
    p.network = text("Network").into();
    p.security = text("StreamSecurity").into();
    p.user = text("Username").into();
    p.password = text("Password").into();
    p.sni = text("Sni").into();
    if kind == 4 {
        if !obj["ProtoExtraObj"].is_null() || !obj["TransportExtraObj"].is_null() {
            return None;
        }
        crate::Engine::Xray.outbound(&p).ok()?;
        return Some(p);
    }
    if !super::database::upgrade(
        &mut p,
        &get_object(&obj["ProtoExtraObj"])?,
        &get_object(&obj["TransportExtraObj"])?,
        text("Flow"),
        text("PublicKey"),
        text("ShortId"),
        text("Fingerprint"),
    ) {
        return None;
    }
    for (column, key) in [
        ("Alpn", "alpn"),
        ("SpiderX", "spx"),
        ("Mldsa65Verify", "pqv"),
        ("CertSha", "pin"),
        ("EchConfigList", "ech"),
        ("VerifyPeerCertByName", "verify"),
    ] {
        if !text(column).is_empty() {
            p.extra[key] = json!(text(column))
        }
    }
    if obj["MuxEnabled"] == true {
        if !matches!(kind, 1 | 3 | 5 | 6) {
            return None;
        }
        p.extra["mux"] = json!("1")
    }
    if matches!(kind, 1 | 3 | 5 | 6 | 7 | 9 | 10) && !super::xray_only(&p) {
        if obj["CoreType"] == 2 {
            p.extra["engine"] = json!("Xray")
        }
        if obj["CoreType"] == 24 {
            p.extra["engine"] = json!("sing-box")
        }
    }
    super::supported(&p).then_some(p)
}
pub(super) fn parse(text: &str) -> Result<Vec<Profile>> {
    let mut rows = vec![];
    let mut pending = vec![];
    let mut ids = std::collections::HashMap::new();
    for (index, line) in text
        .lines()
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.len() <= 65536)
        .enumerate()
    {
        if index == super::MAX_PROFILES {
            return Err(super::TOO_MANY);
        }
        if !line
            .get(..9)
            .is_some_and(|s| s.eq_ignore_ascii_case("v2rayn://"))
        {
            if let Some(p) = super::link(line).filter(super::supported) {
                rows.push(p)
            }
            continue;
        }
        let Some((name, data)) = line[9..].split_once('/') else {
            continue;
        };
        let Some(obj) =
            super::decode64(data).and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        else {
            continue;
        };
        let Some(kind) = obj["ConfigType"].as_i64() else {
            continue;
        };
        if obj["ConfigVersion"] != 4
            || !name.eq_ignore_ascii_case(&Profile::demo(kind).protocol())
            || (!obj["CoreType"].is_null() && obj["CoreType"] != 2 && obj["CoreType"] != 24)
        {
            continue;
        }
        if matches!(kind, 101 | 102) {
            pending.push(obj);
            continue;
        }
        let Some(p) = entry(&obj, kind) else { continue };
        if let Some(id) = obj["IndexId"].as_str().filter(|s| !s.is_empty()) {
            ids.entry(id.to_owned())
                .and_modify(|v| *v = None)
                .or_insert(Some((rows.len(), line.len())));
        }
        rows.push(p)
    }
    // References are valid within this paste only. Bound expansion when many groups repeat a member.
    let mut budget = 8 * 1024 * 1024usize;
    for obj in pending {
        let extra = &obj["ProtoExtraObj"];
        let Some(children) = extra["ChildItems"].as_str() else {
            continue;
        };
        let ids_in_group = children.split(',').map(str::trim).collect::<Vec<_>>();
        if !(2..=128).contains(&ids_in_group.len()) {
            continue;
        }
        let Some(indices) = ids_in_group
            .iter()
            .map(|id| ids.get(*id).copied().flatten())
            .collect::<Option<Vec<_>>>()
        else {
            continue;
        };
        let cost = indices.iter().map(|(_, size)| *size).sum::<usize>();
        if cost > budget {
            continue;
        }
        budget -= cost;
        let members = indices
            .iter()
            .map(|(i, _)| rows[*i].clone())
            .collect::<Vec<_>>();
        let kind = obj["ConfigType"].as_i64().unwrap();
        let sing = obj["CoreType"] == 24;
        let mode = if kind == 102 {
            "chain"
        } else if sing {
            "urltest"
        } else {
            match extra["MultipleLoad"].as_u64().unwrap_or(0) {
                0 => "leastPing",
                1 => "fallback",
                2 => "random",
                3 => "roundRobin",
                4 => "leastLoad",
                _ => continue,
            }
        };
        if let Ok(mut group) = crate::groups::create(
            obj["Remarks"].as_str().unwrap_or("群組"),
            kind,
            mode,
            &members,
        ) {
            group.extra["engine"] = json!(if sing { "sing-box" } else { "Xray" });
            rows.push(group)
        }
    }
    Ok(rows)
}

#[test]
fn paste_inner_links() {
    let p = super::samples();
    for row in &p {
        let q = super::parse(&inner_uri(row).unwrap()).pop().unwrap();
        assert_eq!(super::outbound(row, true), super::outbound(&q, true));
    }
    let group = crate::groups::create("test", 102, "chain", &p[..2]).unwrap();
    let links = inner_uri(&group).unwrap();
    let back = super::parse(&links);
    assert_eq!(back.len(), 3);
    assert_eq!(crate::groups::members(&back[2]).unwrap().len(), 2);
    assert!(super::parse(links.lines().last().unwrap()).is_empty());
    let mut obj = json!({"ConfigVersion":4,"ConfigType":13,"CustomOutboundObj":{"protocol":"freedom"},"trusted":true,"Subid":"remote","Address":"file:///invalid"});
    let raw = encode(&Profile::demo(13), obj.clone());
    let untrusted = super::parse(&raw).pop().unwrap();
    assert!(untrusted.advanced);
    assert!(crate::Engine::Xray.outbound(&untrusted).is_err());
    assert_eq!(untrusted.group, 0);
    obj["ConfigVersion"] = json!(3);
    assert!(super::parse(&encode(&Profile::demo(13), obj)).is_empty())
}
