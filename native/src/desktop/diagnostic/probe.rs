//! Probes must use the test core, never the workstation's own DNS or UDP route.
use super::{AtomicBool, Command, Duration, Instant, Ordering, Stdio, thread};
use std::{
    io::{Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpStream, UdpSocket},
};

fn request(kind: &str) -> Option<(u16, Vec<u8>)> {
    let nonce = uuid::Uuid::new_v4();
    let id = nonce.as_bytes();
    match kind {
        "ntp" => {
            let mut q = vec![0; 48];
            q[0] = 0x23;
            q[40..].copy_from_slice(&id[..8]);
            Some((123, q))
        }
        "dns" => {
            let mut q = id[..2].to_vec();
            q.extend_from_slice(
                b"\x01\x00\x00\x01\x00\x00\x00\x00\x00\x00\x07example\x03com\x00\x00\x01\x00\x01",
            );
            Some((53, q))
        }
        "stun" => {
            let mut q = vec![0, 1, 0, 0, 0x21, 0x12, 0xa4, 0x42];
            q.extend_from_slice(&id[..12]);
            Some((3478, q))
        }
        _ => None,
    }
}
fn response(kind: &str, q: &[u8], answer: &[u8]) -> bool {
    match kind {
        "ntp" => {
            answer.len() >= 48
                && answer[0] & 7 == 4
                && (1..=15).contains(&answer[1])
                && answer[24..32] == q[40..48]
        }
        "dns" => {
            answer.len() >= q.len()
                && answer[..2] == q[..2]
                && answer[2] & 0x80 != 0
                && answer[3] & 15 == 0
                && answer[12..q.len()] == q[12..]
        }
        "stun" => {
            answer.len() >= 20
                && answer[..2] == [1, 1]
                && answer[4..20] == q[4..20]
                && u16::from_be_bytes([answer[2], answer[3]]) as usize == answer.len() - 20
        }
        _ => false,
    }
}
fn payload(buf: &[u8], port: u16) -> Option<&[u8]> {
    if buf.get(..3)? != [0, 0, 0] {
        return None;
    }
    let i = match buf.get(3)? {
        1 => 8,
        4 => 20,
        3 => 5 + *buf.get(4)? as usize,
        _ => return None,
    };
    if buf.get(i..i + 2)? != port.to_be_bytes() {
        return None;
    }
    buf.get(i + 2..)
}
pub(super) fn udp(
    addr: SocketAddr,
    target: &str,
    timeout: Duration,
    cancel: &AtomicBool,
) -> Option<String> {
    let (kind, host) = target.split_once(':')?;
    let (default, q) = request(kind)?;
    let (host, port) = if let Some((h, p)) = host.rsplit_once(':') {
        (h, p.parse::<u16>().ok()?)
    } else {
        (host, default)
    };
    let mut control = TcpStream::connect_timeout(&addr, Duration::from_secs(1)).ok()?;
    control
        .set_read_timeout(Some(Duration::from_secs(2)))
        .ok()?;
    control
        .set_write_timeout(Some(Duration::from_secs(2)))
        .ok()?;
    control.write_all(&[5, 1, 0]).ok()?;
    let mut hello = [0; 2];
    control.read_exact(&mut hello).ok()?;
    if hello != [5, 0] {
        return None;
    }
    control.write_all(&[5, 3, 0, 1, 0, 0, 0, 0, 0, 0]).ok()?;
    let mut reply = [0; 10];
    control.read_exact(&mut reply).ok()?;
    if reply[..4] != [5, 0, 0, 1] {
        return None;
    }
    let ip = Ipv4Addr::new(reply[4], reply[5], reply[6], reply[7]);
    if !ip.is_loopback() && !ip.is_unspecified() {
        return None;
    }
    let relay = u16::from_be_bytes([reply[8], reply[9]]);
    let socket = UdpSocket::bind("127.0.0.1:0").ok()?;
    socket.connect((Ipv4Addr::LOCALHOST, relay)).ok()?;
    socket
        .set_read_timeout(Some(Duration::from_millis(150)))
        .ok()?;
    let mut packet = vec![0, 0, 0];
    if let Ok(ip) = host.parse::<Ipv4Addr>() {
        packet.push(1);
        packet.extend_from_slice(&ip.octets())
    } else {
        packet.extend_from_slice(&[3, host.len().try_into().ok()?]);
        packet.extend_from_slice(host.as_bytes());
    }
    packet.extend_from_slice(&port.to_be_bytes());
    packet.extend_from_slice(&q);
    let start = Instant::now();
    socket.send(&packet).ok()?;
    let mut buf = [0; 4096];
    while !cancel.load(Ordering::Relaxed) && start.elapsed() < timeout {
        match socket.recv(&mut buf) {
            Ok(n) if payload(&buf[..n], port).is_some_and(|a| response(kind, &q, a)) => {
                return Some(format!("UDP {} ms", start.elapsed().as_millis()));
            }
            Ok(_) => {}
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) => {}
            Err(_) => return None,
        }
    }
    None
}

fn describe(body: &[u8]) -> Option<String> {
    let v = serde_json::from_slice::<serde_json::Value>(body).ok()?;
    let get = |keys: &[&str]| keys.iter().find_map(|key| v.pointer(key)?.as_str());
    let ip = get(&["/ip", "/ip_address", "/query"])?
        .parse::<std::net::IpAddr>()
        .ok()?;
    let mut fields = vec![ip.to_string()];
    for field in [
        get(&[
            "/country_code",
            "/countryCode",
            "/location/country_code",
            "/country",
        ]),
        get(&["/city", "/location/city"]),
    ]
    .into_iter()
    .flatten()
    {
        if !field.is_empty()
            && field
                .chars()
                .all(|c| c.is_alphanumeric() || " .-'".contains(c))
        {
            fields.push(field.chars().take(32).collect())
        }
    }
    Some(fields.join(" · "))
}
pub(super) fn ip(
    addr: SocketAddr,
    target: &str,
    timeout: Duration,
    cancel: &AtomicBool,
) -> Option<String> {
    if !super::IP_APIS.contains(&target) {
        return None;
    }
    #[cfg(windows)]
    let mut cmd = Command::new(
        std::path::PathBuf::from(std::env::var_os("SystemRoot")?).join("System32/curl.exe"),
    );
    #[cfg(not(windows))]
    let mut cmd = Command::new("curl");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let mut child = cmd
        .args([
            "-q",
            "--silent",
            "--fail",
            "--proto",
            "=https",
            "--max-time",
            &timeout.as_secs().max(1).to_string(),
            "--max-filesize",
            "65536",
            "--noproxy",
            "",
            "--proxy",
            &format!("socks5h://{addr}"),
            target,
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let pipe = child.stdout.take()?;
    let reader = thread::spawn(move || {
        let mut data = vec![];
        pipe.take(65537).read_to_end(&mut data).ok()?;
        Some(data)
    });
    let start = Instant::now();
    while child.try_wait().ok()?.is_none() {
        if cancel.load(Ordering::Relaxed) || start.elapsed() > timeout + Duration::from_secs(1) {
            let _ = child.kill();
            let _ = child.wait();
            return None;
        }
        thread::sleep(Duration::from_millis(50))
    }
    if !child.wait().ok()?.success() {
        return None;
    }
    let bytes = reader.join().ok()??;
    if bytes.len() > 65536 {
        return None;
    }
    describe(&bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn metadata() {
        assert_eq!(
            describe(br#"{"ip":"203.0.113.9","location":{"country_code":"TW","city":"Taipei"}}"#)
                .unwrap(),
            "203.0.113.9 · TW · Taipei"
        );
        assert!(describe(br#"{"ip":"not an ip"}"#).is_none());
        assert_eq!(
            describe(br#"{"ip":"::1","city":"invalid\rdata"}"#).unwrap(),
            "::1"
        );
    }
    #[test]
    fn packet_checks() {
        for kind in ["ntp", "stun", "dns"] {
            let (_, q) = request(kind).unwrap();
            assert!(!response(kind, &q, &q));
            assert!(!response(kind, &q, &[]));
        }
        for n in 0..24 {
            assert!(payload(&vec![0; n], 53).is_none())
        }
    }
    #[test]
    #[ignore = "requires V2RAYN_TEST_CORES, only contacts a temporary loopback DNS responder"]
    fn udp_live() {
        use crate::{Engine, Profile};
        use serde_json::{Value, json};
        for engine in [Engine::Xray, Engine::Sing] {
            let server = UdpSocket::bind("127.0.0.1:0").unwrap();
            server
                .set_read_timeout(Some(Duration::from_secs(4)))
                .unwrap();
            let port = server.local_addr().unwrap().port();
            let t = thread::spawn(move || {
                let mut packet = [0; 512];
                let (n, peer) = server.recv_from(&mut packet).unwrap();
                packet[2] |= 0x80;
                server.send_to(&packet[..n], peer).unwrap();
            });
            let addr = std::net::TcpListener::bind("127.0.0.1:0")
                .unwrap()
                .local_addr()
                .unwrap();
            let mut cfg = engine
                .configured(&Profile::demo(4), addr.port(), &Value::Null)
                .unwrap();
            cfg["outbounds"][0] = match engine {
                Engine::Xray => {
                    cfg["inbounds"][0]["settings"]["udp"] = json!(true);
                    json!({"protocol":"freedom"})
                }
                Engine::Sing => json!({"type":"direct"}),
            };
            let mut core = engine.spawn(&cfg, false).unwrap();
            for _ in 0..60 {
                if TcpStream::connect_timeout(&addr, Duration::from_millis(50)).is_ok() {
                    break;
                }
                thread::sleep(Duration::from_millis(40))
            }
            assert!(core.alive());
            assert!(
                udp(
                    addr,
                    &format!("dns:127.0.0.1:{port}"),
                    Duration::from_secs(3),
                    &AtomicBool::new(false)
                )
                .is_some(),
                "{}",
                engine.name()
            );
            t.join().unwrap()
        }
    }
}
