use crate::Profile;
use std::{
    collections::HashMap,
    io::Read,
    net::{TcpStream, ToSocketAddrs},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver},
    },
    time::{Duration, Instant},
};

const MAX_BYTES: usize = 8 * 1024 * 1024;
pub fn parse_file(path: &std::path::Path) -> std::io::Result<String> {
    let mut text = String::new();
    std::fs::File::open(path)?
        .take((MAX_BYTES + 1) as u64)
        .read_to_string(&mut text)?;
    Ok(text)
}
pub fn parse_text(text: &str) -> Result<Vec<Profile>, &'static str> {
    if text.len() > MAX_BYTES {
        return Err("訂閱內容超過 8 MiB");
    }
    let list = crate::protocols::parse_checked(text.trim_start_matches('\u{feff}').trim())?;
    if list.is_empty() {
        Err("未找到可用節點，請檢查分享連結、SIP008 或 WireGuard 設定。")
    } else {
        Ok(list)
    }
}

type Endpoint = (String, u16);
type Measurement = (Vec<usize>, Option<u64>);
pub struct Batch {
    rx: Receiver<Measurement>,
    stop: Arc<AtomicBool>,
    pub total: usize,
    pub done: usize,
}
impl Drop for Batch {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}
impl Batch {
    pub fn start(profiles: &[Profile], visible: &[usize]) -> Self {
        let mut jobs: HashMap<Endpoint, Vec<usize>> = HashMap::new();
        for &i in visible {
            let p = &profiles[i];
            if let Ok(port @ 1..=65535) = u16::try_from(p.port)
                && !p.host.is_empty()
                && !matches!(p.kind, 2 | 13 | 101 | 102)
            {
                jobs.entry((p.host.clone(), port)).or_default().push(i)
            }
        }
        let total = jobs.values().map(Vec::len).sum();
        let stop = Arc::new(AtomicBool::new(false));
        let (tx, rx) = mpsc::channel();
        let workers = jobs.len().min(super::options::current().workers);
        let queue = Arc::new(std::sync::Mutex::new(jobs.into_iter()));
        for _ in 0..workers {
            let queue = queue.clone();
            let stop = stop.clone();
            let tx = tx.clone();
            std::thread::spawn(move || {
                while !stop.load(Ordering::Relaxed) {
                    let Some(((host, port), indices)) = queue.lock().expect("TCP queue").next()
                    else {
                        break;
                    };
                    let value = connect(&host, port);
                    if tx.send((indices, value)).is_err() {
                        break;
                    }
                }
            });
        }
        Self {
            rx,
            stop,
            total,
            done: 0,
        }
    }
    pub fn poll(&mut self, values: &mut HashMap<usize, Option<u64>>) -> bool {
        loop {
            match self.rx.try_recv() {
                Ok((indices, value)) => {
                    self.done += indices.len();
                    for index in indices {
                        values.insert(index, value);
                    }
                }
                Err(mpsc::TryRecvError::Empty) => return false,
                Err(mpsc::TryRecvError::Disconnected) => return true,
            }
        }
    }
}
fn connect(host: &str, port: u16) -> Option<u64> {
    let addrs = (host.trim_matches(['[', ']']), port)
        .to_socket_addrs()
        .ok()?;
    let start = Instant::now();
    for addr in addrs.take(3) {
        let timeout = Duration::from_secs(3).checked_sub(start.elapsed())?;
        if TcpStream::connect_timeout(&addr, timeout).is_ok() {
            return Some(start.elapsed().as_millis().max(1) as u64);
        }
    }
    None
}
#[test]
fn loopback_probe_deduplicates_and_keeps_indices() {
    let socket = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let mut rows = vec![Profile::demo(4), Profile::demo(6), Profile::demo(5)];
    for p in &mut rows {
        p.host = "127.0.0.1".into();
        p.port = socket.local_addr().unwrap().port().into();
    }
    let mut batch = Batch::start(&rows, &[0, 2]);
    let mut result = HashMap::new();
    let deadline = Instant::now() + Duration::from_secs(5);
    while !batch.poll(&mut result) {
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(result.len(), 2);
    assert!(result[&0].is_some());
    assert_eq!(result[&0], result[&2]);
}
