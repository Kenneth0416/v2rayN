use super::*;
pub(super) fn normalize(p: &mut Profile) -> Result<(), &'static str> {
    let fields: &[&str] = match p.kind {
        9 => &[
            "publickey",
            "presharedkey",
            "address",
            "reserved",
            "dns",
            "mtu",
        ],
        7 => &[
            "obfs-password",
            "realm",
            "minPacketSize",
            "maxPacketSize",
            "hop",
            "mport",
            "up",
            "down",
        ],
        _ => return Ok(()),
    };
    if p.kind == 9 {
        p.password = p.password.trim().to_owned()
    }
    for &k in fields {
        let Some(s) = p.extra[k].as_str() else {
            continue;
        };
        let mut value = s.trim().to_owned();
        if matches!(k, "address" | "reserved" | "dns" | "mport") {
            value = value
                .split([',', '，', '\n'])
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(",");
        }
        if matches!(k, "minPacketSize" | "maxPacketSize") && value == "0" {
            value.clear()
        }
        if k == "mtu" && (value.is_empty() || value.parse::<u16>().is_ok_and(|n| n < 576)) {
            value = "1280".into()
        }
        p.extra[k] = json!(value);
    }
    if p.kind == 7 {
        let has = |key: &str| p.extra[key].as_str().is_some_and(|v| !v.is_empty());
        if has("minPacketSize") || has("maxPacketSize") {
            if !has("obfs-password") {
                return Err("Gecko 需要混淆密碼");
            }
            if !has("minPacketSize") {
                p.extra["minPacketSize"] = json!("512")
            }
            if p.extra["maxPacketSize"].as_str().is_none_or(str::is_empty) {
                p.extra["maxPacketSize"] = json!("1200")
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::{Engine as _, engine::general_purpose::STANDARD};
    fn draft(kind: i64) -> Editor {
        let mut ed = Editor::new(None);
        ed.kind(kind);
        ed.node.host = "example.invalid".into();
        ed.port = "443".into();
        ed
    }
    #[test]
    #[ignore = "requires installed cores via V2RAYN_TEST_CORES"]
    fn edited_tunnels_validate() {
        let mut wg = draft(9);
        wg.node.password = STANDARD.encode([1; 32]);
        wg.node.extra["publickey"] = json!(STANDARD.encode([2; 32]));
        let mut hy = draft(7);
        hy.node.password = "demo".into();
        hy.node.extra = json!({"obfs-password":"example","minPacketSize":"64","maxPacketSize":"128","mport":"3000-3100,3200","hop":"8-12","up":"11","down":"22"});
        for p in [wg.profile().unwrap(), hy.profile().unwrap()] {
            for e in [Engine::Xray, Engine::Sing] {
                let cfg = e.configured(&p, 17808, &Value::Null).unwrap();
                e.validate(&cfg).unwrap();
            }
        }
    }
    #[test]
    fn wireguard_defaults_and_peer_fields() {
        let mut ed = draft(9);
        assert_eq!(ed.value(Mtu), "1280");
        ed.node.password = STANDARD.encode([1; 32]);
        ed.node.extra["publickey"] = json!(STANDARD.encode([2; 32]));
        let p = ed.profile().unwrap();
        let xr = crate::protocols::outbound(&p, true).unwrap();
        let sb = crate::protocols::outbound(&p, false).unwrap();
        assert_eq!(xr["settings"]["address"], json!(["172.16.0.2/32"]));
        assert_eq!(sb["address"], xr["settings"]["address"]);
        assert_eq!(sb["mtu"], 1280);
        let psk = STANDARD.encode([3; 32]);
        for (field, value) in [
            (Psk, psk.as_str()),
            (Reserved, " 1， 2, 3 "),
            (Addresses, "10.0.0.2/32，fd00::1/128"),
            (Mtu, " 1408 "),
        ] {
            ed.focus_on(field);
            ed.edit("", value);
        }
        let p = ed.profile().unwrap();
        let xr = crate::protocols::outbound(&p, true).unwrap();
        let sb = crate::protocols::outbound(&p, false).unwrap();
        assert_eq!(xr["settings"]["reserved"], json!([1, 2, 3]));
        assert_eq!(sb["peers"][0]["reserved"], xr["settings"]["reserved"]);
        assert_eq!(sb["address"], json!(["10.0.0.2/32", "fd00::1/128"]));
        assert_eq!(sb["mtu"], 1408);
        assert_eq!(sb["peers"][0]["pre_shared_key"], psk);
        assert_eq!(xr["settings"]["peers"][0]["preSharedKey"], psk);
        ed.focus_on(Dns);
        ed.edit("", "192.0.2.1，2001:db8::1");
        let p = ed.profile().unwrap();
        assert_eq!(
            crate::protocols::outbound(&p, true).unwrap()["settings"]["remoteDNS"],
            json!(["192.0.2.1", "2001:db8::1"])
        );
        assert!(crate::protocols::outbound(&p, false).is_err());
    }
    #[test]
    fn hysteria_fields_reach_both_cores() {
        let mut ed = draft(7);
        for (field, value) in [
            (Secret, "demo"),
            (Obfs, "example"),
            (GeckoMin, "64"),
            (GeckoMax, "128"),
            (Ports, "3000-3100， 3200"),
            (Hop, " 8-12 "),
            (Up, "11"),
            (Down, "22"),
        ] {
            ed.focus_on(field);
            ed.edit("", value)
        }
        let p = ed.profile().unwrap();
        let xr = crate::protocols::outbound(&p, true).unwrap();
        let mask = &xr["streamSettings"]["finalmask"];
        let sb = crate::protocols::outbound(&p, false).unwrap();
        assert_eq!(sb["obfs"]["type"], "gecko");
        assert_eq!(sb["obfs"]["min_packet_size"], 64);
        assert_eq!(sb["obfs"]["max_packet_size"], 128);
        assert_eq!(sb["hop_interval_max"], "12s");
        assert_eq!(sb["server_ports"], json!(["3000:3100", "3200:3200"]));
        assert_eq!(sb["up_mbps"], 11);
        assert_eq!(sb["down_mbps"], 22);
        assert_eq!(mask["udp"][0]["settings"]["packetSize"], "64-128");
        assert_eq!(mask["udp"][1]["settings"]["interval"], "8-12");
        assert_eq!(mask["quicParams"]["brutalDown"], "22mbps");
        ed.node.extra["minPacketSize"] = json!("0");
        ed.node.extra["maxPacketSize"] = json!("0");
        assert_eq!(ed.profile().unwrap().extra["obfs"], "salamander");
        ed.node.extra["maxPacketSize"] = json!("1024");
        assert_eq!(ed.profile().unwrap().extra["minPacketSize"], "512");
    }
}
