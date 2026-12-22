use crate::{Engine, Profile};
use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    thread,
    time::{Duration, Instant},
};

const LIMIT: Duration = Duration::from_secs(5);
pub fn run() {
    for e in [Engine::Xray, Engine::Sing] {
        println!("{} loopback", e.name());
        let addr = TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap();
        let mock = TcpListener::bind("127.0.0.1:0").unwrap();
        mock.set_nonblocking(true).unwrap();
        let mut p = Profile::demo(10);
        p.host = "127.0.0.1".into();
        p.port = mock.local_addr().unwrap().port().into();
        let mut session = e.start(&p, addr.port()).unwrap();
        let deadline = Instant::now() + LIMIT;
        let mut client = loop {
            assert!(Instant::now() < deadline && session.alive(), "core failed");
            if let Ok(c) = TcpStream::connect_timeout(&addr, Duration::from_millis(100)) {
                break c;
            }
        };
        client.set_read_timeout(Some(LIMIT)).unwrap();
        client.write_all(&[5, 1, 0]).unwrap();
        let mut hello = [0; 2];
        client.read_exact(&mut hello).unwrap();
        assert_eq!(hello, [5, 0]);
        client
            .write_all(&[5, 1, 0, 1, 192, 0, 2, 1, 1, 187])
            .unwrap();
        let mut server = loop {
            assert!(Instant::now() < deadline, "no request");
            if let Ok((c, _)) = mock.accept() {
                break c;
            }
            thread::sleep(Duration::from_millis(10));
        };
        server.set_nonblocking(false).unwrap();
        server.set_read_timeout(Some(LIMIT)).unwrap();
        let mut req = Vec::new();
        let mut b = [0];
        while !req.ends_with(b"\r\n\r\n") {
            assert!(req.len() < 8192);
            server.read_exact(&mut b).unwrap();
            req.push(b[0]);
        }
        assert!(req.starts_with(b"CONNECT 192.0.2.1:443 "));
        server.write_all(b"HTTP/1.1 200 OK\r\n\r\n").unwrap();
        let mut reply = [0; 4];
        client.read_exact(&mut reply).unwrap();
        assert_eq!(&reply[..2], &[5, 0]);
        let len = match reply[3] {
            1 => 6,
            4 => 18,
            _ => panic!("unexpected reply"),
        };
        client.read_exact(&mut vec![0; len]).unwrap();
        client.write_all(b"ping").unwrap();
        server.read_exact(&mut reply).unwrap();
        assert_eq!(&reply, b"ping");
        server.write_all(b"pong").unwrap();
        client.read_exact(&mut reply).unwrap();
        assert_eq!(&reply, b"pong");
        drop(client);
        drop(server);
        // Exercise HTTP CONNECT on the very same port used by SOCKS5.
        let mut http = TcpStream::connect_timeout(&addr, LIMIT).unwrap();
        http.set_read_timeout(Some(LIMIT)).unwrap();
        http.write_all(b"CONNECT 192.0.2.1:443 HTTP/1.1\r\nHost: 192.0.2.1:443\r\n\r\n")
            .unwrap();
        let deadline = Instant::now() + LIMIT;
        let mut peer = loop {
            assert!(Instant::now() < deadline, "HTTP mixed inbound unavailable");
            if let Ok((c, _)) = mock.accept() {
                break c;
            }
            thread::sleep(Duration::from_millis(10));
        };
        peer.set_nonblocking(false).unwrap();
        peer.set_read_timeout(Some(LIMIT)).unwrap();
        fn headers(stream: &mut TcpStream) -> Vec<u8> {
            let mut buf = vec![];
            let mut byte = [0];
            while !buf.ends_with(b"\r\n\r\n") {
                assert!(buf.len() < 8192);
                stream.read_exact(&mut byte).unwrap();
                buf.push(byte[0]);
            }
            buf
        }
        assert!(headers(&mut peer).starts_with(b"CONNECT 192.0.2.1:443 "));
        peer.write_all(b"HTTP/1.1 200 OK\r\n\r\n").unwrap();
        assert!(headers(&mut http).starts_with(b"HTTP/1.1 200"));
        http.write_all(b"ping").unwrap();
        peer.read_exact(&mut reply).unwrap();
        assert_eq!(&reply, b"ping");
        drop(http);
        drop(peer);
        drop(session);
        drop(TcpListener::bind(addr).expect("listener leaked"));
    }
}
