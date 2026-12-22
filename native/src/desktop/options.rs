use super::*;
mod fonts;
mod fragment;
mod import;
mod lan;
mod legacy;
mod select;
pub(super) use legacy::start_legacy;
mod sources;
pub(super) use sources::poll;
#[cfg(windows)]
mod startup;
pub(super) mod usage;

mod xstats;
use serde::{Deserialize, Serialize};
use std::{
    path::{Path, PathBuf},
    sync::{OnceLock, RwLock},
};

const PROTOCOLS: [(&str, &str); 4] = [
    ("Default", "預設"),
    ("Socks", "SOCKS"),
    ("Split", "HTTP / HTTPS / FTP / SOCKS"),
    ("Http", "HTTP / HTTPS"),
];
fn exception_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b".*_:[];-".contains(&b)
}
const LOG_LEVEL: [&str; 4] = ["warning", "error", "info", "debug"];
const TABS: [(&str, &str); 6] = [
    ("tab-core", "核心設定"),
    ("tab-app", "應用程式"),
    ("tab-test", "測速設定"),
    ("tab-system", "系統代理"),
    ("tab-tun", "TUN 模式"),
    ("tab-engine", "核心類型"),
];
const V4: [&str; 9] = [
    "預設",
    "172.18.0.1/30",
    "172.31.0.1/30",
    "172.20.0.1/30",
    "172.16.0.1/30",
    "192.168.100.1/30",
    "10.10.14.1/30",
    "10.1.0.1/30",
    "10.0.0.1/30",
];
const V6: [&str; 9] = [
    "預設",
    "3fff::172:18:0:1/126",
    "3fff::172:31:0:1/126",
    "3fff::172:20:0:1/126",
    "3fff::172:16:0:1/126",
    "3fff::192:168:100:1/126",
    "3fff::10:10:14:1/126",
    "3fff::10:1:0:1/126",
    "3fff::10:0:0:1/126",
];
fn tab(id: &str) -> usize {
    match id {
        "hwa" | "autorun" | "hide-startup" | "layout" | "font" | "autofit" | "drag"
        | "activation" | "keep_older" | "xstats" | "stats" | "modes" | "history"
        | "clear-history" | "speed" | "cert" | "geo-source" | "srs-source" | "rules-source"
        | "rules-via" | "rules-interval" | "rules-update" => 1,
        "workers" | "timeout" | "ping" | "udp-target" | "ip-api" | "download" => 2,
        "protocol" | "bypass" | "exceptions" => 3,
        "tun_route_only" | "stack" | "mtu" | "auto_route" | "strict" | "ipv6" | "ipv4-address"
        | "ipv6-address" | "icmp" | "dns_mode" | "exclude" | "legacy" => 4,
        _ if id.starts_with("core") => 5,
        _ => 0,
    }
}
const TUN_DNS: [&str; 4] = ["預設", "disabled", "native", "hijack"];
const CERT: [&str; 3] = ["system", "chrome", "mozilla"];
const CORES: [&str; 3] = ["跟隨目前核心", "Xray", "sing-box"];
const KINDS: [(usize, &str, &str); 10] = [
    (1, "core1", "VMess"),
    (2, "core2", "Custom Pre · 新增自訂設定"),
    (3, "core3", "Shadowsocks"),
    (4, "core4", "SOCKS"),
    (5, "core5", "VLESS"),
    (6, "core6", "Trojan"),
    (7, "core7", "Hysteria2"),
    (9, "core9", "WireGuard（無遠端 DNS）"),
    (14, "core14", "MASQUE（內附 sing-box 不支援）"),
    (10, "core10", "HTTP"),
];
const RATES: [u32; 10] = [0, 5, 10, 20, 50, 100, 200, 300, 500, 1000];
const ICMP: [&str; 5] = ["rule", "direct", "unreachable", "drop", "reply"];
fn rate(index: usize) -> String {
    if index == 0 {
        "預設".into()
    } else {
        format!("{} Mbps", RATES[index])
    }
}
const STACKS: [&str; 4] = ["預設", "system", "mixed", "gvisor"];
const MTUS: [u16; 9] = [0, 1280, 1400, 1500, 4000, 9000, 1408, 4064, 65535];
// Preserve indices in settings written before individual switches existed.
const DEST: [u8; 8] = [7, 3, 1, 2, 4, 5, 6, 0];
fn dest_index(bits: u8) -> usize {
    DEST.iter().position(|mask| *mask == bits).unwrap_or(7)
}
const SNIFFERS: [&str; 3] = ["http", "tls", "quic"];

const AGENTS: [&str; 8] = [
    "預設",
    "v2rayN-rs",
    "Mozilla/5.0",
    "chrome",
    "firefox",
    "edge",
    "curl",
    "golang",
];
const MUX: [u16; 6] = [0, 1, 2, 4, 8, 16];
const XUDP: [&str; 3] = ["reject", "allow", "skip"];
const SBMUX: [&str; 4] = ["停用", "smux", "yamux", "h2mux"];
const FP: [&str; 11] = [
    "預設",
    "chrome",
    "firefox",
    "safari",
    "edge",
    "ios",
    "android",
    "360",
    "qq",
    "random",
    "randomized",
];
fn on(v: bool) -> String {
    if v { "開啟" } else { "關閉" }.to_owned()
}
const FONTS: [&str; 4] = [
    "Microsoft JhengHei UI",
    "Microsoft YaHei UI",
    "Segoe UI",
    "Microsoft JhengHei",
];
const LAYOUTS: [&str; 3] = ["上下分割", "左右分割", "頁籤"];
const DOWNLOAD: [&str; 7] = [
    "https://speed.cloudflare.com/__down?bytes=10000000",
    "https://cachefly.cachefly.net/1mb.test",
    "https://cachefly.cachefly.net/10mb.test",
    "https://speed.cloudflare.com/__down?bytes=50000000",
    "https://cachefly.cachefly.net/50mb.test",
    "https://cachefly.cachefly.net/100mb.test",
    "https://speed.cloudflare.com/__down?bytes=99999999",
];
const PING: [&str; 6] = [
    "https://www.gstatic.com/generate_204",
    "https://www.google.com/generate_204",
    "https://www.youtube.com/generate_204",
    "https://www.apple.com/library/test/success.html",
    "https://www.googlevideo.com/generate_204",
    "http://www.msftconnecttest.com/connecttest.txt",
];
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Settings {
    modes: bool,
    fragment: fragment::Fragment,
    #[cfg(windows)]
    #[serde(skip)]
    autorun: bool,
    #[cfg(windows)]
    hide_startup: bool,
    sources: sources::Sources,
    protocol: usize,
    bypass: bool,
    exceptions: String,
    interface: String,
    send: String,
    history: bool,
    xstats: bool,
    stats: bool,
    speed: bool,
    software_rendering: bool,
    logs: bool,
    level: usize,
    cert: usize,
    dns_mode: usize,
    cores: [usize; 11],
    masque_follow: bool,
    masque_sing: bool,
    keep_older: bool,
    up: usize,
    down: usize,
    icmp: usize,
    exclude_private: bool,
    cache: bool,
    port: u16,
    pub imported_proxy: Option<u8>,
    udp: bool,
    sniff: bool,
    route_only: bool,
    tun_route_only: bool,
    second_local: bool,
    dest: usize,
    stack: usize,
    mtu: usize,
    auto_route: bool,
    strict: bool,
    legacy: bool,
    v4: usize,
    v6: usize,
    ipv6: bool,
    fp: usize,
    ua: usize,
    mux: usize,
    xudp: usize,
    udp443: usize,
    sbmux: usize,
    layout: u8,
    font: usize,
    #[serde(skip_serializing_if = "String::is_empty")]
    font_family: String,
    drag: bool,
    autofit: bool,
    activate: bool,
    pub workers: usize,
    pub timeout: u64,
    custom_ping: String,
    custom_download: String,
    download: usize,
    ping: usize,
    udp_target: usize,
    ip_api: usize,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            modes: false,
            fragment: Default::default(),
            #[cfg(windows)]
            autorun: false,
            #[cfg(windows)]
            hide_startup: false,
            sources: Default::default(),
            protocol: 0,
            bypass: false,
            exceptions: String::new(),
            interface: String::new(),
            send: String::new(),
            history: false,
            xstats: false,
            stats: false,
            speed: true,
            software_rendering: false,
            logs: false,
            level: 0,
            cert: 0,
            dns_mode: 0,
            cores: [0; 11],
            masque_follow: false,
            masque_sing: false,
            keep_older: true,
            up: 0,
            down: 0,
            icmp: 0,
            exclude_private: false,
            cache: false,
            port: 17808,
            imported_proxy: None,
            udp: false,
            sniff: false,
            route_only: true,
            tun_route_only: true,
            second_local: false,
            dest: 0,
            stack: 0,
            mtu: 0,
            auto_route: true,
            strict: true,
            legacy: false,
            v4: 0,
            v6: 0,
            ipv6: true,
            fp: 0,
            ua: 0,
            mux: 0,
            xudp: 0,
            udp443: 0,
            sbmux: 0,
            layout: 0,
            font: 0,
            font_family: String::new(),
            drag: false,
            autofit: false,
            activate: false,
            workers: 2,
            timeout: 15,
            custom_ping: String::new(),
            custom_download: String::new(),
            download: 0,
            ping: 0,
            udp_target: 0,
            ip_api: 0,
        }
    }
}
impl Settings {
    pub fn apply_test(
        &self,
        cfg: &mut serde_json::Value,
        engine: Engine,
    ) -> Result<(), &'static str> {
        let mut settings = self.clone();
        settings.logs = false;
        settings.cache = false;
        apply_saved(&settings, cfg, engine)
    }
    // Older releases persisted an 11-slot array plus a MASQUE follow flag.
    // Keep that representation readable without shifting any saved indices.
    fn core_index(&self, kind: usize) -> usize {
        match kind {
            14 if self.masque_follow => 0,
            14 if self.masque_sing => 2,
            14 => 1,
            _ => self.cores.get(kind).copied().unwrap_or(0),
        }
    }
    fn set_core_index(&mut self, kind: usize, index: usize) {
        if kind == 14 {
            self.masque_follow = index == 0;
            self.masque_sing = index == 2;
        } else if let Some(item) = self.cores.get_mut(kind) {
            *item = index;
        }
    }
    pub fn preferred(&self, kind: i64, current: Engine) -> Engine {
        if matches!(kind, 8 | 11) {
            return Engine::Sing;
        }
        if !matches!(kind, 1..=7 | 9 | 10 | 14) {
            return current;
        }
        match self.core_index(kind as usize) {
            1 => Engine::Xray,
            2 => Engine::Sing,
            _ => current,
        }
    }

    fn valid(&self) -> bool {
        self.port > 0
            && (!self.second_local || self.port < u16::MAX)
            && self.v4 < V4.len()
            && self.v6 < V6.len()
            && self.sources.valid()
            && self.protocol < PROTOCOLS.len()
            && self.exceptions.len() <= 2048
            && self.exceptions.bytes().all(exception_char)
            && self.fragment.valid()
            && self.interface.len() <= 128
            && !self.interface.chars().any(char::is_control)
            && (self.send.is_empty()
                || self
                    .send
                    .parse::<std::net::Ipv4Addr>()
                    .is_ok_and(|v| !v.is_unspecified() && !v.is_multicast() && !v.is_broadcast()))
            && self.level < LOG_LEVEL.len()
            && self.dns_mode < TUN_DNS.len()
            && self.cert < CERT.len()
            && self.cores.iter().all(|&c| c < CORES.len())
            && self.up < RATES.len()
            && self.down < RATES.len()
            && self.icmp < ICMP.len()
            && self.stack < STACKS.len()
            && self.mtu < MTUS.len()
            && self.dest < DEST.len()
            && self.fp < FP.len()
            && self.ua < AGENTS.len()
            && self.mux < MUX.len()
            && self.xudp < MUX.len()
            && self.udp443 < XUDP.len()
            && self.sbmux < SBMUX.len()
            && self.font < FONTS.len()
            && (self.font_family.is_empty() || fonts::valid(&self.font_family))
            && (self.layout as usize) < LAYOUTS.len()
            && (1..=29).contains(&self.workers)
            && self.targets_valid()
            && (3..=120).contains(&self.timeout)
            && self.ping < PING.len()
            && self.udp_target < diagnostic::UDP_TARGETS.len()
            && self.ip_api < diagnostic::IP_APIS.len()
            && self.download < DOWNLOAD.len()
    }
    pub fn proxy_args(&self, cmd: &mut std::process::Command) {
        cmd.args([
            "-Protocol",
            PROTOCOLS[self.protocol].0,
            "-SocksPort",
            &self.port.to_string(),
        ]);
        if self.bypass {
            cmd.arg("-BypassLocal");
        }
        if !self.exceptions.is_empty() {
            cmd.arg("-ReadExceptions")
                .env("V2RAYN_RS_EXCEPTIONS", &self.exceptions);
        }
    }
    pub fn udp_target(&self) -> &'static str {
        diagnostic::UDP_TARGETS[self.udp_target]
    }
    pub fn ip_api(&self) -> &'static str {
        diagnostic::IP_APIS[self.ip_api]
    }
    fn targets_valid(&self) -> bool {
        [&self.custom_ping, &self.custom_download]
            .into_iter()
            .all(|s| s.is_empty() || valid_test_url(s))
    }
    pub fn target(&self, speed: bool) -> &str {
        if speed {
            if self.custom_download.is_empty() {
                DOWNLOAD[self.download]
            } else {
                &self.custom_download
            }
        } else if self.custom_ping.is_empty() {
            PING[self.ping]
        } else {
            &self.custom_ping
        }
    }
}
// curl interprets braces and brackets as URL glob expressions: never pass
// expanded lists, credentials, local files or command line options to it.
fn valid_test_url(s: &str) -> bool {
    s.len() <= 2048
        && s.bytes().all(|b| b.is_ascii_graphic())
        && !s.contains(['{', '}', '[', ']', '\\', '#', '@'])
        && (s.starts_with("https://") || s.starts_with("http://"))
        && url::Url::parse(s).is_ok_and(|url| {
            url.has_host()
                && url.username().is_empty()
                && url.password().is_none()
                && url.port() != Some(0)
        })
}
static LIVE: OnceLock<RwLock<Settings>> = OnceLock::new();
fn active() -> &'static RwLock<Settings> {
    LIVE.get_or_init(|| RwLock::new(Settings::default()))
}
pub(super) fn current() -> Settings {
    active().read().unwrap().clone()
}
#[cfg(windows)]
pub(super) fn software_rendering() -> bool {
    match std::env::args().nth(1).as_deref() {
        Some("--ui-smoke") => std::env::var_os("V2RAYN_TEST_WARP").is_some(),
        Some("--demo") => false,
        _ => path()
            .and_then(|p| load(&p))
            .is_some_and(|s| s.software_rendering),
    }
}
fn path() -> Option<PathBuf> {
    let root = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(root.join("v2rayN-rs").join("options.json"))
}
pub(super) fn log_path(engine: Engine) -> Option<PathBuf> {
    Some(path()?.with_file_name(match engine {
        Engine::Xray => "xray-error.log",
        Engine::Sing => "sing-box.log",
    }))
}
fn persist(path: &Path, s: &Settings) -> Result<(), &'static str> {
    if !s.fragment.valid() {
        return Err("分片區間格式錯誤，請用逗號分隔整數或遞增範圍");
    }
    if !s.targets_valid() {
        return Err("測試網址須為 HTTP 或 HTTPS，不可使用帳密、空格或展開語法");
    }
    if !s.valid() {
        return Err("設定超出範圍");
    }
    let dir = path.parent().ok_or("找不到設定目錄")?;
    std::fs::create_dir_all(dir).map_err(|_| "無法建立設定目錄")?;
    let f = tempfile::NamedTempFile::new_in(dir).map_err(|_| "無法建立設定檔")?;
    serde_json::to_writer_pretty(f.as_file(), s).map_err(|_| "無法寫入設定")?;
    f.as_file().sync_all().map_err(|_| "儲存失敗")?;
    f.persist(path).map_err(|_| "無法套用設定")?;
    Ok(())
}
fn load(path: &Path) -> Option<Settings> {
    serde_json::from_slice::<Settings>(&std::fs::read(path).ok()?)
        .ok()
        .filter(Settings::valid)
}
pub(super) struct Options {
    tab: usize,
    job: sources::Job,
    pub traffic: Traffic,
    saved: Settings,
    draft: Settings,
    entry: String,
    lan: lan::Lan,
    lan_draft: lan::Lan,
    editing: &'static str,
    dropdown: Option<select::Menu>,
    confirm_clear: bool,
    pub show_usage: bool,
    fitted: Option<f32>,
    replace: bool,
}
impl Default for Options {
    fn default() -> Self {
        let saved = if matches!(
            std::env::args().nth(1).as_deref(),
            Some("--demo" | "--ui-smoke")
        ) {
            Settings::default()
        } else {
            path().as_deref().and_then(load).unwrap_or_default()
        };
        #[cfg(windows)]
        let saved = if matches!(
            std::env::args().nth(1).as_deref(),
            Some("--demo" | "--ui-smoke")
        ) {
            saved
        } else {
            Settings {
                autorun: startup::state().unwrap_or_default(),
                ..saved
            }
        };
        if saved.history {
            usage::load()
        }
        *active().write().unwrap() = saved.clone();
        Self {
            tab: 0,
            job: Default::default(),
            traffic: Traffic::default(),
            entry: saved.port.to_string(),
            draft: saved.clone(),
            saved,
            lan: Default::default(),
            lan_draft: Default::default(),
            editing: "",
            dropdown: None,
            confirm_clear: false,
            show_usage: false,
            fitted: None,
            replace: false,
        }
    }
}
impl Options {
    pub fn apply(&self, cfg: &mut serde_json::Value, engine: Engine) -> Result<(), &'static str> {
        apply_saved(&self.saved, cfg, engine)?;
        second_local(&self.saved, cfg, engine)
    }
    pub fn apply_lan(
        &self,
        cfg: &mut serde_json::Value,
        engine: Engine,
    ) -> Result<(), &'static str> {
        self.lan.apply(cfg, engine, self.port())
    }
    pub fn lan_label(&self) -> Option<String> {
        self.lan
            .endpoint(self.port())
            .ok()
            .flatten()
            .map(|(ip, port)| format!("LAN {ip}:{port}"))
    }
    #[cfg(windows)]
    pub fn hide_startup(&self) -> bool {
        self.saved.hide_startup
    }
    fn save(&self, file: &Path) -> Result<(), &'static str> {
        #[cfg(windows)]
        return startup::save(self.saved.autorun, self.draft.autorun, || {
            persist(file, &self.draft)
        });
        #[cfg(not(windows))]
        persist(file, &self.draft)
    }
    pub fn legacy(&self) -> bool {
        self.saved.legacy
    }
    pub fn keep_older(&self) -> bool {
        self.saved.keep_older
    }
    pub fn preferred(&self, kind: i64, current: Engine) -> Engine {
        self.saved.preferred(kind, current)
    }
    pub fn port(&self) -> u16 {
        self.saved.port
    }
    pub fn layout(&self) -> u8 {
        self.saved.layout
    }
    pub fn drag(&self) -> bool {
        self.saved.drag
    }
    pub fn history(&self) -> bool {
        self.saved.history
    }
    pub fn double_click(&self) -> bool {
        self.saved.activate
    }
    pub fn font(&self, cx: &Context<Panel>) -> &'static str {
        fonts::init(cx);
        fonts::resolved(&self.saved, fonts::families())
    }
    fn edit(&mut self, key: &str, text: &str) {
        let (field, max) = match self.editing {
            "ping" => (&mut self.draft.custom_ping, 2048),
            "download" => (&mut self.draft.custom_download, 2048),
            "port" => (&mut self.entry, 5),
            "lan-port" => (&mut self.lan_draft.port, 5),
            "lan-ip" => (&mut self.lan_draft.address, 15),
            "lan-user" => (&mut self.lan_draft.user, 128),
            "lan-pass" => (&mut self.lan_draft.password, 128),
            "interface" => (&mut self.draft.interface, 128),
            "send" => (&mut self.draft.send, 15),
            "exceptions" => (&mut self.draft.exceptions, 2048),
            "lengths" => (&mut self.draft.fragment.lengths, 128),
            "delays" => (&mut self.draft.fragment.delays, 128),
            "max-split" => (&mut self.draft.fragment.max_split, 5),
            _ => return,
        };
        if text.is_empty() && !matches!(key, "backspace" | "delete") {
            return;
        }
        let ok = match self.editing {
            "lengths" | "delays" => text
                .bytes()
                .all(|b| b.is_ascii_digit() || matches!(b, b'-' | b',')),
            "port" | "lan-port" | "max-split" => text.bytes().all(|b| b.is_ascii_digit()),
            "lan-ip" | "send" => text.bytes().all(|b| b.is_ascii_digit() || b == b'.'),
            "exceptions" => text.bytes().all(exception_char),
            "interface" => !text.chars().any(char::is_control),
            _ => text.bytes().all(|b| b.is_ascii_graphic()),
        };
        if !ok || text.len() + (if self.replace { 0 } else { field.len() }) > max {
            return;
        }
        if self.replace || key == "delete" {
            field.clear();
            self.replace = false;
        }
        if key == "backspace" {
            field.pop();
        } else {
            field.push_str(text)
        }
    }
}
// Only the actual client may expose the second loopback listener. Diagnostics
// and the authenticated inner legacy bridge must remain single-listener.
fn second_local(
    d: &Settings,
    cfg: &mut serde_json::Value,
    engine: Engine,
) -> Result<(), &'static str> {
    if !d.second_local {
        return Ok(());
    }
    let next = d
        .port
        .checked_add(1)
        .ok_or("第二入口需使用本機連接埠加一")?;
    let (protocol, port) = match engine {
        Engine::Xray => ("protocol", "port"),
        Engine::Sing => ("type", "listen_port"),
    };
    let rows = cfg["inbounds"].as_array_mut().ok_or("缺少混合入口")?;
    if rows.iter().any(|v| v[port] == next || v["tag"] == "socks2") {
        return Err("第二入口與其他入口衝突，請檢查獨立 HTTP 連接埠");
    }
    let mut second = rows
        .iter()
        .find(|v| v[protocol] == "mixed" && v[port] == d.port && v["listen"] == "127.0.0.1")
        .cloned()
        .ok_or("找不到本機混合入口")?;
    second[port] = serde_json::json!(next);
    second["tag"] = serde_json::json!("socks2");
    rows.push(second);
    Ok(())
}

fn apply_saved(
    d: &Settings,
    cfg: &mut serde_json::Value,
    engine: Engine,
) -> Result<(), &'static str> {
    use serde_json::json;
    if d.logs {
        let file = log_path(engine).ok_or("找不到日誌目錄")?;
        let dest = file.to_str().ok_or("日誌路徑無效")?;
        cfg["log"] = match engine {
            Engine::Xray => json!({"loglevel":LOG_LEVEL[d.level],"access":"none","error":dest}),
            Engine::Sing => {
                json!({"level":if d.level==0{"warn"}else{LOG_LEVEL[d.level]},"output":dest,"timestamp":true})
            }
        };
    }
    if matches!(engine, Engine::Sing) && d.cert != 0 {
        cfg["certificate"]["store"] = json!(CERT[d.cert]);
    }
    lan::bind(d, cfg, engine);
    let mut tun = false;
    let protocol_route = cfg
        .pointer("/routing/rules")
        .and_then(|v| v.as_array())
        .is_some_and(|rows| rows.iter().any(|r| r.get("protocol").is_some()));
    let ins = cfg["inbounds"].as_array_mut().ok_or("找不到核心入站設定")?;
    for input in ins {
        match engine {
            Engine::Xray => {
                let socks = input["protocol"] == "socks" || input["protocol"] == "mixed";
                if socks {
                    input["settings"]["udp"] = json!(d.udp)
                }
                let is_tun = input["protocol"] == "tun";
                if is_tun {
                    if d.mtu != 0 {
                        input["settings"]["MTU"] = json!(MTUS[d.mtu]);
                    }
                    if let Some(gateway) = input["settings"]["gateway"].as_array_mut() {
                        if d.v4 != 0 {
                            let first = gateway.first_mut().ok_or("缺少 Xray TUN IPv4 位址")?;
                            *first = json!(V4[d.v4]);
                        }
                        if !d.ipv6 {
                            gateway.retain(|v| v.as_str().is_some_and(|a| !a.contains(':')));
                        } else if d.v6 != 0 {
                            gateway.retain(|v| v.as_str().is_some_and(|a| !a.contains(':')));
                            gateway.push(json!(V6[d.v6]));
                        }
                    }
                }
                if d.sniff && (socks || input["protocol"] == "http" || is_tun) {
                    let target: Vec<_> = SNIFFERS
                        .iter()
                        .enumerate()
                        .filter_map(|(i, v)| (DEST[d.dest] & (1 << i) != 0).then_some(*v))
                        .collect();
                    input["sniffing"] = json!({"enabled":true,"destOverride":target,"routeOnly":if is_tun{d.tun_route_only}else{d.route_only}});
                } else if is_tun {
                    input["sniffing"]["enabled"] = json!(protocol_route);
                    input["sniffing"]["routeOnly"] = json!(d.tun_route_only);
                }
            }
            Engine::Sing if input["type"] == "tun" => {
                tun = true;
                if d.dns_mode != 0 {
                    input["dns_mode"] = json!(TUN_DNS[d.dns_mode]);
                }
                if d.exclude_private && d.auto_route {
                    input["route_exclude_address"] =
                        json!(["10.0.0.0/8", "172.16.0.0/12", "192.168.0.0/16"]);
                }
                if d.stack != 0 {
                    input["stack"] = json!(STACKS[d.stack])
                }
                if d.mtu != 0 {
                    input["mtu"] = json!(MTUS[d.mtu])
                }
                input["auto_route"] = json!(d.auto_route);
                input["strict_route"] = json!(d.strict && d.auto_route);
                if let Some(items) = input["address"].as_array_mut() {
                    for value in items {
                        if let Some(address) = value.as_str() {
                            if address.contains(':') && d.v6 != 0 {
                                *value = json!(V6[d.v6]);
                            } else if !address.contains(':') && d.v4 != 0 {
                                *value = json!(V4[d.v4]);
                            }
                        }
                    }
                }
                if !d.ipv6
                    && let Some(addresses) = input["address"].as_array_mut()
                {
                    addresses.retain(|v| v.as_str().is_some_and(|s| !s.contains(':')));
                    if addresses.is_empty() {
                        return Err("TUN 需要有效 IPv4 位址");
                    }
                }
            }
            _ => {}
        }
    }
    if matches!(engine, Engine::Sing) && d.sniff {
        if cfg["route"]["rules"].is_null() {
            cfg["route"]["rules"] = json!([]);
        }
        let rules = cfg["route"]["rules"]
            .as_array_mut()
            .ok_or("無效的 sing-box 路由")?;
        if !rules.iter().any(|r| r["action"] == "sniff") {
            rules.insert(0, json!({"action":"sniff"}));
        }
    }
    if tun
        && !d.sniff
        && let Some(rules) = cfg["route"]["rules"].as_array_mut()
        && !rules.iter().any(|r| r.get("protocol").is_some())
    {
        rules.retain(|r| r["action"] != "sniff");
    }
    if matches!(engine, Engine::Sing) && d.cache {
        let file = path().ok_or("找不到快取目錄")?.with_file_name("cache.db");
        cfg["experimental"]["cache_file"] =
            json!({"enabled":true,"path":file.to_str().ok_or("快取路徑無效")?});
    }
    if tun && d.dns_mode == 1 {
        let rules = cfg["route"]["rules"]
            .as_array_mut()
            .ok_or("缺少 TUN 路由")?;
        rules.retain(|r| r["action"] != "hijack-dns");
    }
    if tun && d.icmp != 0 {
        let rule = if d.icmp == 1 {
            let outs = cfg["outbounds"].as_array_mut().ok_or("缺少出站")?;
            if !outs.iter().any(|out| out["tag"] == "direct") {
                outs.push(json!({"type":"direct","tag":"direct"}))
            }
            json!({"network":["icmp"],"action":"route","outbound":"direct"})
        } else {
            json!({"network":["icmp"],"action":"reject","method":if d.icmp==2{"default"} else {ICMP[d.icmp]}})
        };
        cfg["route"]["rules"]
            .as_array_mut()
            .ok_or("缺少 TUN 路由")?
            .insert(0, rule);
    }
    if let Some(out) = cfg["outbounds"].as_array_mut().and_then(|a| a.first_mut()) {
        for (index, sb, xr) in [
            (d.up, "up_mbps", "brutalUp"),
            (d.down, "down_mbps", "brutalDown"),
        ] {
            if index == 0 {
                continue;
            }
            if out["type"] == "hysteria2" && out[sb].is_null() {
                out[sb] = json!(RATES[index])
            }
            if out["protocol"] == "hysteria" {
                let q = &mut out["streamSettings"]["finalmask"]["quicParams"];
                if q[xr].is_null() {
                    q[xr] = json!(format!("{}mbps", RATES[index]));
                    q["congestion"] = json!("brutal")
                }
            }
        }
        match engine {
            Engine::Xray => {
                if d.ua != 0
                    && out["streamSettings"]["network"] == "ws"
                    && out["streamSettings"]["wsSettings"]["headers"]["User-Agent"].is_null()
                {
                    out["streamSettings"]["wsSettings"]["headers"]["User-Agent"] =
                        json!(AGENTS[d.ua]);
                }
                if d.ua != 0
                    && out["streamSettings"]["network"] == "httpupgrade"
                    && out["streamSettings"]["httpupgradeSettings"]["headers"]["User-Agent"]
                        .is_null()
                {
                    out["streamSettings"]["httpupgradeSettings"]["headers"]["User-Agent"] =
                        json!(AGENTS[d.ua]);
                }
                if (d.mux != 0 || d.xudp != 0)
                    && matches!(out["protocol"].as_str(), Some("vmess" | "vless"))
                    && out["settings"]["vnext"][0]["users"][0]["flow"].is_null()
                {
                    out["mux"] = json!({"enabled":true,"concurrency":if d.mux==0{-1}else{MUX[d.mux] as i32}});
                    if d.xudp != 0 {
                        out["mux"]["xudpConcurrency"] = json!(MUX[d.xudp]);
                        out["mux"]["xudpProxyUDP443"] = json!(XUDP[d.udp443]);
                    }
                }
            }
            Engine::Sing => {
                if d.ua != 0
                    && matches!(
                        out["transport"]["type"].as_str(),
                        Some("ws" | "httpupgrade")
                    )
                    && out["transport"]["headers"]["User-Agent"].is_null()
                {
                    out["transport"]["headers"]["User-Agent"] = json!(AGENTS[d.ua]);
                }
                if d.sbmux != 0
                    && matches!(
                        out["type"].as_str(),
                        Some("vmess" | "vless" | "trojan" | "shadowsocks")
                    )
                    && out["flow"].is_null()
                {
                    out["multiplex"] = json!({"enabled":true,"protocol":SBMUX[d.sbmux]});
                }
            }
        }
    }
    if d.fp > 0
        && let Some(out) = cfg["outbounds"].as_array_mut().and_then(|a| a.first_mut())
    {
        if matches!(engine, Engine::Xray) {
            for key in ["tlsSettings", "realitySettings"] {
                if out["streamSettings"][key].is_object()
                    && out["streamSettings"][key]["fingerprint"].is_null()
                {
                    out["streamSettings"][key]["fingerprint"] = json!(FP[d.fp]);
                }
            }
        } else if matches!(
            out["type"].as_str(),
            Some("trojan" | "vmess" | "vless" | "anytls")
        ) && out["tls"]["enabled"] == true
            && out["tls"]["utls"].is_null()
        {
            out["tls"]["utls"] = json!({"enabled":true,"fingerprint":FP[d.fp]})
        }
    }
    d.fragment.apply(cfg, engine)
}
fn change(p: &mut Panel, id: &'static str) {
    let o = &mut p.options;
    if id != "clear-history" {
        o.confirm_clear = false
    }
    o.editing = "";
    if o.dropdown.take().is_some_and(|m| m.id == id) {
        return;
    }
    if let Some(menu) = select::Menu::new(&o.draft, id) {
        o.dropdown = Some(menu);
        return;
    }
    if let Some(index) = TABS.iter().position(|&(key, _)| key == id) {
        o.tab = index;
        return;
    }
    let d = &mut o.draft;
    match id {
        "keep_older" => d.keep_older = !d.keep_older,
        "exclude" => d.exclude_private = !d.exclude_private,
        "modes" => d.modes = !d.modes,
        "clear-history" => {
            if p.session.is_some() {
                p.status = "請先停止核心再清除用量".into();
                o.confirm_clear = false;
                return;
            }
            if !o.confirm_clear {
                o.confirm_clear = true;
                p.status = "再次點擊將永久清除所有本機用量統計".into();
                return;
            }
            o.confirm_clear = false;
            p.status = match usage::clear() {
                Ok(()) => "用量統計已清除".into(),
                Err(e) => e.into(),
            }
        }
        "history" => d.history = !d.history,
        "xstats" => d.xstats = !d.xstats,
        "stats" => d.stats = !d.stats,
        "speed" => d.speed = !d.speed,
        "hwa" => d.software_rendering = !d.software_rendering,
        "logs" => d.logs = !d.logs,
        "cache" => d.cache = !d.cache,
        "lan" => o.lan_draft.enabled = !o.lan_draft.enabled,
        "separate" => o.lan_draft.separate = !o.lan_draft.separate,
        "fragment" => d.fragment.enabled = !d.fragment.enabled,
        "final-fragment" => d.fragment.final_enabled = !d.fragment.final_enabled,
        #[cfg(windows)]
        "autorun" => d.autorun = !d.autorun,
        #[cfg(windows)]
        "hide-startup" => d.hide_startup = !d.hide_startup,
        "bypass" => d.bypass = !d.bypass,
        "exceptions" | "lengths" | "delays" | "max-split" | "port" | "lan-ip" | "lan-port"
        | "lan-user" | "lan-pass" | "interface" | "send" => {
            o.editing = id;
            o.replace = true
        }
        "second_local" => d.second_local = !d.second_local,
        "tun_route_only" => d.tun_route_only = !d.tun_route_only,
        "dest-http" | "dest-tls" | "dest-quic" => {
            let bit = match id {
                "dest-http" => 1,
                "dest-tls" => 2,
                _ => 4,
            };
            d.dest = dest_index(DEST[d.dest] ^ bit);
        }
        "udp" => d.udp = !d.udp,
        "sniff" => d.sniff = !d.sniff,
        "route_only" => d.route_only = !d.route_only,
        "auto_route" => d.auto_route = !d.auto_route,
        "strict" => d.strict = !d.strict,
        "legacy" => d.legacy = !d.legacy,
        "ipv6" => d.ipv6 = !d.ipv6,
        "drag" => d.drag = !d.drag,
        "autofit" => d.autofit = !d.autofit,
        "activation" => d.activate = !d.activate,
        "rules-via" => d.sources.via = !d.sources.via,
        "rules-update" => {
            if d.sources != o.saved.sources {
                p.status = "請先儲存規則來源設定".into();
                return;
            }
            sources::start(p)
        }
        "defaults" => {
            o.lan_draft = Default::default();
            *d = Settings::default();
            o.entry = d.port.to_string();
            p.status = "已載入預設值，按儲存套用".into()
        }
        "cancel" => {
            o.lan_draft = o.lan.clone();
            *d = o.saved.clone();
            o.entry = d.port.to_string();
            p.status = "已取消設定變更".into()
        }
        "save" => {
            if p.session.is_some() || p.batch.is_some() || p.test.is_some() {
                p.status = "請先停止核心與測試再儲存".into();
                return;
            }
            let Ok(port) = o.entry.parse::<u16>() else {
                p.status = "請輸入 1 至 65535 的連接埠".into();
                return;
            };
            if port == 0 || p.policy()["http_port"] == port {
                p.status = "連接埠不可為 0 或與 HTTP 入口相同".into();
                return;
            }
            if p.options.draft.second_local
                && (port == u16::MAX || p.policy()["http_port"] == port + 1)
            {
                p.status = "第二入口需使用本機連接埠加一，請避開獨立 HTTP 入口".into();
                return;
            }
            let o = &mut p.options;
            if let Err(err) = o.lan_draft.endpoint(port) {
                p.status = err.into();
                return;
            }
            o.draft.port = port;
            match path()
                .ok_or("無法定位設定目錄")
                .and_then(|file| o.save(&file))
            {
                Ok(()) => {
                    if !o.lan_draft.enabled {
                        o.lan_draft = Default::default()
                    }
                    o.lan = o.lan_draft.clone();
                    o.fitted = None;
                    if o.draft.history && !o.saved.history {
                        usage::load()
                    }
                    if !o.draft.history {
                        o.show_usage = false
                    }
                    if o.saved.sources != o.draft.sources {
                        o.job.last = std::time::Instant::now()
                    }
                    o.saved = o.draft.clone();
                    *active().write().unwrap() = o.saved.clone();
                    p.layout = o.layout();
                    p.tab = if p.layout == 2 { 3 } else { 0 };
                    p.status = "常用設定已儲存，將套用至後續連線和測試".into()
                }
                Err(e) => p.status = e.into(),
            }
        }
        _ => {}
    }
}
pub(super) fn key(p: &mut Panel, ev: &gpui::KeyDownEvent, cx: &mut Context<Panel>) {
    let k = &ev.keystroke;
    if p.options.dropdown.is_some() && !(k.key == "tab" && k.modifiers.control) {
        select::key(&mut p.options, k.key.as_str());
        cx.notify();
        return;
    }
    match k.key.as_str() {
        "tab" if k.modifiers.control => {
            let delta = if k.modifiers.shift { TABS.len() - 1 } else { 1 };
            let id = TABS[(p.options.tab + delta) % TABS.len()].0;
            change(p, id);
        }
        "enter" => change(p, "save"),
        "escape" => change(p, "cancel"),
        "a" if k.modifiers.control && !p.options.editing.is_empty() => p.options.replace = true,
        "v" if k.modifiers.control && !p.options.editing.is_empty() => {
            if let Some(s) = cx.read_from_clipboard().and_then(|c| c.text()) {
                p.options.edit("paste", s.trim())
            }
        }
        key if !p.options.editing.is_empty() && !k.modifiers.control => p.options.edit(
            key,
            k.key_char
                .as_deref()
                .unwrap_or(if key.len() == 1 { key } else { "" }),
        ),
        _ => {}
    }
    cx.notify()
}
pub(super) fn check_font_draft(o: &Options, selected: Option<usize>) {
    let names = fonts::families();
    let expected = selected.map_or_else(
        || fonts::resolved(&o.saved, names),
        |i| names[i.min(names.len() - 1)].as_str(),
    );
    assert!(o.dropdown.is_none());
    assert_eq!(fonts::resolved(&o.draft, names), expected);
}

fn button(
    id: &'static str,
    label: impl Into<gpui::SharedString>,
    blue: bool,
    cx: &Context<Panel>,
) -> gpui::Stateful<gpui::Div> {
    click_smoke::target(div(), id)
        .id(id)
        .min_w_0()
        .truncate()
        .cursor_pointer()
        .rounded_md()
        .px_3()
        .py_2()
        .bg(rgb(if blue { 0x1464ea } else { 0xeaf1fb }))
        .text_color(rgb(if blue { 0xffffff } else { 0x153c72 }))
        .hover(|v| v.opacity(0.8))
        .child(label.into())
        .on_click(cx.listener(move |p, _, _, cx| {
            change(p, id);
            cx.notify()
        }))
}
pub(super) fn render(p: &Panel, cx: &mut Context<Panel>) -> impl IntoElement + 'static {
    let o = &p.options;
    let d = &o.draft;
    let val = |id: &str, text: &str| {
        if o.editing == id {
            format!("{text}│")
        } else if text.is_empty() {
            "未設定".to_owned()
        } else {
            text.to_owned()
        }
    };
    let lan = &o.lan_draft;
    let mut fields = vec![
        ("port", "本機混合代理連接埠", val("port", &o.entry)),
        (
            "second_local",
            "啟用第二個本機混合入口（主連接埠加一）",
            on(d.second_local),
        ),
        #[cfg(windows)]
        (
            "autorun",
            "登入 Windows 時啟動（目前使用者）",
            on(d.autorun),
        ),
        #[cfg(windows)]
        ("hide-startup", "啟動時隱藏至系統匣", on(d.hide_startup)),
        ("layout", "主視窗排列", LAYOUTS[d.layout as usize].into()),
        (
            "font",
            "顯示字型",
            fonts::resolved(d, fonts::families()).into(),
        ),
        ("autofit", "自動調整節點位址欄", on(d.autofit)),
        ("drag", "允許拖放排序（停止連線時）", on(d.drag)),
        (
            "activation",
            "雙擊節點",
            if d.activate { "啟動" } else { "編輯" }.into(),
        ),
        (
            "keep_older",
            "重複節點處理",
            if d.keep_older {
                "保留首筆"
            } else {
                "保留末筆"
            }
            .into(),
        ),
        (
            "lan",
            "本次開啟 LAN SOCKS5（帳密明文傳輸）",
            on(lan.enabled),
        ),
        ("lan-ip", "本機私有 IPv4", val("lan-ip", &lan.address)),
        ("separate", "LAN 使用不同連接埠", on(lan.separate)),
        ("lan-port", "獨立 LAN 連接埠", val("lan-port", &lan.port)),
        (
            "lan-user",
            "LAN 帳號（英數符號）",
            val("lan-user", &lan.user),
        ),
        (
            "lan-pass",
            "LAN 獨立密碼（12–128 英數符號）",
            val("lan-pass", &"•".repeat(lan.password.len())),
        ),
        ("cache", "sing-box 啟用快取檔案", on(d.cache)),
        (
            "interface",
            "代理出站網路介面名稱",
            val("interface", &d.interface),
        ),
        ("send", "代理出站來源 IPv4", val("send", &d.send)),
        (
            "protocol",
            "WinINet 代理協定",
            PROTOCOLS[d.protocol].1.into(),
        ),
        ("bypass", "略過本機名稱（<local>）", on(d.bypass)),
        (
            "exceptions",
            "代理例外（分號分隔，空白沿用原設定）",
            val("exceptions", &d.exceptions),
        ),
        ("fragment", "出站 TLS 分片", on(d.fragment.enabled)),
        (
            "packets",
            "Xray 封包範圍",
            fragment::PACKETS[d.fragment.packets].into(),
        ),
        (
            "lengths",
            "Xray 長度（可用逗號分隔）",
            val("lengths", &d.fragment.lengths),
        ),
        (
            "delays",
            "Xray 延遲（毫秒）",
            val("delays", &d.fragment.delays),
        ),
        (
            "max-split",
            "Xray 最大分割次數",
            val("max-split", &d.fragment.max_split),
        ),
        (
            "final-fragment",
            "最終連線分片",
            on(d.fragment.final_enabled),
        ),
        (
            "xstats",
            "Xray 統計（本機其他使用者也可讀取或清零）",
            on(d.xstats),
        ),
        (
            "stats",
            "sing-box 工作階段統計（啟用本機認證 API）",
            on(d.stats),
        ),
        (
            "modes",
            "允許全域與直連切換（需統計，停用快取）",
            on(d.modes),
        ),
        (
            "history",
            "依節點儲存用量（sing-box 含直連，需統計）",
            on(d.history),
        ),
        (
            "clear-history",
            "本機所有節點的用量記錄",
            if o.confirm_clear {
                "確認永久清除"
            } else {
                "清除統計"
            }
            .into(),
        ),
        ("speed", "顯示即時速率（需啟用統計）", on(d.speed)),
        (
            "logs",
            "核心日誌寫入設定目錄（可能包含連線資訊）",
            on(d.logs),
        ),
        ("level", "日誌等級", LOG_LEVEL[d.level].into()),
        ("cert", "sing-box 根憑證來源", CERT[d.cert].into()),
        ("up", "Hysteria2 預設上行", rate(d.up)),
        ("down", "Hysteria2 預設下行", rate(d.down)),
        ("udp", "Xray SOCKS UDP", on(d.udp)),
        ("sniff", "流量嗅探（Xray 與 sing-box）", on(d.sniff)),
        ("dest-http", "Xray 嗅探 HTTP", on(DEST[d.dest] & 1 != 0)),
        ("dest-tls", "Xray 嗅探 TLS", on(DEST[d.dest] & 2 != 0)),
        ("dest-quic", "Xray 嗅探 QUIC", on(DEST[d.dest] & 4 != 0)),
        (
            "tun_route_only",
            "Xray TUN 嗅探僅供路由",
            on(d.tun_route_only),
        ),
        ("route_only", "Xray 嗅探僅供路由", on(d.route_only)),
        ("fp", "預設 TLS 指紋（節點未指定時）", FP[d.fp].to_string()),
        ("stack", "TUN 協定棧", STACKS[d.stack].to_string()),
        (
            "mtu",
            "TUN MTU",
            if d.mtu == 0 {
                "預設".to_string()
            } else {
                MTUS[d.mtu].to_string()
            },
        ),
        ("auto_route", "TUN 自動路由", on(d.auto_route)),
        ("strict", "TUN 嚴格路由（需啟用自動路由）", on(d.strict)),
        ("legacy", "Xray 相容橋接（需 TUN 自動路由）", on(d.legacy)),
        ("ipv4-address", "TUN IPv4 位址", V4[d.v4].into()),
        ("ipv6", "TUN IPv6 位址", on(d.ipv6)),
        ("ipv6-address", "TUN IPv6 位址", V6[d.v6].into()),
        ("icmp", "TUN ICMP 路由", ICMP[d.icmp].into()),
        ("dns_mode", "TUN DNS 模式", TUN_DNS[d.dns_mode].into()),
        (
            "exclude",
            "TUN 排除私有 IPv4 網段（自動路由）",
            on(d.exclude_private),
        ),
        (
            "ua",
            "WebSocket / HTTP Upgrade 預設 User-Agent",
            AGENTS[d.ua].to_string(),
        ),
        (
            "mux",
            "Xray Mux 併發（非 Vision VMess / VLESS）",
            if d.mux == 0 {
                "停用".into()
            } else {
                MUX[d.mux].to_string()
            },
        ),
        (
            "xudp",
            "Xray XUDP 併發",
            if d.xudp == 0 {
                "預設".into()
            } else {
                MUX[d.xudp].to_string()
            },
        ),
        (
            "udp443",
            "XUDP 對 UDP 443 的處理（指定併發數後生效）",
            XUDP[d.udp443].to_string(),
        ),
        (
            "sbmux",
            "sing-box 多路複用（需伺服器支援）",
            SBMUX[d.sbmux].to_string(),
        ),
        ("workers", "測試併發數", d.workers.to_string()),
        ("timeout", "測速逾時", format!("{} 秒", d.timeout)),
        (
            "ping",
            "真實延遲網址",
            val(
                "ping",
                if o.editing == "ping" {
                    &d.custom_ping
                } else {
                    d.target(false)
                },
            ),
        ),
        ("udp-target", "UDP 測試目標", d.udp_target().into()),
        ("ip-api", "出口 IP 查詢服務", d.ip_api().into()),
        (
            "download",
            "下載測速網址",
            val(
                "download",
                if o.editing == "download" {
                    &d.custom_download
                } else {
                    d.target(true)
                },
            ),
        ),
        (
            "geo-source",
            "Xray Geo 資料來源",
            sources::GEO[d.sources.geo].into(),
        ),
        (
            "srs-source",
            "sing-box SRS 來源（依目前路由區域）",
            sources::SRS[d.sources.srs].into(),
        ),
        (
            "rules-source",
            "路由範本來源",
            sources::TEMPLATE[d.sources.rules].into(),
        ),
        ("rules-via", "透過代理更新規則", on(d.sources.via)),
        (
            "rules-interval",
            "自動下載間隔",
            if d.sources.interval == 0 {
                "停用".into()
            } else {
                format!("{} 小時", sources::HOURS[d.sources.interval])
            },
        ),
        (
            "rules-update",
            "儲存到 rule-downloads，需手動選用",
            if o.job.rx.is_some() {
                "下載中"
            } else {
                "立即下載"
            }
            .into(),
        ),
    ];
    #[cfg(windows)]
    fields.push(("hwa", "硬體加速（重啟後生效）", on(!d.software_rendering)));
    fields.extend(KINDS.map(|(i, key, label)| (key, label, CORES[d.core_index(i)].to_string())));
    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .gap_3()
        .child(
            div().flex().flex_wrap().gap_1().text_sm().children(
                TABS.into_iter()
                    .enumerate()
                    .map(|(i, (id, title))| button(id, title, i == o.tab, cx)),
            ),
        )
        .child(div().text_xs().text_color(rgb(0x60728b)).child(
            "Ctrl+Tab 切換頁籤 · 點擊欄位後可輸入或貼上 · Delete 清空 · Enter 儲存 · Esc 取消",
        ))
        .child(
            div()
                .id(("options-scroll", o.tab))
                .min_h_0()
                .min_w_0()
                .overflow_y_scroll()
                .flex_1()
                .children(
                    fields
                        .into_iter()
                        .filter(|(id, _, _)| tab(id) == o.tab)
                        .map(|(id, title, value)| {
                            let section = match id {
                                "port" => Some("本機代理"),
                                "layout" => Some("介面與操作"),
                                "xstats" => Some("流量統計"),
                                "protocol" => Some("Windows 系統代理 · 於下次啟用時生效"),
                                "lan" => Some("區域網路 · 僅限可信網路，帳密不寫入設定檔"),
                                "cache" => Some("核心與傳輸"),
                                "stack" => Some("TUN 虛擬網路介面"),
                                "ua" => Some("多路複用與標頭"),
                                "geo-source" => Some("規則來源 · 僅檢查檔案格式，未驗證簽章"),
                                "workers" => Some("連線測試 · 自訂網址以明文儲存，請勿填入密鑰"),
                                "core1" => Some("按協定選擇啟動核心"),
                                _ => None,
                            };
                            div()
                                .when_some(section, |v, heading| {
                                    v.child(
                                        div()
                                            .pt_3()
                                            .pb_1()
                                            .text_color(rgb(0x1464ea))
                                            .child(heading),
                                    )
                                })
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .border_b_1()
                                        .border_color(rgb(0xe2e9f4))
                                        .py_2()
                                        .gap_2()
                                        .child(div().min_w(px(98.)).child(title))
                                        .child(button(
                                            id,
                                            if id == "font" || select::Menu::new(d, id).is_some() {
                                                format!("{value}  ▾")
                                            } else {
                                                value
                                            },
                                            id == o.editing
                                                || o.dropdown.as_ref().is_some_and(|m| m.id == id),
                                            cx,
                                        )),
                                )
                                .when_some(o.dropdown.as_ref().filter(|m| m.id == id), |v, m| {
                                    v.child(m.render(cx))
                                })
                        }),
                ),
        )
        .child(
            div()
                .flex()
                .gap_3()
                .child(button("defaults", "載入預設", false, cx))
                .child(button("cancel", "取消", false, cx))
                .child(button("save", "儲存設定", true, cx)),
        )
}
fn measure_width(p: &Panel) -> f32 {
    let upper = if p.layout == 1 { 172. } else { 288. };
    (p.visible
        .iter()
        .take(500)
        .filter_map(|&i| p.rows.get(i))
        .map(|r| {
            r.host
                .chars()
                .take(42)
                .map(|v| if v.is_ascii() { 7 } else { 14 })
                .sum::<u32>()
        })
        .max()
        .unwrap_or(0) as f32
        + 10.)
        .clamp(96., upper)
}
pub(super) fn width(p: &Panel) -> Option<f32> {
    if p.options.saved.autofit {
        Some(measure_width(p))
    } else {
        p.options.fitted
    }
}
pub(super) fn fit_header(
    p: &Panel,
    w: Option<f32>,
    cx: &Context<Panel>,
) -> gpui::Stateful<gpui::Div> {
    let auto = p.options.saved.autofit;
    div()
        .id("autofit-host")
        .text_xs()
        .cursor_pointer()
        .when_some(w, |v, n| v.w(px(n)))
        .when(w.is_none(), |v| v.flex_1())
        .text_color(rgb(if w.is_some() { 0x1464ea } else { 0x60728b }))
        .child(match p.sorted {
            Some(("by-host", true)) => "位址 ↓",
            Some(("by-host", false)) => "位址 ↑",
            _ if auto => "位址 · 自動",
            _ => "位址 ↔",
        })
        .on_click(cx.listener(|p, e: &gpui::ClickEvent, _, cx| {
            if !e.modifiers().shift {
                p.action("by-host", cx);
            } else if !p.options.saved.autofit {
                p.options.fitted = if p.options.fitted.is_some() {
                    None
                } else {
                    Some(measure_width(p))
                };
            }
            cx.notify()
        }))
}
#[derive(Clone, Copy)]
struct Drag(usize);
impl Render for Drag {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .px_3()
            .py_1()
            .rounded_md()
            .bg(rgb(0x1464ea))
            .text_color(rgb(0xffffff))
            .child(format!("移動節點 #{}", self.0 + 1))
    }
}
fn reorder<T>(items: &mut Vec<T>, from: usize, to: usize) -> bool {
    if from == to || from >= items.len() || to >= items.len() {
        return false;
    }
    let item = items.remove(from);
    items.insert(to, item);
    true
}
pub(super) fn sortable(
    row: gpui::Stateful<gpui::Div>,
    i: usize,
    cx: &Context<Panel>,
) -> gpui::Stateful<gpui::Div> {
    row.on_drag(Drag(i), |v, _, _, cx| cx.new(|_| *v))
        .drag_over::<Drag>(|v, _, _, _| v.bg(rgb(0xdceafb)))
        .on_drop(cx.listener(move |p, src: &Drag, _, cx| {
            if p.session.is_some() || p.batch.is_some() || p.test.is_some() || !p.options.drag() {
                return;
            }
            if reorder(&mut p.rows, src.0, i) {
                p.reset_metrics();
                p.refresh();
                p.select(i, false, false);
                p.status = "節點已重新排序".into();
                cx.notify()
            }
        }))
}
#[derive(Default)]
pub(super) struct Traffic {
    node: Option<String>,
    endpoint: Option<clash::Endpoint>,
    pending: Option<(std::net::SocketAddr, Option<String>, bool)>,
    rx: Option<std::sync::mpsc::Receiver<String>>,
    _stop: Option<std::sync::mpsc::Sender<()>>,
    summary: Option<String>,
}
impl Traffic {
    pub fn configure(
        &mut self,
        cfg: &mut serde_json::Value,
        engine: Engine,
        profile: &Profile,
    ) -> Result<(), &'static str> {
        let s = current();
        self.configure_for(cfg, engine, &s)?;
        if s.history && self.pending.is_some() {
            self.node = Some(usage::key(profile))
        }
        Ok(())
    }
    fn configure_for(
        &mut self,
        cfg: &mut serde_json::Value,
        engine: Engine,
        s: &Settings,
    ) -> Result<(), &'static str> {
        *self = Self::default();
        if !match engine {
            Engine::Xray => s.xstats,
            Engine::Sing => s.stats,
        } {
            return Ok(());
        }
        let addr = std::net::TcpListener::bind("127.0.0.1:0")
            .and_then(|l| l.local_addr())
            .map_err(|_| "無法配置本機統計連接埠")?;
        if matches!(engine, Engine::Xray) {
            xstats::configure(cfg, addr)?;
            self.pending = Some((addr, None, s.speed));
            return Ok(());
        }
        let secret = uuid::Uuid::new_v4().to_string();
        cfg["experimental"]["clash_api"] = serde_json::json!({"external_controller":addr.to_string(),"secret":secret,"access_control_allow_origin":["http://127.0.0.1"]});
        if let Some(out) = cfg["outbounds"].as_array_mut().and_then(|o| o.first_mut())
            && out["tag"].is_null()
        {
            out["tag"] = serde_json::json!("proxy")
        }
        if s.modes {
            clash::modes(cfg)?;
        }
        self.endpoint = Some(clash::Endpoint::new(addr, secret.clone()));
        self.pending = Some((addr, Some(secret), s.speed));
        Ok(())
    }
    pub fn endpoint(&self) -> Option<&clash::Endpoint> {
        self.endpoint.as_ref()
    }
    pub fn label(&self) -> Option<String> {
        self.summary.clone()
    }
    pub fn poll(&mut self, running: bool) -> bool {
        if !running {
            let changed = self.summary.is_some();
            *self = Self::default();
            return changed;
        }
        if let Some((addr, secret, speed)) = self.pending.take() {
            let (tx, rx) = std::sync::mpsc::sync_channel(1);
            self.rx = Some(rx);
            let (stop, stopped) = std::sync::mpsc::channel();
            self._stop = Some(stop);
            let node = self.node.take();
            std::thread::spawn(move || {
                let mut previous = None;
                let mut previous_direct = Totals::default();
                let db = node.as_ref().and_then(|_| usage::open());
                loop {
                    let response = if let Some(token) = secret.as_ref() {
                        sample(addr, token).map(|v| (v, Totals::default()))
                    } else {
                        xstats::sample(addr)
                    };
                    let report = match response {
                        Some((totals, direct)) => {
                            let now = std::time::Instant::now();
                            let rates = previous.map(|(last, before)| {
                                rate_delta(totals, before, now.duration_since(last).as_secs_f64())
                            });
                            let written = node.as_ref().is_none_or(|k| {
                                db.as_ref().is_some_and(|conn| {
                                    usage::update(
                                        conn,
                                        k,
                                        previous.map(|(_, totals)| totals),
                                        totals,
                                    )
                                })
                            });
                            let text = if secret.is_some() {
                                describe(totals, rates.filter(|_| speed))
                            } else if speed
                                && let Some((last, _)) = previous
                                && let Some(rates) = rates
                            {
                                xstats::label(
                                    rates,
                                    rate_delta(
                                        direct,
                                        previous_direct,
                                        now.duration_since(last).as_secs_f64(),
                                    ),
                                    true,
                                )
                            } else {
                                xstats::label(totals, direct, false)
                            };
                            previous = Some((now, totals));
                            previous_direct = direct;
                            if written {
                                text
                            } else {
                                format!("{text} · 用量儲存失敗")
                            }
                        }
                        None => "統計暫無資料".into(),
                    };
                    if tx.send(report).is_err() {
                        break;
                    }
                    if !matches!(
                        stopped.recv_timeout(std::time::Duration::from_secs(1)),
                        Err(std::sync::mpsc::RecvTimeoutError::Timeout)
                    ) {
                        break;
                    }
                }
            });
        }
        if let Some(v) = self.rx.as_ref().and_then(|rx| rx.try_recv().ok())
            && self.summary.as_ref() != Some(&v)
        {
            self.summary = Some(v);
            return true;
        }
        false
    }
}
#[derive(Deserialize, Debug, PartialEq, Clone, Copy, Default)]
#[serde(rename_all = "camelCase")]
struct Totals {
    upload_total: u64,
    download_total: u64,
}
fn sample(addr: std::net::SocketAddr, secret: &str) -> Option<Totals> {
    use std::{
        io::{Read, Write},
        time::{Duration, Instant},
    };
    let timeout = Duration::from_millis(500);
    let mut stream = std::net::TcpStream::connect_timeout(&addr, timeout).ok()?;
    stream.set_read_timeout(Some(timeout)).ok()?;
    stream.set_write_timeout(Some(timeout)).ok()?;
    write!(stream,"GET /connections HTTP/1.0\r\nHost: {addr}\r\nAuthorization: Bearer {secret}\r\nConnection: close\r\n\r\n").ok()?;
    let start = Instant::now();
    let mut buf = [0u8; 8192];
    let mut data = Vec::new();
    while start.elapsed() < timeout && data.len() < 2 * 1024 * 1024 {
        let n = stream.read(&mut buf).ok()?;
        if n == 0 {
            let text = std::str::from_utf8(&data).ok()?;
            let (head, body) = text.split_once("\r\n\r\n")?;
            if head.split_whitespace().nth(1) != Some("200") {
                return None;
            }
            return serde_json::from_str(body).ok();
        }
        data.extend_from_slice(&buf[..n]);
    }
    None
}
fn rate_delta(now: Totals, before: Totals, secs: f64) -> Totals {
    let rate = |a: u64, b: u64| (a.saturating_sub(b) as f64 / secs.max(0.001)) as u64;
    Totals {
        upload_total: rate(now.upload_total, before.upload_total),
        download_total: rate(now.download_total, before.download_total),
    }
}
fn describe(t: Totals, rates: Option<Totals>) -> String {
    fn size(n: u64) -> String {
        let mut v = n as f64;
        for unit in ["B", "KiB", "MiB", "GiB"] {
            if v < 1024. {
                return format!("{v:.1}{unit}");
            }
            v /= 1024.;
        }
        format!("{v:.1}TiB")
    }
    let mut text = format!("↑{} ↓{}", size(t.upload_total), size(t.download_total));
    if let Some(r) = rates {
        text.push_str(&format!(
            " · ↑{}/s ↓{}/s",
            size(r.upload_total),
            size(r.download_total)
        ))
    }
    text
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sniff_and_second_listener_from_original_settings() {
        use serde_json::json;
        for bits in 0..=7 {
            let target: Vec<_> = SNIFFERS
                .iter()
                .enumerate()
                .filter_map(|(i, v)| (bits & (1 << i) != 0).then_some(*v))
                .collect();
            let raw = json!({"Inbound":[{"LocalPort":12080,"SniffingEnabled":true,"RouteOnly":false,"SecondLocalPortEnabled":true,"DestOverride":target}],"TunModeItem":{"XrayRouteOnly":true,"Mtu":1408,"IPv4Address":V4[2]}});
            let s = Settings::from_v2rayn(raw.to_string().as_bytes()).unwrap();
            let mut cfg = Engine::Xray
                .configured(
                    &Profile::demo(6),
                    12080,
                    &json!({"tun":true,"dns":"1.1.1.1","tun_engine":"xray"}),
                )
                .unwrap();
            apply_saved(&s, &mut cfg, Engine::Xray).unwrap();
            assert_eq!(
                cfg["inbounds"][0]["sniffing"]["destOverride"],
                json!(target)
            );
            assert_eq!(cfg["inbounds"][0]["sniffing"]["routeOnly"], false);
            assert_eq!(cfg["inbounds"][1]["sniffing"]["routeOnly"], true);
            assert_eq!(cfg["inbounds"][1]["settings"]["MTU"], 1408);
            assert_eq!(cfg["inbounds"][1]["settings"]["gateway"][0], V4[2]);
            second_local(&s, &mut cfg, Engine::Xray).unwrap();
            assert_eq!(cfg["inbounds"][2]["tag"], "socks2");
            assert_eq!(cfg["inbounds"][2]["port"], 12081);
            assert!(second_local(&s, &mut cfg, Engine::Xray).is_err());
        }
    }
    #[test]
    fn second_port_avoids_conflicts_and_test_processes() {
        let s = Settings {
            second_local: true,
            ..Default::default()
        };
        for e in [Engine::Sing, Engine::Xray] {
            let mut cfg = e
                .configured(
                    &Profile::demo(6),
                    s.port,
                    &serde_json::json!({"http_port":s.port+1}),
                )
                .unwrap();
            assert!(second_local(&s, &mut cfg, e).is_err());
            let mut single = e
                .configured(&Profile::demo(6), s.port, &serde_json::Value::Null)
                .unwrap();
            s.apply_test(&mut single, e).unwrap();
            assert_eq!(single["inbounds"].as_array().unwrap().len(), 1);
        }
    }
    #[test]
    #[ignore = "requires bundled Xray and sing-box binaries"]
    fn core_check_mixed_listeners_and_tun() {
        let s = Settings {
            sniff: true,
            second_local: true,
            dest: 4,
            mtu: 6,
            v4: 2,
            v6: 3,
            ..Default::default()
        };
        for e in [Engine::Sing, Engine::Xray] {
            for tun in [true, false] {
                let mut cfg = e
                    .configured(
                        &Profile::demo(6),
                        s.port,
                        &serde_json::json!({"tun":tun,"dns":"1.1.1.1","tun_engine":if matches!(e,Engine::Xray){"xray"}else{"sing-box"}}),
                    )
                    .unwrap();
                apply_saved(&s, &mut cfg, e).unwrap();
                second_local(&s, &mut cfg, e).unwrap();
                e.validate(&cfg).unwrap();
            }
        }
    }
    #[test]
    fn core_options() {
        let mut s = Settings {
            sniff: true,
            udp: true,
            fp: 1,
            mtu: 2,
            stack: 2,
            ipv6: false,
            ..Default::default()
        };
        let mut cfg = Engine::Xray
            .configured(&Profile::demo(6), 17808, &serde_json::Value::Null)
            .unwrap();
        apply_saved(&s, &mut cfg, Engine::Xray).unwrap();
        assert_eq!(cfg["inbounds"][0]["settings"]["udp"], true);
        assert_eq!(cfg["inbounds"][0]["sniffing"]["routeOnly"], true);
        assert_eq!(
            cfg["outbounds"][0]["streamSettings"]["tlsSettings"]["fingerprint"],
            "chrome"
        );
        s.fp = 2;
        apply_saved(&s, &mut cfg, Engine::Xray).unwrap();
        assert_eq!(
            cfg["outbounds"][0]["streamSettings"]["tlsSettings"]["fingerprint"],
            "chrome"
        );
        let mut cfg = Engine::Sing
            .configured(
                &Profile::demo(6),
                17808,
                &serde_json::json!({"tun":true,"dns":"1.1.1.1"}),
            )
            .unwrap();
        apply_saved(&s, &mut cfg, Engine::Sing).unwrap();
        assert_eq!(cfg["inbounds"][1]["address"].as_array().unwrap().len(), 1);
        assert_eq!(cfg["inbounds"][1]["mtu"], 1400);
        assert_eq!(cfg["outbounds"][0]["tls"]["utls"]["fingerprint"], "firefox");
    }
    #[test]
    fn multiplex_and_user_agent() {
        let s = Settings {
            ua: 1,
            mux: 4,
            xudp: 4,
            sbmux: 1,
            ..Default::default()
        };
        let vm = crate::protocols::samples()
            .into_iter()
            .find(|p| p.kind == 1)
            .unwrap();
        let mut x = Engine::Xray
            .configured(&vm, 17808, &serde_json::Value::Null)
            .unwrap();
        apply_saved(&s, &mut x, Engine::Xray).unwrap();
        assert_eq!(x["outbounds"][0]["mux"]["concurrency"], 8);
        assert_eq!(x["outbounds"][0]["mux"]["xudpConcurrency"], 8);
        assert_eq!(
            x["outbounds"][0]["streamSettings"]["wsSettings"]["headers"]["User-Agent"],
            "v2rayN-rs"
        );
        let mut sb = Engine::Sing
            .configured(&vm, 17808, &serde_json::Value::Null)
            .unwrap();
        apply_saved(&s, &mut sb, Engine::Sing).unwrap();
        assert_eq!(sb["outbounds"][0]["multiplex"]["protocol"], "smux");
        let vision = crate::protocols::samples()
            .into_iter()
            .find(|p| p.kind == 5)
            .unwrap();
        let mut sb = Engine::Sing
            .configured(&vision, 17808, &serde_json::Value::Null)
            .unwrap();
        apply_saved(&s, &mut sb, Engine::Sing).unwrap();
        assert!(sb["outbounds"][0]["multiplex"].is_null());
    }
    #[test]
    fn tun_rules_and_hy_limits() {
        for icmp in 0..ICMP.len() {
            let s = Settings {
                icmp,
                exclude_private: true,
                up: 2,
                down: 5,
                ..Default::default()
            };
            let mut cfg = Engine::Sing
                .configured(
                    &Profile::demo(6),
                    17808,
                    &serde_json::json!({"tun":true,"dns":"1.1.1.1"}),
                )
                .unwrap();
            apply_saved(&s, &mut cfg, Engine::Sing).unwrap();
            assert_eq!(cfg["inbounds"][1]["route_exclude_address"][0], "10.0.0.0/8");
            if icmp > 0 {
                assert_eq!(cfg["route"]["rules"][0]["network"][0], "icmp");
            }
            if icmp == 1 {
                assert!(
                    cfg["outbounds"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|o| o["tag"] == "direct")
                )
            }
            let mut hy =
                serde_json::json!({"inbounds":[],"outbounds":[{"type":"hysteria2","up_mbps":123}]});
            apply_saved(&s, &mut hy, Engine::Sing).unwrap();
            assert_eq!(hy["outbounds"][0]["up_mbps"], 123);
            assert_eq!(hy["outbounds"][0]["down_mbps"], 100);
            assert!(hy["route"].is_null());
            let mut xr = serde_json::json!({"inbounds":[],"outbounds":[{"protocol":"hysteria"}]});
            apply_saved(&s, &mut xr, Engine::Xray).unwrap();
            assert_eq!(
                xr["outbounds"][0]["streamSettings"]["finalmask"]["quicParams"]["brutalUp"],
                "10mbps"
            );
        }
    }
    fn isolated_options() -> Options {
        Options {
            tab: 0,
            job: Default::default(),
            traffic: Traffic::default(),
            saved: Settings::default(),
            draft: Settings::default(),
            entry: String::new(),
            lan: Default::default(),
            lan_draft: Default::default(),
            editing: "",
            dropdown: None,
            confirm_clear: false,
            show_usage: false,
            fitted: None,
            replace: false,
        }
    }
    #[test]
    fn dropdown_stages_choices_without_saving() {
        let mut o = isolated_options();
        o.dropdown = select::Menu::new(&o.draft, "workers");
        select::key(&mut o, "end");
        select::key(&mut o, "enter");
        assert_eq!(o.draft.workers, 29);
        assert_eq!(o.saved.workers, 2);
        o.dropdown = select::Menu::new(&o.draft, "workers");
        select::key(&mut o, "home");
        select::key(&mut o, "escape");
        assert_eq!(o.draft.workers, 29);
        for id in ["ping", "download"] {
            o.dropdown = select::Menu::new(&o.draft, id);
            select::key(&mut o, "end");
            select::key(&mut o, "enter");
            assert_eq!(o.editing, id);
            o.edit("paste", "https://example.invalid/test?bytes=1536");
            assert_eq!(
                o.draft.target(id == "download"),
                "https://example.invalid/test?bytes=1536"
            );
            assert!(o.draft.valid());
            o.dropdown = select::Menu::new(&o.draft, id);
            select::key(&mut o, "home");
            select::key(&mut o, "enter");
            assert_eq!(
                o.draft.target(id == "download"),
                if id == "download" {
                    DOWNLOAD[4]
                } else {
                    PING[1]
                }
            );
        }
        for url in [
            "file:///tmp/other",
            "--verbose",
            "https://a:b@example.invalid",
            "https://example.invalid/{a,b}",
            "https://example.invalid/test[1-100]",
        ] {
            assert!(!valid_test_url(url));
        }
        assert!(
            DOWNLOAD
                .iter()
                .chain(PING.iter())
                .all(|v| valid_test_url(v))
        );
    }
    #[test]
    #[ignore = "requires Xray and sing-box binaries"]
    fn configured_preferences_validate_with_requested_binary() {
        let mut profiles = crate::protocols::samples();
        profiles.push(Profile::demo(4));
        profiles.push(crate::protocols::sing_samples().remove(0));
        for profile in profiles {
            for (i, previous) in [(1, Engine::Sing), (2, Engine::Xray)] {
                let mut s = Settings::default();
                s.set_core_index(profile.kind as usize, i);
                let engine = s.preferred(profile.kind, previous);
                assert_ne!(engine.name(), previous.name());
                s.check_import(&profile, engine).unwrap();
            }
        }
    }
    #[test]
    fn all_wpf_core_selectors_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("options.json");
        for (kind, key, _) in KINDS {
            let mut o = isolated_options();
            for (command, expected) in [("home", 1), ("down", 2), ("end", 0)] {
                o.dropdown = select::Menu::new(&o.draft, key);
                select::key(&mut o, command);
                select::key(&mut o, "enter");
                assert_eq!(o.draft.core_index(kind), expected);
                persist(&file, &o.draft).unwrap();
                let got = load(&file).unwrap();
                for current in [Engine::Xray, Engine::Sing] {
                    let e = got.preferred(kind as i64, current);
                    assert_eq!(
                        e.name(),
                        match expected {
                            1 => Engine::Xray,
                            2 => Engine::Sing,
                            _ => current,
                        }
                        .name()
                    );
                }
            }
        }
        let legacy: Settings = serde_json::from_str(r#"{"masque_follow":true}"#).unwrap();
        assert!(matches!(legacy.preferred(14, Engine::Sing), Engine::Sing));
    }
    #[test]
    fn core_preferences() {
        let mut o = isolated_options();
        assert!(o.keep_older());
        assert!(matches!(o.preferred(14, Engine::Sing), Engine::Xray));
        o.saved.masque_follow = true;
        assert!(matches!(o.preferred(14, Engine::Sing), Engine::Sing));
        o.saved.cores[9] = 2;
        assert!(matches!(o.preferred(9, Engine::Xray), Engine::Sing));
        o.saved.cores[7] = 1;
        assert!(matches!(o.preferred(7, Engine::Sing), Engine::Xray));
        assert!(matches!(o.preferred(8, Engine::Xray), Engine::Sing));
        assert!(matches!(o.preferred(-1, Engine::Sing), Engine::Sing));
    }
    #[test]
    fn logging_dns_and_test_isolation() {
        let s = Settings {
            logs: true,
            cache: true,
            dns_mode: 1,
            cert: 2,
            ..Default::default()
        };
        let mut cfg = Engine::Sing
            .configured(
                &Profile::demo(6),
                17808,
                &serde_json::json!({"tun":true,"dns":"1.1.1.1"}),
            )
            .unwrap();
        let mut test = cfg.clone();
        apply_saved(&s, &mut cfg, Engine::Sing).unwrap();
        assert_eq!(cfg["log"]["level"], "warn");
        assert_eq!(cfg["inbounds"][1]["dns_mode"], "disabled");
        assert!(
            cfg["route"]["rules"]
                .as_array()
                .unwrap()
                .iter()
                .all(|r| r["action"] != "hijack-dns")
        );
        assert_eq!(cfg["certificate"]["store"], "mozilla");
        assert_eq!(cfg["experimental"]["cache_file"]["enabled"], true);
        s.apply_test(&mut test, Engine::Sing).unwrap();
        assert!(test["log"].is_null() && test["experimental"].is_null());
        let mut x = Engine::Xray
            .configured(&Profile::demo(6), 17808, &serde_json::Value::Null)
            .unwrap();
        apply_saved(&s, &mut x, Engine::Xray).unwrap();
        assert_eq!(x["log"]["loglevel"], "warning");
        assert!(x["certificate"].is_null());
    }
    #[test]
    fn local_statistics() {
        let mut traffic = Traffic::default();
        let mut cfg = serde_json::json!({});
        let mut s = Settings::default();
        traffic.configure_for(&mut cfg, Engine::Sing, &s).unwrap();
        assert!(cfg["experimental"].is_null());
        s.stats = true;
        traffic.configure_for(&mut cfg, Engine::Xray, &s).unwrap();
        assert!(cfg["experimental"].is_null());
        traffic.configure_for(&mut cfg, Engine::Sing, &s).unwrap();
        let api = &cfg["experimental"]["clash_api"];
        assert!(
            api["external_controller"]
                .as_str()
                .unwrap()
                .starts_with("127.0.0.1:")
        );
        assert_eq!(api["secret"].as_str().unwrap().len(), 36);
        let prev = Totals {
            upload_total: 0,
            download_total: 100,
        };
        let next = Totals {
            upload_total: 2048,
            download_total: 99,
        };
        let rates = rate_delta(next, prev, 2.);
        assert_eq!(rates.download_total, 0);
        assert!(describe(next, Some(rates)).contains("1.0KiB/s"));
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let worker = std::thread::spawn(move || {
            use std::io::{BufRead, Write};
            let (mut stream, _) = listener.accept().unwrap();
            let lines = std::io::BufReader::new(&stream)
                .lines()
                .map(Result::unwrap)
                .take_while(|l| !l.is_empty())
                .collect::<Vec<_>>();
            assert!(lines.iter().any(|l| l == "Authorization: Bearer example"));
            stream.write_all(b"HTTP/1.0 200 OK\r\n\r\n{\"uploadTotal\":2048,\"downloadTotal\":99,\"connections\":[]}").unwrap();
        });
        assert_eq!(sample(addr, "example"), Some(next));
        worker.join().unwrap()
    }
    #[test]
    fn node_reordering() {
        let mut v = vec![1, 2, 3, 4];
        assert!(reorder(&mut v, 0, 2));
        assert_eq!(v, [2, 3, 1, 4]);
        assert!(reorder(&mut v, 2, 0));
        assert_eq!(v, [1, 2, 3, 4]);
        assert!(!reorder(&mut v, 7, 2));
    }
    #[test]
    fn wininet_arguments() {
        let mut cmd = std::process::Command::new("pwsh");
        let mut s = Settings {
            protocol: 2,
            bypass: true,
            exceptions: "localhost;*.example.test".into(),
            ..Default::default()
        };
        assert!(s.valid());
        s.proxy_args(&mut cmd);
        let args = cmd.get_args().collect::<Vec<_>>();
        assert_eq!(
            args,
            [
                "-Protocol",
                "Split",
                "-SocksPort",
                "17808",
                "-BypassLocal",
                "-ReadExceptions"
            ]
        );
        assert_eq!(cmd.get_envs().count(), 1);
        for invalid in ["bad space", "a\nb", "*|cmd"] {
            s.exceptions = invalid.into();
            assert!(!s.valid());
        }
        s.protocol = PROTOCOLS.len();
        s.exceptions.clear();
        assert!(!s.valid());
    }
    #[test]
    fn tabs_and_tun_addresses() {
        assert_eq!(tab("port"), 0);
        assert_eq!(tab("layout"), 1);
        assert_eq!(tab("timeout"), 2);
        assert_eq!(tab("protocol"), 3);
        assert_eq!(tab("ipv4-address"), 4);
        for (_, id, _) in KINDS {
            assert_eq!(tab(id), 5)
        }
        for index in 1..V4.len() {
            let mut cfg = Engine::Sing
                .configured(
                    &Profile::demo(6),
                    17808,
                    &serde_json::json!({"tun":true,"dns":"1.1.1.1"}),
                )
                .unwrap();
            let s = Settings {
                v4: index,
                v6: index,
                ..Default::default()
            };
            apply_saved(&s, &mut cfg, Engine::Sing).unwrap();
            assert_eq!(
                cfg["inbounds"][1]["address"],
                serde_json::json!([V4[index], V6[index]])
            );
        }
    }
    #[test]
    fn roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("options.json");
        let mut s = Settings::default();
        persist(&path, &s).unwrap();
        s.port = 5432;
        s.timeout = 30;
        s.layout = 2;
        s.download = 1;
        persist(&path, &s).unwrap();
        assert_eq!(load(&path).unwrap(), s);
        s.port = 0;
        assert!(persist(&path, &s).is_err());
        assert_eq!(load(&path).unwrap().port, 5432);
        std::fs::write(&path, r#"{"layout":99}"#).unwrap();
        assert!(load(&path).is_none());
    }
    #[test]
    fn limits() {
        for raw in [
            r#"{"workers":0}"#,
            r#"{"timeout":121}"#,
            r#"{"download":9}"#,
            r#"{"font":88}"#,
        ] {
            assert!(!serde_json::from_str::<Settings>(raw).unwrap().valid())
        }
    }
}
