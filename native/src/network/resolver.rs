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
    let mut doh = Vec::new();
    for address in raw.split(',').map(str::trim) {
        if values.len() >= 8 || values.contains(&address) {
            return Err("每組 DNS 最多八個且不可重複");
        }
        if address != "localhost" && !address.parse().is_ok_and(valid) {
            let url = url::Url::parse(address).map_err(|_| "無效的 DNS 位址")?;
            // URL serialization drops the default HTTPS port.
            let explicit_default = url.port().is_none()
                && address
                    .strip_suffix(":443/dns-query")
                    .is_some_and(|prefix| url.as_str().strip_suffix("/dns-query") == Some(prefix));
            if url.scheme() != "https"
                || !url.username().is_empty()
                || url.password().is_some()
                || url.port() == Some(0)
                || url.path() != "/dns-query"
                || url.query().is_some()
                || url.fragment().is_some()
                || (url.as_str() != address && !explicit_default)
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
                return Err("DNS 支援 IP、localhost 或 https://主機[:連接埠]/dns-query");
            }
            if doh.contains(&url) {
                return Err("每組 DNS 最多八個且不可重複");
            }
            doh.push(url);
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
        let server = if let Some(url) = url::Url::parse(address)
            .ok()
            .filter(|u| u.scheme() == "https")
        {
            let host = url.host_str().unwrap_or_default().trim_matches(['[', ']']);
            let mut v = json!({"type":"https","server":host,"path":"/dns-query","tag":tag});
            if let Some(port) = url.port() {
                v["server_port"] = json!(port);
            }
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
        "https://example.org:0/dns-query",
        "https://example.org:65536/dns-query",
        "https://example.org:08443/dns-query",
        "https://example.org/dns-query,https://example.org:443/dns-query",
        "http://a/dns-query",
        "224.0.0.1",
    ] {
        assert!(list(bad).is_err(), "{bad}");
    }
}

#[test]
fn doh_ports_are_separate_from_sing_box_hosts() {
    let group = list("https://example.org:8443/dns-query,https://[2606:4700:4700::1111]:9443/dns-query,https://dns.google:443/dns-query").unwrap();
    let mut servers = vec![];
    sing_servers(&mut servers, &group, "custom", false, true);
    assert_eq!(servers[0]["server"], "example.org");
    assert_eq!(servers[0]["server_port"], 8443);
    assert_eq!(servers[0]["domain_resolver"], "node-bootstrap");
    assert_eq!(servers[1]["server"], "2606:4700:4700::1111");
    assert_eq!(servers[1]["server_port"], 9443);
    assert!(servers[1].get("domain_resolver").is_none());
    assert_eq!(servers[2]["server"], "dns.google");
    assert!(servers[2].get("server_port").is_none());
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
