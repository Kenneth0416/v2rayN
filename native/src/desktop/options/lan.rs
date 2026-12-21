use super::*;
use serde_json::{Value, json};
use std::net::Ipv4Addr;

// Session-only to keep passwords out of settings, exports, and diagnostic instances.
#[derive(Clone, Default)]
pub(super) struct Lan {
    pub enabled: bool,
    pub separate: bool,
    pub address: String,
    pub port: String,
    pub user: String,
    pub password: String,
}
impl Lan {
    pub fn endpoint(&self, local: u16) -> Result<Option<(Ipv4Addr, u16)>, &'static str> {
        if !self.enabled {
            return Ok(None);
        }
        let addr = self
            .address
            .parse::<Ipv4Addr>()
            .ok()
            .filter(Ipv4Addr::is_private)
            .ok_or("請輸入本機私有 IPv4，禁止公開或萬用位址")?;
        let port = if self.separate {
            self.port
                .parse::<u16>()
                .ok()
                .filter(|&v| v > 0 && v != local)
                .ok_or("請輸入 1–65535 且不同於本機的 LAN 連接埠")?
        } else {
            local
        };
        if self.user.trim().is_empty()
            || self.user.len() > 128
            || self.password.len() < 12
            || self.password.len() > 128
            || self.password.trim().is_empty()
            || self.user == self.password
        {
            return Err("LAN 需帳號及至少 12 字元的獨立密碼");
        }
        Ok(Some((addr, port)))
    }
    pub fn apply(&self, cfg: &mut Value, engine: Engine, local: u16) -> Result<(), &'static str> {
        let Some((addr, port)) = self.endpoint(local)? else {
            return Ok(());
        };
        let input = match engine {
            Engine::Sing => {
                json!({"tag":"lan-socks","type":"socks","listen":addr,"listen_port":port,"users":[{"username":self.user,"password":self.password}]})
            }
            Engine::Xray => {
                json!({"tag":"lan-socks","protocol":"socks","listen":addr,"port":port,"settings":{"auth":"password","accounts":[{"user":self.user,"pass":self.password}],"udp":false}})
            }
        };
        cfg["inbounds"]
            .as_array_mut()
            .ok_or("缺少入站設定")?
            .push(input);
        Ok(())
    }
}
pub(super) fn bind(d: &Settings, cfg: &mut Value, engine: Engine) {
    if d.interface.is_empty() && d.send.is_empty() {
        return;
    }
    let Some(out) = cfg["outbounds"].as_array_mut().and_then(|a| a.first_mut()) else {
        return;
    };
    if matches!(
        out["type"].as_str(),
        Some("direct" | "selector" | "urltest" | "dns" | "block")
    ) || !out["detour"].is_null()
    {
        return;
    }
    if !d.interface.is_empty() {
        match engine {
            Engine::Sing => out["bind_interface"] = json!(d.interface),
            Engine::Xray => {
                out["streamSettings"]["sockopt"]["interface"] = json!(d.interface);
                if out["streamSettings"]["xhttpSettings"]["extra"]["downloadSettings"].is_object() {
                    out["streamSettings"]["xhttpSettings"]["extra"]["downloadSettings"]["sockopt"]
                        ["interface"] = json!(d.interface)
                }
            }
        }
    }
    if !d.send.is_empty() {
        out[match engine {
            Engine::Sing => "inet4_bind_address",
            Engine::Xray => "sendThrough",
        }] = json!(d.send)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn requires_private_address_and_credentials() {
        let mut lan = Lan::default();
        assert_eq!(lan.endpoint(17808), Ok(None));
        lan.enabled = true;
        for addr in ["0.0.0.0", "8.8.8.8", "127.0.0.1", "::"] {
            lan.address = addr.into();
            assert!(lan.endpoint(17808).is_err())
        }
        lan.address = "192.168.20.2".into();
        assert!(lan.endpoint(17808).is_err());
        lan.user = "operator".into();
        lan.password = "sample-test-only".into();
        lan.separate = true;
        lan.port = "17808".into();
        assert!(lan.endpoint(17808).is_err());
        lan.port = "17810".into();
        for e in [Engine::Sing, Engine::Xray] {
            let mut cfg = e
                .configured(&Profile::demo(6), 17808, &Value::Null)
                .unwrap();
            let original = cfg["inbounds"][0].clone();
            lan.apply(&mut cfg, e, 17808).unwrap();
            assert_eq!(cfg["inbounds"][0], original);
            let input = &cfg["inbounds"][1];
            assert_eq!(input["listen"], lan.address);
            match e {
                Engine::Sing => assert_eq!(input["users"][0]["password"], lan.password),
                Engine::Xray => assert_eq!(input["settings"]["auth"], "password"),
            }
        }
    }
    #[test]
    fn bind_outbound() {
        let d = Settings {
            interface: "Ethernet".into(),
            send: "192.168.20.2".into(),
            ..Default::default()
        };
        let mut cfg = json!({"outbounds":[{},{"type":"direct"}]});
        bind(&d, &mut cfg, Engine::Sing);
        assert_eq!(cfg["outbounds"][0]["bind_interface"], "Ethernet");
        assert_eq!(cfg["outbounds"][0]["inet4_bind_address"], "192.168.20.2");
        assert!(cfg["outbounds"][1]["bind_interface"].is_null());
        bind(&d, &mut cfg, Engine::Xray);
        assert_eq!(
            cfg["outbounds"][0]["streamSettings"]["sockopt"]["interface"],
            "Ethernet"
        );
        assert_eq!(cfg["outbounds"][0]["sendThrough"], "192.168.20.2");
    }
}
