//! Optional network policy. Domain rules apply to names visible to the core.
//! DNS config affects core lookups, not the system resolver. Explicit TUN
//! requires a DNS IP and privileges. Never enable it during startup probes.
use serde_json::{Value, json};
use std::net::IpAddr;
type Result<T> = std::result::Result<T, &'static str>;

pub fn sample() -> Value {
    json!({"dns":"1.1.1.1","direct":["example.org"],"block":["ads.example.org"],"tun":false,"http_port":17809})
}

fn domains(list: Option<&Value>) -> Result<Vec<String>> {
    let Some(list) = list else { return Ok(vec![]) };
    let list = list.as_array().ok_or("網域規則須為陣列")?;
    if list.len() > 4096 {
        return Err("網域規則過多");
    }
    list.iter()
        .map(|v| {
            let s = v.as_str().ok_or("網域須為字串")?;
            if s.len() > 253
                || s.parse::<IpAddr>().is_ok()
                || !s.split('.').all(|label| {
                    (1..=63).contains(&label.len())
                        && !label.starts_with('-')
                        && !label.ends_with('-')
                        && label
                            .bytes()
                            .all(|c| c.is_ascii_alphanumeric() || c == b'-')
                })
            {
                return Err("請使用有效 ASCII 網域，國際網域請轉為 Punycode");
            }
            Ok(s.to_ascii_lowercase())
        })
        .collect()
}

pub fn apply(cfg: &mut Value, xray: bool, options: &Value) -> Result<()> {
    if options.is_null() {
        return Ok(());
    }
    let obj = options.as_object().ok_or("網路設定須為 JSON 物件")?;
    if obj.is_empty() {
        return Ok(());
    }
    if obj
        .keys()
        .any(|k| !matches!(k.as_str(), "dns" | "direct" | "block" | "tun" | "http_port"))
    {
        return Err("無法辨識的網路設定欄位");
    }
    let dns = obj
        .get("dns")
        .map(|v| {
            v.as_str()
                .and_then(|s| s.parse::<IpAddr>().ok())
                .filter(|ip| !ip.is_unspecified() && !ip.is_multicast())
                .ok_or("DNS 必須為有效 IP")
        })
        .transpose()?;
    let tun = match obj.get("tun") {
        Some(Value::Bool(b)) => *b,
        None => false,
        _ => return Err("tun 須為布林值"),
    };
    if tun && (xray || dns.is_none()) {
        return Err("TUN 僅支援 sing-box 且需指定 DNS");
    }
    let block = domains(obj.get("block"))?;
    let direct = domains(obj.get("direct"))?;
    let mut next = cfg.clone();
    let inbound = next["inbounds"].as_array_mut().ok_or("缺少入站設定")?;
    if let Some(port) = obj.get("http_port") {
        let port = port
            .as_u64()
            .filter(|n| (1..=65535).contains(n))
            .ok_or("HTTP 連接埠無效")?;
        if inbound
            .iter()
            .any(|i| i["port"] == port || i["listen_port"] == port)
        {
            return Err("HTTP 連接埠與既有入站衝突");
        }
        inbound.push(if xray {
            json!({"protocol":"http","listen":"127.0.0.1","port":port})
        } else {
            json!({"type":"http","listen":"127.0.0.1","listen_port":port})
        });
    }
    if tun {
        inbound.push(json!({"type":"tun","address":["172.19.0.1/30","fdfe:dcba:9876::1/126"],"auto_route":true,"strict_route":true}));
    }
    if dns.is_some() || tun || !block.is_empty() || !direct.is_empty() {
        if ["dns", "routing", "route"]
            .iter()
            .any(|k| next.get(*k).is_some())
            || !matches!(next["outbounds"].as_array(),Some(a) if a.len()==1 && a[0].is_object())
        {
            return Err("只支援無既有規則的單節點設定");
        }
        next["outbounds"][0]["tag"] = json!("proxy");
        let mut rules = Vec::new();
        if xray {
            if let Some(ip) = dns {
                next["dns"] = json!({"servers":[ip]});
                next["outbounds"][0]["streamSettings"]["sockopt"]["domainStrategy"] =
                    json!("UseIP");
            }
            for (tag, items) in [("block", block), ("direct", direct)] {
                if items.is_empty() {
                    continue;
                }
                let patterns: Vec<_> = items.iter().map(|s| format!("domain:{s}")).collect();
                rules.push(json!({"type":"field","domain":patterns,"outboundTag":tag}));
                let mut out = if tag == "block" {
                    json!({"protocol":"blackhole","tag":tag})
                } else {
                    json!({"protocol":"freedom","tag":tag})
                };
                if tag == "direct" && dns.is_some() {
                    out["streamSettings"] = json!({"sockopt":{"domainStrategy":"UseIP"}})
                }
                next["outbounds"].as_array_mut().unwrap().push(out);
            }
            if !rules.is_empty() {
                next["routing"] = json!({"rules":rules});
            }
        } else {
            let mut route = json!({"final":"proxy"});
            if let Some(ip) = dns {
                next["dns"] = json!({"servers":[{"type":"udp","tag":"custom","server":ip}]});
                route["default_domain_resolver"] = json!("custom");
            }
            if tun {
                route["auto_detect_interface"] = json!(true);
                rules.push(json!({"port":53,"action":"hijack-dns"}));
                rules.push(json!({"action":"sniff"}));
            }
            if !block.is_empty() {
                rules.push(json!({"domain_suffix":block,"action":"reject"}));
            }
            if !direct.is_empty() {
                rules.push(json!({"domain_suffix":direct,"action":"route","outbound":"direct"}));
                next["outbounds"]
                    .as_array_mut()
                    .unwrap()
                    .push(json!({"type":"direct","tag":"direct"}));
            }
            route["rules"] = json!(rules);
            next["route"] = route;
        }
    }
    *cfg = next;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn cfg() -> Value {
        json!({"inbounds":[{"port":17808}],"outbounds":[{"tag":"old"}]})
    }
    #[test]
    fn network_default_is_inert_and_errors_atomic() {
        let mut c = cfg();
        for opts in [Value::Null, json!({}), json!({"tun":false})] {
            apply(&mut c, false, &opts).unwrap();
            assert_eq!(c, cfg());
        }
        for opts in [
            json!({"tun":true}),
            json!({"dns":"invalid"}),
            json!({"block":["*.invalid"]}),
            json!({"direct":["bad:host"]}),
            json!({"http_port":17808}),
            json!({"tun":"yes"}),
            json!({"typo":true}),
        ] {
            assert!(apply(&mut c, false, &opts).is_err());
            assert_eq!(c, cfg());
        }
    }
    #[test]
    fn network_block_before_direct() {
        for xray in [true, false] {
            let mut c = cfg();
            apply(&mut c, xray, &sample()).unwrap();
            assert_eq!(c["inbounds"][1]["listen"], "127.0.0.1");
            if xray {
                assert_eq!(c["routing"]["rules"][0]["outboundTag"], "block")
            } else {
                assert_eq!(c["route"]["rules"][0]["action"], "reject")
            }
        }
    }
    #[test]
    fn network_tun_explicit() {
        let mut o = sample();
        o["tun"] = json!(true);
        let mut c = cfg();
        assert!(apply(&mut c, true, &o).is_err());
        apply(&mut c, false, &o).unwrap();
        assert_eq!(c["inbounds"][2]["type"], "tun");
        assert_eq!(c["route"]["auto_detect_interface"], true);
    }
}
