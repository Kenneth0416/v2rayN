use super::*;
use serde_json::{Value, json};
#[derive(Clone)]
pub(super) struct Templates {
    pub active: [Template; 2],
    pub draft: [Template; 2],
    pub core: usize,
    editor: Edit,
    issue: Option<&'static str>,
    imported: bool,
}
#[derive(Default, Clone, serde::Serialize, serde::Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(super) struct Template {
    enabled: bool,
    only: bool,
    via: String,
    data: [String; 2],
}
type Result<T> = std::result::Result<T, &'static str>;
fn public(host: &str) -> bool {
    if host.is_empty() || host.eq_ignore_ascii_case("localhost") {
        return false;
    }
    match host.trim_matches(['[', ']']).parse::<std::net::IpAddr>() {
        Ok(std::net::IpAddr::V4(ip)) => {
            !(ip.is_private() || ip.is_loopback() || ip.is_link_local() || ip.is_unspecified())
        }
        Ok(std::net::IpAddr::V6(ip)) => {
            !(ip.is_loopback()
                || ip.is_unique_local()
                || ip.is_unicast_link_local()
                || ip.is_unspecified())
        }
        Err(_) => true,
    }
}
impl Template {
    fn apply(&self, engine: Engine, is_tun: bool, cfg: &mut Value) -> Result<()> {
        if !self.enabled {
            return Ok(());
        }
        let raw = &self.data[usize::from(is_tun)];
        if raw.trim().is_empty() {
            return Ok(());
        }
        let mut data = parse(raw)?;
        let ray = matches!(engine, Engine::Xray);
        let mut generated = vec![];
        for mut out in cfg["outbounds"]
            .as_array()
            .ok_or("沒有可用的出站")?
            .iter()
            .cloned()
        {
            let kind = out[if ray { "protocol" } else { "type" }]
                .as_str()
                .unwrap_or_default();
            if matches!(kind, "dns" | "block" | "direct" | "freedom" | "blackhole") {
                if self.only {
                    continue;
                }
            } else if !self.via.is_empty() {
                let server = if ray {
                    out["settings"]["servers"][0]["address"]
                        .as_str()
                        .or_else(|| out["settings"]["vnext"][0]["address"].as_str())
                } else {
                    out["server"].as_str()
                };
                if server.is_some_and(public) {
                    if ray {
                        if out["streamSettings"]["sockopt"]["dialerProxy"].is_null() {
                            if !matches!(out["streamSettings"], Value::Null | Value::Object(_))
                                || !matches!(
                                    out["streamSettings"]["sockopt"],
                                    Value::Null | Value::Object(_)
                                )
                            {
                                return Err("不支援的自訂 sockopt");
                            }
                            out["streamSettings"]["sockopt"]["dialerProxy"] = json!(self.via);
                        }
                    } else if out["detour"].is_null() {
                        out["detour"] = json!(self.via)
                    }
                }
            }
            generated.push(out)
        }
        if let Some(entries) = data["outbounds"].as_array() {
            if ray {
                generated.extend(entries.iter().cloned())
            } else {
                generated.splice(..0, entries.iter().cloned());
            }
        }
        let mut tags = std::collections::HashSet::new();
        for tag in generated.iter().filter_map(|v| v["tag"].as_str()) {
            if !tags.insert(tag) {
                return Err("範本出站標籤重複");
            }
        }
        if !self.via.is_empty() && !tags.contains(self.via.as_str()) {
            return Err("範本中找不到指定的上游代理");
        }
        data["outbounds"] = Value::Array(generated);
        if data["inbounds"].is_null() {
            data["inbounds"] = cfg["inbounds"].clone();
        }
        if crate::engine::has_tun(&data) != is_tun {
            return Err("範本與目前的 TUN 模式不符");
        }
        if ray && let Some(incoming) = cfg.pointer("/routing/balancers").and_then(Value::as_array) {
            if data["routing"].is_null() {
                data["routing"] = json!({});
            }
            if !data["routing"].is_object() {
                return Err("範本路由格式錯誤");
            }
            if incoming.iter().any(|v| v["tag"] == "proxy-balancer")
                && let Some(rules) = data["routing"]["rules"].as_array_mut()
            {
                for rule in rules.iter_mut().filter(|v| v["outboundTag"] == "proxy") {
                    if let Some(obj) = rule.as_object_mut() {
                        obj.remove("outboundTag");
                        obj.insert("balancerTag".to_string(), json!("proxy-balancer"));
                    }
                }
            }
            let mut combined = data["routing"]["balancers"]
                .as_array()
                .cloned()
                .unwrap_or_default();
            combined.extend(incoming.iter().cloned());
            data["routing"]["balancers"] = json!(combined);
            for key in ["observatory", "burstObservatory"] {
                if data[key].is_null() && cfg[key].is_object() {
                    data[key] = cfg[key].clone();
                } else if let Some(selectors) = cfg[key]["subjectSelector"].as_array()
                    && data[key].is_object()
                {
                    let mut merged = data[key]["subjectSelector"]
                        .as_array()
                        .cloned()
                        .unwrap_or_default();
                    for v in selectors {
                        if !merged.contains(v) {
                            merged.push(v.clone());
                        }
                    }
                    data[key]["subjectSelector"] = json!(merged);
                }
            }
        }
        if !ray && let Some(endpoints) = cfg["endpoints"].as_array() {
            let mut combined = data["endpoints"].as_array().cloned().unwrap_or_default();
            for mut ep in endpoints.iter().cloned() {
                if !self.via.is_empty() && ep["detour"].is_null() && ep.is_object() {
                    ep["detour"] = json!(self.via);
                }
                combined.push(ep);
            }
            data["endpoints"] = json!(combined);
        }
        *cfg = data;
        Ok(())
    }
}
impl Templates {
    pub(super) fn begin(&mut self) -> &'static str {
        self.imported = false;
        self.editor = Edit::default();
        self.core = 0;
        self.draft = self.active.clone();
        match store::pending() {
            Ok(Some(items)) => {
                self.imported = true;
                self.draft = items;
                "已載入原版草稿。確認信任並儲存前不會套用"
            }
            Ok(None) => "編輯配置範本，儲存後於下次啟動核心時套用",
            Err(e) => e,
        }
    }
    pub(super) fn apply(&self, engine: Engine, cfg: &mut Value) -> Result<()> {
        if let Some(issue) = self.issue {
            return Err(issue);
        }
        self.active[usize::from(matches!(engine, Engine::Sing))].apply(engine, tun(), cfg)
    }
}
fn parse(text: &str) -> Result<Value> {
    if text.len() > 2_000_000 {
        return Err("範本過大");
    }
    let v: Value = serde_json::from_str(text).map_err(|_| "請貼上合法 JSON")?;
    if !v.is_object()
        || ["inbounds", "outbounds", "endpoints"]
            .iter()
            .any(|k| !v[*k].is_null() && !v[*k].is_array())
    {
        return Err("範本格式有誤");
    }
    if let Some(ins) = v["inbounds"].as_array() {
        for inbound in ins {
            if inbound["type"] != "tun"
                && inbound["protocol"] != "tun"
                && !matches!(inbound["listen"].as_str(), Some("127.0.0.1" | "::1"))
            {
                return Err("範本入站須綁定本機");
            }
        }
    }
    Ok(v)
}
mod edit;
mod store;
use edit::Edit;
pub(super) use edit::key;
#[cfg(windows)]
pub(super) use store::stage_original;
impl Default for Templates {
    fn default() -> Self {
        let (active, issue) = match store::load() {
            Ok(items) => (items, None),
            Err(e) => (Default::default(), Some(e)),
        };
        Self {
            draft: active.clone(),
            active,
            core: 0,
            editor: Edit::default(),
            issue,
            imported: false,
        }
    }
}
fn validate(items: &[Template; 2], port: u16) -> Result<()> {
    for (idx, t) in items.iter().enumerate() {
        if t.via.len() > 256 || t.via.chars().any(char::is_control) {
            return Err("上游標籤過長或含控制字元");
        }
        if t.enabled && t.data.iter().all(|s| s.trim().is_empty()) {
            return Err("請先設定範本再啟用");
        }
        let engine = [Engine::Xray, Engine::Sing][idx];
        for (i, raw) in t.data.iter().enumerate() {
            if raw.trim().is_empty() {
                continue;
            }
            if !t.enabled {
                parse(raw)?;
                continue;
            }
            let policy = if i == 1 {
                json!({"tun":true,"tun_engine":if idx==0{"xray"}else{"sing-box"},"dns":"1.1.1.1"})
            } else {
                Value::Null
            };
            let mut cfg = engine.configured(&Profile::demo(6), port, &policy)?;
            t.apply(engine, i == 1, &mut cfg)?;
            engine.validate(&cfg)?;
        }
    }
    Ok(())
}

fn act(s: &mut Panel, id: &str, cx: &mut Context<Panel>) -> Result<()> {
    let t = &mut s.templates;
    let d = &mut t.draft[t.core];
    match id {
        "Xray" | "sing-box" => {
            t.core = usize::from(id == "sing-box");
            t.editor = Default::default();
        }
        "啟用" => d.enabled = !d.enabled,
        "僅加入代理出站" => d.only = !d.only,
        "上游標籤" => t.editor.focus(2, d.via.len()),
        "一般配置" => t.editor.focus(0, d.data[0].len()),
        "TUN 配置" => t.editor.focus(1, d.data[1].len()),
        "取消" => {
            t.draft = t.active.clone();
            t.editor = Default::default();
            s.page = "network";
        }
        "確認信任並儲存" => {
            if s.session.is_some() {
                return Err("請先停止核心");
            }
            if let Some(e) = t.issue {
                return Err(e);
            }
            validate(&t.draft, s.options.port())?;
            store::save(&t.draft)?;
            t.active = t.draft.clone();
            t.editor = Default::default();
            s.status = "已驗證並加密儲存兩個核心的配置範本".into();
            s.page = "network";
        }
        _ => t.editor.command(d, id, cx)?,
    }
    Ok(())
}

pub(super) fn render(s: &Panel, cx: &Context<Panel>) -> gpui::Div {
    let t = &s.templates;
    let d = &t.draft[t.core];
    let btn = |id: &'static str, active: bool| {
        div()
            .id(id)
            .px_3()
            .py_2()
            .rounded_md()
            .cursor_pointer()
            .text_sm()
            .bg(rgb(if active { 0x1464ea } else { 0xeaf1fb }))
            .text_color(rgb(if active { 0xffffff } else { 0x153c72 }))
            .child(id)
            .on_click(cx.listener(move |p, _, _, cx| {
                if let Err(e) = act(p, id, cx) {
                    p.status = e.into();
                }
                cx.notify();
            }))
    };
    let row = || div().flex().items_center().gap_2();
    let editor = |i: usize, id: &'static str| {
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .gap_1()
            .child(btn(id, t.editor.active(i)))
            .child(
                div()
                    .id(("template", i))
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p_2()
                    .rounded_md()
                    .text_sm()
                    .bg(rgb(if t.editor.selected(i) {
                        0xd3e7ff
                    } else {
                        0xf4f7fb
                    }))
                    .child(t.editor.preview(i, &d.data[i]))
                    .on_click(cx.listener(move |p, _, _, cx| {
                        let _ = act(p, id, cx);
                        cx.notify();
                    })),
            )
    };
    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .gap_2()
        .child(t.issue.unwrap_or(if t.imported {
            "原版草稿尚未套用。儲存會同時套用兩個核心的啟用選項，請先檢查兩個分頁。"
        } else {
            "範本會取代路由及 DNS。請只使用可信 JSON，未指定入站時沿用原有入口。"
        }))
        .child(
            row()
                .child(btn("Xray", t.core == 0))
                .child(btn("sing-box", t.core == 1))
                .child(btn("啟用", d.enabled))
                .child(btn("僅加入代理出站", d.only))
                .child(btn("上游標籤", t.editor.active(2)))
                .child(div().flex_1().truncate().child(t.editor.preview(2, &d.via))),
        )
        .child(
            row()
                .child(btn("貼上", false))
                .child(btn("複製", false))
                .child(btn("清除", false))
                .child("點選欄位後編輯 · Ctrl+A 全選 · Ctrl+S 儲存 · Esc 取消"),
        )
        .child(editor(0, "一般配置"))
        .child(editor(1, "TUN 配置"))
        .child(
            row()
                .child(btn("確認信任並儲存", true))
                .child(btn("取消", false))
                .child("使用 Windows 帳號加密"),
        )
}
#[test]
fn template_merge() {
    let mut t = Template {
        enabled: true,
        only: true,
        via: "next".into(),
        ..Default::default()
    };
    assert!(parse(r#"{"inbounds":[{"listen":"0.0.0.0"}]}"#).is_err());
    t.data[0] = json!({"outbounds":[{"tag":"next","type":"direct"}]}).to_string();
    let mut cfg = json!({"inbounds":[{}],"outbounds":[{"tag":"proxy","server":"example.invalid"},{"type":"direct"},{"server":"127.0.0.1","tag":"local"}]});
    t.apply(Engine::Sing, false, &mut cfg).unwrap();
    assert_eq!(cfg["outbounds"][1]["detour"], "next");
    assert!(cfg["outbounds"][2]["detour"].is_null());
    assert_eq!(cfg["outbounds"][0]["tag"], "next");
    assert!(t.apply(Engine::Sing, false, &mut cfg).is_ok());
    t.only = false;
    assert!(t.apply(Engine::Sing, false, &mut cfg).is_err())
}

#[test]
#[ignore = "requires bundled cores"]
fn validate_all_modes() {
    let t = Template {
        enabled: true,
        data: ["{}".into(), "{}".into()],
        ..Default::default()
    };
    validate(&[t.clone(), t], 17808).unwrap();
}
#[test]
fn merge_balancers_and_preserve_mode() {
    let t = Template {
        enabled: true,
        data: [
            r#"{"routing":{"rules":[{"outboundTag":"proxy"}]}}"#.into(),
            r#"{"inbounds":[]}"#.into(),
        ],
        ..Default::default()
    };
    let mut cfg = json!({"routing":{"balancers":[{"tag":"proxy-balancer"}]},"observatory":{"subjectSelector":["member-"]},"outbounds":[{"tag":"member-1"}]});
    t.apply(Engine::Xray, false, &mut cfg).unwrap();
    assert_eq!(cfg["routing"]["rules"][0]["balancerTag"], "proxy-balancer");
    assert!(cfg["routing"]["rules"][0].get("outboundTag").is_none());
    assert_eq!(cfg["observatory"]["subjectSelector"][0], "member-");
    let original = cfg.clone();
    assert!(t.apply(Engine::Xray, true, &mut cfg).is_err());
    assert_eq!(cfg, original);
}
