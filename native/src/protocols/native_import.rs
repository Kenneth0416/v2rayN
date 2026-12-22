//! Import structured subscriptions without interpreting custom core configs or shell directives.
use super::{Profile, Value, json, supported};
use std::collections::HashMap;

pub(super) fn parse(input: &str) -> Option<Vec<Profile>> {
    if input
        .lines()
        .next()?
        .trim()
        .eq_ignore_ascii_case("[Interface]")
        || input.starts_with(['#', ';'])
            && input
                .lines()
                .any(|l| l.trim().eq_ignore_ascii_case("[Interface]"))
    {
        return Some(wireguard(input));
    }
    if !input.starts_with(['{', '[']) {
        return None;
    }
    let data: Value = serde_json::from_str(input).ok()?;
    let rows = data.as_array().or_else(|| data["servers"].as_array())?;
    Some(
        rows.iter()
            .filter_map(shadowsocks)
            .filter(supported)
            .take(super::MAX_PROFILES + 1)
            .collect(),
    )
}

fn shadowsocks(v: &Value) -> Option<Profile> {
    // No SIP003 plugin support. Do not silently connect without it.
    for key in ["plugin", "plugin_opts", "plugin-opts"] {
        if !v[key].is_null() && v[key] != "" {
            return None;
        }
    }
    let mut p = Profile::demo(3);
    p.host = v["server"]
        .as_str()?
        .trim()
        .trim_matches(['[', ']'])
        .to_owned();
    p.port = v["server_port"]
        .as_i64()
        .or_else(|| v["server_port"].as_str()?.parse().ok())?;
    p.name = v["remarks"].as_str().unwrap_or(&p.host).to_owned();
    p.password = v["password"].as_str()?.to_owned();
    p.extra = json!({"method":v["method"].as_str()?});
    Some(p)
}

type Fields = HashMap<String, String>;
fn peer(interface: &Fields, fields: &Fields, no: usize) -> Option<Profile> {
    let mut p = Profile::demo(9);
    p.name = format!("WireGuard Peer {no}");
    p.password = interface.get("privatekey")?.clone();
    let endpoint = fields.get("endpoint")?;
    if endpoint.contains(['@', '/', '?', '#', '\\']) || endpoint.ends_with(':') {
        return None;
    }
    let url = url::Url::parse(&format!("wg://{endpoint}")).ok()?;
    p.host = url.host_str()?.trim_matches(['[', ']']).to_owned();
    p.port = url.port().unwrap_or(2408).into();
    p.extra = json!({"publickey":fields.get("publickey")?,"address":interface.get("address")?});
    for (key, source) in [
        ("dns", interface),
        ("mtu", interface),
        ("presharedkey", fields),
        ("reserved", fields),
    ] {
        if let Some(v) = source.get(key) {
            p.extra[key] = json!(v)
        }
    }
    supported(&p).then_some(p)
}

fn wireguard(input: &str) -> Vec<Profile> {
    let mut interface = Fields::new();
    let mut fields = Fields::new();
    let mut peers = vec![];
    let mut in_peer = false;
    // Shared interface fields are copied to each peer. Bound expanded input too.
    let mut budget = 8 * 1024 * 1024usize;
    for raw in input.lines().chain(["[Peer]"]) {
        let line = raw.split(['#', ';']).next().unwrap_or_default().trim();
        if line.is_empty() {
            continue;
        }
        if line.eq_ignore_ascii_case("[Interface]") {
            if in_peer || !interface.is_empty() {
                return vec![];
            }
            continue;
        }
        if line.eq_ignore_ascii_case("[Peer]") {
            if in_peer && fields.contains_key("endpoint") {
                let bytes = interface.values().map(String::len).sum::<usize>();
                let Some(remaining) = budget.checked_sub(bytes) else {
                    return vec![];
                };
                budget = remaining;
            }
            if in_peer && let Some(p) = peer(&interface, &fields, peers.len() + 1) {
                peers.push(p);
                if peers.len() > super::MAX_PROFILES {
                    break;
                }
            }
            fields.clear();
            in_peer = true;
            continue;
        }
        if line.starts_with('[') {
            return vec![];
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim().to_ascii_lowercase();
        let value = value.trim();
        if value.is_empty() {
            continue;
        }
        let target = if in_peer { &mut fields } else { &mut interface };
        match key.as_str() {
            "dns" | "address" => {
                let v = target.entry(key).or_default();
                if !v.is_empty() {
                    v.push_str(", ")
                }
                v.push_str(value);
            }
            "privatekey" | "publickey" | "presharedkey" | "endpoint" | "reserved" | "mtu" => {
                target.insert(key, value.to_owned());
            }
            // Like upstream, import peer nodes, never OS routing or lifecycle commands.
            _ => {}
        }
    }
    peers
}

#[cfg(test)]
mod tests {
    use super::super::{Engine, STANDARD_NO_PAD, outbound, parse};
    #[test]
    fn sip008() {
        let list = r#"[{"server":"host.invalid","server_port":443,"method":"aes-256-gcm","password":"a://b","remarks":"測試"},{"server":"unsupported.invalid","server_port":443,"password":"test","method":"aes-256-gcm","plugin":"test"}]"#;
        let envelope = format!(r#"{{"version":1,"servers":{list}}}"#);
        for input in [
            list.to_owned(),
            envelope.clone(),
            STANDARD_NO_PAD.encode(envelope),
        ] {
            let rows = parse(&input);
            assert_eq!(rows.len(), 1);
            let p = &rows[0];
            assert_eq!(p.name, "測試");
            assert_eq!(p.password, "a://b");
            assert!(outbound(p, true).is_ok() && outbound(p, false).is_ok());
        }
    }
    #[test]
    fn wireguard_peers() {
        let key = base64::engine::general_purpose::STANDARD.encode([11; 32]);
        let conf = format!(
            "# test\n[Interface]\nPrivateKey={key}\nAddress=10.0.0.2/32\nAddress=fd00::1/128\nMTU=1400\n[Peer]\nEndpoint=bad.invalid:0\nPublicKey={key}\n[peer]\nPublicKey = {key}\nEndpoint = [2001:db8::1]:51820 ; comment\nReserved = 1, 2, 3\n[Peer]\nPublicKey={key}\nEndpoint=example.invalid\n"
        );
        let nodes = parse(&conf);
        assert_eq!(nodes.len(), 2);
        assert_eq!(nodes[0].host, "2001:db8::1");
        assert_eq!(nodes[0].port, 51820);
        assert_eq!(nodes[1].port, 2408);
        assert_eq!(nodes[0].extra["address"], "10.0.0.2/32, fd00::1/128");
        assert_eq!(nodes[0].extra["reserved"], "1, 2, 3");
        assert_eq!(nodes[1].name, "WireGuard Peer 2");
        assert!(outbound(&nodes[0], true).is_ok() && outbound(&nodes[0], false).is_ok());
        assert!(parse(&conf.replace("PrivateKey", "Unknown")).is_empty());
    }
}
