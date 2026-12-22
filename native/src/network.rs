//! Optional network policy. Domain rules apply to names visible to the core.
//! DNS config affects core lookups, not the system resolver. Explicit TUN
//! requires a DNS IP and privileges. Never enable it during startup probes.
#[cfg(feature = "desktop")]
#[path = "desktop/rules/region_assets.rs"]
pub mod region_assets;
use serde_json::{Value, json};
use std::net::IpAddr;
mod resolver;
type Result<T> = std::result::Result<T, &'static str>;

pub fn sample() -> Value {
    json!({"serve_stale":true,"bootstrap":"9.9.9.9","direct_strategy":"ipv4","dial_strategy":"ipv4","common_hosts":true,"domain_strategy":"IPIfNonMatch","resolve_strategy":"prefer_ipv4","dns":"1.1.1.1","dns_tcp":true,"dns_strategy":"ipv4","hosts":"127.0.0.1 localhost.test","direct":["example.org"],"block":["ads.example.org"],"tun":false,"http_port":17809,"rules":[{"domain":["domain:bad.invalid","full:other.invalid"],"ip":["192.0.2.1"],"protocol":["http","tls"],"inboundTag":["socks"],"outboundTag":"block"},{"port":"80,443,9000-9010","network":"tcp","outboundTag":"proxy"},{"ip":["127.0.0.1","192.0.2.0/24"],"outboundTag":"direct"}],"final":"block"})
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
            "domain_strategy"
                | "resolve_strategy"
                | "srs_dir"
                | "region"
                | "dns_strategy"
                | "dns_tcp"
                | "x_dns"
                | "sb_dns"
                | "sb_tun_dns"
                | "x_system_hosts"
                | "direct_strategy"
                | "direct_dns"
                | "serve_stale"
                | "parallel_query"
                | "expected_ips"
                | "dial_strategy"
                | "bootstrap"
                | "fake_ip"
                | "fake_ipv6"
                | "fake_range"
                | "fake_range6"
                | "system_hosts"
                | "common_hosts"
                | "hosts"
                | "block_aaaa"
                | "block_binding"
                | "rules"
                | "session_nodes"
                | "final"
                | "dns"
                | "direct"
                | "block"
                | "tun"
                | "tun_engine"
                | "happy_eyeballs"
                | "x_tun_dns"
                | "http_port"
        )
    }) {
        return Err("無法辨識的網路設定欄位");
    }
    let dns = obj
        .get("dns")
        .map(|v| v.as_str().ok_or("DNS 必須是文字"))
        .transpose()?;
    let bootstrap = obj.get("bootstrap").map(resolver::bootstrap).transpose()?;
    let configured = match (xray, options["tun"] == true) {
        (true, true) => obj.get("x_tun_dns").or_else(|| obj.get("x_dns")),
        (true, false) => obj.get("x_dns"),
        (false, true) => obj.get("sb_tun_dns").or_else(|| obj.get("sb_dns")),
        _ => obj.get("sb_dns"),
    };
    let mut dns_settings = match configured {
        Some(value) => {
            check_custom_dns(value, xray)?;
            let mut settings = value.clone();
            if xray && options["x_system_hosts"] == true {
                let mut hosts = parse_hosts(&system_hosts()?, true, true)?;
                if let Some(explicit) = settings["hosts"].as_object() {
                    hosts.extend(explicit.clone())
                }
                settings["hosts"] = Value::Object(hosts)
            }
            Some(settings)
        }
        None => build_dns(options, dns, xray)?,
    };
    let direct_strategy = resolution(options, "direct_strategy", xray)?;
    let dial_strategy = resolution(options, "dial_strategy", xray)?;
    if dns_settings.is_none()
        && (bootstrap.is_some() || direct_strategy != "UseIP" || dial_strategy != "UseIP")
    {
        return Err("請先指定 DNS 解析伺服器");
    }
    if let (Some(ip), Some(settings)) = (bootstrap, dns_settings.as_mut()) {
        let node = &cfg["outbounds"][0];
        let host = if xray {
            node.pointer("/settings/vnext/0/address")
                .or_else(|| node.pointer("/settings/servers/0/address"))
                .and_then(Value::as_str)
        } else {
            node["server"].as_str()
        };
        if xray {
            if let Some(name) = host.filter(|n| n.parse::<IpAddr>().is_err()) {
                settings["servers"].as_array_mut().unwrap().insert(
                    0,
                    json!({"address":ip,"domains":[format!("full:{name}")],"skipFallback":true}),
                );
            }
        } else {
            settings["servers"]
                .as_array_mut()
                .unwrap()
                .push(if ip == "localhost" {
                    json!({"type":"local","tag":"node-bootstrap"})
                } else {
                    json!({"type":"udp","tag":"node-bootstrap","server":ip})
                });
        }
    }
    let use_dns = dns_settings.is_some();
    let tun = match obj.get("tun") {
        Some(Value::Bool(b)) => *b,
        None => false,
        _ => return Err("tun 須為布林值"),
    };
    let tun_xray = match obj.get("tun_engine").map(Value::as_str) {
        None | Some(Some("sing-box")) => false,
        Some(Some("xray")) => true,
        _ => return Err("tun_engine 需指定 xray 或 sing-box"),
    };
    if tun && (!use_dns || tun_xray != xray) {
        return Err("TUN 需要 DNS 且須使用指定核心");
    }
    let happy = match obj.get("happy_eyeballs") {
        Some(Value::Bool(v)) => *v && xray,
        None => false,
        _ => return Err("happy_eyeballs 須為布林值"),
    };
    if happy && !use_dns {
        return Err("Happy Eyeballs 需要指定 DNS");
    }
    let race = json!({"tryDelayMs":250,"prioritizeIPv6":false,"interleave":1,"maxConcurrentTry":4});
    let domain_strategy = match obj.get("domain_strategy").map(Value::as_str) {
        None => "AsIs",
        Some(Some(v @ ("AsIs" | "IPIfNonMatch" | "IPOnDemand"))) => v,
        _ => return Err("無效的網域路由策略"),
    };
    let resolve_strategy = match obj.get("resolve_strategy").map(Value::as_str) {
        None => "auto",
        Some(Some(v @ ("auto" | "ipv4_only" | "ipv6_only" | "prefer_ipv4" | "prefer_ipv6"))) => v,
        _ => return Err("無效的 sing-box 解析策略"),
    };
    if domain_strategy != "AsIs" && !use_dns && !xray {
        return Err("sing-box 網域解析策略需要指定 DNS IP");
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
    let mut nodes = std::collections::BTreeMap::<String, Value>::new();
    if let Some(arr) = custom {
        if arr.len() > 4096 {
            return Err("過多路由規則");
        }
        for item in arr {
            if let Some(mut v) = convert(item, xray)? {
                if let Some(name) = profile_name(item) {
                    let next = nodes.len();
                    if !nodes.contains_key(name) {
                        let mut outbound = linked_outbound(options, name, xray)?;
                        outbound["tag"] = json!(format!("route-profile-{next}"));
                        nodes.insert(name.to_string(), outbound);
                    }
                    v[if xray { "outboundTag" } else { "outbound" }] = nodes[name]["tag"].clone();
                }
                if item["ruleType"] == 2 {
                    if configured.is_some() || !use_dns {
                        return Err("僅 DNS 規則需啟用基本 DNS");
                    }
                    if item["outboundTag"] == "direct" && !obj.contains_key("direct_dns") {
                        return Err("需設定直連 DNS IP");
                    }
                } else {
                    translated.push(v)
                }
            }
        }
    }
    let matches = translated
        .iter()
        .flat_map(|v| std::iter::once(v).chain(v["rules"].as_array().into_iter().flatten()))
        .collect::<Vec<_>>();
    let sniff = matches.iter().any(|v| v.get("protocol").is_some());
    let inbound_key = if xray { "inboundTag" } else { "inbound" };
    let filter_inbound = matches.iter().any(|v| v.get(inbound_key).is_some());
    let uses = |tag: &str| {
        final_tag == tag
            || translated
                .iter()
                .any(|v| v["outboundTag"] == tag || v["outbound"] == tag)
    };
    let split_dns = configured.is_none() && obj.contains_key("direct_dns");
    let needs_direct = uses("direct") || split_dns;
    let needs_block = uses("block") || (tun && xray);
    let mut next = cfg.clone();
    let regional = match obj.get("region").map(Value::as_str) {
        None | Some(Some("")) => false,
        Some(Some(code @ ("default" | "ru" | "ir"))) if cfg!(feature = "desktop") => {
            next["__region_assets"] = json!(code);
            true
        }
        _ => return Err("需要桌面版及有效區域代碼"),
    };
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
    if tun && xray {
        let mut device: Value = serde_json::from_str(include_str!(
            "../../v2rayN/ServiceLib/Sample/SampleTunInbound"
        ))
        .map_err(|_| "上游 Xray TUN 格式不支援")?;
        if let Some(addr) = dns
            .and_then(|s| s.split(',').next()?.trim().parse::<IpAddr>().ok())
            .or_else(|| bootstrap?.parse().ok())
        {
            device["settings"]["dns"] = json!([addr])
        }
        device["sniffing"]["routeOnly"] = json!(true);
        inbound.push(device)
    } else if tun {
        inbound.push(json!({"type":"tun","address":["172.19.0.1/30","fdfe:dcba:9876::1/126"],"auto_route":true,"strict_route":true}));
    }
    if filter_inbound || (xray && sniff) {
        for input in inbound.iter_mut() {
            if filter_inbound {
                let kind = input[if xray { "protocol" } else { "type" }]
                    .as_str()
                    .ok_or("無法辨識入站標籤")?;
                input["tag"] = json!(if kind == "mixed" { "socks" } else { kind })
            }
            if xray && sniff {
                input["sniffing"] =
                    json!({"enabled":true,"destOverride":["http","tls","quic"],"routeOnly":true})
            }
        }
        for name in matches
            .iter()
            .filter_map(|v| v[inbound_key].as_array())
            .flatten()
        {
            if !inbound.iter().any(|v| &v["tag"] == name) {
                return Err("所選入站尚未啟用");
            }
        }
    }
    if !translated.is_empty()
        || final_tag != "proxy"
        || use_dns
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
            if let Some(settings) = dns_settings {
                next["dns"] = settings;
                next["outbounds"][0]["streamSettings"]["sockopt"]["domainStrategy"] =
                    json!(dial_strategy);
                if happy {
                    next["outbounds"][0]["streamSettings"]["sockopt"]["happyEyeballs"] =
                        race.clone();
                }
            }
            if tun {
                let extras: Vec<Value> = serde_json::from_str(include_str!(
                    "../../v2rayN/ServiceLib/Sample/SampleTunRules"
                ))
                .map_err(|_| "上游 TUN 規則無效")?;
                for rule in extras {
                    if let Some(v) = convert(&rule, true)? {
                        rules.push(v)
                    }
                }
                rules.push(json!({"type":"field","inboundTag":["tun"],"port":"53","outboundTag":"dns-out"}));
                next["outbounds"]
                    .as_array_mut()
                    .unwrap()
                    .push(json!({"protocol":"dns","tag":"dns-out"}));
            }
            if split_dns {
                rules.push(
                    json!({"type":"field","inboundTag":["dns-direct"],"outboundTag":"direct"}),
                );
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
                if tag == "direct" && use_dns {
                    out["streamSettings"] = json!({"sockopt":{"domainStrategy":direct_strategy}});
                    if happy {
                        out["streamSettings"]["sockopt"]["happyEyeballs"] = race.clone();
                    }
                }
                next["outbounds"].as_array_mut().unwrap().push(out);
            }
            if final_tag != "proxy" {
                rules.push(json!({"type":"field","network":"tcp,udp","outboundTag":final_tag}));
            }
            if !rules.is_empty() {
                next["routing"] = json!({"rules":rules,"domainStrategy":domain_strategy});
            }
        } else {
            let mut route = json!({"final":"proxy"});
            let tags = translated
                .iter()
                .chain(
                    dns_settings
                        .as_ref()
                        .and_then(|d| d["rules"].as_array())
                        .into_iter()
                        .flatten(),
                )
                .flat_map(|r| std::iter::once(r).chain(r["rules"].as_array().into_iter().flatten()))
                .filter_map(|r| r["rule_set"].as_array())
                .flatten()
                .filter_map(Value::as_str)
                .collect::<std::collections::BTreeSet<_>>();
            if !tags.is_empty() {
                let path = options["srs_dir"].as_str().unwrap_or("");
                let root = std::path::Path::new(path);
                if !regional
                    && (!root.is_absolute() || path.starts_with(['\\', '/']) && cfg!(windows))
                {
                    return Err("請選取本機 geoip、geosite 規則目錄");
                }
                let mut files = vec![];
                for tag in tags {
                    if tag.len() > 128 || !valid_rule_set_name(tag, tag.starts_with("geosite-")) {
                        return Err("無效的規則集名稱");
                    }
                    let name = format!("{tag}.srs");
                    let file = if regional {
                        std::path::PathBuf::from(name)
                    } else {
                        root.join(name)
                    };
                    if !regional && !file.is_file() {
                        return Err("選定的目錄缺少對應的 geoip 或 geosite .srs 檔案");
                    }
                    files.push(json!({"tag":tag,"type":"local","format":"binary","path":file}));
                }
                route["rule_set"] = json!(files)
            }
            if let Some(settings) = dns_settings {
                let default = settings["final"].as_str().unwrap_or("custom");
                route["default_domain_resolver"] = json!(default);
                if bootstrap.is_some() || dial_strategy != "UseIP" {
                    let resolver = if bootstrap.is_some() {
                        "node-bootstrap"
                    } else {
                        default
                    };
                    let mut node = json!({"server":resolver});
                    if dial_strategy != "UseIP" {
                        node["strategy"] = json!(dial_strategy)
                    }
                    next["outbounds"][0]["domain_resolver"] = node;
                }
                next["dns"] = settings;
            }
            if tun {
                route["auto_detect_interface"] = json!(true);
                rules.push(json!({"port":53,"action":"hijack-dns"}));
            }
            if tun || sniff {
                rules.push(json!({"action":"sniff"}));
            }
            let mut resolve = json!({"action":"resolve"});
            if resolve_strategy != "auto" {
                resolve["strategy"] = json!(resolve_strategy)
            }
            let mut retry = vec![];
            if domain_strategy == "IPOnDemand" {
                rules.push(resolve);
            } else if domain_strategy == "IPIfNonMatch" {
                retry.push(resolve);
                retry.extend(
                    translated
                        .iter()
                        .filter(|r| {
                            std::iter::once(*r)
                                .chain(r["rules"].as_array().into_iter().flatten())
                                .any(|v| {
                                    v.get("ip_cidr").is_some()
                                        || v["rule_set"].as_array().is_some_and(|a| {
                                            a.iter().any(|v| {
                                                v.as_str().is_some_and(|t| t.starts_with("geoip-"))
                                            })
                                        })
                                })
                        })
                        .cloned(),
                );
            }
            rules.extend(translated);
            if !block.is_empty() {
                rules.push(json!({"domain_suffix":block,"action":"reject"}));
            }
            if !direct.is_empty() {
                rules.push(json!({"domain_suffix":direct,"action":"route","outbound":"direct"}));
            }
            if !direct.is_empty() || needs_direct {
                let mut out = json!({"type":"direct","tag":"direct"});
                if direct_strategy != "UseIP" {
                    out["domain_resolver"] = json!({"server":route["default_domain_resolver"],"strategy":direct_strategy})
                }
                next["outbounds"].as_array_mut().unwrap().push(out);
            }
            rules.extend(retry);
            if final_tag == "direct" {
                route["final"] = json!("direct")
            } else if final_tag == "block" {
                rules.push(json!({"network":["tcp","udp"],"action":"reject"}))
            }
            route["rules"] = json!(rules);
            next["route"] = route;
        }
    }
    if !nodes.is_empty() {
        next["outbounds"]
            .as_array_mut()
            .ok_or("缺少出站設定")?
            .extend(nodes.into_values())
    }
    *cfg = next;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn cfg() -> Value {
        json!({"inbounds":[{"port":17808,"protocol":"socks","type":"socks"}],"outbounds":[{"tag":"old"}]})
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
                assert_eq!(c["route"]["rules"][0]["action"], "sniff");
                assert_eq!(c["route"]["rules"][1]["action"], "reject")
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

fn valid_rule_set_name(name: &str, geosite: bool) -> bool {
    !name.is_empty()
        && name.bytes().all(|b| {
            b.is_ascii_alphanumeric()
                || matches!(b, b'-' | b'_')
                || (geosite && matches!(b, b'!' | b'@'))
        })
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
                | "process"
                | "inboundTag"
                | "protocol"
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
    if item["ruleType"] == 2 {
        if item["domain"].as_array().is_none_or(Vec::is_empty)
            || item["outboundTag"] == "block"
            || ["ip", "port", "network", "process", "protocol", "inboundTag"]
                .iter()
                .any(|k| !item[*k].is_null() && item[*k] != "" && item[*k] != json!([]))
        {
            return Err("僅 DNS 規則只接受網域及直連或代理解析器");
        }
    } else if !item["ruleType"].is_null() && item["ruleType"] != 1 && item["ruleType"] != 0 {
        return Err("規則類型無效");
    }
    let tag = item["outboundTag"]
        .as_str()
        .filter(|s| !s.trim().is_empty() && s.len() <= 256 && !s.chars().any(char::is_control))
        .ok_or("出口無效")?;
    if item["ruleType"] == 2 && profile_name(item).is_some() {
        return Err("僅 DNS 規則不支援指定節點");
    }
    let has_region = |key: &str, prefix: &str| {
        item[key].as_array().is_some_and(|a| {
            a.iter()
                .any(|v| v.as_str().is_some_and(|s| s.starts_with(prefix)))
        })
    };
    if !x
        && item["domain"].as_array().is_some_and(|a| !a.is_empty())
        && item["ip"].as_array().is_some_and(|a| !a.is_empty())
        && (has_region("domain", "geosite:") || has_region("ip", "geoip:"))
    {
        let mut domain = item.clone();
        domain["ip"] = Value::Null;
        let mut domains = convert(&domain, false)?.ok_or("缺少區域條件")?;
        domains.as_object_mut().unwrap().remove("action");
        domains.as_object_mut().unwrap().remove("outbound");
        let mut ip =
            convert(&json!({"ip":item["ip"],"outboundTag":tag}), false)?.ok_or("缺少 IP 條件")?;
        ip.as_object_mut().unwrap().remove("action");
        ip.as_object_mut().unwrap().remove("outbound");
        let mut rule = json!({"type":"logical","mode":"and","rules":[domains,ip]});
        if tag == "block" {
            rule["action"] = json!("reject")
        } else {
            rule["action"] = json!("route");
            rule["outbound"] = json!(tag)
        }
        return Ok(Some(rule));
    }
    const DOMAIN_FIELDS: [&str; 4] = ["domain", "domain_suffix", "domain_keyword", "domain_regex"];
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
        let kind = if key == "ip" { "geoip" } else { "geosite" };
        let prefix = format!("{kind}:");
        let mut regions = vec![];
        for name in arr.iter().filter_map(|v| v.as_str()?.strip_prefix(&prefix)) {
            if name.len() > 80 || !valid_rule_set_name(name, kind == "geosite") {
                return Err("區域規則名稱僅限英數、連字號和底線，geosite 另可使用 ! 和 @");
            }
            regions.push(format!("{kind}-{}", name.to_ascii_lowercase()));
        }
        if !regions.is_empty() {
            if regions.len() != arr.len()
                || (!x
                    && ["rule_set", "ip_cidr"]
                        .into_iter()
                        .chain(DOMAIN_FIELDS)
                        .any(|k| r.get(k).is_some()))
            {
                return Err("請將區域條件獨立為一條規則");
            }
            if x {
                r[key] = json!(arr)
            } else {
                r["rule_set"] = json!(regions)
            }
            continue;
        }
        if !x && r.get("rule_set").is_some() {
            return Err("請將區域條件獨立為一條規則");
        }
        let mut out = Vec::<String>::new();
        let target = if x { "ip" } else { "ip_cidr" };
        for v in arr {
            let val = v.as_str().ok_or("條件須為字串")?;
            if key == "ip" {
                let (s, m) = val.split_once('/').unwrap_or((val, ""));
                let ip = s.parse::<IpAddr>().map_err(|_| "無效 IP")?;
                let size = if ip.is_ipv4() { 32 } else { 128 };
                if val.contains('/') && m.parse::<u8>().ok().is_none_or(|n| n > size) {
                    return Err("無效 CIDR");
                }

                out.push(if !x && m.is_empty() {
                    format!("{s}/{size}")
                } else {
                    val.into()
                })
            } else if let Some(raw) = val.strip_prefix("regexp:") {
                // The upstream comma-separated editor escapes quantifiers.
                let pattern = raw.replace("<COMMA>", ",");
                if pattern.trim().is_empty()
                    || pattern.len() > 4096
                    || pattern.chars().any(char::is_control)
                    || regex::RegexBuilder::new(&pattern)
                        .size_limit(1024 * 1024)
                        .build()
                        .is_err()
                {
                    return Err("無效的網域正則式");
                }
                let (field, value) = if x {
                    ("domain", format!("regexp:{pattern}"))
                } else {
                    ("domain_regex", pattern)
                };
                r.as_object_mut()
                    .unwrap()
                    .entry(field)
                    .or_insert_with(|| json!([]))
                    .as_array_mut()
                    .unwrap()
                    .push(json!(value));
            } else {
                let (prefix, d) = val.split_once(':').unwrap_or(("keyword", val));
                let t = match prefix {
                    "domain" => "domain_suffix",
                    "full" => "domain",
                    "keyword" => "domain_keyword",
                    _ => return Err("支援 domain:、full:、keyword: 與 regexp:"),
                };
                if d.is_empty() || d.contains(':') || d.chars().any(char::is_whitespace) {
                    return Err("無效網域條件");
                }
                let field = if x { "domain" } else { t };
                let entry = r
                    .as_object_mut()
                    .unwrap()
                    .entry(field)
                    .or_insert_with(|| json!([]));
                entry
                    .as_array_mut()
                    .unwrap()
                    .push(json!(if x && prefix != "keyword" { val } else { d }));
            }
        }
        if !out.is_empty() {
            r[target] = json!(out)
        }
    }
    for key in ["process", "inboundTag", "protocol"] {
        if item[key].is_null() {
            continue;
        }
        let items = item[key].as_array().ok_or("條件須為陣列")?;
        if items.is_empty() {
            continue;
        }
        if items.len() > 4096 {
            return Err("條件過多");
        }
        let field = match key {
            "process" if x => "process",
            "process" => "process_name",
            "inboundTag" if !x => "inbound",
            _ => key,
        };
        for v in items {
            let name = v.as_str().ok_or("規則條件須為文字")?;
            let valid = match key {
                "process" => {
                    !name.trim().is_empty()
                        && name.len() <= 255
                        && !name.chars().any(|c| {
                            c.is_control() || matches!(c, '/' | '\\' | ':' | '*' | '?' | ',')
                        })
                }
                "inboundTag" => matches!(name, "socks" | "http" | "tun"),
                _ => matches!(name, "tls" | "http" | "quic" | "bittorrent"),
            };
            if !valid {
                return Err("無效的程序名稱、入站標籤或協定");
            }
        }
        r[field] = json!(items)
    }
    let mut conditions = None;
    // A sing-box default rule ORs destination domains and IPs. Upstream
    // requires both when these occur together, so isolate the IP condition.
    if !x && r.get("ip_cidr").is_some() && DOMAIN_FIELDS.iter().any(|k| r.get(*k).is_some()) {
        let ip = r.as_object_mut().unwrap().remove("ip_cidr").unwrap();
        let mut names = json!({});
        for k in DOMAIN_FIELDS {
            if let Some(v) = r.as_object_mut().unwrap().remove(k) {
                names[k] = v
            }
        }
        conditions = Some(vec![names, json!({"ip_cidr":ip})]);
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
    if let Some(mut conditions) = conditions {
        if !r.as_object().unwrap().is_empty() {
            conditions.push(r)
        }
        r = json!({"type":"logical","mode":"and","rules":conditions})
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

// ServiceLib/Global.cs PredefinedHosts, applied only when explicitly selected.
const COMMON_HOSTS: &str = "dns.google 8.8.8.8 8.8.4.4 2001:4860:4860::8888 2001:4860:4860::8844
dns.alidns.com 223.5.5.5 223.6.6.6 2400:3200::1 2400:3200:baba::1
one.one.one.one 1.1.1.1 1.0.0.1 2606:4700:4700::1111 2606:4700:4700::1001
1dot1dot1dot1.cloudflare-dns.com 1.1.1.1 1.0.0.1 2606:4700:4700::1111 2606:4700:4700::1001
cloudflare-dns.com 104.16.249.249 104.16.248.249 2606:4700::6810:f8f9 2606:4700::6810:f9f9
dns.cloudflare.com 162.159.61.8 172.64.41.8 2a06:98c1:52::8 2803:f800:53::8
dot.pub 1.12.12.12 120.53.53.53
doh.pub 1.12.12.12 120.53.53.53
dns.quad9.net 9.9.9.9 149.112.112.112 2620:fe::fe 2620:fe::9
dns.yandex.net 77.88.8.8 77.88.8.1 2a02:6b8::feed:0ff 2a02:6b8:0:1::feed:0ff
dns.sb 45.11.45.11 185.222.222.222 2a09:: 2a11::
dns.umbrella.com 208.67.220.220 208.67.222.222 2620:119:35::35 2620:119:53::53
dns.sse.cisco.com 208.67.220.220 208.67.222.222 2620:119:35::35 2620:119:53::53
engage.cloudflareclient.com 162.159.192.1 2606:4700:d0::a29f:c001";

type HostMap = serde_json::Map<String, Value>;
fn parse_hosts(text: &str, x: bool, system: bool) -> Result<HostMap> {
    let mut hosts = HostMap::new();
    for line in text.trim_start_matches('\u{feff}').lines() {
        let mut fields = line.split('#').next().unwrap_or("").split_whitespace();
        let Some(first) = fields.next() else { continue };
        let rest = fields.collect::<Vec<_>>();
        if rest.is_empty() {
            return Err("Hosts 格式為 IP 網域，或網域 IP1 IP2");
        }
        let (names, addresses) = if let Ok(ip) = first.parse::<IpAddr>() {
            (rest, vec![ip])
        } else if !system {
            let ips = rest
                .into_iter()
                .map(|ip| ip.parse::<IpAddr>().map_err(|_| "Hosts 只能對應至 IP"))
                .collect::<Result<Vec<_>>>()?;
            (vec![first.strip_prefix("full:").unwrap_or(first)], ips)
        } else {
            return Err("系統 Hosts 存在非標準資料");
        };
        if addresses.len() > 256 {
            return Err("每個網域最多 256 個地址");
        }
        for name in domains(Some(&json!(names)))? {
            let key = if x { format!("full:{name}") } else { name };
            let list = hosts
                .entry(key)
                .or_insert_with(|| json!([]))
                .as_array_mut()
                .unwrap();
            for address in &addresses {
                let addr = json!(address);
                if !list.contains(&addr) {
                    list.push(addr)
                }
                if list.len() > 256 {
                    return Err("每個網域最多 256 個地址");
                }
            }
            if hosts.len() > 32768 {
                return Err("Hosts 超過 32768 筆網域");
            }
        }
    }
    Ok(hosts)
}

fn system_hosts() -> Result<String> {
    use std::{io::Read, path::PathBuf};
    #[cfg(windows)]
    let path = PathBuf::from(std::env::var_os("SystemRoot").ok_or("找不到 Windows 目錄")?)
        .join("System32/drivers/etc/hosts");
    #[cfg(not(windows))]
    let path = PathBuf::from("/etc/hosts");
    let mut buf = vec![];
    let max = 2 * 1024 * 1024;
    std::fs::File::open(path)
        .and_then(|f| f.take(max + 1).read_to_end(&mut buf))
        .map_err(|_| "無法讀取系統 Hosts")?;
    if buf.len() as u64 > max {
        return Err("系統 Hosts 超過 2 MiB");
    }
    Ok(String::from_utf8_lossy(&buf).into_owned())
}

fn build_dns(v: &Value, dns: Option<&str>, x: bool) -> Result<Option<Value>> {
    let flag = |key: &str| match v.get(key) {
        None => Ok(false),
        Some(b) => b.as_bool().ok_or("DNS 選項須為布林值"),
    };
    let stale = flag("serve_stale")?;
    let parallel = flag("parallel_query")?;
    let direct = v
        .get("direct_dns")
        .map(|s| resolver::list(s.as_str().ok_or("無效的直連 DNS")?))
        .transpose()?;
    let expected = match v.get("expected_ips").map(Value::as_str) {
        None | Some(Some("")) => None,
        Some(Some(value @ ("geoip:cn" | "geoip:ir" | "geoip:ru"))) if x && direct.is_some() => {
            Some(value)
        }
        _ => return Err("預期區域需使用 Xray 及直連 DNS，可選 cn、ir 或 ru"),
    };
    let fake = flag("fake_ip")?;
    let fake6 = flag("fake_ipv6")?;
    let range4 = match v.get("fake_range").map(Value::as_str) {
        None => "198.18.0.0/15",
        Some(Some(v @ ("198.18.0.0/15" | "11.0.0.0/8"))) => v,
        _ => return Err("請選擇支援的 FakeIP IPv4 網段"),
    };
    let range6 = match v.get("fake_range6").map(Value::as_str) {
        None => "fc00::/18",
        Some(Some(v @ ("fc00::/18" | "2001:2::/48"))) => v,
        _ => return Err("請選擇支援的 FakeIP IPv6 網段"),
    };
    if fake && (x || !flag("tun")? || dns.is_none()) {
        return Err("FakeIP 需 sing-box、TUN 及 DNS IP");
    }
    if fake6 && (!fake || flag("block_aaaa")?) {
        return Err("FakeIPv6 需啟用 FakeIP 並允許 AAAA 查詢");
    }
    let tcp = flag("dns_tcp")?;
    let aaaa = flag("block_aaaa")?;
    let binding = flag("block_binding")?;
    let strategy = match v.get("dns_strategy").map(Value::as_str) {
        None | Some(Some("auto")) => "auto",
        Some(Some(s @ ("ipv4" | "ipv6"))) => s,
        _ => return Err("DNS 策略須為 auto、ipv4 或 ipv6"),
    };
    let system = flag("system_hosts")?;
    let common = flag("common_hosts")?;
    let mut hosts = HostMap::new();
    if system {
        hosts = parse_hosts(&system_hosts()?, x, true)?
    }
    if common {
        hosts.extend(parse_hosts(COMMON_HOSTS, x, false)?)
    }
    if let Some(raw) = v.get("hosts") {
        let text = raw.as_str().ok_or("Hosts 必須是文字")?;
        if text.len() > 65536 {
            return Err("Hosts 過長");
        }
        hosts.extend(parse_hosts(text, x, false)?);
    }
    let Some(ip) = dns else {
        if stale
            || parallel
            || direct.is_some()
            || system
            || common
            || tcp
            || aaaa
            || binding
            || strategy != "auto"
            || !hosts.is_empty()
        {
            return Err("啟用 DNS 選項前請設定 DNS IP");
        }
        return Ok(None);
    };
    let remote = resolver::list(ip)?;
    let mut routes = vec![];
    if direct.is_some() {
        for item in v["rules"].as_array().into_iter().flatten() {
            if item["enabled"] == false
                || item["ruleType"] == 1
                || item["outboundTag"] == "block"
                || item["domain"].as_array().is_none_or(Vec::is_empty)
            {
                continue;
            }
            let mut match_rule = convert(
                &json!({"outboundTag":item["outboundTag"],"domain":item["domain"]}),
                x,
            )?
            .ok_or("無效的 DNS 規則")?;
            let obj = match_rule.as_object_mut().unwrap();
            obj.remove("type");
            obj.remove("outboundTag");
            obj.remove("outbound");
            obj.remove("action");
            routes.push((match_rule, item["outboundTag"] == "direct"));
        }
    }
    if direct.is_some() {
        let names = domains(v.get("direct"))?;
        if !names.is_empty() {
            let rule = if x {
                json!({"domain":names.iter().map(|n|format!("domain:{n}")).collect::<Vec<_>>()})
            } else {
                json!({"domain_suffix":names})
            };
            routes.push((rule, true))
        }
    }
    if aaaa && strategy == "ipv6" {
        return Err("僅 IPv6 與封鎖 AAAA 衝突");
    }
    if x {
        if aaaa || binding {
            return Err("封鎖 AAAA 或 HTTPS/SVCB 需使用 sing-box");
        }
        let addresses = remote
            .iter()
            .map(|&a| match a.parse::<IpAddr>() {
                Ok(ip) if tcp => format!("tcp://{}", std::net::SocketAddr::new(ip, 53)),
                _ => a.to_string(),
            })
            .collect::<Vec<_>>();
        let mode = match strategy {
            "ipv4" => "UseIPv4",
            "ipv6" => "UseIPv6",
            _ => "UseIP",
        };
        let mut servers = vec![];
        if let Some(local) = direct {
            // Xray supports ordered domain lists per resolver. Keep the first
            // assignment when multiple imported rules repeat the same name.
            let mut seen = std::collections::BTreeSet::new();
            let mut classified = [Vec::new(), Vec::new()];
            for (item, is_direct) in routes {
                for d in item["domain"].as_array().into_iter().flatten() {
                    if seen.insert(d.to_string()) {
                        classified[usize::from(is_direct)].push(d.clone())
                    }
                }
            }
            for (i, domains) in classified.into_iter().enumerate() {
                if domains.is_empty() {
                    continue;
                }
                let group = if i == 1 {
                    local.clone()
                } else {
                    addresses.iter().map(String::as_str).collect()
                };
                for address in group {
                    let mut server =
                        json!({"address":address,"domains":domains,"skipFallback":true});
                    if i == 1 {
                        server["tag"] = json!("dns-direct");
                        if let Some(region) = expected {
                            server["expectIPs"] = json!([region]);
                        }
                    }
                    servers.push(server);
                }
            }
        }
        servers.extend(addresses.into_iter().map(Value::String));
        let mut result = json!({"servers":servers,"queryStrategy":mode,"hosts":hosts});
        if stale {
            result["serveStale"] = json!(true)
        }
        if parallel {
            result["enableParallelQuery"] = json!(true)
        }
        Ok(Some(result))
    } else {
        let mut rules = vec![];
        let mut servers = vec![];
        let bootstrap = v.get("bootstrap").is_some();
        let tags = resolver::sing_servers(&mut servers, &remote, "custom", tcp, bootstrap);
        let mut reject = vec![];
        if aaaa {
            reject.push("AAAA")
        }
        if binding {
            reject.extend(["HTTPS", "SVCB"])
        }
        if !reject.is_empty() {
            rules.push(json!({"query_type":reject,"action":"reject"}))
        }
        if !hosts.is_empty() {
            rules.push(json!({"domain":hosts.keys().collect::<Vec<_>>(),"action":"route","server":"local-hosts"}));
            servers.push(json!({"type":"hosts","tag":"local-hosts","predefined":hosts}));
        }
        if fake {
            let mut server = json!({"type":"fakeip","tag":"synthetic","inet4_range":range4});
            let mut types = vec!["A"];
            if fake6 {
                server["inet6_range"] = json!(range6);
                types.push("AAAA");
            }
            servers.push(server);
            // Use the fork's upstream bypass list so updates take effect on rebuild.
            let mut filter: Value = serde_json::from_str(include_str!(
                "../../v2rayN/ServiceLib/Sample/singbox_fakeip_filter"
            ))
            .map_err(|_| "上游 FakeIP 排除清單格式錯誤")?;
            if !filter.is_object() {
                return Err("上游 FakeIP 排除清單格式錯誤");
            }
            filter["invert"] = json!(true);
            rules.push(json!({"type":"logical","mode":"and","rules":[{"query_type":types},filter],"action":"route","server":"synthetic","rewrite_ttl":1}));
        }
        if let Some(local) = direct {
            let local =
                resolver::sing_servers(&mut servers, &local, "dns-direct", false, bootstrap);
            for (rule, is_direct) in routes {
                resolver::sing_rules(
                    &mut rules,
                    rule,
                    if is_direct { &local } else { &tags },
                    parallel,
                );
            }
        }
        if tags.len() > 1 {
            resolver::sing_rules(&mut rules, json!({}), &tags, parallel);
        }
        let mut result = json!({"servers":servers,"rules":rules,"final":"custom"});
        if stale {
            result["optimistic"] = json!(true)
        }
        if strategy != "auto" {
            result["strategy"] = json!(format!("{strategy}_only"))
        }
        Ok(Some(result))
    }
}
#[test]
fn dns_policy() {
    let ip = Some("1.1.1.1");
    let mut opts = sample();
    let ray = build_dns(&opts, ip, true).unwrap().unwrap();
    assert_eq!(ray["queryStrategy"], "UseIPv4");
    assert_eq!(ray["hosts"]["full:localhost.test"][0], "127.0.0.1");
    opts["block_aaaa"] = json!(true);
    opts["block_binding"] = json!(true);
    assert!(build_dns(&opts, ip, true).is_err());
    let sb = build_dns(&opts, ip, false).unwrap().unwrap();
    assert_eq!(
        sb["rules"][0]["query_type"],
        json!(["AAAA", "HTTPS", "SVCB"])
    );
    assert_eq!(
        sb["servers"][1]["predefined"]["localhost.test"][0],
        "127.0.0.1"
    );
    opts["dns_strategy"] = json!("ipv6");
    assert!(build_dns(&opts, ip, false).is_err());
    opts["hosts"] = json!("notanip example.org");
    assert!(build_dns(&opts, ip, false).is_err())
}

#[test]
fn resolve_order() {
    let mut options = sample();
    let cfg = || json!({"inbounds":[{"protocol":"socks","type":"socks"}],"outbounds":[{}]});
    let mut sb = cfg();
    apply(&mut sb, false, &options).unwrap();
    let rules = sb["route"]["rules"].as_array().unwrap();
    let idx = rules.iter().position(|r| r["action"] == "resolve").unwrap();
    assert_eq!(rules[idx]["strategy"], "prefer_ipv4");
    assert_eq!(rules[idx + 1], rules[1]);
    assert_eq!(rules[idx + 2], rules[3]);
    assert_eq!(rules[idx + 3]["action"], "reject");
    options["domain_strategy"] = json!("IPOnDemand");
    let mut sb = cfg();
    apply(&mut sb, false, &options).unwrap();
    assert_eq!(sb["route"]["rules"][1]["action"], "resolve");
    let mut x = cfg();
    apply(&mut x, true, &options).unwrap();
    assert_eq!(x["routing"]["domainStrategy"], "IPOnDemand");
    options["resolve_strategy"] = json!("unknown");
    assert!(apply(&mut cfg(), false, &options).is_err());
}

#[test]
fn regexp_matchers_preserve_routing_and_dns() {
    let rule = json!({"domain":[r"regexp:^(?:a|b)[0-9]{1<COMMA>3}\.test$", "full:other.test"],"ip":["192.0.2.1"],"port":"443","outboundTag":"direct"});
    let pattern = r"^(?:a|b)[0-9]{1,3}\.test$";
    let ray = convert(&rule, true).unwrap().unwrap();
    assert_eq!(
        ray["domain"],
        json!([format!("regexp:{pattern}"), "full:other.test"])
    );
    let sb = convert(&rule, false).unwrap().unwrap();
    assert_eq!(sb["mode"], "and");
    assert_eq!(sb["rules"][0]["domain_regex"], json!([pattern]));
    assert_eq!(sb["rules"][0]["domain"], json!(["other.test"]));
    assert_eq!(sb["rules"][1]["ip_cidr"][0], "192.0.2.1/32");
    assert_eq!(sb["rules"][2]["port"][0], 443);
    let opts = json!({"rules":[rule], "direct_dns":"9.9.9.9"});
    let dns = build_dns(&opts, Some("1.1.1.1"), true).unwrap().unwrap();
    assert_eq!(dns["servers"][0]["domains"], ray["domain"]);
    let dns = build_dns(&opts, Some("1.1.1.1"), false).unwrap().unwrap();
    assert_eq!(dns["rules"][0]["domain_regex"], json!([pattern]));
    assert_eq!(dns["rules"][0]["server"], "dns-direct");
    for domain in ["regexp:", "regexp:(", "regexp:a\nb"] {
        for x in [true, false] {
            assert!(convert(&json!({"domain":[domain],"outboundTag":"direct"}), x).is_err());
        }
    }
}

#[test]
fn geosite_attributes_and_regex_geoip_retry() {
    let dir = tempfile::tempdir().unwrap();
    for name in [
        "geosite-test-!xx.srs",
        "geosite-test@xx.srs",
        "geoip-private.srs",
    ] {
        std::fs::write(dir.path().join(name), []).unwrap();
    }
    let opts = json!({"dns":"1.1.1.1", "domain_strategy":"IPIfNonMatch", "srs_dir":dir.path(), "rules":[
        {"domain":["geosite:test-!xx","geosite:test@xx"],"outboundTag":"direct"},
        {"domain":["regexp:^test$"],"ip":["geoip:private"],"outboundTag":"proxy"}
    ]});
    let mut cfg = json!({"inbounds":[],"outbounds":[{}]});
    apply(&mut cfg, false, &opts).unwrap();
    let rules = &cfg["route"]["rules"];
    assert_eq!(
        rules[0]["rule_set"],
        json!(["geosite-test-!xx", "geosite-test@xx"])
    );
    assert_eq!(rules[1]["rules"][0]["domain_regex"][0], "^test$");
    assert_eq!(rules[1]["rules"][1]["rule_set"][0], "geoip-private");
    assert_eq!(rules[2]["action"], "resolve");
    assert_eq!(rules[3], rules[1]);
    assert_eq!(
        convert(&opts["rules"][0], true).unwrap().unwrap()["domain"],
        opts["rules"][0]["domain"]
    );
    assert!(
        convert(
            &json!({"domain":["geosite:a@../x"],"outboundTag":"direct"}),
            false
        )
        .is_err()
    );
}

#[test]
fn matcher_types() {
    let rule = json!({"domain":["full:a.test","domain:b.test","keyword:abc"],"ip":["127.0.0.1"],"process":["Browser App.exe"],"outboundTag":"block"});
    assert_eq!(
        convert(&rule, true).unwrap().unwrap()["process"][0],
        "Browser App.exe"
    );
    let got = convert(&rule, false).unwrap().unwrap();
    assert_eq!(got["mode"], "and");
    assert_eq!(got["rules"][0]["domain_keyword"][0], "abc");
    assert_eq!(got["rules"][1]["ip_cidr"][0], "127.0.0.1/32");
    assert_eq!(got["rules"][2]["process_name"][0], "Browser App.exe");
    for k in ["protocol", "inboundTag", "process"] {
        let mut invalid = rule.clone();
        invalid[k] = json!(["*"]);
        assert!(convert(&invalid, false).is_err());
    }
}

#[test]
fn hosts_upstream_format_and_override() {
    let ips = Some("1.1.1.1");
    let opts = json!({"common_hosts":true,"hosts":"full:dns.google 127.0.0.1 ::1 # local\n127.0.0.1 a.local b.local"});
    let ray = build_dns(&opts, ips, true).unwrap().unwrap();
    assert_eq!(ray["hosts"]["full:dns.google"], json!(["127.0.0.1", "::1"]));
    assert_eq!(ray["hosts"]["full:b.local"][0], "127.0.0.1");
    let sb = build_dns(&opts, ips, false).unwrap().unwrap();
    assert_eq!(
        sb["servers"][1]["predefined"]["dns.quad9.net"][0],
        "9.9.9.9"
    );
    let system = parse_hosts("::1 localhost\n127.0.0.1 localhost LOCALHOST", false, true).unwrap();
    assert_eq!(system["localhost"], json!(["::1", "127.0.0.1"]));
    assert!(parse_hosts("localhost 127.0.0.1", false, true).is_err());
    assert!(parse_hosts("domain:test.local ::1", false, false).is_err());
}

#[test]
fn fake_ip_only_on_explicit_sing_tun() {
    let ip = Some("1.1.1.1");
    let mut opts = json!({"fake_ip":true});
    assert!(build_dns(&opts, ip, false).is_err());
    opts["tun"] = json!(true);
    assert!(build_dns(&opts, ip, true).is_err());
    assert!(build_dns(&opts, None, false).is_err());
    let v4 = build_dns(&opts, ip, false).unwrap().unwrap();
    assert_eq!(v4["servers"][1]["inet4_range"], "198.18.0.0/15");
    assert_eq!(v4["rules"][0]["rules"][0]["query_type"], json!(["A"]));
    assert_eq!(v4["rules"][0]["rules"][1]["invert"], true);
    opts["fake_ipv6"] = json!(true);
    opts["fake_range6"] = json!("2001:2::/48");
    let dual = build_dns(&opts, ip, false).unwrap().unwrap();
    assert_eq!(dual["servers"][1]["inet6_range"], "2001:2::/48");
    assert_eq!(
        dual["rules"][0]["rules"][0]["query_type"],
        json!(["A", "AAAA"])
    );
    opts["block_aaaa"] = json!(true);
    assert!(build_dns(&opts, ip, false).is_err());
    opts["block_aaaa"] = json!(false);
    opts["fake_range"] = json!("0.0.0.0/0");
    assert!(build_dns(&opts, ip, false).is_err());
}

fn resolution<'a>(v: &'a Value, k: &str, x: bool) -> Result<&'a str> {
    match v.get(k).map(Value::as_str) {
        None | Some(Some("auto")) => Ok("UseIP"),
        Some(Some("ipv4")) => Ok(if x { "UseIPv4" } else { "ipv4_only" }),
        Some(Some("ipv6")) => Ok(if x { "UseIPv6" } else { "ipv6_only" }),
        _ => Err("無效的連線解析策略"),
    }
}
pub fn check_custom_dns(v: &Value, x: bool) -> Result<()> {
    let obj = v.as_object().ok_or("自訂 DNS 需為 JSON 物件")?;
    if v.to_string().len() > 262144 {
        return Err("自訂 DNS 超過 256 KiB");
    }
    let servers = v["servers"]
        .as_array()
        .filter(|a| !a.is_empty() && a.len() <= 64)
        .ok_or("須設定 1 至 64 個 DNS 伺服器")?;
    if x {
        if obj.keys().any(|k| {
            !matches!(
                k.as_str(),
                "servers"
                    | "queryStrategy"
                    | "hosts"
                    | "disableCache"
                    | "disableFallback"
                    | "disableFallbackIfMatch"
                    | "clientIp"
                    | "tag"
            )
        }) {
            return Err("不支援的 Xray DNS 選項");
        }
        if obj.get("hosts").is_some_and(|v| !v.is_object()) {
            return Err("Xray hosts 需為物件");
        }
        for item in servers {
            let address = item
                .as_str()
                .or_else(|| item["address"].as_str())
                .ok_or("缺少 Xray DNS 位址")?;
            if address.parse::<IpAddr>().is_err()
                && address != "localhost"
                && !address.starts_with("https://")
                && !address.starts_with("tcp://")
            {
                return Err("Xray DNS 支援 IP、localhost、TCP 或 HTTPS");
            }
        }
    } else {
        if obj.keys().any(|k| {
            !matches!(
                k.as_str(),
                "servers"
                    | "final"
                    | "rules"
                    | "disable_cache"
                    | "disable_expire"
                    | "strategy"
                    | "independent_cache"
                    | "reverse_mapping"
            )
        }) {
            return Err("不支援的 sing-box DNS 選項");
        }
        let mut tags = std::collections::BTreeSet::new();
        for server in servers {
            let tag = server["tag"]
                .as_str()
                .filter(|tag| !tag.is_empty() && *tag != "node-bootstrap")
                .ok_or("每個解析器都需要有效標籤")?;
            if !tags.insert(tag) {
                return Err("解析器標籤重複");
            }
            if !matches!(
                server["type"].as_str(),
                Some("udp" | "tcp" | "https" | "tls" | "quic" | "h3")
            ) || server["server"]
                .as_str()
                .is_none_or(|s| s.parse::<IpAddr>().is_err())
            {
                return Err("sing-box 解析器需指定協定與 IP");
            }
            if server.as_object().unwrap().keys().any(|k| {
                !matches!(
                    k.as_str(),
                    "tag" | "type" | "server" | "server_port" | "path" | "detour"
                )
            }) {
                return Err("不支援的解析器欄位");
            }
        }
        if !v["final"].as_str().is_some_and(|tag| tags.contains(tag)) {
            return Err("需要指定有效的 final 解析器");
        }
    }
    Ok(())
}
#[test]
fn custom_dns_priority() {
    let opts = json!({"x_dns":{"servers":["8.8.8.8"]},"sb_dns":{"servers":[{"type":"tcp","server":"9.9.9.9","tag":"resolver"}],"final":"resolver"},"bootstrap":"1.1.1.1","dial_strategy":"ipv4","direct_strategy":"ipv6","final":"direct"});
    let mut ray =
        json!({"inbounds":[],"outbounds":[{"settings":{"servers":[{"address":"test.local"}]}}]});
    apply(&mut ray, true, &opts).unwrap();
    assert_eq!(ray["dns"]["servers"][0]["domains"][0], "full:test.local");
    assert_eq!(
        ray["outbounds"][1]["streamSettings"]["sockopt"]["domainStrategy"],
        "UseIPv6"
    );
    let mut sb = json!({"inbounds":[],"outbounds":[{}]});
    apply(&mut sb, false, &opts).unwrap();
    assert_eq!(sb["route"]["default_domain_resolver"], "resolver");
    assert_eq!(
        sb["outbounds"][0]["domain_resolver"]["server"],
        "node-bootstrap"
    );
    assert_eq!(
        sb["outbounds"][1]["domain_resolver"]["strategy"],
        "ipv6_only"
    );
    assert!(check_custom_dns(&json!({"servers":[]}), false).is_err());
    assert!(
        check_custom_dns(
            &json!({"servers":[{"type":"hosts","path":"/tmp/test"}]}),
            false
        )
        .is_err()
    );
}

#[test]
fn local_rulesets() {
    let dir = tempfile::tempdir().unwrap();
    let mut opts = json!({"rules":[{"domain":["geosite:cn"],"outboundTag":"direct"},{"ip":["geoip:private"],"outboundTag":"direct"}],"srs_dir":dir.path()});
    let mut cfg = json!({"inbounds":[],"outbounds":[{}]});
    let mut ray = cfg.clone();
    apply(&mut ray, true, &opts).unwrap();
    assert_eq!(ray["routing"]["rules"][0]["domain"][0], "geosite:cn");
    assert!(apply(&mut cfg, false, &opts).is_err());
    for name in ["geoip-private.srs", "geosite-cn.srs"] {
        std::fs::write(dir.path().join(name), []).unwrap()
    }
    apply(&mut cfg, false, &opts).unwrap();
    assert_eq!(cfg["route"]["rule_set"].as_array().unwrap().len(), 2);
    assert_eq!(cfg["route"]["rules"][0]["rule_set"][0], "geosite-cn");
    opts["rules"][0]["domain"] = json!(["geosite:../file"]);
    assert!(convert(&opts["rules"][0], false).is_err());
}

#[test]
fn xray_tun_uses_separate_dns_only_when_explicit() {
    let mut opts = json!({"tun":true,"x_dns":{"servers":["1.1.1.1"]},"x_tun_dns":{"servers":["9.9.9.9"]},"happy_eyeballs":true,"final":"direct"});
    let engine = crate::Engine::Xray;
    let demo = crate::Profile::demo(6);
    assert!(engine.configured(&demo, 17808, &opts).is_err());
    opts["tun_engine"] = json!("xray");
    let cfg = engine.configured(&demo, 17808, &opts).unwrap();
    assert_eq!(cfg["dns"]["servers"][0], "9.9.9.9");
    assert_eq!(cfg["inbounds"][1]["protocol"], "tun");
    assert_eq!(
        cfg["outbounds"][0]["streamSettings"]["sockopt"]["happyEyeballs"]["maxConcurrentTry"],
        4
    );
    assert!(
        cfg["routing"]["rules"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["outboundTag"] == "dns-out")
    );
    if std::env::var_os("V2RN_CHECK_XRAY_TUN").is_some() {
        engine.validate(&cfg).unwrap()
    }
    opts["tun"] = json!(false);
    let regular = engine.configured(&demo, 17808, &opts).unwrap();
    assert_eq!(regular["inbounds"].as_array().unwrap().len(), 1);
    assert_eq!(regular["dns"]["servers"][0], "1.1.1.1");
}
#[test]
fn direct_dns_policy() {
    let mut v = json!({"direct_dns":"9.9.9.9","dns":"8.8.8.8","serve_stale":true,"rules":[{"domain":["domain:example.org"],"outboundTag":"direct","ruleType":2},{"domain":["full:www.example.net"],"outboundTag":"proxy","ruleType":1}]});
    let mut sb = json!({"inbounds":[],"outbounds":[{}]});
    let mut ray = sb.clone();
    apply(&mut sb, false, &v).unwrap();
    assert_eq!(sb["dns"]["rules"][0]["server"], "dns-direct");
    assert_eq!(sb["dns"]["rules"].as_array().unwrap().len(), 1);
    assert_eq!(sb["route"]["rules"].as_array().unwrap().len(), 1);
    assert_eq!(sb["dns"]["optimistic"], true);
    v["parallel_query"] = json!(true);
    v["expected_ips"] = json!("geoip:cn");
    apply(&mut ray, true, &v).unwrap();
    assert_eq!(ray["dns"]["servers"][0]["expectIPs"][0], "geoip:cn");
    assert_eq!(ray["dns"]["enableParallelQuery"], true);
    assert_eq!(ray["routing"]["rules"][0]["inboundTag"][0], "dns-direct");
    v["rules"][0]["port"] = json!("443");
    assert!(convert(&v["rules"][0], true).is_err());
}

// A policy can name another local profile. Only the GUI may bind that name
// to a session snapshot. The process-local token is never part of RuleSet JSON.
fn profile_token() -> &'static str {
    static TOKEN: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    TOKEN.get_or_init(|| uuid::Uuid::new_v4().to_string())
}
pub fn profile_name(rule: &Value) -> Option<&str> {
    rule["outboundTag"]
        .as_str()
        .filter(|s| !matches!(*s, "proxy" | "direct" | "block"))
}
#[cfg(any(feature = "desktop", test))]
pub fn bind_profiles(policy: &mut Value, profiles: &[crate::Profile]) -> Result<()> {
    let mut map = serde_json::Map::new();
    let rules = policy["rules"].as_array().ok_or("請選擇規則")?;
    for name in rules
        .iter()
        .filter(|v| v["enabled"] != false)
        .filter_map(profile_name)
    {
        if map.contains_key(name) {
            continue;
        }
        if map.len() >= 32 {
            return Err("最多支援 32 個額外出口");
        }
        let mut candidates = profiles.iter().filter(|p| p.name == name);
        let node = candidates
            .next()
            .ok_or("指定的出口節點不存在，請重新選擇")?;
        if candidates.next().is_some() {
            return Err("出口節點名稱重複，請先重新命名");
        }
        if !matches!(node.kind, 1 | 3..=12 | 14) || node.advanced {
            return Err("不支援自訂設定或群組作為出口");
        }
        map.insert(name.to_owned(), json!(node));
    }
    policy.as_object_mut().unwrap().remove("session_nodes");
    if !map.is_empty() {
        policy["session_nodes"] = json!({"session":profile_token(),"profiles":map})
    }
    Ok(())
}
fn linked_outbound(policy: &Value, name: &str, xray: bool) -> Result<Value> {
    let linked = &policy["session_nodes"];
    if linked["session"] != profile_token() {
        return Err("請在路由設定選取本機出口節點");
    }
    let node = serde_json::from_value::<crate::Profile>(linked["profiles"][name].clone())
        .map_err(|_| "此節點尚未綁定")?;
    let engine = if xray {
        crate::Engine::Xray
    } else {
        crate::Engine::Sing
    };
    engine.outbound(&node)
}
#[test]
fn session_targets_only() {
    let mut node = crate::Profile::demo(6);
    node.name = "backup".into();
    let mut opts = json!({"rules":[{"outboundTag":"backup","network":"tcp","ruleType":1},{"outboundTag":"backup","network":"udp","ruleType":1}]});
    let cfg = || json!({"inbounds":[],"outbounds":[{}]});
    assert!(apply(&mut cfg(), true, &opts).is_err());
    assert!(bind_profiles(&mut opts, &[node.clone(), node.clone()]).is_err());
    bind_profiles(&mut opts, &[node]).unwrap();
    assert!(!opts["rules"].to_string().contains("test-only"));
    for x in [false, true] {
        let mut config = cfg();
        apply(&mut config, x, &opts).unwrap();
        assert_eq!(config["outbounds"].as_array().unwrap().len(), 2);
        assert_eq!(config["outbounds"][1]["tag"], "route-profile-0");
        assert_eq!(
            config[if x { "routing" } else { "route" }]["rules"][0]
                [if x { "outboundTag" } else { "outbound" }],
            "route-profile-0"
        );
    }
    opts["session_nodes"]["session"] = json!("fake");
    assert!(apply(&mut cfg(), false, &opts).is_err());
}
