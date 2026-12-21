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
enum Action {
    List,
    Close(String),
    CloseAll,
}
enum Reply {
    List(Vec<Connection>),
    Done,
}
fn execute(ep: &Endpoint, a: Action) -> Option<Reply> {
    match a {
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
        if self.rx.is_some() && matches!(a, Action::List) {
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
            Some(Reply::List(rows)) => c.rows = rows,
            Some(Reply::Done) => c.send(Action::List),
            None => {}
        }
        changed = true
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
