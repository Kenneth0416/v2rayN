use super::{Profile, Value, json};

/// Only migrate fields whose semantics are known on both pinned cores.
/// Nonempty, unknown keys fail closed so new upstream options remain visible
/// in the list without being silently discarded during connection.
pub fn upgrade(
    p: &mut Profile,
    proto: &str,
    transport: &str,
    flow: &str,
    public_key: &str,
    short_id: &str,
    fingerprint: &str,
) -> bool {
    if !matches!(p.kind, 1 | 3 | 5 | 6 | 7 | 8 | 9 | 10 | 11 | 12 | 14)
        || p.advanced
        || !p.extra.is_null()
        || (!matches!(p.kind, 8 | 10 | 12 | 14) && !p.user.is_empty())
    {
        return false;
    }
    let mut args = json!({"flow":flow,"pbk":public_key,"sid":short_id,"fp":fingerprint});
    for (is_transport, s) in [(false, proto), (true, transport)] {
        if matches!(s.trim(), "" | "null") {
            continue;
        }
        let Ok(Value::Object(fields)) = serde_json::from_str::<Value>(s) else {
            return false;
        };
        for (k, val) in fields {
            if val.is_null() || val == "" {
                continue;
            }
            let target = match (is_transport, p.kind, k.to_ascii_lowercase().as_str()) {
                (false, 1, "alterid") => "aid",
                (false, 10, "httpheaders") => "httpHeaders",
                (false, 1, "vmesssecurity") | (false, 3, "ssmethod") => "method",
                (false, 7, "salamanderpass") => {
                    args["obfs"] = json!("salamander");
                    "obfs-password"
                }
                (false, 9, "wgpublickey") => "publickey",
                (false, 9, "wgpresharedkey") => "presharedkey",
                (false, 9, "wginterfaceaddress") => "address",
                (false, 9, "wgreserved") => "reserved",
                (false, 9, "wgmtu") => "mtu",
                (false, 9, "wgdns") => "dns",
                (false, 7, "hy2realmurl") => "realm",
                (false, 7, "ports") => "mport",
                (false, 7, "hopinterval") => "hop",
                (false, 7, "upmbps" | "downmbps") if val == -1 => continue,
                (false, 7, "upmbps") => "up",
                (false, 7, "downmbps") => "down",
                (false, 7, "geckominpacketsize") => "minPacketSize",
                (false, 7, "geckomaxpacketsize") => "maxPacketSize",
                (false, 8 | 12, "congestioncontrol") => "congestion_control",
                (false, 5, "flow") => "flow",
                (false, 5, "vlessencryption") if val == "none" => continue,
                (false, 5, "vlessencryption") => "encryption",
                (true, _, "xhttpextra") if p.network == "xhttp" => "extra",
                (true, 5, key) if p.network == "xdrive" => match key {
                    "xdriveservice" => "driveService",
                    "xdriveremotefolder" => "driveFolder",
                    "xdrivesecrets" => "driveSecrets",
                    "xdrives3endpoint" => "endpoint",
                    "xdrives3bucket" => "bucket",
                    "xdrives3region" => "region",
                    "xdrives3pathstyle" if val.is_boolean() => {
                        args["pathStyle"] = json!(if val == true { "1" } else { "0" });
                        continue;
                    }
                    "xdriveextra" => "driveExtra",
                    _ => return false,
                },
                (false, 3 | 12, "uot") if val == false => continue,
                (false, 3 | 12, "uot") if val == true => {
                    args["uot"] = json!("1");
                    continue;
                }
                (false, 12, "naivequic") if val == false => continue,
                (false, 12, "naivequic") if val == true => {
                    args["quic"] = json!("1");
                    continue;
                }
                (false, 12, "insecureconcurrency") => "insecure-concurrency",
                (false, 14, "masquepath") => "masquePath",
                (false, 14, "masqueheaders") => "masqueHeaders",
                (false, 14, "warpprivatekey") => "warpPrivateKey",
                (false, 14, "warppublickey") => "warpPublicKey",
                (false, 14, "warpaddress") => "warpAddress",
                (true, _, "rawheadertype") if val == "none" => continue,
                (true, _, "grpcauthority") if p.network == "grpc" => "authority",
                (true, _, "grpcservicename") if p.network == "grpc" => "serviceName",
                (true, _, "grpcmode") if p.network == "grpc" => "mode",
                (true, _, "xhttpmode") if p.network == "xhttp" => "mode",
                (true, _, "kcpseed") if p.network == "kcp" => "seed",
                (true, _, "kcpheadertype") if p.network == "kcp" => "headerType",
                (true, _, "rawheadertype") if matches!(p.network.as_str(), "" | "tcp" | "raw") => {
                    "headerType"
                }
                (true, _, "kcpmtu") if p.network == "kcp" && val.is_u64() => {
                    args["mtu"] = json!(val.to_string());
                    continue;
                }
                (true, _, "host")
                    if matches!(
                        p.network.as_str(),
                        "ws" | "xhttp" | "httpupgrade" | "" | "tcp" | "raw"
                    ) =>
                {
                    "host"
                }
                (true, _, "path")
                    if matches!(
                        p.network.as_str(),
                        "ws" | "xhttp" | "httpupgrade" | "" | "tcp" | "raw"
                    ) =>
                {
                    "path"
                }
                _ => return false,
            };
            let val = if val.is_u64()
                && matches!(
                    target,
                    "aid"
                        | "insecure-concurrency"
                        | "mtu"
                        | "hop"
                        | "up"
                        | "down"
                        | "minPacketSize"
                        | "maxPacketSize"
                ) {
                json!(val.to_string())
            } else {
                val
            };
            if !val.is_string()
                || (!args[target].is_null() && args[target] != "" && args[target] != val)
            {
                return false;
            }
            if target == "masqueHeaders" {
                let Ok(converted) = super::header_json(val.as_str().unwrap_or_default()) else {
                    return false;
                };
                args[target] = json!(converted);
            } else {
                args[target] = val;
            }
        }
    }
    if args["minPacketSize"].is_string() || args["maxPacketSize"].is_string() {
        args["obfs"] = json!("gecko");
    }
    if p.network == "xdrive" {
        args["mux"] = json!("1")
    }
    let mut candidate = p.clone();
    candidate.extra = args;
    if !super::supported(&candidate) {
        return false;
    }
    p.extra = candidate.extra;
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn modern_sqlite_columns() {
        let mut vm = Profile::demo(1);
        vm.password = Profile::demo(5).password;
        vm.network = "ws".into();
        vm.security = "tls".into();
        assert!(upgrade(
            &mut vm,
            r#"{"VmessSecurity":"auto","AlterId":"0"}"#,
            r#"{"path":"/ws","host":"example.invalid","XhttpExtra":null}"#,
            "",
            "",
            "",
            "chrome"
        ));
        assert_eq!(vm.extra["path"], "/ws");
        let mut ss = Profile::demo(3);
        ss.password = "test".to_owned();
        assert!(upgrade(
            &mut ss,
            r#"{"ssMethod":"aes-256-gcm","uot":false}"#,
            "{}",
            "",
            "",
            "",
            ""
        ));
        assert_eq!(ss.extra["method"], "aes-256-gcm");
    }
    #[test]
    fn ambiguous_or_new_settings_are_preserved() {
        let mut p = Profile::demo(5);
        for input in [
            r#"{"flow":"unexpected"}"#,
            r#"{"VlessEncryption":"new"}"#,
            r#"{"Unknown":true}"#,
            "{",
        ] {
            assert!(!upgrade(&mut p, input, "", "xtls-rprx-vision", "", "", ""));
            assert!(p.extra.is_null());
        }
        assert!(upgrade(
            &mut p,
            r#"{"VlessEncryption":"none","Flow":"xtls-rprx-vision"}"#,
            "",
            "",
            "",
            "",
            ""
        ));
        assert_eq!(p.extra["flow"], "xtls-rprx-vision");
    }
}

#[test]
fn singbox_sqlite_fields() {
    for (kind, proto) in [
        (7, r#"{"SalamanderPass":"test"}"#),
        (8, r#"{"CongestionControl":"bbr"}"#),
        (11, "{}"),
    ] {
        let mut p = Profile::demo(kind);
        p.password = "test".to_string();
        if kind == 8 {
            p.user = Profile::demo(5).password;
        }
        assert!(upgrade(&mut p, proto, "", "", "", "", ""));
        assert!(super::outbound(&p, false).is_ok());
        assert_eq!(super::outbound(&p, true).is_ok(), kind == 7);
    }
}

#[test]
fn advanced_protocol_sqlite_fields() {
    for (kind, proto, key) in [
        (
            12,
            r#"{"NaiveQuic":true,"CongestionControl":"bbr","InsecureConcurrency":2,"Uot":true}"#,
            "quic",
        ),
        (
            14,
            r#"{"MasqueHeaders":"X-Test: value\nHost: localhost","MasquePath":"/connect"}"#,
            "masqueHeaders",
        ),
        (3, r#"{"SsMethod":"aes-256-gcm","Uot":true}"#, "uot"),
        (
            7,
            r#"{"Ports":"5000-5500","HopInterval":10,"SalamanderPass":"test","GeckoMinPacketSize":"512","GeckoMaxPacketSize":"1200","UpMbps":1,"DownMbps":2}"#,
            "mport",
        ),
    ] {
        let mut p = Profile::demo(kind);
        p.password = "test".into();
        if matches!(kind, 12 | 14) {
            p.user = "guest".into();
            p.security = "tls".into();
        }
        assert!(upgrade(&mut p, proto, "", "", "", "", ""), "kind {kind}");
        assert!(p.extra[key].is_string());
    }
}
