use super::{Engine, Profile, Value, json};
use base64::engine::general_purpose::STANDARD;

const BEGIN: &str = "-----BEGIN CERTIFICATE-----";
const END: &str = "-----END CERTIFICATE-----";

fn pem(der: &[u8]) -> String {
    let encoded = STANDARD.encode(der);
    let mut text = format!("{BEGIN}\\n");
    for chunk in encoded.as_bytes().chunks(64) {
        text.push_str(std::str::from_utf8(chunk).unwrap());
        text.push_str("\\n");
    }
    text.push_str(END);
    text
}

fn chain(text: &str) -> Result<Vec<Value>, &'static str> {
    let normalized = text.replace("\\n", "\n");
    let mut input = normalized.trim();
    let mut result = vec![];
    while !input.is_empty() {
        let (body, tail) = input
            .strip_prefix(BEGIN)
            .and_then(|s| s.split_once(END))
            .ok_or("憑證需使用 PEM，不能含私鑰")?;
        let der = STANDARD
            .decode(body.split_ascii_whitespace().collect::<String>())
            .map_err(|_| "憑證 Base64 無效")?;
        if der.first() != Some(&0x30) {
            return Err("憑證 DER 格式無效");
        }
        let normalized = pem(&der);
        result.push(
            json!({"usage":"verify","certificate":normalized.split("\\n").collect::<Vec<_>>()}),
        );
        input = tail.trim();
    }
    if result.is_empty() {
        return Err("憑證內容不可空白");
    }
    Ok(result)
}

pub fn configure(p: &Profile, tls: &mut Value) -> Result<(), &'static str> {
    let get = |key: &str| p.extra[key].as_str().unwrap_or_default();
    if !get("verify").is_empty() {
        if get("verify")
            .chars()
            .any(|c| c.is_control() || c.is_whitespace())
        {
            return Err("憑證驗證名稱不可包含空白");
        }
        tls["verifyPeerCertByName"] = json!(get("verify"))
    }
    if !get("ech").is_empty() {
        tls["echConfigList"] = json!(get("ech"))
    }
    if !get("cert").is_empty() {
        tls["certificates"] = json!(chain(get("cert"))?);
        tls["disableSystemRoot"] = json!(true);
    } else if !get("pin").is_empty() {
        let mut pins = Vec::new();
        for pin in get("pin").split(',') {
            let clean = pin.trim().replace(':', "");
            if clean.len() != 64 || !clean.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err("SHA-256 指紋需為 64 個十六進位字元");
            }
            pins.push(clean.to_ascii_lowercase());
        }
        tls["pinnedPeerCertSha256"] = json!(pins.join(","));
    }
    Ok(())
}

/// Resolve and perform an authenticated TLS handshake on a background worker.
/// This never sends HTTP, profile credentials, or proxy traffic.
#[cfg(feature = "desktop")]
pub fn fetch(
    host: &str,
    port: u16,
    sni: &str,
    full: bool,
) -> Result<(String, String), &'static str> {
    use rustls::{ClientConfig, ClientConnection, RootCertStore, pki_types::ServerName};
    use sha2::{Digest, Sha256};
    use std::{
        net::{TcpStream, ToSocketAddrs},
        sync::Arc,
        time::Duration,
    };
    let name = ServerName::try_from(if sni.is_empty() { host } else { sni }.to_owned())
        .map_err(|_| "無效 SNI")?;
    let mut roots = RootCertStore::empty();
    roots.add_parsable_certificates(rustls_native_certs::load_native_certs().certs);
    if roots.is_empty() {
        return Err("無法取得本機信任根憑證");
    }
    // Use the same ring provider as the desktop HTTP stack. Only authenticate the
    // certificate during this probe. The proxy core negotiates its own TLS.
    #[allow(
        deprecated,
        reason = "rustls ring currently has no post-quantum key exchange"
    )]
    let provider = rustls::crypto::ring::default_provider();
    let config = ClientConfig::builder_with_provider(Arc::new(provider))
        .with_safe_default_protocol_versions()
        .map_err(|_| "無法啟用安全 TLS 版本")?
        .with_root_certificates(roots)
        .with_no_client_auth();
    let timeout = Duration::from_secs(5);
    let mut socket = (host, port)
        .to_socket_addrs()
        .map_err(|_| "無法解析位址")?
        .take(3)
        .find_map(|a| TcpStream::connect_timeout(&a, timeout).ok())
        .ok_or("無法連線至伺服器")?;
    socket
        .set_read_timeout(Some(timeout))
        .and_then(|_| socket.set_write_timeout(Some(timeout)))
        .map_err(|_| "無法設定 TLS 逾時")?;
    let mut client = ClientConnection::new(Arc::new(config), name).map_err(|_| "無法設定 TLS")?;
    client
        .complete_io(&mut socket)
        .map_err(|_| "TLS 交握或憑證驗證失敗，未變更設定")?;
    let certs = client
        .peer_certificates()
        .filter(|s| !s.is_empty())
        .ok_or("對端未提供憑證")?;
    let fingerprint = format!("{:x}", Sha256::digest(certs[0].as_ref()));
    let text = certs
        .iter()
        .take(if full { certs.len() } else { 1 })
        .map(|v| pem(v.as_ref()))
        .collect::<Vec<_>>()
        .join("\\n");
    Ok((text, fingerprint))
}

#[test]
fn parse_certificates() {
    let encoded = pem(&[0x30, 1, 2]);
    assert_eq!(chain(&format!("{encoded}\n{encoded}")).unwrap().len(), 2);
    assert!(chain("-----BEGIN PRIVATE KEY-----").is_err());
    let mut p = Profile::demo(5);
    p.extra = json!({"pin":"AA:00"});
    assert!(configure(&p, &mut json!({})).is_err());
}

#[cfg(feature = "desktop")]
#[test]
#[ignore = "manual TLS handshake against example.com"]
fn fetch_test_chain() {
    let (cert, pin) = fetch("example.com", 443, "example.com", true).unwrap();
    assert_eq!(pin.len(), 64);
    let mut p = Profile::demo(5);
    p.extra = json!({"cert":cert,"pin":pin});
    let result = super::outbound(&p, true).unwrap();
    let tls = &result["streamSettings"]["tlsSettings"];
    assert_eq!(tls["disableSystemRoot"], true);
    assert!(tls["certificates"][0]["certificate"].is_array());
    assert!(super::share(&p).is_err());
    if let Some(bin) = std::env::var_os("XRAY_TEST_BIN") {
        use std::process::{Command, Stdio};
        let cfg = crate::Engine::Xray
            .configured(&p, 17808, &Value::Null)
            .unwrap();
        let mut child = Command::new(bin)
            .args(["run", "-test", "-format", "json", "-config", "stdin:"])
            .stdin(Stdio::piped())
            .spawn()
            .unwrap();
        serde_json::to_writer(child.stdin.take().unwrap(), &cfg).unwrap();
        assert!(child.wait().unwrap().success());
    }
}
