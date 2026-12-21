//! Serve one PAC document on a temporary loopback port, only while enabled.
use std::{
    io::{BufRead, BufReader, Write},
    net::TcpListener,
    path::Path,
    sync::mpsc,
    time::Duration,
};
pub(super) struct Pac {
    pub port: u16,
    pub token: String,
    _stop: mpsc::Sender<()>,
}
fn body(port: u16, file: Option<&Path>) -> Result<String, &'static str> {
    if let Some(path) = file {
        let source = std::fs::read_to_string(path).map_err(|_| "無法讀取 PAC")?;
        if !source.contains("FindProxyForURL") || source.len() > 1024 * 1024 {
            return Err("無效或過大的 PAC");
        }
        return Ok(source.replace("__PROXY__", &format!("PROXY 127.0.0.1:{port}")));
    }
    Ok(format!(
        r#"function FindProxyForURL(url,host){{
 if(isPlainHostName(host)||host=="127.0.0.1"||host=="[::1]"||dnsDomainIs(host,".localhost"))return "DIRECT";
 return "PROXY 127.0.0.1:{port}";
}}"#
    ))
}
pub(super) fn serve(port: u16, file: Option<&Path>) -> Result<Pac, &'static str> {
    let doc = body(port, file)?;
    let sock = TcpListener::bind(("127.0.0.1", 0)).map_err(|_| "無法啟動 PAC")?;
    let port = sock.local_addr().map_err(|_| "無法取得 PAC 埠")?.port();
    sock.set_nonblocking(true).map_err(|_| "無法啟動 PAC")?;
    let token = uuid::Uuid::new_v4().simple().to_string();
    let prefix = format!("GET /{token}.pac HTTP/1.");
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        use std::io::Read;
        while matches!(
            rx.recv_timeout(Duration::from_millis(25)),
            Err(mpsc::RecvTimeoutError::Timeout)
        ) {
            let Ok((mut stream, _)) = sock.accept() else {
                continue;
            };
            let timeout = Some(Duration::from_millis(500));
            if stream.set_read_timeout(timeout).is_err()
                || stream.set_write_timeout(timeout).is_err()
            {
                continue;
            }
            let mut request = String::new();
            let mut input = BufReader::new((&stream).take(8192));
            if input.read_line(&mut request).is_err() || !request.starts_with(&prefix) {
                continue;
            }
            let mut line = String::new();
            while input.read_line(&mut line).is_ok_and(|n| n > 2) {
                line.clear()
            }
            let _ = write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: application/x-ns-proxy-autoconfig\r\nCache-Control: no-store\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{}",
                doc.len(),
                doc
            );
        }
    });
    Ok(Pac {
        port,
        token,
        _stop: tx,
    })
}
#[test]
fn local_document() {
    use std::{io::Read, net::TcpStream};
    let p = serve(9876, None).unwrap();
    let mut s = TcpStream::connect(("127.0.0.1", p.port)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
    write!(
        s,
        "GET /{}.pac HTTP/1.1\r\nHost: localhost\r\n\r\n",
        p.token
    )
    .unwrap();
    let mut buf = String::new();
    s.read_to_string(&mut buf).unwrap();
    assert!(buf.contains("PROXY 127.0.0.1:9876"));
    assert!(buf.contains("DIRECT"))
}
