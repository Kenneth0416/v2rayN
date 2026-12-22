//! A button press is the only GUI operation allowed to authorize a TUN session.
use super::*;
use serde_json::{Value, json};
use std::net::{SocketAddr, TcpStream};
use std::time::Instant;

#[cfg(windows)]
fn elevated() -> bool {
    #[link(name = "shell32")]
    unsafe extern "system" {
        fn IsUserAnAdmin() -> i32;
    }
    // SAFETY: parameterless Win32 token membership query.
    unsafe { IsUserAnAdmin() != 0 }
}
#[cfg(not(windows))]
fn elevated() -> bool {
    false
}

fn plan(
    mut policy: Value,
    engine: Engine,
    enabled: bool,
    temporary: bool,
) -> Result<(Value, bool), &'static str> {
    if policy.is_null() {
        policy = json!({})
    }
    let obj = policy.as_object_mut().ok_or("網路設定無效")?;
    obj.insert("tun".into(), json!(enabled));
    if !enabled {
        obj.remove("tun_engine");
        if temporary && obj.get("dns").is_some_and(|v| v == "1.1.1.1") {
            obj.remove("dns");
        }
        if obj.get("fake_ip").is_some_and(|v| v == true) {
            obj.insert("fake_ip".into(), json!(false));
        }
        return Ok((policy, false));
    }
    let (name, dns, tun_dns) = match engine {
        Engine::Xray => ("xray", "x_dns", "x_tun_dns"),
        Engine::Sing => ("sing-box", "sb_dns", "sb_tun_dns"),
    };
    obj.insert("tun_engine".into(), json!(name));
    let fallback = !["dns", dns, tun_dns]
        .into_iter()
        .any(|key| obj.contains_key(key));
    if fallback {
        obj.insert("dns".into(), json!("1.1.1.1"));
    }
    Ok((policy, fallback))
}

fn confirm(engine: Engine, fallback: bool) -> bool {
    let dns = if fallback {
        "尚未指定 DNS。本次 TUN 將使用 1.1.1.1。"
    } else {
        "將沿用目前的 DNS 設定。"
    };
    rfd::MessageDialog::new()
        .set_title("開啟 TUN")
        .set_description(format!(
            "將啟動或重新載入 {}，建立虛擬介面並可能改變整台電腦的路由。\n{}\n繼續開啟？",
            engine.name(),
            dns
        ))
        .set_level(rfd::MessageLevel::Warning)
        .set_buttons(rfd::MessageButtons::OkCancel)
        .show()
        == rfd::MessageDialogResult::Ok
}

impl Panel {
    pub(super) fn start_ready(&mut self, index: usize) -> Result<Session, &'static str> {
        let mut session = self.start_node(index)?;
        let addr = SocketAddr::from(([127, 0, 0, 1], self.options.port()));
        let deadline = Instant::now() + Duration::from_secs(4);
        while session.alive() && Instant::now() < deadline {
            if TcpStream::connect_timeout(&addr, Duration::from_millis(80)).is_ok() {
                std::thread::sleep(Duration::from_millis(150));
                if session.alive() {
                    return Ok(session);
                }
            }
            std::thread::sleep(Duration::from_millis(30));
        }
        Err("核心未就緒，請檢查管理員權限、驅動及本機埠")
    }
    pub(super) fn toggle_tun(&mut self, cx: &mut Context<Self>) {
        self.status = match self.switch_tun() {
            Ok(msg) => msg.into(),
            Err(e) => e.into(),
        };
        cx.notify();
    }
    fn switch_tun(&mut self) -> Result<&'static str, &'static str> {
        let enable = !tun();
        let running = self.session.is_some();
        let (policy, temporary) = plan(
            self.policy(),
            self.engine,
            enable,
            self.tools.temporary_tun_dns,
        )?;
        if !enable && !running {
            self.tools.policy = Some(policy);
            self.tools.temporary_tun_dns = false;
            crate::engine::set_gui_tun(false);
            return Ok("已關閉 TUN，核心仍停止");
        }
        let i = self
            .active
            .or(self.selected)
            .filter(|&i| i < self.rows.len())
            .ok_or("請先選取節點")?;
        if enable {
            if !elevated() {
                return Err("TUN 需要管理員權限，請先停止核心，從說明 → 管理員重啟後再次開啟");
            }
            if !confirm(self.engine, temporary) {
                return Ok("已取消，未變更 TUN");
            }
        }
        self.sources();
        let old = self.tools.policy.replace(policy);
        let old_dns = std::mem::replace(&mut self.tools.temporary_tun_dns, temporary);
        crate::engine::set_gui_tun(enable);
        // Validate ordinary profiles before dropping a working core. The legacy
        // bridge validates both generated configurations inside start_legacy.
        if !(enable && matches!(self.engine, Engine::Xray) && self.options.legacy()) {
            let check = self.node_config(i).and_then(|mut cfg| {
                self.apply_profile_options(i, &mut cfg)?;
                if crate::engine::has_tun(&cfg) != enable {
                    return Err("自訂設定或範本與 TUN 模式不符");
                }
                self.engine.validate(&cfg)
            });
            if let Err(e) = check {
                self.tools.policy = old;
                self.tools.temporary_tun_dns = old_dns;
                crate::engine::set_gui_tun(!enable);
                return Err(e);
            }
        }
        // The same node and loopback port are reused, so no WinINet writes or
        // PAC restart are necessary while replacing the process.
        drop(self.session.take());
        match self.start_ready(i) {
            Ok(session) => {
                self.active = Some(i);
                self.session = Some(session);
                self.autosave();
                Ok(if enable {
                    "TUN 已開啟，尚未驗證遠端連線"
                } else {
                    "TUN 已關閉，核心已重新載入"
                })
            }
            Err(e) => {
                if enable {
                    self.tools.policy = old;
                    self.tools.temporary_tun_dns = old_dns;
                    crate::engine::set_gui_tun(false);
                    if running && let Ok(session) = self.start_ready(i) {
                        self.active = Some(i);
                        self.session = Some(session);
                        return Err("TUN 啟動失敗，已恢復原核心");
                    }
                }
                // Never bring a TUN back after an explicit request to turn it off.
                self.active = None;
                if !self.restore_proxy() {
                    return Err("核心已停止，系統代理還原失敗，請檢查 Windows 設定");
                }
                Err(e)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn temporary_dns_and_policy_roundtrip() {
        for e in [Engine::Sing, Engine::Xray] {
            let base = json!({"final":"proxy","http_port":19091,"tun":false});
            let (on, temporary) = plan(base.clone(), e, true, false).unwrap();
            assert!(temporary);
            let cfg = e.configured(&Profile::demo(6), 19090, &on).unwrap();
            assert!(crate::engine::has_tun(&cfg));
            let (off, temporary) = plan(on, e, false, temporary).unwrap();
            assert!(!temporary);
            assert_eq!(off, base);
            assert!(!crate::engine::has_tun(
                &e.configured(&Profile::demo(6), 19090, &off).unwrap()
            ));
        }
    }
    #[test]
    fn consent_does_not_cross_threads() {
        assert!(!tun());
        crate::engine::set_gui_tun(true);
        let other = std::thread::spawn(tun).join().unwrap();
        let local = tun();
        crate::engine::set_gui_tun(false);
        assert!(local && !other && !tun());
    }
    #[test]
    fn never_replace_explicit_dns() {
        let (on, tmp) = plan(json!({"dns":"1.1.1.1"}), Engine::Sing, true, false).unwrap();
        assert!(!tmp);
        assert_eq!(
            plan(on, Engine::Sing, false, tmp).unwrap().0["dns"],
            "1.1.1.1"
        );
        assert!(plan(json!([]), Engine::Sing, true, false).is_err());
        let (on, tmp) = plan(
            json!({"sb_tun_dns":{"servers":[]}}),
            Engine::Sing,
            true,
            false,
        )
        .unwrap();
        assert!(!tmp && on["dns"].is_null());
    }
}
