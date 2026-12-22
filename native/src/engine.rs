#[cfg(any(windows, test))]
mod assets;
#[path = "protocols/custom_config.rs"]
mod custom;
use crate::profile::Profile;
use serde_json::{Value, json};
use std::{
    path::PathBuf,
    process::{Child, Command, Stdio},
};

#[derive(Clone, Copy)]
pub enum Engine {
    Xray,
    Sing,
}
pub type Result<T> = std::result::Result<T, &'static str>;
impl Engine {
    pub fn name(self) -> &'static str {
        match self {
            Self::Xray => "Xray",
            Self::Sing => "sing-box",
        }
    }
    pub(crate) fn binary(self) -> Result<PathBuf> {
        #[cfg(windows)]
        let locks: Value = serde_json::from_str(include_str!("../compatibility.json")).unwrap();
        #[cfg(windows)]
        let entry = locks
            .as_array()
            .unwrap()
            .iter()
            .find(|x| x["exe"] == format!("{}.exe", self.name().to_lowercase()))
            .ok_or("找不到核心版本")?;
        #[cfg(not(windows))]
        let exe = std::env::current_exe()
            .map_err(|_| "找不到程式")?
            .with_file_name("cores")
            .join(self.name().to_lowercase());
        #[cfg(windows)]
        let exe = std::env::current_exe()
            .map_err(|_| "找不到程式")?
            .with_file_name("cores")
            .join(entry["tag"].as_str().unwrap())
            .join(entry["exe"].as_str().unwrap());
        #[cfg(all(test, windows))]
        let exe = if let Some(root) = std::env::var_os("V2RAYN_TEST_CORES") {
            PathBuf::from(root)
                .join(entry["tag"].as_str().unwrap())
                .join(entry["exe"].as_str().unwrap())
        } else {
            exe
        };
        if !exe.is_file() {
            return Err("請先執行安裝腳本取得核心");
        }
        Ok(exe)
    }
    pub(crate) fn outbound(self, p: &Profile) -> Result<Value> {
        if p.kind == 9 && matches!(self, Self::Sing) {
            return Err("WireGuard 在 sing-box 需要 Endpoint");
        }
        if matches!(p.kind, 2 | 13) {
            return custom::outbound(self, p);
        }
        if !p.extra.is_null() {
            return crate::protocols::outbound(p, matches!(self, Self::Xray));
        }
        if p.advanced
            || !matches!(p.network.as_str(), "" | "tcp" | "raw")
            || !matches!(
                (p.kind, p.security.as_str()),
                (4 | 10, "" | "none") | (5 | 6, "tls")
            )
        {
            return Err("此節點含未支援的協定或進階設定");
        }
        if !(1..=65535).contains(&p.port)
            || p.host.trim().is_empty()
            || p.host.chars().any(char::is_whitespace)
        {
            return Err("位址或連接埠無效");
        }
        let tls = matches!(p.kind, 5 | 6);
        if p.kind == 5 && uuid::Uuid::parse_str(&p.password).is_err() {
            return Err("VLESS 需要有效 UUID");
        }
        if (tls && (p.password.is_empty() || !p.user.is_empty()))
            || (!tls && p.password.is_empty() != p.user.is_empty())
        {
            return Err("帳號或密碼不完整");
        }
        let protocol = match p.kind {
            4 => "socks",
            5 => "vless",
            10 => "http",
            _ => "trojan",
        };
        let sni = if p.sni.is_empty() { &p.host } else { &p.sni };
        Ok(match self {
            Self::Xray => {
                let mut server = json!({"address":p.host,"port":p.port});
                if tls {
                    server["password"] = json!(p.password)
                } else if !p.user.is_empty() {
                    server["users"] = json!([{"user":p.user,"pass":p.password}])
                }
                let mut out = json!({"protocol":protocol,"settings":{"servers":[server]}});
                if tls {
                    if p.kind == 5 {
                        out["settings"] = json!({"vnext":[{"address":p.host,"port":p.port,"users":[{"id":p.password,"encryption":"none"}]}]});
                    }
                    out["streamSettings"] =
                        json!({"network":"tcp","security":"tls","tlsSettings":{"serverName":sni}})
                }
                out
            }
            Self::Sing => {
                let mut out = json!({"type":protocol,"server":p.host,"server_port":p.port});
                if tls {
                    out["tls"] = json!({"enabled":true,"server_name":sni});
                    out[if p.kind == 5 { "uuid" } else { "password" }] = json!(p.password)
                } else if !p.user.is_empty() {
                    out["username"] = json!(p.user);
                    out[if p.kind == 5 { "uuid" } else { "password" }] = json!(p.password)
                }
                out
            }
        })
    }

    fn config(self, p: &Profile, local: u16) -> Result<Value> {
        let out = self.outbound(p)?;
        let inbound = match self {
            Self::Xray => {
                json!({"protocol":"mixed","listen":"127.0.0.1","port":local,"settings":{"auth":"noauth","udp":false}})
            }
            Self::Sing => json!({"type":"mixed","listen":"127.0.0.1","listen_port":local}),
        };
        Ok(json!({"inbounds":[inbound],"outbounds":[out]}))
    }
    pub(crate) fn spawn(self, cfg: &Value, check: bool) -> Result<Session> {
        if !check && has_tun(cfg) && !tun_authorized() {
            return Err("請使用狀態列 TUN 開關或 --network 搭配 --allow-tun 明確授權");
        }
        let mut cmd = Command::new(self.binary()?);
        #[cfg(windows)]
        if matches!(self, Self::Xray) {
            let root = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
            assets::configure(&mut cmd, root.as_deref(), cfg["__region_assets"].as_str());
        }
        #[cfg(feature = "desktop")]
        let prepared = if cfg.get("__region_assets").is_some() {
            Some(crate::network::region_assets::prepare(
                cfg,
                &mut cmd,
                matches!(self, Self::Xray),
            )?)
        } else {
            None
        };
        #[cfg(feature = "desktop")]
        let cfg = prepared.as_ref().unwrap_or(cfg);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000);
        }
        cmd.stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        match (self, check) {
            (Self::Xray, true) => cmd.args(["run", "-test"]),
            (Self::Sing, true) => cmd.arg("check"),
            _ => cmd.arg("run"),
        };
        match self {
            Self::Xray => cmd.args(["-c", "stdin:", "-format", "json"]),
            Self::Sing => cmd.args(["-c", "stdin"]),
        };
        let mut session = Session {
            companion: None,
            child: cmd.spawn().map_err(|_| "無法啟動核心")?,
            #[cfg(windows)]
            job: None,
        };
        #[cfg(windows)]
        {
            session.job = Some(crate::job::attach(&session.child).map_err(|_| "無法隔離核心程序")?);
        }
        // The core cannot process credentials until attached to its lifetime guard.
        let input = session.child.stdin.take().ok_or("核心輸入不可用")?;
        use std::io::Write;
        let mut writer = std::io::BufWriter::new(input);
        serde_json::to_writer(&mut writer, cfg).map_err(|_| "寫入設定失敗")?;
        writer.flush().map_err(|_| "核心輸入失敗")?;
        drop(writer);
        Ok(session)
    }
    pub fn validate(self, cfg: &Value) -> Result<()> {
        #[cfg(windows)]
        if matches!(self, Self::Sing)
            && cfg["outbounds"]
                .as_array()
                .is_some_and(|v| v.iter().any(|o| o["type"] == "naive"))
            && !self.binary()?.with_file_name("libcronet.dll").is_file()
        {
            return Err("Naive 需要完整的 sing-box 套件，缺少 libcronet.dll");
        }
        let mut probe = self.spawn(cfg, true)?;
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(12);
        loop {
            if let Some(status) = probe.child.try_wait().map_err(|_| "無法查詢核心")? {
                return if status.success() {
                    Ok(())
                } else {
                    Err("核心拒絕此設定")
                };
            }
            if std::time::Instant::now() >= deadline {
                return Err("核心檢查逾時");
            }
            std::thread::sleep(std::time::Duration::from_millis(15));
        }
    }
    pub fn configured(self, p: &Profile, local: u16, options: &Value) -> Result<Value> {
        if p.kind == 9 && matches!(self, Self::Sing) {
            let endpoint = crate::protocols::outbound(p, false)?;
            return custom::endpoint_config(self, endpoint, local, options);
        }
        if matches!(p.kind, 2 | 13) {
            return custom::config(self, p, local, options);
        }
        if matches!(p.kind, 101 | 102) {
            return crate::groups::config(self, p, local, options);
        }
        let mut cfg = self.config(p, local)?;
        crate::network::apply(&mut cfg, matches!(self, Self::Xray), options)?;
        Ok(cfg)
    }
    pub fn start(self, p: &Profile, local: u16) -> Result<Session> {
        let cfg = self.configured(p, local, crate::OPTIONS.get().unwrap_or(&Value::Null))?;
        self.validate(&cfg)?;
        self.spawn_profile(p, &cfg)
    }
    pub fn spawn_profile(self, p: &Profile, cfg: &Value) -> Result<Session> {
        if tun_authorized() && !has_tun(cfg) {
            return Err("要求使用 TUN，但設定沒有 TUN 入站，已中止啟動");
        }
        let mut companion = None;
        if p.kind == 2 && custom::port(p)? != 0 {
            let port = custom::port(p)?;
            let check = std::net::TcpListener::bind(("127.0.0.1", port))
                .map_err(|_| "前置連接埠已被使用")?;
            let original = custom::complete(self, p, port)?;
            self.validate(&original)?;
            drop(check);
            let mut inner = self.spawn(&original, false)?;
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(4);
            let addr = std::net::SocketAddr::from(([127, 0, 0, 1], custom::port(p)?));
            loop {
                if !inner.alive() || std::time::Instant::now() >= deadline {
                    return Err("自訂核心未就緒");
                }
                if std::net::TcpStream::connect_timeout(&addr, std::time::Duration::from_millis(80))
                    .is_ok()
                {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            companion = Some(Box::new(inner));
        }
        let mut session = self.spawn(cfg, false)?;
        session.companion = companion;
        Ok(session)
    }
}
// GUI consent applies only on this window's event thread. Background probes and
// subscription work must never inherit permission to create a virtual interface.
#[cfg(feature = "desktop")]
thread_local! {
    static GUI_TUN: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
}
#[cfg(feature = "desktop")]
pub(crate) fn set_gui_tun(enabled: bool) {
    GUI_TUN.set(Some(enabled))
}
pub(crate) fn tun_authorized() -> bool {
    #[cfg(feature = "desktop")]
    if let Some(enabled) = GUI_TUN.get() {
        return enabled;
    }
    crate::OPTIONS.get().is_some_and(|o| o["tun"] == true)
}
pub(crate) fn has_tun(cfg: &Value) -> bool {
    cfg["inbounds"].as_array().is_some_and(|ins| {
        ins.iter().any(|v| {
            ["type", "protocol"].iter().any(|k| {
                v[*k]
                    .as_str()
                    .is_some_and(|s| s.trim().eq_ignore_ascii_case("tun"))
            })
        })
    })
}
#[test]
fn reject_implicit_tun() {
    for cfg in [
        json!({"inbounds":[{"type":"tun"}]}),
        json!({"inbounds":[{"protocol":"TUN"}]}),
    ] {
        assert!(has_tun(&cfg));
        assert!(!tun_authorized());
    }
    assert!(!has_tun(&json!({"inbounds":[{"type":"socks"}]})))
}
pub struct Session {
    companion: Option<Box<Session>>,
    child: Child,
    #[cfg(windows)]
    job: Option<std::os::windows::io::OwnedHandle>,
}
impl Session {
    #[cfg(feature = "desktop")]
    pub(crate) fn with_companion(mut self, inner: Session) -> Self {
        self.companion = Some(Box::new(inner));
        self
    }
    #[cfg(feature = "desktop")]
    pub fn connections(&self) -> Vec<String> {
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            if let Ok(o) = Command::new("netstat.exe")
                .args(["-ano", "-p", "tcp"])
                .creation_flags(0x08000000)
                .output()
            {
                let id = self.child.id().to_string();
                return String::from_utf8_lossy(&o.stdout)
                    .lines()
                    .filter(|l| l.split_whitespace().last() == Some(id.as_str()))
                    .map(|l| {
                        l.split_whitespace()
                            .take(4)
                            .collect::<Vec<_>>()
                            .join("    ")
                    })
                    .collect();
            }
        }
        vec![]
    }
    #[cfg(feature = "desktop")]
    pub fn pid(&self) -> u32 {
        self.child.id()
    }
    pub fn alive(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
            && self.companion.as_mut().is_none_or(|v| v.alive())
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
#[test]
fn reject_unsupported() {
    for e in [Engine::Xray, Engine::Sing] {
        let mut p = Profile::demo(6);
        p.network = "ws".into();
        assert!(e.config(&p, 17808).is_err());
        p.network.clear();
        p.port = 65536;
        assert!(e.config(&p, 17808).is_err());
        assert!(e.config(&Profile::demo(999), 17808).is_err());
    }
}
#[test]
fn local_listener_only() {
    for e in [Engine::Xray, Engine::Sing] {
        for k in [4, 5, 6, 10] {
            let v = e.config(&Profile::demo(k), 17808).unwrap();
            assert_eq!(v["inbounds"][0]["listen"], "127.0.0.1");
            assert_eq!(v["outbounds"].as_array().unwrap().len(), 1);
        }
    }
}
