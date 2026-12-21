use super::*;
use serde_json::Value;
use std::{
    io::{Read, Write},
    net::{SocketAddr, TcpStream},
    sync::mpsc,
    time::Instant,
};

#[derive(Clone, PartialEq)]
pub(super) struct Endpoint {
    addr: SocketAddr,
    token: String,
}
impl Endpoint {
    pub(super) fn new(addr: SocketAddr, token: String) -> Self {
        Self { addr, token }
    }
    fn request(&self, method: &str, path: &str, body: &str) -> Option<Value> {
        let timeout = Duration::from_secs(if path.contains("/delay?") { 8 } else { 1 });
        let mut stream = TcpStream::connect_timeout(&self.addr, timeout).ok()?;
        stream.set_read_timeout(Some(timeout)).ok()?;
        stream.set_write_timeout(Some(timeout)).ok()?;
        write!(stream,"{method} {path} HTTP/1.0\r\nHost: {}\r\nAuthorization: Bearer {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",self.addr,self.token,body.len()).ok()?;
        let mut response = Vec::new();
        let start = Instant::now();
        let mut buf = [0u8; 8192];
        while start.elapsed() < timeout && response.len() < 2 * 1024 * 1024 {
            let n = stream.read(&mut buf).ok()?;
            if n == 0 {
                let (headers, data) = std::str::from_utf8(&response)
                    .ok()?
                    .split_once("\r\n\r\n")?;
                return match headers.split_whitespace().nth(1)? {
                    "204" => Some(Value::Null),
                    "200" => serde_json::from_str(data).ok(),
                    _ => None,
                };
            }
            response.extend_from_slice(&buf[..n]);
        }
        None
    }
}
fn encode(s: &str) -> String {
    percent_encoding::utf8_percent_encode(s, percent_encoding::NON_ALPHANUMERIC).to_string()
}
struct Connection {
    id: String,
    host: String,
    chain: String,
    net: String,
    process: String,
    bytes: String,
}
fn connections(data: &Value) -> Vec<Connection> {
    data["connections"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|c| {
            let id = c["id"].as_str()?.to_owned();
            if id.is_empty() {
                return None;
            }
            let m = &c["metadata"];
            let get = |key: &str| m[key].as_str().unwrap_or_default();
            let mut host = get("host");
            if host.is_empty() {
                host = get("destinationIP")
            }
            let port = get("destinationPort");
            let chain = c["chains"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(" › ");
            Some(Connection {
                id,
                host: if port.is_empty() {
                    host.into()
                } else {
                    format!("{host}:{port}")
                },
                chain,
                net: format!("{} {}", get("network"), get("type")),
                process: get("processPath").into(),
                bytes: format!(
                    "↑{} ↓{} B",
                    c["upload"].as_u64().unwrap_or_default(),
                    c["download"].as_u64().unwrap_or_default()
                ),
            })
        })
        .collect()
}
pub(super) fn modes(cfg: &mut Value) -> Result<(), &'static str> {
    use serde_json::json;
    let outs = cfg["outbounds"].as_array_mut().ok_or("無法讀取出站設定")?;
    if !outs.iter().any(|o| o["tag"] == "proxy") || outs.iter().any(|o| o["tag"] == "Policy") {
        return Err("核心未提供相容的代理出口");
    }
    if !outs.iter().any(|o| o["tag"] == "direct") {
        outs.push(json!({"type":"direct","tag":"direct"}))
    }
    outs.push(
        json!({"type":"selector","tag":"Policy","outbounds":["proxy","direct"],"default":"proxy"}),
    );
    if cfg["route"]["rules"].is_null() {
        cfg["route"]["rules"] = json!([])
    }
    let rules = cfg["route"]["rules"].as_array_mut().ok_or("路由格式錯誤")?;
    let start = rules
        .iter()
        .take_while(|r| {
            matches!(r["action"].as_str(), Some("sniff" | "hijack-dns"))
                || r["network"][0] == "icmp"
        })
        .count();
    rules.splice(
        start..start,
        [
            json!({"clash_mode":"Global","outbound":"Policy"}),
            json!({"clash_mode":"Direct","outbound":"direct"}),
        ],
    );
    cfg["experimental"]["clash_api"]["default_mode"] = json!("Rule");
    if let Some(e) = cfg["experimental"].as_object_mut() {
        e.remove("cache_file");
    }
    Ok(())
}
#[derive(Default)]
struct Proxies {
    mode: String,
    modes: Vec<String>,
    active: String,
    details: Vec<(String, String)>,
    selector: bool,
}
fn proxies(data: &Value, settings: &Value) -> Option<Proxies> {
    let all = data["proxies"].as_object()?;
    let selector = all.get("Policy").filter(|g| g["type"] == "Selector");
    let mut details = Vec::new();
    for (name, p) in all {
        if name == "GLOBAL" || name == "Policy" {
            continue;
        }
        if let Some(group) = selector
            && !group["all"].as_array()?.iter().any(|v| v == name)
        {
            continue;
        }
        details.push((name.clone(), p["type"].as_str().unwrap_or_default().into()));
    }
    Some(Proxies {
        mode: settings["mode"].as_str()?.into(),
        modes: settings["mode-list"]
            .as_array()?
            .iter()
            .filter_map(Value::as_str)
            .filter(|&s| matches!(s, "Rule" | "Direct" | "Global"))
            .map(str::to_owned)
            .collect(),
        active: selector
            .and_then(|v| v["now"].as_str())
            .unwrap_or_default()
            .into(),
        selector: selector.is_some(),
        details,
    })
}
enum Action {
    Reload,
    Mode(String),
    Select(String),
    Delay(Vec<String>),
    List,
    Close(String),
    CloseAll,
}
enum Reply {
    Reload(Proxies),
    Delays(Vec<(String, Option<u64>)>),
    List(Vec<Connection>),
    Done,
}
fn execute(ep: &Endpoint, a: Action) -> Option<Reply> {
    let reload = || {
        Some(Reply::Reload(proxies(
            &ep.request("GET", "/proxies", "")?,
            &ep.request("GET", "/configs", "")?,
        )?))
    };
    match a {
        Action::Reload => reload(),
        Action::Mode(mode) => {
            ep.request(
                "PATCH",
                "/configs",
                &serde_json::json!({"mode":mode}).to_string(),
            )?;
            reload()
        }
        Action::Select(name) => {
            ep.request(
                "PUT",
                "/proxies/Policy",
                &serde_json::json!({"name":name}).to_string(),
            )?;
            reload()
        }
        Action::Delay(names) => {
            let target = encode(options::current().target(false));
            let values = names
                .into_iter()
                .map(|name| {
                    let path =
                        format!("/proxies/{}/delay?timeout=5000&url={target}", encode(&name));
                    let value = ep
                        .request("GET", &path, "")
                        .and_then(|d| d["delay"].as_u64());
                    (name, value)
                })
                .collect();
            Some(Reply::Delays(values))
        }
        Action::List => Some(Reply::List(connections(&ep.request(
            "GET",
            "/connections",
            "",
        )?))),
        Action::Close(id) => ep
            .request("DELETE", &format!("/connections/{}", encode(&id)), "")
            .map(|_| Reply::Done),
        Action::CloseAll => ep
            .request("DELETE", "/connections", "")
            .map(|_| Reply::Done),
    }
}
#[derive(Default)]
pub(super) struct Clash {
    ep: Option<Endpoint>,
    rx: Option<mpsc::Receiver<Option<Reply>>>,
    proxies: Proxies,
    delays: HashMap<String, Option<u64>>,
    focus_proxy: Option<String>,
    sort: usize,
    stop_proxy: bool,
    tab: u8,
    rows: Vec<Connection>,
    paused: bool,
    editing: bool,
    query: String,
    wide: bool,
    confirm: bool,
    last: Option<Instant>,
    error: bool,
}
impl Clash {
    fn send(&mut self, a: Action) {
        let Some(ep) = self.ep.clone() else { return };
        if self.rx.is_some() && matches!(a, Action::List | Action::Reload) {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        self.last = Some(Instant::now());
        self.confirm = false;
        std::thread::spawn(move || {
            let _ = tx.send(execute(&ep, a));
        });
    }
}
pub(super) fn poll(p: &mut Panel) -> bool {
    let c = &mut p.clash;
    let ep = p.options.traffic.endpoint();
    if c.ep.as_ref() != ep {
        *c = Clash {
            ep: ep.cloned(),
            ..Default::default()
        };
        return true;
    }
    if c.ep.is_none() {
        return false;
    }
    let mut changed = false;
    if let Some(reply) = c.rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
        c.rx = None;
        c.error = reply.is_none();
        match reply {
            Some(Reply::Reload(proxies)) => c.proxies = proxies,
            Some(Reply::Delays(details)) => c.delays.extend(details),
            Some(Reply::List(rows)) => c.rows = rows,
            Some(Reply::Done) => c.send(Action::List),
            None => {}
        }
        changed = true
    }
    if p.tab != c.tab {
        c.last = None;
        c.tab = p.tab;
        c.editing = false;
        c.confirm = false
    }
    if p.page == "nodes"
        && p.tab == 1
        && !c.stop_proxy
        && c.last.is_none_or(|t| t.elapsed() >= Duration::from_secs(3))
    {
        c.send(Action::Reload)
    }
    if p.page == "nodes"
        && p.tab == 2
        && !c.paused
        && !c.confirm
        && c.last.is_none_or(|t| t.elapsed() >= Duration::from_secs(2))
    {
        c.send(Action::List)
    }
    changed
}
pub(super) fn key(p: &mut Panel, ev: &gpui::KeyDownEvent, cx: &mut Context<Panel>) -> bool {
    let c = &mut p.clash;
    if p.page == "nodes"
        && p.tab == 1
        && p.editor.is_none()
        && !p.typing
        && p.popup.is_empty()
        && c.ep.is_some()
    {
        match ev.keystroke.key.as_str() {
            "f5" => c.send(Action::Reload),
            "enter" if c.proxies.selector && c.focus_proxy.is_some() => {
                if let Some(name) = c
                    .focus_proxy
                    .clone()
                    .filter(|name| c.proxies.details.iter().any(|item| item.0 == *name))
                    && c.rx.is_none()
                {
                    c.send(Action::Select(name))
                }
            }
            _ => return false,
        }
        cx.notify();
        return true;
    }
    if p.page != "nodes"
        || p.tab != 2
        || !c.editing
        || p.editor.is_some()
        || !p.popup.is_empty()
        || c.ep.is_none()
    {
        return false;
    }
    let k = &ev.keystroke;
    match k.key.as_str() {
        "escape" | "enter" => c.editing = false,
        "backspace" => {
            c.query.pop();
        }
        "delete" => c.query.clear(),
        "v" if k.modifiers.control => {
            if let Some(t) = cx.read_from_clipboard().and_then(|v| v.text()) {
                c.query = t.trim().chars().take(128).collect()
            }
        }
        _ if !k.modifiers.control && !k.modifiers.alt && c.query.chars().count() < 128 => {
            if let Some(v) = k
                .key_char
                .as_deref()
                .or_else(|| (k.key.len() == 1).then_some(k.key.as_str()))
            {
                c.query.push_str(v)
            }
        }
        _ => {}
    }
    cx.notify();
    true
}
fn button(
    id: &'static str,
    title: impl Into<gpui::SharedString>,
    on: bool,
    cx: &Context<Panel>,
    f: impl Fn(&mut Clash) + 'static,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .rounded_md()
        .px_2()
        .py_1()
        .text_xs()
        .truncate()
        .cursor_pointer()
        .bg(rgb(if on { 0x1464ea } else { 0xeaf1fb }))
        .text_color(rgb(if on { 0xffffff } else { 0x153c72 }))
        .child(title.into())
        .on_click(cx.listener(move |p, _, _, cx| {
            p.clash.editing = false;
            f(&mut p.clash);
            cx.notify()
        }))
}
pub(super) fn render(p: &Panel, cx: &Context<Panel>) -> gpui::Div {
    let c = &p.clash;
    if p.tab == 1 {
        return proxy_view(c, cx);
    }
    let filter = c.query.to_lowercase();
    let shown = c
        .rows
        .iter()
        .filter(|r| r.host.to_lowercase().contains(&filter))
        .collect::<Vec<_>>();
    let width = if c.wide {
        (shown
            .iter()
            .map(|r| r.host.chars().count())
            .max()
            .unwrap_or(12) as f32
            * 7.)
            .clamp(100., 380.)
    } else {
        160.
    };
    let bar = div()
        .flex()
        .items_center()
        .flex_wrap()
        .gap_1()
        .py_1()
        .child(
            button(
                "clash-filter",
                if c.editing {
                    format!("{}│", c.query)
                } else if filter.is_empty() {
                    "篩選主機".into()
                } else {
                    c.query.clone()
                },
                c.editing,
                cx,
                |c| c.editing = true,
            )
            .max_w(px(180.)),
        )
        .child(button("clash-fit", "欄寬", c.wide, cx, |c| {
            c.wide = !c.wide
        }))
        .child(button(
            "clash-pause",
            if c.paused { "繼續" } else { "暫停" },
            c.paused,
            cx,
            |c| {
                c.paused = !c.paused;
                c.last = None
            },
        ))
        .child(button(
            "clash-close",
            if c.confirm {
                "確認中斷全部"
            } else {
                "中斷全部"
            },
            c.confirm,
            cx,
            |c| {
                if c.confirm {
                    c.send(Action::CloseAll)
                } else {
                    c.confirm = true
                }
            },
        ))
        .when(c.confirm, |v| {
            v.child(button("clash-cancel", "取消", false, cx, |c| {
                c.confirm = false
            }))
        });
    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .px_2()
        .text_xs()
        .child(bar)
        .when(c.error, |v| v.child("本機 API 請求失敗"))
        .child(
            div()
                .id("clash-connections")
                .overflow_y_scroll()
                .flex_1()
                .min_h_0()
                .when(shown.is_empty(), |v| v.child("無符合的連線"))
                .when(shown.len() > 500, |v| v.child("顯示前 500 筆，請篩選主機"))
                .children(shown.into_iter().take(500).enumerate().map(|(i, r)| {
                    let id = r.id.clone();
                    div()
                        .flex()
                        .gap_2()
                        .items_center()
                        .py_1()
                        .border_b_1()
                        .border_color(rgb(0xe2e9f4))
                        .child(
                            div()
                                .flex_none()
                                .w(px(width))
                                .truncate()
                                .child(r.host.clone()),
                        )
                        .child(div().flex_1().min_w_0().truncate().child(format!(
                            "{} · {} · {} · {}",
                            r.chain, r.net, r.bytes, r.process
                        )))
                        .child(
                            div()
                                .id(("close-connection", i))
                                .text_color(rgb(0xc83f4b))
                                .cursor_pointer()
                                .flex_none()
                                .child("中斷")
                                .on_click(cx.listener(move |p, _, _, cx| {
                                    p.clash.send(Action::Close(id.clone()));
                                    cx.notify()
                                })),
                        )
                })),
        )
}
fn proxy_view(c: &Clash, cx: &Context<Panel>) -> gpui::Div {
    let g = &c.proxies;
    let mut rows = g.details.clone();
    match c.sort {
        0 => {
            rows.sort_by_key(|(name, _)| c.delays.get(name).copied().flatten().unwrap_or(u64::MAX))
        }
        1 => rows.sort_by(|a, b| a.0.cmp(&b.0)),
        _ => {}
    }
    let busy = c.rx.is_some();
    let bar = div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_1()
        .py_1()
        .child(button("clash-reload", "重新載入", false, cx, |c| {
            c.send(Action::Reload)
        }))
        .child(button(
            "clash-refresh",
            if c.stop_proxy { "繼續" } else { "暫停" },
            c.stop_proxy,
            cx,
            |c| {
                c.stop_proxy = !c.stop_proxy;
                c.last = None
            },
        ))
        .child(button(
            "clash-sort",
            ["依延遲", "依名稱", "原始順序"][c.sort],
            false,
            cx,
            |c| c.sort = (c.sort + 1) % 3,
        ))
        .when(!rows.is_empty() && !busy, |v| {
            v.child(button(
                "clash-all-delay",
                if rows.iter().any(|(_, t)| t == "Direct") {
                    "群組測試含直連"
                } else {
                    "群組測試"
                },
                false,
                cx,
                |c| {
                    c.send(Action::Delay(
                        c.proxies
                            .details
                            .iter()
                            .map(|(name, _)| name.clone())
                            .collect(),
                    ))
                },
            ))
        })
        .children(g.modes.iter().map(|mode| {
            let value = mode.clone();
            let title = match mode.as_str() {
                "Direct" => "直連",
                "Global" => "全域",
                _ => "規則",
            };
            button(
                match mode.as_str() {
                    "Direct" => "mode-direct",
                    "Global" => "mode-global",
                    _ => "mode-rule",
                },
                title,
                g.mode == *mode,
                cx,
                move |c| {
                    if c.rx.is_none() {
                        c.send(Action::Mode(value.clone()))
                    }
                },
            )
        }));
    div()
        .flex()
        .flex_col()
        .min_h_0()
        .flex_1()
        .px_2()
        .text_xs()
        .child(bar)
        .when(c.error, |v| v.child("本機 API 請求失敗"))
        .child(
            div()
                .id("clash-proxies")
                .overflow_y_scroll()
                .flex_1()
                .min_h_0()
                .child(div().py_1().text_color(rgb(0x60728b)).child(if g.selector {
                    format!(
                        "Policy · 全域模式出口 {}    F5 更新 · 選取後按 Enter 套用",
                        g.active
                    )
                } else {
                    "目前出口 · 若需切換模式，請於設定啟用全域與直連切換".into()
                }))
                .children(rows.into_iter().enumerate().map(|(i, (name, kind))| {
                    let elapsed = match c.delays.get(&name) {
                        Some(Some(ms)) => format!("{ms} ms"),
                        Some(None) => "失敗".into(),
                        None => "—".into(),
                    };
                    let dest = name.clone();
                    let active = g.active == name;
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .py_1()
                        .border_b_1()
                        .border_color(rgb(0xe2e9f4))
                        .child({
                            let focus = name.clone();
                            div()
                                .id(("proxy-focus", i))
                                .flex_1()
                                .truncate()
                                .cursor_pointer()
                                .bg(rgb(if c.focus_proxy.as_ref() == Some(&name) {
                                    0xdbeafe
                                } else {
                                    0xffffff
                                }))
                                .child(format!("{name} · {kind}"))
                                .on_click(cx.listener(move |p, _, _, cx| {
                                    p.clash.focus_proxy = Some(focus.clone());
                                    cx.notify()
                                }))
                        })
                        .child(elapsed)
                        .when(!busy, |v| {
                            v.child(
                                div()
                                    .id(("proxy-delay", i))
                                    .text_color(rgb(0x1464ea))
                                    .cursor_pointer()
                                    .child("測試")
                                    .on_click(cx.listener(move |p, _, _, cx| {
                                        p.clash.send(Action::Delay(vec![dest.clone()]));
                                        cx.notify()
                                    })),
                            )
                        })
                        .when(g.selector, |v| {
                            v.child(
                                div()
                                    .id(("proxy-select", i))
                                    .text_color(rgb(if active { 0x059669 } else { 0x1464ea }))
                                    .cursor_pointer()
                                    .child(if active { "已選" } else { "選用" })
                                    .on_click(cx.listener(move |p, _, _, cx| {
                                        if p.clash.rx.is_none() {
                                            p.clash.send(Action::Select(name.clone()));
                                            cx.notify()
                                        }
                                    })),
                            )
                        })
                })),
        )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn read_connections() {
        let data = serde_json::json!({"connections":[{"id":"a","metadata":{"destinationIP":"127.0.0.1","destinationPort":"443"},"chains":["proxy","group"]},{"id":""}]});
        let out = connections(&data);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].host, "127.0.0.1:443");
        assert_eq!(out[0].chain, "proxy › group");
        assert_eq!(encode("a/b?"), "a%2Fb%3F");
    }
    #[test]
    fn selector_preserves_routes() {
        use serde_json::json;
        let mut config = json!({"outbounds":[{"tag":"proxy"}],"route":{"rules":[{"action":"hijack-dns"},{"action":"reject"}]},"experimental":{"cache_file":{"enabled":true}}});
        modes(&mut config).unwrap();
        assert_eq!(config["route"]["rules"][0]["action"], "hijack-dns");
        assert_eq!(config["route"]["rules"][1]["clash_mode"], "Global");
        assert_eq!(config["route"]["rules"][3]["action"], "reject");
        assert_eq!(config["experimental"]["clash_api"]["default_mode"], "Rule");
        assert!(config["experimental"]["cache_file"].is_null());
        let data = json!({"proxies":{"Policy":{"type":"Selector","now":"proxy","all":["proxy","direct"]},"proxy":{"type":"Trojan"},"direct":{"type":"Direct"},"GLOBAL":{"type":"Fallback"}}});
        let modes = json!({"mode":"Rule","mode-list":["Rule","Global","Direct"]});
        let proxies = proxies(&data, &modes).unwrap();
        assert_eq!(proxies.active, "proxy");
        assert_eq!(proxies.details.len(), 2);
        assert_eq!(proxies.modes.len(), 3);
    }
    #[test]
    fn close_by_id() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let ep = Endpoint::new(listener.local_addr().unwrap(), "test".into());
        let worker = std::thread::spawn(move || {
            use std::io::BufRead;
            let (mut s, _) = listener.accept().unwrap();
            let h = std::io::BufReader::new(&s)
                .lines()
                .map(Result::unwrap)
                .take_while(|l| !l.is_empty())
                .collect::<Vec<_>>();
            assert_eq!(h[0], "DELETE /connections/abc HTTP/1.0");
            assert!(h.iter().any(|v| v == "Authorization: Bearer test"));
            s.write_all(b"HTTP/1.0 204 No Content\r\n\r\n").unwrap()
        });
        assert!(matches!(
            execute(&ep, Action::Close("abc".into())),
            Some(Reply::Done)
        ));
        worker.join().unwrap()
    }
}
