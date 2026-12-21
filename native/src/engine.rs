use crate::profile::Profile;
use serde_json::{Value, json};
use std::{
    path::PathBuf,
    process::{Child, Command, Stdio},
};
use tempfile::NamedTempFile;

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
    fn binary(self) -> Result<PathBuf> {
        let locks: Value = serde_json::from_str(include_str!("../compatibility.json")).unwrap();
        let entry = locks
            .as_array()
            .unwrap()
            .iter()
            .find(|x| x["exe"] == format!("{}.exe", self.name().to_lowercase()))
            .ok_or("找不到核心版本")?;
        let exe = std::env::current_exe()
            .map_err(|_| "找不到程式")?
            .with_file_name("cores")
            .join(entry["tag"].as_str().unwrap())
            .join(entry["exe"].as_str().unwrap());
        if !exe.is_file() {
            return Err("請先執行安裝腳本取得核心");
        }
        Ok(exe)
    }
    fn config(self, p: &Profile, local: u16) -> Result<Value> {
        if p.advanced
            || !matches!(p.network.as_str(), "" | "tcp" | "raw")
            || !matches!(
                (p.kind, p.security.as_str()),
                (4 | 10, "" | "none") | (5 | 6, "tls")
            )
        {
            return Err("僅支援基本 SOCKS5、HTTP 及 VLESS / Trojan TCP + TLS");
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
                json!({"inbounds":[{"protocol":"socks","listen":"127.0.0.1","port":local,"settings":{"auth":"noauth","udp":false}}],"outbounds":[out]})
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
                json!({"inbounds":[{"type":"socks","listen":"127.0.0.1","listen_port":local}],"outbounds":[out]})
            }
        })
    }
    fn command(self, file: &NamedTempFile, check: bool) -> Result<Command> {
        let mut cmd = Command::new(self.binary()?);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000);
        }
        cmd.stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        match (self, check) {
            (Self::Xray, true) => cmd.args(["run", "-test"]),
            (Self::Sing, true) => cmd.arg("check"),
            _ => cmd.arg("run"),
        };
        cmd.arg("-c").arg(file.path());
        Ok(cmd)
    }
    pub fn check(self, p: &Profile, local: u16) -> Result<NamedTempFile> {
        let cfg = self.config(p, local)?;
        let mut file = tempfile::Builder::new()
            .suffix(".json")
            .tempfile()
            .map_err(|_| "無法建立暫存檔")?;
        serde_json::to_writer(&mut file, &cfg).map_err(|_| "寫入設定失敗")?;
        if !self
            .command(&file, true)?
            .status()
            .map_err(|_| "無法執行核心")?
            .success()
        {
            return Err("核心拒絕此設定");
        }
        Ok(file)
    }
    pub fn start(self, p: &Profile, local: u16) -> Result<Session> {
        let file = self.check(p, local)?;
        let child = self
            .command(&file, false)?
            .spawn()
            .map_err(|_| "無法啟動核心")?;
        Ok(Session { child, _file: file })
    }
}
pub struct Session {
    child: Child,
    _file: NamedTempFile,
}
impl Session {
    pub fn alive(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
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
