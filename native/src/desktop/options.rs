use super::*;
use serde::{Deserialize, Serialize};
use std::{
    path::{Path, PathBuf},
    sync::{OnceLock, RwLock},
};

const FONTS: [&str; 4] = [
    "Microsoft JhengHei UI",
    "Microsoft YaHei UI",
    "Segoe UI",
    "Microsoft JhengHei",
];
const LAYOUTS: [&str; 3] = ["上下分割", "左右分割", "頁籤"];
const DOWNLOAD: [&str; 4] = [
    "https://speed.cloudflare.com/__down?bytes=10000000",
    "https://cachefly.cachefly.net/1mb.test",
    "https://cachefly.cachefly.net/10mb.test",
    "https://speed.cloudflare.com/__down?bytes=50000000",
];
const PING: [&str; 4] = [
    "https://www.gstatic.com/generate_204",
    "https://www.google.com/generate_204",
    "https://www.youtube.com/generate_204",
    "https://www.apple.com/library/test/success.html",
];
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Settings {
    port: u16,
    layout: u8,
    font: usize,
    activate: bool,
    pub workers: usize,
    pub timeout: u64,
    download: usize,
    ping: usize,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            port: 17808,
            layout: 0,
            font: 0,
            activate: false,
            workers: 2,
            timeout: 15,
            download: 0,
            ping: 0,
        }
    }
}
impl Settings {
    fn valid(&self) -> bool {
        self.port > 0
            && self.font < FONTS.len()
            && (self.layout as usize) < LAYOUTS.len()
            && (1..=12).contains(&self.workers)
            && (3..=120).contains(&self.timeout)
            && self.ping < PING.len()
            && self.download < DOWNLOAD.len()
    }
    pub fn target(&self, speed: bool) -> &'static str {
        if speed {
            DOWNLOAD[self.download]
        } else {
            PING[self.ping]
        }
    }
}
static LIVE: OnceLock<RwLock<Settings>> = OnceLock::new();
fn active() -> &'static RwLock<Settings> {
    LIVE.get_or_init(|| RwLock::new(Settings::default()))
}
pub(super) fn current() -> Settings {
    active().read().unwrap().clone()
}
fn path() -> Option<PathBuf> {
    let root = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(root.join("v2rayN-rs").join("options.json"))
}
fn persist(path: &Path, s: &Settings) -> Result<(), &'static str> {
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
    saved: Settings,
    draft: Settings,
    entry: String,
    editing: bool,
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
        *active().write().unwrap() = saved.clone();
        Self {
            entry: saved.port.to_string(),
            draft: saved.clone(),
            saved,
            editing: false,
            replace: false,
        }
    }
}
impl Options {
    pub fn port(&self) -> u16 {
        self.saved.port
    }
    pub fn layout(&self) -> u8 {
        self.saved.layout
    }
    pub fn double_click(&self) -> bool {
        self.saved.activate
    }
    pub fn font(&self) -> &'static str {
        FONTS[self.saved.font]
    }
    fn edit(&mut self, key: &str, text: &str) {
        if self.replace || key == "delete" {
            self.entry.clear();
            self.replace = false;
        }
        if key == "backspace" {
            self.entry.pop();
        } else if self.entry.len() + text.len() <= 5 && text.bytes().all(|b| b.is_ascii_digit()) {
            self.entry.push_str(text);
        }
    }
}
fn change(p: &mut Panel, id: &str) {
    let o = &mut p.options;
    o.editing = false;
    let d = &mut o.draft;
    match id {
        "port" => {
            o.editing = true;
            o.replace = true
        }
        "layout" => d.layout = (d.layout + 1) % 3,
        "font" => d.font = (d.font + 1) % FONTS.len(),
        "activation" => d.activate = !d.activate,
        "workers" => d.workers = d.workers % 12 + 1,
        "timeout" => {
            d.timeout = match d.timeout {
                3 => 5,
                5 => 10,
                10 => 15,
                15 => 30,
                30 => 60,
                60 => 120,
                _ => 3,
            }
        }
        "download" => d.download = (d.download + 1) % DOWNLOAD.len(),
        "ping" => d.ping = (d.ping + 1) % PING.len(),
        "defaults" => {
            *d = Settings::default();
            o.entry = d.port.to_string();
            p.status = "已載入預設值，按儲存套用".into()
        }
        "cancel" => {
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
            let o = &mut p.options;
            o.draft.port = port;
            match path()
                .ok_or("無法定位設定目錄")
                .and_then(|file| persist(&file, &o.draft))
            {
                Ok(()) => {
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
    match k.key.as_str() {
        "enter" => change(p, "save"),
        "escape" => change(p, "cancel"),
        "a" if k.modifiers.control && p.options.editing => p.options.replace = true,
        "v" if k.modifiers.control && p.options.editing => {
            if let Some(s) = cx.read_from_clipboard().and_then(|c| c.text()) {
                p.options.edit("paste", s.trim())
            }
        }
        key if p.options.editing && !k.modifiers.control => {
            p.options.edit(key, if key.len() == 1 { key } else { "" })
        }
        _ => {}
    }
    cx.notify()
}
fn button(
    id: &'static str,
    label: impl Into<gpui::SharedString>,
    blue: bool,
    cx: &Context<Panel>,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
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
    let fields = [
        (
            "port",
            "本機 SOCKS5 連接埠",
            format!("{}{}", o.entry, if o.editing { "│" } else { "" }),
        ),
        ("layout", "主視窗排列", LAYOUTS[d.layout as usize].into()),
        ("font", "顯示字型", FONTS[d.font].into()),
        (
            "activation",
            "雙擊節點",
            if d.activate { "啟動" } else { "編輯" }.into(),
        ),
        ("workers", "測試併發數", d.workers.to_string()),
        ("timeout", "測速逾時", format!("{} 秒", d.timeout)),
        ("ping", "真實延遲網址", d.target(false).into()),
        ("download", "下載測速網址", d.target(true).into()),
    ];
    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .gap_3()
        .child("點擊選項切換，連接埠可直接輸入數字。Enter 儲存，Esc 取消。")
        .child(
            div()
                .id("options-scroll")
                .overflow_y_scroll()
                .flex_1()
                .children(fields.into_iter().map(|(id, title, value)| {
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .border_b_1()
                        .border_color(rgb(0xe2e9f4))
                        .py_2()
                        .child(title)
                        .child(button(id, value, id == "port" && o.editing, cx))
                })),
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
#[cfg(test)]
mod tests {
    use super::*;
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
