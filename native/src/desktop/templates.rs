use super::*;
use serde_json::{Value, json};
#[derive(Default, Clone)]
pub(super) struct Templates {
    pub active: [Template; 2],
    pub draft: [Template; 2],
    pub core: usize,
    pub variant: usize,
}
#[derive(Default, Clone)]
pub(super) struct Template {
    enabled: bool,
    only: bool,
    via: String,
    data: [Option<Value>; 2],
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
        let Some(mut data) = self.data[usize::from(is_tun)].clone() else {
            return Ok(());
        };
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
            generated.extend(entries.iter().cloned())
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
        for key in ["inbounds", "endpoints"] {
            if data[key].is_null() && !cfg[key].is_null() {
                data[key] = cfg[key].clone()
            }
        }
        *cfg = data;
        Ok(())
    }
}
impl Templates {
    pub(super) fn apply(&self, engine: Engine, cfg: &mut Value) -> Result<()> {
        self.active[usize::from(matches!(engine, Engine::Sing))].apply(engine, tun(), cfg)
    }
}
fn parse(text: &str) -> Result<Value> {
    if text.len() > 2_000_000 {
        return Err("範本過大");
    }
    let v: Value = serde_json::from_str(text).map_err(|_| "請貼上合法 JSON")?;
    if !v.is_object() || (!v["outbounds"].is_null() && !v["outbounds"].is_array()) {
        return Err("範本格式有誤");
    }
    if let Some(ins) = v["inbounds"].as_array() {
        for inbound in ins {
            if inbound["type"] != "tun"
                && !matches!(inbound["listen"].as_str(), Some("127.0.0.1" | "::1"))
            {
                return Err("範本入站須綁定本機");
            }
        }
    }
    Ok(v)
}
fn act(s: &mut Panel, a: &str, cx: &mut Context<Panel>) -> Result<()> {
    let t = &mut s.templates;
    let d = &mut t.draft[t.core];
    let clip = || {
        cx.read_from_clipboard()
            .and_then(|v| v.text())
            .unwrap_or_default()
    };
    match a {
        "核心" => t.core ^= 1,
        "一般 / TUN" => t.variant ^= 1,
        "啟用" => d.enabled = !d.enabled,
        "僅加入代理出站" => d.only = !d.only,
        "貼上上游標籤" => d.via = clip().trim().to_string(),
        "取消上游" => d.via.clear(),
        "貼上 JSON" => d.data[t.variant] = Some(parse(&clip())?),
        "清除" => d.data[t.variant] = None,
        "複製 JSON" => {
            if let Some(v) = &d.data[t.variant] {
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(
                    serde_json::to_string_pretty(v).unwrap(),
                ))
            }
        }
        "取消" => s.page = "network",
        "確認信任並儲存" => {
            if s.session.is_some() {
                return Err("請先停止核心");
            }
            for (idx, template) in t.draft.iter().enumerate() {
                if template.enabled {
                    if template.data.iter().all(Option::is_none) {
                        return Err("請貼上範本後再啟用");
                    }
                    let e = [Engine::Xray, Engine::Sing][idx];
                    for mode in [false, true] {
                        if template.data[usize::from(mode)].is_some() {
                            let mut cfg =
                                e.configured(&Profile::demo(6), s.options.port(), &Value::Null)?;
                            template.apply(e, mode, &mut cfg)?;
                            e.validate(&cfg)?;
                        }
                    }
                }
            }
            t.active = t.draft.clone();
            s.page = "network";
            s.status = "已驗證範本，本次啟動與匯出時生效".into()
        }
        _ => {}
    }
    Ok(())
}
pub(super) fn render(s: &Panel, cx: &Context<Panel>) -> gpui::Div {
    let t = &s.templates;
    let d = &t.draft[t.core];
    let btn = |id: &'static str| {
        div()
            .id(id)
            .px_3()
            .py_2()
            .bg(rgb(
                if (id == "啟用" && d.enabled) || (id == "僅加入代理出站" && d.only) {
                    0xb5d9ff
                } else {
                    0xeef3fa
                },
            ))
            .rounded_md()
            .cursor_pointer()
            .child(id)
            .on_click(cx.listener(move |s, _, _, cx| {
                if let Err(err) = act(s, id, cx) {
                    s.status = err.into()
                }
                cx.notify()
            }))
    };
    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .gap_2()
        .child("範本將取代路由及 DNS，缺省時沿用入站。僅使用可信 JSON，內容可能包含明文憑證。")
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(btn("核心"))
                .child(["Xray", "sing-box"][t.core])
                .child(btn("一般 / TUN"))
                .child(["一般", "TUN"][t.variant])
                .child(btn("啟用"))
                .child(btn("僅加入代理出站")),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .children(
                    ["貼上 JSON", "複製 JSON", "清除", "貼上上游標籤", "取消上游"]
                        .into_iter()
                        .map(btn),
                )
                .child(d.via.clone()),
        )
        .child(
            div()
                .id("preview-template")
                .overflow_y_scroll()
                .flex_1()
                .p_3()
                .bg(rgb(0xf6f8fc))
                .child(
                    d.data[t.variant]
                        .as_ref()
                        .map(|v| serde_json::to_string_pretty(v).unwrap())
                        .unwrap_or_else(|| "尚未設定，使用預設配置".into()),
                ),
        )
        .child(
            div()
                .flex()
                .gap_2()
                .child(btn("取消"))
                .child(btn("確認信任並儲存"))
                .child("僅本次執行"),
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
    t.data[0] = Some(json!({"outbounds":[{"tag":"next","type":"direct"}]}));
    let mut cfg = json!({"inbounds":[{}],"outbounds":[{"tag":"proxy","server":"example.invalid"},{"type":"direct"},{"server":"127.0.0.1","tag":"local"}]});
    t.apply(Engine::Sing, false, &mut cfg).unwrap();
    assert_eq!(cfg["outbounds"][0]["detour"], "next");
    assert!(cfg["outbounds"][1]["detour"].is_null());
    assert_eq!(cfg["outbounds"][2]["tag"], "next");
    assert!(t.apply(Engine::Sing, false, &mut cfg).is_ok());
    t.only = false;
    assert!(t.apply(Engine::Sing, false, &mut cfg).is_err())
}
