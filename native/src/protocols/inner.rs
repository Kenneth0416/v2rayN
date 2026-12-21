//! Version 4 v2rayN internal URI. Never export vault paths, subscription identifiers or local group IDs.
use super::{Engine, Profile, URL_SAFE_NO_PAD, Value, json};
type Result<T> = std::result::Result<T, &'static str>;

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
        links.push(encode(p,json!({"IndexId":uuid::Uuid::new_v4().simple().to_string(),"ConfigType":p.kind,"ConfigVersion":4,"Remarks":p.name,"ProtoExtraObj":extra})));
    } else {
        links.push(one(p, &uuid::Uuid::new_v4().simple().to_string())?)
    }
    Ok(links.join("\n"))
}
fn encode(p: &Profile, v: Value) -> String {
    format!(
        "v2rayn://{}/{}",
        p.protocol().to_ascii_lowercase(),
        URL_SAFE_NO_PAD.encode(v.to_string())
    )
}
fn one(p: &Profile, id: &str) -> Result<String> {
    if p.advanced || !matches!(p.kind, 1 | 3..=14) {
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
    if super::xray_only(p) {
        obj["CoreType"] = json!(2)
    } else if super::sing_only(p.kind) {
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
