//! Mirror upstream InsecureNodeChecker. No network requests are made.
use super::{Engine, Profile};
use std::net::IpAddr;

pub fn insecure(p: &Profile, engine: Engine) -> bool {
    if !matches!(engine, Engine::Xray)
        || !matches!(p.kind, 5 | 6)
        || matches!(p.security.as_str(), "tls" | "reality")
        || (p.kind == 5
            && p.extra["encryption"]
                .as_str()
                .is_some_and(|v| !matches!(v, "" | "none")))
    {
        return false;
    }
    let host = p.host.trim();
    let host = host
        .strip_prefix('[')
        .and_then(|h| h.strip_suffix(']'))
        .unwrap_or(host);
    if let Ok(ip) = host.parse::<IpAddr>() {
        return match ip.to_canonical() {
            IpAddr::V4(ip) => !ip.is_loopback() && !ip.is_private() && !ip.is_link_local(),
            IpAddr::V6(ip) => {
                !ip.is_loopback() && !ip.is_unique_local() && !ip.is_unicast_link_local()
            }
        };
    }
    let domain = host.trim_end_matches('.');
    if !domain.contains('.')
        || domain.len() > 253
        || domain.split('.').any(|label| {
            label.is_empty()
                || label.len() > 63
                || label.starts_with('-')
                || label.ends_with('-')
                || !label
                    .chars()
                    .all(|c| c.is_alphanumeric() || c == '-' || c == '_')
        })
    {
        return false;
    }
    let name = domain.to_ascii_lowercase();
    ![
        "lan",
        "localdomain",
        "example",
        "invalid",
        "localhost",
        "test",
        "local",
        "home.arpa",
        "internal",
    ]
    .iter()
    .any(|suffix| name == *suffix || name.strip_suffix(suffix).is_some_and(|s| s.ends_with('.')))
}

#[test]
fn private_hosts() {
    let mut p = Profile::demo(5);
    p.security = "none".into();
    for host in [
        "",
        "intranet",
        "router.home.ARPA.",
        "service.localdomain",
        "home.lan",
        "a.test",
        "x.example",
        "x.invalid",
        "x.internal",
        "x.localhost",
        "x.local",
        "a b.com",
        "[::1]",
        "[::ffff:10.0.0.1]",
        "169.254.1.2",
        "10.1.2.3",
        "192.168.1.1",
        "172.16.0.1",
        "172.31.255.255",
        "fd12::1",
        "fe80::1",
        "127.0.0.2",
    ] {
        p.host = host.into();
        assert!(!insecure(&p, Engine::Xray), "{host}")
    }
    for host in [
        "example.com",
        "notlocal.example.org.",
        "1.1.1.1",
        "[::ffff:8.8.4.4]",
        "[2001:db8::2]",
        "172.32.0.1",
    ] {
        p.host = host.into();
        assert!(insecure(&p, Engine::Xray), "{host}");
        assert!(!insecure(&p, Engine::Sing))
    }
    p.extra = serde_json::json!({"encryption":"configured"});
    assert!(!insecure(&p, Engine::Xray));
    p.kind = 6;
    assert!(insecure(&p, Engine::Xray));
    p.security = "tls".into();
    assert!(!insecure(&p, Engine::Xray));
    p.kind = 1;
    p.security.clear();
    assert!(!insecure(&p, Engine::Xray));
}
