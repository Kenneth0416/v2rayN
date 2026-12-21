//! Optional network policy. Domain rules apply to names visible to the core.
//! DNS config affects core lookups, not the system resolver. Explicit TUN
//! requires a DNS IP and privileges. Never enable it during startup probes.
use serde_json::{Value, json};
use std::net::IpAddr;
type Result<T> = std::result::Result<T, &'static str>;

pub fn sample() -> Value {
    json!({"dns":"1.1.1.1","direct":["example.org"],"block":["ads.example.org"],"tun":false,"http_port":17809,"rules":[{"domain":["domain:bad.invalid"],"outboundTag":"block"},{"port":"80,443,9000-9010","network":"tcp","outboundTag":"proxy"},{"ip":["127.0.0.1","192.0.2.0/24"],"outboundTag":"direct"}],"final":"block"})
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
    if obj.keys().any(|k| {
        !matches!(
            k.as_str(),
            "rules" | "final" | "dns" | "direct" | "block" | "tun" | "http_port"
        )
    }) {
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
    let custom = obj
        .get("rules")
        .map(|v| v.as_array().ok_or("路由規則須為陣列"))
        .transpose()?;
    let final_tag = match obj.get("final").map(Value::as_str) {
        None | Some(Some("proxy")) => "proxy",
        Some(Some(t @ ("direct" | "block"))) => t,
        _ => return Err("未知預設出口"),
    };
    let mut translated = vec![];
    if let Some(arr) = custom {
        if arr.len() > 4096 {
            return Err("過多路由規則");
        }
        for item in arr {
            if let Some(v) = convert(item, xray)? {
                translated.push(v)
            }
        }
    }
    let uses = |tag: &str| {
        final_tag == tag
            || translated
                .iter()
                .any(|v| v["outboundTag"] == tag || v["outbound"] == tag)
    };
    let needs_direct = uses("direct");
    let needs_block = uses("block");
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
    if !translated.is_empty()
        || final_tag != "proxy"
        || dns.is_some()
        || tun
        || !block.is_empty()
        || !direct.is_empty()
    {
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
            rules.extend(translated);
            for (tag, items) in [("block", block), ("direct", direct)] {
                if items.is_empty()
                    && !(if tag == "block" {
                        needs_block
                    } else {
                        needs_direct
                    })
                {
                    continue;
                }
                if !items.is_empty() {
                    let patterns: Vec<_> = items.iter().map(|s| format!("domain:{s}")).collect();
                    rules.push(json!({"type":"field","domain":patterns,"outboundTag":tag}));
                }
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
            if final_tag != "proxy" {
                rules.push(json!({"type":"field","network":"tcp,udp","outboundTag":final_tag}));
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
            rules.extend(translated);
            if !block.is_empty() {
                rules.push(json!({"domain_suffix":block,"action":"reject"}));
            }
            if !direct.is_empty() {
                rules.push(json!({"domain_suffix":direct,"action":"route","outbound":"direct"}));
            }
            if !direct.is_empty() || needs_direct {
                next["outbounds"]
                    .as_array_mut()
                    .unwrap()
                    .push(json!({"type":"direct","tag":"direct"}));
            }
            if final_tag == "direct" {
                route["final"] = json!("direct")
            } else if final_tag == "block" {
                rules.push(json!({"network":["tcp","udp"],"action":"reject"}))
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

/// Convert one v2rayN RulesItem. Reject any matcher we cannot represent instead
/// of accidentally broadening its scope to all destinations.
pub fn convert(item: &Value, x: bool) -> Result<Option<Value>> {
    let o = item.as_object().ok_or("規則須為物件")?;
    if item["enabled"] == false {
        return Ok(None);
    }
    if !item["enabled"].is_null() && !item["enabled"].is_boolean() {
        return Err("enabled 須為布林值");
    }
    for (k, v) in o {
        if !matches!(
            k.as_str(),
            "remarks"
                | "id"
                | "enabled"
                | "ruleType"
                | "outboundTag"
                | "domain"
                | "ip"
                | "network"
                | "port"
        ) && !v.is_null()
            && v != ""
            && v != &json!([])
        {
            return Err("不支援的規則欄位");
        }
    }
    if !item["ruleType"].is_null() && item["ruleType"] != 1 && item["ruleType"] != 0 {
        return Err("僅支援流量路由規則");
    }
    let tag = item["outboundTag"]
        .as_str()
        .filter(|s| matches!(*s, "direct" | "proxy" | "block"))
        .ok_or("出口無效")?;
    let mut r = json!({});
    for key in ["domain", "ip"] {
        if item[key].is_null() {
            continue;
        }
        let arr = item[key].as_array().ok_or("網域與 IP 須為陣列")?;
        if arr.len() > 4096 {
            return Err("規則過長");
        }
        if arr.is_empty() {
            continue;
        }
        let mut out = Vec::<String>::new();
        let mut target = "";
        for v in arr {
            let val = v.as_str().ok_or("條件須為字串")?;
            if key == "ip" {
                let (s, m) = val.split_once('/').unwrap_or((val, ""));
                let ip = s.parse::<IpAddr>().map_err(|_| "無效 IP")?;
                let size = if ip.is_ipv4() { 32 } else { 128 };
                if val.contains('/') && m.parse::<u8>().ok().is_none_or(|n| n > size) {
                    return Err("無效 CIDR");
                }
                target = if x { "ip" } else { "ip_cidr" };
                out.push(if !x && m.is_empty() {
                    format!("{s}/{size}")
                } else {
                    val.into()
                })
            } else {
                let (prefix, d) = val.split_once(':').unwrap_or(("keyword", val));
                let t = match prefix {
                    "domain" => "domain_suffix",
                    "full" => "domain",
                    "keyword" => "domain_keyword",
                    _ => return Err("支援 domain:、full: 與 keyword:"),
                };
                if d.is_empty() || d.contains(':') || d.chars().any(char::is_whitespace) {
                    return Err("無效網域條件");
                }
                if !x && !target.is_empty() && target != t {
                    return Err("sing-box 需將不同類型網域條件分成多條規則");
                }
                target = if x { "domain" } else { t };
                out.push(if x && prefix != "keyword" {
                    val.into()
                } else {
                    d.into()
                });
            }
        }
        r[target] = json!(out)
    }
    for key in ["network", "port"] {
        if item[key].is_null() || item[key] == "" {
            continue;
        }
        let raw = item[key].as_str().ok_or("網路與連接埠須為字串")?;
        if key == "network" {
            if !matches!(raw, "tcp" | "udp" | "tcp,udp") {
                return Err("無效網路類型");
            }
            r[key] = if raw == "tcp,udp" && !x {
                json!(["tcp", "udp"])
            } else {
                json!(raw)
            };
        } else {
            let mut ports = vec![];
            let mut ranges = vec![];
            let number = |v: &str| v.parse::<u16>().ok().filter(|n| *n > 0).ok_or("無效連接埠");
            for part in raw.split(',') {
                if let Some((a, b)) = part.split_once('-') {
                    if number(a)? > number(b)? {
                        return Err("連接埠區間錯誤");
                    }
                    ranges.push(format!("{a}:{b}"))
                } else {
                    ports.push(number(part)?)
                }
            }
            if x {
                r[key] = json!(raw)
            } else {
                if !ports.is_empty() {
                    r[key] = json!(ports)
                }
                if !ranges.is_empty() {
                    r["port_range"] = json!(ranges)
                }
            }
        }
    }
    if r.as_object().unwrap().is_empty() {
        return Err("規則須有條件");
    }
    if x {
        r["type"] = json!("field");
        r["outboundTag"] = json!(tag)
    } else if tag == "block" {
        r["action"] = json!("reject")
    } else {
        r["action"] = json!("route");
        r["outbound"] = json!(tag)
    }
    Ok(Some(r))
}
#[test]
fn custom_rule_order() {
    for x in [false, true] {
        let mut c = json!({"inbounds":[],"outbounds":[{}]});
        let mut options = json!({"rules":[{"enabled":false},{"domain":["domain:test.invalid"],"outboundTag":"direct","port":"80,443,9000-9010"},{"ip":["127.0.0.1"],"outboundTag":"block"}],"final":"block"});
        apply(&mut c, x, &options).unwrap();
        assert_eq!(
            c[if x { "routing" } else { "route" }]["rules"]
                .as_array()
                .unwrap()
                .len(),
            3
        );
        let mut empty = json!({"inbounds":[],"outbounds":[{}]});
        let before = empty.clone();
        options["rules"][1]["ip"] = json!(["abc"]);
        assert!(apply(&mut empty, x, &options).is_err());
        assert_eq!(empty, before);
    }
}
