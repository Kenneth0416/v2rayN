use super::*;

fn valid(ip: IpAddr) -> bool {
    !ip.is_unspecified() && !ip.is_multicast()
}

pub(super) fn bootstrap(v: &Value) -> Result<&str> {
    v.as_str()
        .filter(|s| *s == "localhost" || s.parse().is_ok_and(valid))
        .ok_or("啟始 DNS 必須為 IP 或 localhost")
}

pub(super) fn list(raw: &str) -> Result<Vec<&str>> {
    let mut values = vec![];
    for address in raw.split(',').map(str::trim) {
        if values.len() >= 8 || values.contains(&address) {
            return Err("每組 DNS 最多八個且不可重複");
        }
        if address != "localhost" && !address.parse().is_ok_and(valid) {
            let url = url::Url::parse(address).map_err(|_| "無效的 DNS 位址")?;
            if url.scheme() != "https"
                || !url.username().is_empty()
                || url.password().is_some()
                || url.port().is_some()
                || url.path() != "/dns-query"
                || url.query().is_some()
                || url.fragment().is_some()
                || url.as_str() != address
                || address.contains('@')
                || match url.host() {
                    Some(url::Host::Domain(d)) => d.split('.').any(|label| {
                        label.is_empty()
                            || label.len() > 63
                            || !label
                                .bytes()
                                .all(|c| c.is_ascii_alphanumeric() || c == b'-')
                    }),
                    Some(url::Host::Ipv4(ip)) => !valid(ip.into()),
                    Some(url::Host::Ipv6(ip)) => !valid(ip.into()),
                    None => true,
                }
            {
                return Err("DNS 支援 IP、localhost 或 https://主機/dns-query");
            }
        }
        values.push(address)
    }
    Ok(values)
}

pub(super) fn sing_servers(
    servers: &mut Vec<Value>,
    list: &[&str],
    base: &str,
    tcp: bool,
    bootstrap: bool,
) -> Vec<String> {
    let mut tags = vec![];
    for (i, &address) in list.iter().enumerate() {
        let tag = if i == 0 {
            base.to_owned()
        } else {
            format!("{base}-{i}")
        };
        let server = if let Some(host) = address
            .strip_prefix("https://")
            .and_then(|s| s.strip_suffix("/dns-query"))
        {
            let host = host.trim_matches(['[', ']']);
            let mut v = json!({"type":"https","server":host,"path":"/dns-query","tag":tag});
            if host.parse::<IpAddr>().is_err() {
                v["domain_resolver"] = json!(if bootstrap {
                    "node-bootstrap"
                } else {
                    if !servers.iter().any(|v| v["tag"] == "dns-local") {
                        servers.push(json!({"type":"local","tag":"dns-local"}));
                    }
                    "dns-local"
                });
            }
            if base == "custom" {
                v["detour"] = json!("proxy")
            }
            v
        } else if address == "localhost" {
            json!({"type":"local","tag":tag})
        } else {
            json!({"type":if tcp{"tcp"}else{"udp"},"tag":tag,"server":address})
        };
        servers.push(server);
        tags.push(tag);
    }
    tags
}

// Match the upstream evaluate/respond sequence, including the final fallback group.
pub(super) fn sing_rules(rules: &mut Vec<Value>, mut rule: Value, tags: &[String], parallel: bool) {
    if tags.len() == 1 {
        rule["action"] = json!("route");
        rule["server"] = json!(tags[0]);
        rules.push(rule);
        return;
    }
    let index = rules.len();
    let mut pending = vec![];
    for server in tags {
        let tag = format!("{server}-{index}");
        rule["action"] = json!("evaluate");
        rule["server"] = json!(server);
        rule["tag"] = json!(tag);
        rules.push(rule.clone());
        let mut response = json!({"action":"respond","match_response":tag});
        if parallel {
            response["race"] = json!(true);
            pending.push(response);
        } else {
            rules.push(response);
        }
    }
    rules.extend(pending)
}

#[test]
fn rejects_invalid_resolver_groups() {
    for bad in [
        "",
        "1.1.1.1,",
        "localhost,localhost",
        "https://u:p@a/dns-query",
        "https://0.0.0.0/dns-query",
        "https://example.org/dns-query#test",
        "https://example.org/dns-query?x=y",
        "http://a/dns-query",
        "224.0.0.1",
    ] {
        assert!(list(bad).is_err(), "{bad}");
    }
}

#[test]
#[ignore = "requires bundled cores"]
fn upstream_resolvers_validate() {
    for engine in [crate::Engine::Sing, crate::Engine::Xray] {
        for parallel in [true, false] {
            for bootstrap in ["localhost", "119.29.29.29"] {
                let opts = json!({"dns":"https://cloudflare-dns.com/dns-query,https://dns.google/dns-query,8.8.8.8","direct_dns":"119.29.29.29,223.5.5.5,https://doh.pub/dns-query","direct":["example.org"],"bootstrap":bootstrap,"parallel_query":parallel,"common_hosts":true});
                let cfg = engine
                    .configured(&crate::Profile::demo(6), 17808, &opts)
                    .unwrap();
                engine.validate(&cfg).unwrap();
            }
        }
    }
}
