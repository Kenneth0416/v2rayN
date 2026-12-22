mod probe;
mod safety;
pub use safety::insecure;
pub const UDP_TARGETS: [&str; 8] = [
    "ntp:pool.ntp.org",
    "ntp:time.google.com",
    "dns:1.1.1.1",
    "dns:8.8.8.8",
    "dns:dns.google",
    "stun:stun.voztovoice.org",
    "stun:stun.cloudflare.com",
    "stun:stun.l.google.com:19302",
];
pub const IP_APIS: [&str; 6] = [
    "https://api.ip.sb/geoip",
    "https://api-ipv4.ip.sb/geoip",
    "https://api-ipv6.ip.sb/geoip",
    "https://api.ipapi.is",
    "https://api.internetdata.io/myip",
    "https://api.ip2location.io/",
];
use super::*;
use std::{
    net::TcpListener,
    process::{Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::Instant,
};

pub struct Test {
    pub rx: mpsc::Receiver<(usize, String)>,
    stop: Arc<AtomicBool>,
}
impl Drop for Test {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}
pub fn background(list: Vec<(usize, Profile)>, engine: Engine, mode: &'static str) -> Test {
    // The original FastRealping action queues the whole visible list,
    // then runs exactly the same HTTP latency probe as Realping.
    let mode = if mode == "fast" { "real" } else { mode };
    let (tx, rx) = mpsc::channel();
    let stop = Arc::new(AtomicBool::new(false));
    let settings = options::current();
    let count = settings.workers.min(list.len());
    let queue = Arc::new(Mutex::new(list.into_iter()));
    for _ in 0..count {
        let queue = queue.clone();
        let tx = tx.clone();
        let cancel = stop.clone();
        let prefs = settings.clone();
        thread::spawn(move || {
            while !cancel.load(Ordering::Relaxed) {
                let Some((i, p)) = queue.lock().expect("probe queue").next() else {
                    break;
                };
                let result =
                    measure(&p, engine, mode, &cancel, &prefs).unwrap_or_else(|| "失敗".into());
                if tx.send((i, result)).is_err() {
                    break;
                }
            }
        });
    }
    Test { rx, stop }
}
fn measure(
    p: &Profile,
    e: Engine,
    mode: &str,
    cancel: &AtomicBool,
    prefs: &options::Settings,
) -> Option<String> {
    let addr = TcpListener::bind("127.0.0.1:0").ok()?.local_addr().ok()?;
    let e = if matches!(p.kind, 2 | 13 | 101 | 102) && p.extra["engine"].is_string() {
        if p.extra["engine"] == "sing-box" {
            Engine::Sing
        } else {
            Engine::Xray
        }
    } else if p.kind != 14 && crate::protocols::xray_only(p) {
        Engine::Xray
    } else {
        prefs.preferred(p.kind, e)
    };
    let mut cfg = e
        .configured(p, addr.port(), &serde_json::Value::Null)
        .ok()?;
    prefs.apply_test(&mut cfg, e).ok()?;
    if mode == "udp" && matches!(e, Engine::Xray) {
        cfg["inbounds"][0]["settings"]["udp"] = serde_json::json!(true)
    }
    let mut proc = e.spawn_profile(p, &cfg).ok()?;
    let start = Instant::now();
    while std::net::TcpStream::connect_timeout(&addr, Duration::from_millis(100)).is_err() {
        if !proc.alive()
            || start.elapsed() > Duration::from_secs(4)
            || cancel.load(Ordering::Relaxed)
        {
            return None;
        }
        thread::sleep(Duration::from_millis(25));
    }
    let timeout = Duration::from_secs(prefs.timeout);
    if mode == "udp" {
        return probe::udp(addr, prefs.udp_target(), timeout, cancel);
    }
    if mode == "ipinfo" {
        return probe::ip(addr, prefs.ip_api(), timeout, cancel);
    }
    let mut out = vec![];
    for speed in [false, true] {
        if (speed && mode == "real") || (!speed && mode == "speed") {
            continue;
        }
        if !proc.alive() {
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
                "--max-time",
                &prefs.timeout.to_string(),
                "--noproxy",
                "",
                "--proxy",
                &format!("socks5h://{addr}"),
                "--output",
                if cfg!(windows) { "NUL" } else { "/dev/null" },
                "--write-out",
                if speed {
                    "%{speed_download}"
                } else {
                    "%{time_total}"
                },
                prefs.target(speed),
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        while child.try_wait().ok()?.is_none() {
            if cancel.load(Ordering::Relaxed) || !proc.alive() {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
            thread::sleep(Duration::from_millis(40))
        }
        let res = child.wait_with_output().ok()?;
        if !res.status.success() {
            return None;
        }
        let n = String::from_utf8(res.stdout).ok()?.parse::<f64>().ok()?;
        out.push(if speed {
            format!("{:.2} MB/s", n / 1e6)
        } else {
            format!("{:.0} ms", n * 1000.)
        })
    }
    Some(out.join(" · "))
}
pub fn decode_file(path: &std::path::Path) -> Result<String, &'static str> {
    use std::io::Read;
    const MAX: u64 = 32 * 1024 * 1024;
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .and_then(|f| f.take(MAX + 1).read_to_end(&mut bytes))
        .map_err(|_| "無法讀取圖片")?;
    if bytes.len() as u64 > MAX {
        return Err("圖片超過 32 MiB");
    }
    let text = decode(&bytes);
    if text.is_empty() {
        return Err("圖片無法解碼、尺寸過大或未找到 QR Code");
    }
    Ok(text)
}
pub fn decode(bytes: &[u8]) -> String {
    let Ok(mut reader) = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format()
    else {
        return String::new();
    };
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(16384);
    limits.max_image_height = Some(16384);
    limits.max_alloc = Some(128 * 1024 * 1024);
    reader.limits(limits);
    let Ok(im) = reader.decode() else {
        return String::new();
    };
    let mut prepared = rqrr::PreparedImage::prepare(im.to_luma8());
    prepared
        .detect_grids()
        .iter()
        .filter_map(|g| g.decode().ok().map(|v| v.1))
        .collect::<Vec<_>>()
        .join("\n")
}
pub fn screen() -> String {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let script = r#"Add-Type -AssemblyName System.Windows.Forms,System.Drawing
 $b=[System.Windows.Forms.SystemInformation]::VirtualScreen
 $bmp=[Drawing.Bitmap]::new($b.Width,$b.Height)
 $g=[Drawing.Graphics]::FromImage($bmp)
 $g.CopyFromScreen($b.Location,[Drawing.Point]::Empty,$b.Size)
 $ms=[IO.MemoryStream]::new()
 $bmp.Save($ms,[Drawing.Imaging.ImageFormat]::Png)
 $ms.WriteTo([Console]::OpenStandardOutput())"#;
        if let Ok(res) = Command::new("powershell.exe")
            .creation_flags(0x08000000)
            .args(["-NoProfile", "-NonInteractive", "-Command", script])
            .output()
        {
            return decode(&res.stdout);
        }
    }
    String::new()
}
pub fn code(link: String, extent: f32) -> impl IntoElement {
    let qr = qrcode::QrCode::new(link.as_bytes()).ok();
    gpui::canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            if let Some(qr) = qr {
                let w = qr.width();
                let unit = (bounds.size.width / ((w + 8) as f32)).floor();
                for x in 0..w {
                    for y in 0..w {
                        if qr[(x, y)] == qrcode::Color::Dark {
                            let offset = (bounds.size.width - unit * (w as f32)) * 0.5;
                            let origin = bounds.origin
                                + gpui::point(
                                    offset + unit * (x as f32),
                                    offset + unit * (y as f32),
                                );
                            window.paint_quad(gpui::fill(
                                Bounds::new(origin, size(unit, unit)),
                                rgb(0x101828),
                            ));
                        }
                    }
                }
            }
        },
    )
    .size(px(extent))
    .flex_none()
}
#[test]
fn qr_roundtrip() {
    let text = "trojan://test@example.invalid:443";
    let qr = qrcode::QrCode::new(text).unwrap();
    let n = qr.width();
    let im = image::GrayImage::from_fn((n as u32 + 8) * 6, (n as u32 + 8) * 6, |x, y| {
        let (a, b) = (x as usize / 6, y as usize / 6);
        image::Luma([
            if (4..n + 4).contains(&a)
                && (4..n + 4).contains(&b)
                && qr[(a - 4, b - 4)] == qrcode::Color::Dark
            {
                0
            } else {
                255
            },
        ])
    });
    use image::ImageFormat::{Bmp, Gif, Jpeg, Png};
    for format in [Png, Jpeg, Bmp, Gif] {
        let mut buf = std::io::Cursor::new(vec![]);
        image::DynamicImage::ImageLuma8(im.clone())
            .to_rgb8()
            .write_to(&mut buf, format)
            .unwrap();
        assert_eq!(decode(&buf.into_inner()), text);
    }
    assert!(decode(b"invalid").is_empty());
}
