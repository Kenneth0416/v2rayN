use super::*;
#[derive(Default)]
pub(super) struct Compat {
    pub(super) visible: bool,
    pub(super) enabled: [bool; 2],
    pub(super) bootstrap: String,
    system: bool,
    index: usize,
    values: [Value; 4],
    pub(super) direct: String,
    pub(super) dial: String,
}
fn template(i: usize) -> Value {
    if is_ray(i) {
        json!({"servers":["1.1.1.1","8.8.8.8"],"queryStrategy":"UseIP"})
    } else {
        json!({"servers":[{"tag":"remote","type":"tcp","server":"8.8.8.8","detour":"proxy"},{"tag":"local","type":"udp","server":"223.5.5.5"}],"final":"remote","strategy":"prefer_ipv4"})
    }
}
const KEYS: [&str; 4] = ["x_dns", "sb_dns", "sb_tun_dns", "x_tun_dns"];
fn is_ray(i: usize) -> bool {
    matches!(i, 0 | 3)
}
fn core(i: usize) -> usize {
    usize::from(!is_ray(i))
}
const DEFAULT_DNS: [&str; 4] = [
    include_str!("../../../../v2rayN/ServiceLib/Sample/dns_v2ray_normal"),
    include_str!("../../../../v2rayN/ServiceLib/Sample/dns_singbox_normal"),
    include_str!("../../../../v2rayN/ServiceLib/Sample/tun_singbox_dns"),
    include_str!("../../../../v2rayN/ServiceLib/Sample/dns_v2ray_normal"),
];
impl Compat {
    pub(super) fn load_draft(&mut self) -> Result<usize> {
        let idx = core(self.index);
        let draft = dns_source::load(idx)?;
        self.apply_draft(draft)
    }
    fn apply_draft(&mut self, draft: dns_source::Source) -> Result<usize> {
        let idx = core(self.index);
        let (normal, tun) = if idx == 0 { (0, 3) } else { (1, 2) };
        if draft.normal.is_none() && draft.tun.is_none() {
            return Err("原版 DNS 草稿無可支援的 JSON");
        }
        for v in draft.normal.iter().chain(draft.tun.iter()) {
            crate::network::check_custom_dns(v, idx == 0)?;
        }
        if let Some(v) = draft.normal {
            self.values[normal] = v;
        }
        if let Some(v) = draft.tun {
            self.values[tun] = v;
        }
        self.enabled[idx] = false;
        if idx == 0 {
            self.system = draft.system;
        }
        if let Some(ip) = draft.address {
            self.bootstrap = ip;
        }
        if let Some(strategy) = draft.strategy {
            self.direct = strategy;
        }
        Ok(draft.skipped)
    }
    fn restore_defaults(&mut self) -> Result<()> {
        let mut next = self.values.clone();
        for (i, raw) in DEFAULT_DNS.iter().enumerate() {
            if core(i) == core(self.index) {
                next[i] = serde_json::from_str(raw.trim_start_matches('\u{feff}'))
                    .map_err(|_| "上游 DNS 範本格式錯誤")?;
                crate::network::check_custom_dns(&next[i], is_ray(i))?;
            }
        }
        self.values = next;
        Ok(())
    }
    pub(super) fn text(&self) -> String {
        serde_json::to_string_pretty(&self.values[self.index]).unwrap()
    }
    pub(super) fn replace_text(&mut self, text: &str) -> Result<()> {
        let value = serde_json::from_str(text).map_err(|_| "DNS JSON 格式錯誤")?;
        crate::network::check_custom_dns(&value, is_ray(self.index))?;
        self.values[self.index] = value;
        Ok(())
    }

    pub(super) fn load(v: &Value, x: bool) -> Self {
        Self {
            enabled: [!v["x_dns"].is_null(), !v["sb_dns"].is_null()],
            bootstrap: v["bootstrap"].as_str().unwrap_or("").into(),
            system: v["x_system_hosts"] == true,
            index: usize::from(!x),
            values: std::array::from_fn(|i| match v.get(KEYS[i]) {
                Some(data) => data.clone(),
                None if i == 2 && !v["sb_dns"].is_null() => v["sb_dns"].clone(),
                None if i == 3 && !v["x_dns"].is_null() => v["x_dns"].clone(),
                _ => template(i),
            }),
            direct: v["direct_strategy"].as_str().unwrap_or("auto").into(),
            dial: v["dial_strategy"].as_str().unwrap_or("auto").into(),
            visible: false,
        }
    }
    pub(super) fn write(&self, v: &mut Value) -> Result<()> {
        v["direct_strategy"] = json!(self.direct);
        v["dial_strategy"] = json!(self.dial);
        v["x_system_hosts"] = json!(self.system);
        if self.bootstrap.trim().is_empty() {
            v.as_object_mut().unwrap().remove("bootstrap");
        } else {
            v["bootstrap"] = json!(self.bootstrap.trim())
        }
        for (i, k) in KEYS.iter().enumerate() {
            if self.enabled[core(i)] {
                crate::network::check_custom_dns(&self.values[i], is_ray(i))?;
                v[*k] = self.values[i].clone()
            } else {
                v.as_object_mut().unwrap().remove(*k);
            }
        }
        Ok(())
    }
    pub(super) fn action(&mut self, key: &str, cx: &mut Context<Panel>) -> Result<()> {
        match key {
            "custom-view" => self.visible = !self.visible,
            "custom-x" => self.index = 0,
            "custom-x-tun" => self.index = 3,
            "custom-sing" => self.index = 1,
            "custom-tun" => self.index = 2,
            "custom-toggle" => {
                let i = core(self.index);
                self.enabled[i] = !self.enabled[i]
            }
            "custom-hosts" => self.system = !self.system,

            "custom-default" => self.restore_defaults()?,
            "custom-template" => self.values[self.index] = template(self.index),
            "custom-copy" => cx.write_to_clipboard(ClipboardItem::new_string(
                serde_json::to_string_pretty(&self.values[self.index]).unwrap(),
            )),
            "custom-paste" => {
                let text = cx
                    .read_from_clipboard()
                    .and_then(|v| v.text())
                    .filter(|s| s.len() <= 262144)
                    .ok_or("需要 256 KiB 內的 DNS JSON")?;
                self.replace_text(&text)?;
            }
            _ => return Err("不支援的動作"),
        }
        Ok(())
    }
    pub(super) fn render(
        &self,
        view: Div,
        cx: &Context<Panel>,
        active: bool,
        menu: Option<dns_menu::Menu>,
    ) -> Div {
        let row = || div().flex().items_center().gap_2();
        let tab = row()
            .child(button(cx, "custom-x", "Xray", self.index == 0))
            .child(button(cx, "custom-x-tun", "Xray TUN", self.index == 3))
            .child(button(cx, "custom-sing", "sing-box", self.index == 1))
            .child(button(cx, "custom-tun", "sing-box TUN", self.index == 2))
            .child(button(
                cx,
                "custom-toggle",
                "此核心使用自訂 DNS",
                self.enabled[core(self.index)],
            ))
            .when(is_ray(self.index), |r| {
                r.child(button(cx, "custom-hosts", "系統 Hosts", self.system))
            });
        let options = row()
            .child(
                button(
                    cx,
                    "bootstrap",
                    format!(
                        "啟始 DNS IP    {}{}",
                        self.bootstrap,
                        if active { "│" } else { "" }
                    ),
                    active,
                )
                .flex_1()
                .truncate(),
            )
            .child(button(cx, "bootstrap-presets", "啟始 ▾", false))
            .child(button(
                cx,
                "custom-direct",
                format!("直連  {}", self.direct),
                false,
            ))
            .child(button(
                cx,
                "custom-dial",
                format!("節點連線  {}", self.dial),
                false,
            ));
        view.child("相容 DNS · 啟用後使用此核心的 JSON，取代基本 DNS 與 FakeIP")
            .child(tab.child(button(cx,"load-dns-item","載入原版 DNS",false)))
            .child(options).when_some(menu,|v,m|v.child(m.render(cx)))
            .child("啟始 DNS 使用 UDP 53。原版預設需 geosite 資料或 geosite-google、geosite-cn 規則集，缺少時可載入基本範本。")
            .child(
                row()
                    .child(button(cx,"custom-default","匯入預設設定（一般及 TUN）",false))
                    .child(button(cx,"edit-json","編輯 JSON",false))
                    .child(button(cx, "custom-template", "載入基本範本", false))
                    .child(button(cx, "custom-paste", "貼上 JSON", false))
                    .child(button(cx, "custom-copy", "複製 JSON", false)),
            )
            .child(
                div()
                    .id("custom-json")
                    .overflow_y_scroll()
                    .flex_1()
                    .bg(rgb(0xf5f8fd))
                    .p_2()
                    .child(serde_json::to_string_pretty(&self.values[self.index]).unwrap()),
            )
            .child(
                row()
                    .child(button(cx, "custom-view", "返回", false))
                    .child(button(cx, "save", "套用本次設定", true))
                    .child(button(cx, "cancel", "重設草稿", false)),
            )
    }
}
#[test]
fn compatible_roundtrip() {
    let mut item = Compat::load(&Value::Null, true);
    item.enabled = [true, true];
    let mut o = Value::Null;
    item.write(&mut o).unwrap();
    let mut reload = Compat::load(&o, false);
    assert_eq!(reload.values, item.values);
    reload.enabled[1] = false;
    reload.write(&mut o).unwrap();
    assert!(o["sb_tun_dns"].is_null());
    assert!(o["x_dns"].is_object());
    assert!(o["x_tun_dns"].is_object());
}

#[test]
fn original_dns_templates_replace_both_modes_of_selected_core() {
    for i in 0..4 {
        let mut c = Compat::load(&Value::Null, true);
        c.index = i;
        let old = c.values.clone();
        c.restore_defaults().unwrap();
        for (j, prev) in old.iter().enumerate() {
            if core(i) == core(j) {
                assert_ne!(&c.values[j], prev);
                assert_eq!(
                    c.values[j],
                    serde_json::from_str::<Value>(DEFAULT_DNS[j]).unwrap()
                );
            } else {
                assert_eq!(&c.values[j], prev);
            }
        }
        let text = c.text();
        assert!(c.replace_text("{}").is_err());
        assert_eq!(c.text(), text);
    }
}

#[test]
fn import_never_enables_or_crosses_modes() {
    let mut c = Compat::load(&Value::Null, true);
    let baseline = c.values.clone();
    c.enabled = [true, true];
    c.apply_draft(dns_source::Source {
        tun: Some(json!({"servers":["8.8.8.8"]})),
        ..Default::default()
    })
    .unwrap();
    assert_eq!(c.enabled, [false, true]);
    assert_eq!(c.values[..3], baseline[..3]);
    assert_eq!(c.values[3]["servers"][0], "8.8.8.8");
    let before = c.values.clone();
    assert!(
        c.apply_draft(dns_source::Source {
            normal: Some(json!({"servers":["1.1.1.1"]})),
            tun: Some(json!({})),
            ..Default::default()
        })
        .is_err()
    );
    assert_eq!(c.values, before);
}
