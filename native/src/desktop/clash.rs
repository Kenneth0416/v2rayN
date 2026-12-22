pub(super) mod preferences;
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
    kind: String,
    elapsed: Option<u64>,
    time: String,
    upload: u64,
    download: u64,
    bytes: String,
}
fn connections(data: &Value) -> Vec<Connection> {
    // Use the bundled SQLite RFC3339 parser on the background worker. The
    // statement and reference time are shared across this snapshot.
    let clock = rusqlite::Connection::open_in_memory().ok();
    let mut age = clock
        .as_ref()
        .and_then(|db| db.prepare("SELECT max(0,?1-unixepoch(?2))").ok());
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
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
            let mut host = host.to_owned();
            let sniff = get("sniffHost");
            let distinct = !sniff.is_empty() && !host.eq_ignore_ascii_case(sniff);
            let port = &m["destinationPort"];
            if let Some(p) = port.as_str().filter(|p| !p.is_empty()) {
                host.push(':');
                host.push_str(p)
            } else if let Some(p) = port.as_u64() {
                host.push_str(&format!(":{p}"))
            }
            if distinct {
                host.push_str(&format!(" ({sniff})"))
            }
            let elapsed = c["start"].as_str().and_then(|start| {
                age.as_mut()?
                    .query_row(rusqlite::params![now, start], |r| r.get::<_, u64>(0))
                    .ok()
            });
            let time = elapsed
                .map(|n| format!("{:02}:{:02}:{:02}", n / 3600 % 24, n / 60 % 60, n % 60))
                .unwrap_or_else(|| "—".into());
            let upload = c["upload"].as_u64().unwrap_or_default();
            let download = c["download"].as_u64().unwrap_or_default();
            let chain = c["chains"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(" › ");
            Some(Connection {
                id,
                host,
                chain: match c["rule"].as_str().filter(|v| !v.is_empty()) {
                    Some(rule) => format!("{rule} , {chain}"),
                    None => chain,
                },
                net: get("network").into(),
                kind: get("type").into(),
                process: get("processPath").into(),
                time,
                elapsed,
                upload,
                download,
                bytes: format!("↑{upload} ↓{download} B"),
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
struct ProxyGroup {
    name: String,
    kind: String,
    active: String,
    details: Vec<(String, String)>,
}
impl ProxyGroup {
    fn select(&self, name: &str) -> Option<Action> {
        (self.kind == "Selector"
            && !self.name.is_empty()
            && !name.is_empty()
            && self.details.iter().any(|(n, _)| n == name))
        .then(|| Action::Select(self.name.clone(), name.into()))
    }
}
#[derive(Default)]
struct Proxies {
    mode: String,
    modes: Vec<String>,
    groups: Vec<ProxyGroup>,
    index: usize,
    history: HashMap<String, Option<u64>>,
}
impl Proxies {
    fn current(&self) -> Option<&ProxyGroup> {
        self.groups.get(self.index)
    }
}
fn valid_delay(ms: u64) -> bool {
    ms > 0 && ms != 99_999_999
}

// Match ClashProxiesViewModel.TestGroupProxiesDelay. Each worker takes a
// distinct output slot, so a slow proxy neither stalls a batch nor reorders it.
const DELAY_WORKERS: usize = 4;
fn measure_delays(
    names: Vec<String>,
    probe: impl Fn(&str) -> Option<u64> + Sync,
) -> Vec<(String, Option<u64>)> {
    let workers = names.len().min(DELAY_WORKERS);
    let mut results: Vec<_> = names.into_iter().map(|name| (name, None)).collect();
    let pending = std::sync::Mutex::new(results.iter_mut());
    let run = || loop {
        let next = pending.lock().unwrap().next();
        let Some((name, value)) = next else { break };
        *value = probe(name).filter(|ms| valid_delay(*ms));
    };
    std::thread::scope(|scope| {
        for _ in 1..workers {
            // On thread exhaustion the calling worker still drains the queue.
            if std::thread::Builder::new()
                .spawn_scoped(scope, run)
                .is_err()
            {
                break;
            }
        }
        run();
    });
    results
}
fn proxies(data: &Value, settings: &Value) -> Option<Proxies> {
    let all = data["proxies"].as_object()?;
    let mut groups = Vec::new();
    let mut history = HashMap::new();
    for (name, p) in all {
        if let Some(last) = p["history"].as_array().and_then(|l| l.last()) {
            history.insert(
                name.clone(),
                last["delay"].as_u64().filter(|v| valid_delay(*v)),
            );
        }
        let kind = p["type"].as_str().unwrap_or_default();
        if name != "GLOBAL"
            && !matches!(
                kind.to_ascii_lowercase().as_str(),
                "selector" | "urltest" | "loadbalance" | "fallback"
            )
        {
            continue;
        }
        let details = p["all"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .filter_map(|n| {
                let p = all.get(n)?;
                Some((
                    n.to_owned(),
                    p["type"].as_str().unwrap_or_default().to_owned(),
                ))
            })
            .collect();
        groups.push(ProxyGroup {
            name: name.clone(),
            kind: kind.into(),
            active: p["now"].as_str().unwrap_or_default().into(),
            details,
        });
    }
    groups.sort_by_key(|g| g.name == "GLOBAL");
    if groups.is_empty() {
        groups.push(ProxyGroup {
            name: "目前出口".into(),
            details: all
                .iter()
                .map(|(name, p)| {
                    (
                        name.clone(),
                        p["type"].as_str().unwrap_or_default().to_owned(),
                    )
                })
                .collect(),
            ..Default::default()
        });
    }
    Some(Proxies {
        groups,
        index: 0,
        history,
        mode: settings["mode"].as_str().unwrap_or_default().into(),
        modes: settings["mode-list"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .filter(|m| !m.is_empty())
            .map(str::to_owned)
            .collect(),
    })
}
enum Action {
    Reload,
    Mode(String),
    Select(String, String),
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
        Action::Select(group, name) => {
            ep.request(
                "PUT",
                &format!("/proxies/{}", encode(&group)),
                &serde_json::json!({"name":name}).to_string(),
            )?;
            reload()
        }
        Action::Delay(names) => {
            let target = encode(options::current().target(false));
            let values = measure_delays(names, |name| {
                let path = format!("/proxies/{}/delay?timeout=5000&url={target}", encode(name));
                ep.request("GET", &path, "")?["delay"].as_u64()
            });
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
    delay_rx: Option<mpsc::Receiver<Option<Reply>>>,
    proxies: Proxies,
    delays: HashMap<String, Option<u64>>,
    focus_proxy: Option<String>,
    proxy_menu: bool,
    prefs: preferences::Preferences,
    dropdown: Option<&'static str>,
    column: Option<usize>,
    save_error: bool,
    tab: u8,
    rows: Vec<Connection>,
    editing: bool,
    query: String,
    context: Option<String>,
    confirm: bool,
    last: Option<Instant>,
    error: bool,
}
impl Clash {
    fn persist(&mut self) {
        self.save_error = !preferences::save(&self.prefs);
    }
    fn toggle(&mut self, id: &'static str) {
        self.dropdown = if self.dropdown == Some(id) {
            None
        } else {
            Some(id)
        };
    }
    fn reload_proxies(&mut self, mut proxies: Proxies) {
        let previous = self.proxies.current().map(|g| g.name.as_str());
        if let Some(i) = proxies
            .groups
            .iter()
            .position(|g| Some(g.name.as_str()) == previous)
        {
            proxies.index = i;
            self.focus_proxy
                .take_if(|name| !proxies.groups[i].details.iter().any(|r| r.0 == *name));
        } else {
            self.focus_proxy = None;
        }
        if self.focus_proxy.is_none() {
            self.proxy_menu = false;
        }
        self.delays.extend(proxies.history.drain());
        self.proxies = proxies;
    }
    fn focus_group(&mut self, i: usize) {
        self.proxy_menu = false;
        if i != self.proxies.index && i < self.proxies.groups.len() {
            self.proxies.index = i;
            self.focus_proxy = None;
        }
    }
    fn activate_proxy(&mut self) {
        self.proxy_menu = false;
        if let Some(group) = self.proxies.current()
            && let Some(name) = self.focus_proxy.as_deref()
            && let Some(a) = group.select(name)
        {
            self.send(a);
        }
    }
    fn send(&mut self, a: Action) {
        let Some(ep) = self.ep.clone() else { return };
        if self.rx.is_some() && matches!(a, Action::List | Action::Reload | Action::Delay(_))
            || self.delay_rx.is_some() && matches!(a, Action::Reload | Action::Delay(_))
        {
            return;
        }
        let (tx, rx) = mpsc::channel();
        if matches!(a, Action::Delay(_)) {
            self.delay_rx = Some(rx);
        } else {
            self.rx = Some(rx);
        }
        self.last = Some(Instant::now());
        self.confirm = false;
        if std::thread::Builder::new()
            .spawn(move || {
                let _ = tx.send(execute(&ep, a));
            })
            .is_err()
        {
            self.error = true;
        }
    }
}
pub(super) fn poll(p: &mut Panel) -> bool {
    let c = &mut p.clash;
    let ep = p.options.traffic.endpoint();
    if c.ep.as_ref() != ep {
        *c = Clash {
            ep: ep.cloned(),
            prefs: preferences::load(),
            ..Default::default()
        };
        return true;
    }
    if c.ep.is_none() {
        return false;
    }
    let mut changed = false;
    let ready = |slot: &mut Option<mpsc::Receiver<Option<Reply>>>| {
        let reply = match slot.as_ref()?.try_recv() {
            Ok(reply) => reply,
            Err(mpsc::TryRecvError::Empty) => return None,
            Err(mpsc::TryRecvError::Disconnected) => None,
        };
        *slot = None;
        Some(reply)
    };
    for reply in [ready(&mut c.rx), ready(&mut c.delay_rx)]
        .into_iter()
        .flatten()
    {
        c.error = reply.is_none() || (changed && c.error);
        match reply {
            Some(Reply::Reload(proxies)) => c.reload_proxies(proxies),
            Some(Reply::Delays(details)) => c.delays.extend(details),
            Some(Reply::List(rows)) => {
                c.context.take_if(|id| !rows.iter().any(|r| r.id == *id));
                c.rows = rows;
            }
            Some(Reply::Done) => c.send(Action::List),
            None => {}
        }
        changed = true
    }
    if p.tab != c.tab {
        c.last = None;
        c.tab = p.tab;
        c.dropdown = None;
        c.column = None;
        c.context = None;
        c.proxy_menu = false;
        c.editing = false;
        c.confirm = false
    }
    if p.page == "nodes"
        && p.tab == 1
        && c.last.is_none_or(|t| {
            !c.prefs.stop_proxy && t.elapsed() >= Duration::from_secs(c.prefs.proxy_interval)
        })
    {
        c.send(Action::Reload)
    }
    if p.page == "nodes"
        && p.tab == 2
        && !c.confirm
        && c.last.is_none_or(|t| {
            !c.prefs.paused && t.elapsed() >= Duration::from_secs(c.prefs.connection_interval)
        })
    {
        c.send(Action::List)
    }
    changed
}
pub(super) fn key(p: &mut Panel, ev: &gpui::KeyDownEvent, cx: &mut Context<Panel>) -> bool {
    let c = &mut p.clash;
    if p.page == "nodes"
        && p.editor.is_none()
        && p.popup.is_empty()
        && ev.keystroke.key == "escape"
        && (c.dropdown.is_some() || c.column.is_some())
    {
        c.dropdown = None;
        c.column = None;
        cx.notify();
        return true;
    }
    if p.page == "nodes"
        && p.tab == 1
        && p.editor.is_none()
        && !p.typing
        && p.popup.is_empty()
        && c.ep.is_some()
    {
        match ev.keystroke.key.as_str() {
            "enter" if c.dropdown.is_some() => c.dropdown = None,
            "escape" if c.proxy_menu => c.proxy_menu = false,
            "f5" => c.send(Action::Reload),
            "enter" => {
                if !ev.is_held {
                    c.activate_proxy()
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
            let previous = p.clash.prefs.clone();
            f(&mut p.clash);
            if previous != p.clash.prefs {
                p.clash.persist();
            }
            cx.notify()
        }))
}
const COLS: [&str; 7] = [
    "主機",
    "規則與代理鏈",
    "網路",
    "類型",
    "程序路徑",
    "經過時間",
    "流量",
];
impl Connection {
    fn fields(&self) -> [&str; 7] {
        [
            &self.host,
            &self.chain,
            &self.net,
            &self.kind,
            &self.process,
            &self.time,
            &self.bytes,
        ]
    }
}
impl Clash {
    fn shown(&self) -> Vec<usize> {
        let mut ids: Vec<_> = self
            .rows
            .iter()
            .enumerate()
            .filter_map(|(i, r)| r.host.contains(&self.query).then_some(i))
            .collect();
        if let Some((col, reverse)) = self.prefs.order {
            ids.sort_by(|&a, &b| {
                let (x, y) = (&self.rows[a], &self.rows[b]);
                let cmp = match col {
                    5 => x.elapsed.cmp(&y.elapsed),
                    6 => x
                        .upload
                        .saturating_add(x.download)
                        .cmp(&y.upload.saturating_add(y.download)),
                    _ => x.fields()[col].cmp(y.fields()[col]),
                };
                if reverse { cmp.reverse() } else { cmp }
            });
        }
        ids
    }
    fn widths(&self, ids: &[usize]) -> [f32; 7] {
        if !self.prefs.wide {
            return self.prefs.widths;
        }
        let mut widths = [60., 100., 60., 60., 80., 80., 60.];
        for &i in ids {
            for (width, value) in widths.iter_mut().zip(self.rows[i].fields()) {
                let estimate = value
                    .chars()
                    .take(160)
                    .map(|ch| if ch.is_ascii() { 7. } else { 14. })
                    .sum::<f32>()
                    + 12.;
                *width = f32::max(*width, estimate);
            }
        }
        widths
    }
}
pub(super) fn render(p: &Panel, cx: &Context<Panel>) -> gpui::Div {
    let c = &p.clash;
    if p.tab == 1 {
        return proxy_view(c, cx);
    }
    let shown = c.shown();
    let widths = c.widths(&shown);
    let total = widths.iter().sum::<f32>() + 56.;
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
                } else if c.query.is_empty() {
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
        .child(format!("{}/{}", shown.len(), c.rows.len()))
        .when(!c.query.is_empty(), |v| {
            v.child(button("clash-reset", "清除", false, cx, |c| {
                c.query.clear()
            }))
        })
        .child(button("clash-refresh", "刷新", false, cx, |c| {
            c.send(Action::List)
        }))
        .child(button("clash-fit", "欄寬", c.prefs.wide, cx, |c| {
            c.prefs.wide = !c.prefs.wide
        }))
        .child(button(
            "clash-pause",
            if c.prefs.paused {
                "自動刷新關"
            } else {
                "自動刷新開"
            },
            !c.prefs.paused,
            cx,
            |c| {
                c.prefs.paused = !c.prefs.paused;
                if !c.prefs.paused {
                    c.last = None
                }
            },
        ))
        .child(button(
            "clash-rate",
            format!("{} 秒", c.prefs.connection_interval),
            false,
            cx,
            |c| {
                c.prefs.connection_interval = preferences::cycle(c.prefs.connection_interval);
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
        .when(c.save_error, |v| v.child("無法儲存顯示設定"))
        .when(c.error, |v| v.child("本機 API 請求失敗"))
        .when_some(c.context.as_ref(), |v, id| {
            let id = id.clone();
            v.child(
                div()
                    .flex()
                    .gap_1()
                    .child(button(
                        "clash-one",
                        "中斷選取連線",
                        false,
                        cx,
                        move |c| {
                            c.context = None;
                            c.send(Action::Close(id.clone()));
                        },
                    ))
                    .child(button("clash-all", "中斷全部", false, cx, |c| {
                        c.context = None;
                        c.confirm = true
                    }))
                    .child(button("clash-dismiss", "取消", false, cx, |c| {
                        c.context = None
                    })),
            )
        })
        .when_some(c.column, |v, col| {
            v.child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_1()
                    .items_center()
                    .child(format!("{} · {} px", COLS[col], widths[col]))
                    .child(button("col-minus", "縮窄", false, cx, move |c| {
                        c.prefs.resize(widths, col, -20.)
                    }))
                    .child(button("col-plus", "加寬", false, cx, move |c| {
                        c.prefs.resize(widths, col, 20.)
                    }))
                    .child(button("col-left", "左移", false, cx, move |c| {
                        c.prefs.shift(col, false)
                    }))
                    .child(button("col-right", "右移", false, cx, move |c| {
                        c.prefs.shift(col, true)
                    }))
                    .child(button("col-reset", "重設欄位", false, cx, |c| {
                        c.prefs.reset_columns()
                    }))
                    .child(button("col-close", "關閉", false, cx, |c| {
                        c.column = None
                    })),
            )
        })
        .when(shown.is_empty(), |v| v.child("無符合的連線"))
        .child(
            div()
                .id("clash-grid")
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .overflow_x_scroll()
                .child(
                    div()
                        .flex()
                        .flex_none()
                        .w(px(total))
                        .h(px(25.))
                        .child(div().w(px(48.)).flex_none().child("操作"))
                        .children(c.prefs.columns.into_iter().map(|i| {
                            let title = COLS[i];
                            let arrow = match c.prefs.order {
                                Some((col, true)) if i == col => " ↓",
                                Some((col, false)) if i == col => " ↑",
                                _ => "",
                            };
                            div()
                                .id(("connection-col", i))
                                .flex_none()
                                .w(px(widths[i]))
                                .cursor_pointer()
                                .child(format!("{title}{arrow}"))
                                .on_mouse_down(
                                    gpui::MouseButton::Right,
                                    cx.listener(move |p, _, _, cx| {
                                        p.clash.column = Some(i);
                                        cx.notify();
                                    }),
                                )
                                .on_click(cx.listener(move |p, _, _, cx| {
                                    p.clash.prefs.order =
                                        Some((i, p.clash.prefs.order == Some((i, false))));
                                    p.clash.persist();
                                    p.clash.editing = false;
                                    cx.notify()
                                }))
                        })),
                )
                .child(
                    uniform_list(
                        "clash-connections",
                        shown.len(),
                        cx.processor(move |p, range: std::ops::Range<usize>, _, cx| {
                            range
                                .filter_map(|ix| {
                                    let r = p.clash.rows.get(*shown.get(ix)?)?;
                                    let id = r.id.clone();
                                    let target = id.clone();
                                    Some(
                                        div()
                                            .id(("connection-row", ix))
                                            .flex()
                                            .items_center()
                                            .w(px(total))
                                            .h(px(28.))
                                            .border_b_1()
                                            .border_color(rgb(0xe2e9f4))
                                            .when(p.clash.context.as_ref() == Some(&id), |v| {
                                                v.bg(rgb(0xeaf1fb))
                                            })
                                            .on_mouse_down(
                                                gpui::MouseButton::Right,
                                                cx.listener(move |p, _, _, cx| {
                                                    p.clash.editing = false;
                                                    p.clash.context = Some(target.clone());
                                                    p.clash.confirm = false;
                                                    cx.notify()
                                                }),
                                            )
                                            .child(
                                                div()
                                                    .id(("close-connection", ix))
                                                    .text_color(rgb(0xc83f4b))
                                                    .cursor_pointer()
                                                    .flex_none()
                                                    .w(px(48.))
                                                    .child("中斷")
                                                    .on_click(cx.listener(move |p, _, _, cx| {
                                                        p.clash.context = None;
                                                        p.clash.send(Action::Close(id.clone()));
                                                        cx.notify()
                                                    })),
                                            )
                                            .children(p.clash.prefs.columns.into_iter().map(|i| {
                                                let (s, width) = (r.fields()[i], widths[i]);
                                                div()
                                                    .flex_none()
                                                    .w(px(width))
                                                    .truncate()
                                                    .child(s.to_owned())
                                            })),
                                    )
                                })
                                .collect()
                        }),
                    )
                    .w(px(total))
                    .flex_1()
                    .min_h_0(),
                ),
        )
}
fn proxy_view(c: &Clash, cx: &Context<Panel>) -> gpui::Div {
    let empty = ProxyGroup::default();
    let g = c.proxies.current().unwrap_or(&empty);
    let mut rows = g.details.clone();
    match c.prefs.sort {
        0 => {
            rows.sort_by_key(|(name, _)| c.delays.get(name).copied().flatten().unwrap_or(u64::MAX))
        }
        1 => rows.sort_by(|a, b| a.0.cmp(&b.0)),
        _ => {}
    }
    let busy = c.rx.is_some() || c.delay_rx.is_some();
    const SORT: [&str; 3] = ["依延遲", "依名稱", "原始順序"];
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
            if c.prefs.stop_proxy {
                "自動刷新關"
            } else {
                "自動刷新開"
            },
            !c.prefs.stop_proxy,
            cx,
            |c| {
                c.prefs.stop_proxy = !c.prefs.stop_proxy;
                if !c.prefs.stop_proxy {
                    c.last = None
                }
            },
        ))
        .child(button(
            "proxy-rate",
            format!("{} 秒", c.prefs.proxy_interval),
            false,
            cx,
            |c| {
                c.prefs.proxy_interval = preferences::cycle(c.prefs.proxy_interval);
            },
        ))
        .child(button(
            "clash-sort",
            format!("{} ▾", SORT[c.prefs.sort]),
            c.dropdown == Some("sort"),
            cx,
            |c| c.toggle("sort"),
        ))
        .when(!c.proxies.modes.is_empty(), |v| {
            v.child(button(
                "clash-mode",
                format!("模式 · {} ▾", c.proxies.mode),
                c.dropdown == Some("mode"),
                cx,
                |c| c.toggle("mode"),
            ))
        })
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
                            .current()
                            .into_iter()
                            .flat_map(|group| &group.details)
                            .map(|(name, _)| name.clone())
                            .collect(),
                    ))
                },
            ))
        });
    div()
        .flex()
        .flex_col()
        .min_h_0()
        .flex_1()
        .px_2()
        .text_xs()
        .child(bar)
        .when_some(c.dropdown, |v, id| {
            let sort = id == "sort";
            let values: Vec<&str> = if sort {
                SORT.to_vec()
            } else {
                c.proxies.modes.iter().map(String::as_str).collect()
            };
            v.child(
                div()
                    .id("proxy-choices")
                    .max_h(px(120.))
                    .overflow_y_scroll()
                    .flex_none()
                    .rounded_md()
                    .bg(rgb(0xf3f5fb))
                    .children(values.into_iter().enumerate().map(|(i, item)| {
                        let selected = if sort {
                            i == c.prefs.sort
                        } else {
                            item == c.proxies.mode
                        };
                        let title = match item.to_ascii_lowercase().as_str() {
                            "direct" => "直連",
                            "global" => "全域",
                            "rule" => "規則",
                            _ => item,
                        };
                        let value = item.to_owned();
                        div()
                            .id(("proxy-choice", i))
                            .py_1()
                            .px_2()
                            .cursor_pointer()
                            .child(format!("{} {title}", if selected { "✓" } else { "  " }))
                            .on_click(cx.listener(move |p, _, _, cx| {
                                let c = &mut p.clash;
                                if sort {
                                    c.prefs.sort = i;
                                    c.persist();
                                } else if !selected {
                                    c.send(Action::Mode(value.clone()));
                                }
                                c.dropdown = None;
                                cx.notify();
                            }))
                    })),
            )
        })
        .when(c.save_error, |v| v.child("無法儲存顯示設定"))
        .when(c.error, |v| v.child("本機 API 請求失敗"))
        .when(c.proxy_menu, |v| {
            v.child(
                div()
                    .flex()
                    .gap_1()
                    .child(button(
                        "proxy-test-selected",
                        "延遲測試",
                        false,
                        cx,
                        |c| {
                            c.proxy_menu = false;
                            if let Some(name) = c.focus_proxy.clone() {
                                c.send(Action::Delay(vec![name]))
                            }
                        },
                    ))
                    .when(g.kind == "Selector", |v| {
                        v.child(button(
                            "proxy-use-selected",
                            "設為活動節點 Enter",
                            false,
                            cx,
                            Clash::activate_proxy,
                        ))
                    })
                    .child(button("proxy-dismiss", "取消", false, cx, |c| {
                        c.proxy_menu = false
                    })),
            )
        })
        .child(
            div()
                .id("clash-proxies")
                .overflow_y_scroll()
                .flex_1()
                .min_h_0()
                .child(div().flex().flex_wrap().gap_1().children(
                    c.proxies.groups.iter().enumerate().map(|(i, group)| {
                        div()
                            .id(("clash-group", i))
                            .cursor_pointer()
                            .rounded_md()
                            .px_2()
                            .py_1()
                            .truncate()
                            .bg(rgb(if i == c.proxies.index {
                                0xdbeafe
                            } else {
                                0xf3f5fb
                            }))
                            .child(format!("{} · {}", group.name, group.kind))
                            .on_click(cx.listener(move |p, _, _, cx| {
                                p.clash.focus_group(i);
                                cx.notify()
                            }))
                    }),
                ))
                .child(
                    div()
                        .py_1()
                        .text_color(rgb(0x60728b))
                        .child(if g.kind == "Selector" {
                            format!("目前出口 {} · F5 更新 · 雙擊或按 Enter 套用", g.active)
                        } else {
                            format!("目前出口 {} · F5 更新", g.active)
                        }),
                )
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
                            let menu_name = name.clone();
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
                                .on_mouse_down(
                                    gpui::MouseButton::Right,
                                    cx.listener(move |p, _, _, cx| {
                                        p.clash.focus_proxy = Some(menu_name.clone());
                                        p.clash.proxy_menu = true;
                                        cx.notify();
                                    }),
                                )
                                .on_click(cx.listener(move |p, ev: &gpui::ClickEvent, _, cx| {
                                    p.clash.proxy_menu = false;
                                    p.clash.focus_proxy = Some(focus.clone());
                                    if ev.click_count() == 2 {
                                        p.clash.activate_proxy()
                                    }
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
                        .when(g.kind == "Selector", |v| {
                            v.child(
                                div()
                                    .id(("proxy-select", i))
                                    .text_color(rgb(if active { 0x059669 } else { 0x1464ea }))
                                    .cursor_pointer()
                                    .child(if active { "已選" } else { "選用" })
                                    .on_click(cx.listener(move |p, _, _, cx| {
                                        p.clash.focus_proxy = Some(name.clone());
                                        p.clash.activate_proxy();
                                        cx.notify()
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
    fn group_delay_limits_parallelism_and_keeps_failed_slots() {
        use std::sync::{Condvar, Mutex};
        let active = Mutex::new((0usize, 0usize));
        let started = Condvar::new();
        let names: Vec<_> = (0..13).map(|i| i.to_string()).collect();
        let results = measure_delays(names.clone(), |name| {
            let mut state = active.lock().unwrap();
            state.0 += 1;
            state.1 = state.1.max(state.0);
            started.notify_all();
            let (mut state, _) = started
                .wait_timeout_while(state, Duration::from_secs(2), |s| s.1 < 4)
                .unwrap();
            state.0 -= 1;
            match name {
                "1" => None,
                "2" => Some(99_999_999),
                _ => name.parse().ok(),
            }
        });
        assert_eq!(active.into_inner().unwrap(), (0, 4));
        assert_eq!(results.len(), names.len());
        for (i, (name, ms)) in results.iter().enumerate() {
            assert_eq!(name, &names[i]);
            assert_eq!(*ms, (i >= 3).then_some(i as u64));
        }
        assert!(measure_delays(vec![], |_| unreachable!()).is_empty());
    }
    #[test]
    fn repeated_delay_does_not_replace_inflight_batch() {
        let (tx, rx) = mpsc::channel();
        let mut clash = Clash {
            ep: Some(Endpoint::new("127.0.0.1:1".parse().unwrap(), String::new())),
            delay_rx: Some(rx),
            ..Default::default()
        };
        clash.send(Action::Delay(vec![]));
        assert!(tx.send(None).is_ok());
        assert!(clash.rx.is_none());
    }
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
    fn all_connections_sort_and_filter() {
        use serde_json::json;
        let raw:Vec<_>=(0..503).map(|i|json!({"id":format!("{i}"),"start":"2021-04-01T09:00:00.123456789+08:00","rule":"Rule","metadata":{"host":"site","destinationPort":443,"sniffHost":format!("Host{i}"),"type":"mixed"},"download":i})).collect();
        let mut c = Clash {
            rows: connections(&json!({"connections":raw})),
            ..Default::default()
        };
        assert_eq!(c.shown().len(), 503);
        assert!(c.rows[0].elapsed.is_some());
        assert_eq!(c.rows[0].kind, "mixed");
        assert_eq!(c.rows[0].host, "site:443 (Host0)");
        c.prefs.order = Some((6, true));
        assert_eq!(c.shown()[0], 502);
        c.query = "Host502".into();
        assert_eq!(c.shown(), [502]);
        c.query = "host502".into();
        assert!(c.shown().is_empty());
        c.prefs.wide = true;
        assert!(c.widths(&[502])[0] > 100.);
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
        assert_eq!(proxies.current().unwrap().active, "proxy");
        assert_eq!(proxies.current().unwrap().details.len(), 2);
        assert_eq!(proxies.modes.len(), 3);
    }
    #[test]
    fn selector_groups_keep_membership_and_focus() {
        use serde_json::json;
        let data = json!({"proxies":{
            "GLOBAL":{"type":"Selector","all":["A/B","auto"]},
            "A/B":{"type":"Selector","all":["other","bad","a"],"now":"a"},
            "auto":{"type":"URLTest","all":["a"]},
            "a":{"type":"Direct","history":[{"delay":55},{"delay":1}]},
            "other":{"type":"Trojan","history":[{"delay":99999999}]}
        }});
        let load =
            || proxies(&data, &json!({"mode":"rule","mode-list":["rule","custom"]})).unwrap();
        let mut c = Clash::default();
        c.reload_proxies(load());
        assert_eq!(c.proxies.groups.last().unwrap().name, "GLOBAL");
        assert_eq!(c.proxies.modes[1], "custom");
        assert_eq!(c.delays["a"], Some(1));
        assert_eq!(c.delays["other"], None);
        let first = c.proxies.current().unwrap();
        assert_eq!(first.details[0].0, "other");
        assert_eq!(first.details.len(), 2);
        assert!(matches!(first.select("a"),Some(Action::Select(group,n)) if group=="A/B"&&n=="a"));
        assert!(first.select("bad").is_none());
        c.focus_proxy = Some("a".into());
        c.focus_group(1);
        assert!(c.focus_proxy.is_none());
        assert!(c.proxies.current().unwrap().select("a").is_none());
        c.focus_proxy = Some("a".into());
        c.reload_proxies(load());
        assert_eq!(c.proxies.index, 1);
        assert_eq!(c.focus_proxy.as_deref(), Some("a"));
        c.reload_proxies(
            proxies(&json!({"proxies":{"new":{"type":"Selector"}}}), &json!({})).unwrap(),
        );
        assert!(c.focus_proxy.is_none());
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
