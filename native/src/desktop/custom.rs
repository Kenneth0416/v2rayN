use super::{Panel, options};
use crate::{Engine, Profile};
use gpui::{Context, KeyDownEvent, div, prelude::*, px, rgb, rgba};
use serde_json::{Value, json};

const PAGE: usize = 4096;
const LIMIT: usize = 2 * 1024 * 1024;
const BLUE: u32 = 0x1464ea;
#[derive(Clone, Copy, PartialEq, Eq)]
enum Field {
    Name,
    Path,
    Port,
    Body,
}
use Field::*;
mod draft;

pub(super) struct Custom {
    source: Profile,
    outbound: bool,
    engine: Engine,
    display: bool,
    endpoint: bool,
    trusted: bool,
    history: draft::History,
    core_menu: bool,
    syntax: Option<String>,
    path: String,
    port: String,
    body: String,
    focus: Field,
    cursor: usize,
    selected: bool,
    warning: Option<&'static str>,
}
impl Custom {
    pub(super) fn new(p: Option<&Profile>, outbound: bool) -> Self {
        let mut source = p
            .cloned()
            .unwrap_or_else(|| Profile::demo(if outbound { 13 } else { 2 }));
        if p.is_none() {
            source.host.clear();
            source.name.clear()
        }
        let mut state = Self {
            engine: if p.is_none() && !outbound {
                options::current().preferred(2, Engine::Xray)
            } else if source.extra["engine"] == "sing-box" {
                Engine::Sing
            } else {
                Engine::Xray
            },
            display: source.extra["logPath"].is_string(),
            endpoint: source.extra["endpoint"] == true,
            path: source.extra["path"]
                .as_str()
                .or_else(|| {
                    std::path::Path::new(&source.host)
                        .is_absolute()
                        .then_some(source.host.as_str())
                })
                .unwrap_or_default()
                .to_owned(),
            port: source.extra["prePort"]
                .as_u64()
                .filter(|n| *n != 0)
                .map(|n| n.to_string())
                .unwrap_or_default(),
            body: if source.extra["snapshot"].is_object() {
                serde_json::to_string_pretty(&source.extra["snapshot"]).unwrap()
            } else {
                String::new()
            },
            source,
            outbound,
            trusted: false,
            history: Default::default(),
            core_menu: false,
            syntax: None,
            focus: Name,
            cursor: 0,
            selected: true,
            warning: None,
        };
        state.focus(Name);
        state
    }
    fn value(&self, f: Field) -> &str {
        match f {
            Name => &self.source.name,
            Path => &self.path,
            Port => &self.port,
            Body => &self.body,
        }
    }
    fn focus(&mut self, f: Field) {
        self.core_menu = false;
        self.focus = f;
        self.cursor = self.value(f).len();
        self.selected = true;
        self.warning = None
    }
    fn page(&self) -> usize {
        if self.focus == Body && !self.selected {
            self.cursor.min(self.body.len().saturating_sub(1)) / PAGE
        } else {
            0
        }
    }
    fn move_page(&mut self, forward: bool) {
        let index = self.page();
        let next = if forward {
            index + 1
        } else {
            index.saturating_sub(1)
        };
        self.focus = Body;
        self.cursor = self
            .body
            .ceil_char_boundary((PAGE * next).min(self.body.len()));
        self.selected = false;
    }
    fn load(&mut self) -> Result<(), &'static str> {
        self.load_from(self.path.clone())
    }
    fn load_from(&mut self, candidate: String) -> Result<(), &'static str> {
        self.trusted = false;
        let path = std::path::Path::new(candidate.trim());
        #[cfg(windows)]
        if !matches!(path.components().next(),Some(std::path::Component::Prefix(p)) if matches!(p.kind(),std::path::Prefix::Disk(_)|std::path::Prefix::VerbatimDisk(_)))
        {
            return Err("請選擇本機磁碟上的設定檔");
        }
        if !path.is_absolute()
            || !path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
        {
            return Err("請選擇本機 JSON 設定檔");
        }
        let data = read_file(path)?;
        self.remember();
        if self.source.name.trim().is_empty() {
            self.source.name = path
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned()
        }
        self.path = candidate.trim().to_owned();
        self.body = data;
        self.trusted = false;
        self.focus(Body);
        Ok(())
    }
    fn edit(&mut self, k: &str, input: &str) {
        let f = self.focus;
        let text = self.value(f);
        let i = self.cursor;
        let prev = text[..i].char_indices().next_back().map_or(0, |x| x.0);
        let next = text[i..].chars().next().map_or(i, |c| i + c.len_utf8());
        let mut range = i..i;
        let mut cursor = i;
        let mut insertion = "";
        match k {
            "pageup" | "pagedown" if f == Body => {
                self.move_page(k == "pagedown");
                return;
            }
            "up" | "down" if f == Body => {
                let start = text[..i].rfind('\n').map_or(0, |n| n + 1);
                let col = text[start..i].chars().count();
                let target = if k == "up" {
                    if start == 0 {
                        return;
                    }
                    text[..start - 1].rfind('\n').map_or(0, |n| n + 1)
                } else {
                    let Some(end) = text[i..].find('\n') else {
                        return;
                    };
                    i + end + 1
                };
                cursor = target
                    + text[target..]
                        .chars()
                        .take_while(|c| *c != '\n')
                        .take(col)
                        .map(char::len_utf8)
                        .sum::<usize>();
            }
            "left" => cursor = if self.selected { 0 } else { prev },
            "right" => cursor = if self.selected { text.len() } else { next },
            "home" => cursor = text[..i].rfind('\n').map_or(0, |n| n + 1),
            "end" => cursor = text[i..].find('\n').map_or(text.len(), |n| i + n),
            "backspace" | "delete" if self.selected => range = 0..text.len(),
            "backspace" => range = prev..i,
            "delete" => range = i..next,
            _ => {
                if input.is_empty() {
                    return;
                }
                if input
                    .chars()
                    .any(|c| c.is_control() && !(f == Body && matches!(c, '\t' | '\n' | '\r')))
                {
                    self.warning = Some("請輸入有效文字");
                    return;
                }
                if self.selected {
                    range = 0..text.len()
                }
                if text.len() - range.len() + input.len() > if f == Body { LIMIT } else { 4096 } {
                    self.warning = Some("內容過長，JSON 限 2 MiB");
                    return;
                }
                insertion = input;
            }
        }
        if !range.is_empty() || !insertion.is_empty() {
            cursor = range.start + insertion.len();
            self.remember();
            let value = match f {
                Name => &mut self.source.name,
                Path => &mut self.path,
                Port => &mut self.port,
                Body => &mut self.body,
            };
            value.replace_range(range, insertion);
            if f == Path {
                self.body.clear()
            }
            self.trusted = false;
        }
        self.cursor = cursor;
        self.warning = None;
        self.selected = false;
    }
    fn profile(&self, local: u16) -> Result<Profile, &'static str> {
        if !self.trusted {
            return Err("請先檢視設定並確認信任來源");
        }
        if self.source.name.trim().is_empty() {
            return Err("請填寫節點名稱");
        }
        if self.body.trim().is_empty() {
            return Err("請載入設定檔或輸入 JSON");
        }
        if self.body.len() > LIMIT {
            return Err("設定檔大於 2 MiB");
        }
        let snapshot: Value =
            serde_json::from_str(&self.body).map_err(|_| "JSON 語法錯誤，請檢查設定")?;
        if !snapshot.is_object() {
            return Err("請提供一個 JSON 物件");
        }
        let pre = if self.outbound || self.port.trim().is_empty() {
            0
        } else {
            self.port
                .trim()
                .parse::<u16>()
                .map_err(|_| "無效前置 SOCKS 埠")?
        };
        let mut node = self.source.clone();
        node.kind = if self.outbound { 13 } else { 2 };
        node.advanced = false;
        node.user.clear();
        node.password.clear();
        node.sni.clear();
        node.security.clear();
        node.host = if self.outbound {
            "自訂出站"
        } else {
            "127.0.0.1"
        }
        .into();
        node.port = if self.outbound { 0 } else { local.into() };
        node.network = self.engine.name().into();
        node.name = node.name.trim().into();
        node.extra = json!({"trusted":true,"engine":self.engine.name(),"snapshot":snapshot,"path":self.path,"prePort":pre,"endpoint":self.outbound && self.endpoint});
        if self.display && !self.outbound {
            let log = options::log_path(self.engine).ok_or("無法取得日誌路徑")?;
            node.extra["logPath"] = json!(log)
        }
        let cfg = self.engine.configured(&node, local, &Value::Null)?;
        self.engine.validate(&cfg)?;
        if pre != 0 {
            let mut original = node.clone();
            original.extra["prePort"] = json!(0);
            self.engine
                .validate(&self.engine.configured(&original, pre, &Value::Null)?)?;
        }
        Ok(node)
    }
}
fn read_file(path: &std::path::Path) -> Result<String, &'static str> {
    use std::io::Read;
    let file = std::fs::File::open(path).map_err(|_| "無法讀取檔案")?;
    if !file.metadata().is_ok_and(|m| m.is_file()) {
        return Err("請選擇普通檔案");
    }
    let mut body = String::new();
    file.take(LIMIT as u64 + 1)
        .read_to_string(&mut body)
        .map_err(|_| "僅支援 UTF-8 JSON")?;
    if body.len() > LIMIT {
        return Err("檔案超過 2 MiB");
    }
    Ok(body.trim_start_matches('\u{feff}').replace("\r\n", "\n"))
}
fn action(s: &mut Panel, id: &str) {
    let Some(ed) = s.custom.as_mut() else { return };
    ed.warning = None;
    match id {
        "取消" => {
            s.custom = None;
            s.editing = None
        }
        "確定" if ed.source.name.trim().is_empty() => {
            ed.focus(Name);
            ed.warning = Some("請填寫節點名稱")
        }
        "確定" if ed.body.trim().is_empty() && !ed.path.trim().is_empty() => {
            if let Err(e) = ed.load() {
                ed.warning = Some(e)
            } else {
                ed.warning = Some("已載入副本，請檢查後再確認信任")
            }
        }
        "確定" => match ed.profile(s.options.port()) {
            Ok(node) => {
                if s.session.is_none() {
                    s.engine = ed.engine;
                }
                s.custom = None;
                s.finish_edit(node)
            }
            Err(e) => ed.warning = Some(e),
        },
        "瀏覽" | "重新載入" => {
            if id == "瀏覽" {
                let Some(file) = rfd::FileDialog::new()
                    .add_filter("JSON", &["json"])
                    .pick_file()
                else {
                    return;
                };
                if let Err(e) = ed.load_from(file.to_string_lossy().into_owned()) {
                    ed.warning = Some(e)
                }
            } else if let Err(e) = ed.load() {
                ed.warning = Some(e)
            }
        }
        "上頁" | "下頁" => ed.move_page(id == "下頁"),
        "編輯" => {
            if ed.body.is_empty()
                && !ed.path.trim().is_empty()
                && let Err(e) = ed.load()
            {
                ed.warning = Some(e);
                return;
            }
            ed.focus(Body);
            ed.cursor = 0;
            ed.selected = false
        }
        "復原" => ed.undo(false),
        "重做" => ed.undo(true),
        "檢查 JSON" => ed.inspect(),
        "核心 ▾" => ed.core_menu = !ed.core_menu,
        "格式化" => match serde_json::from_str::<Value>(&ed.body) {
            Ok(value) => {
                let text = serde_json::to_string_pretty(&value).unwrap();
                if text.len() <= LIMIT {
                    ed.remember();
                    ed.body = text;
                    ed.focus(Body);
                    ed.trusted = false
                } else {
                    ed.warning = Some("格式化結果超過 2 MiB")
                }
            }
            Err(_) => ed.warning = Some("JSON 語法錯誤"),
        },
        "Xray" | "sing-box" => {
            ed.core_menu = false;
            ed.engine = if id == "Xray" {
                ed.endpoint = false;
                Engine::Xray
            } else {
                Engine::Sing
            };
            ed.trusted = false
        }
        "顯示日誌" => {
            ed.display = !ed.display;
            ed.trusted = false
        }
        "Endpoint" => {
            ed.endpoint = !ed.endpoint;
            ed.trusted = false
        }
        "我已檢查並信任此設定" => ed.trusted = !ed.trusted,
        _ => {}
    }
}
pub(super) fn key(s: &mut Panel, ev: &KeyDownEvent, cx: &mut Context<Panel>) {
    let Some(ed) = s.custom.as_mut() else { return };
    let k = &ev.keystroke;
    let ctrl = k.modifiers.control || k.modifiers.platform;
    match k.key.as_str() {
        "escape" | "enter" if ed.core_menu => ed.core_menu = false,
        "up" | "down" if ed.core_menu => {
            let target = if matches!(ed.engine, Engine::Sing) {
                "Xray"
            } else {
                "sing-box"
            };
            action(s, target);
        }
        "escape" => action(s, "取消"),
        "o" if ctrl => action(s, "瀏覽"),
        "s" if ctrl => action(s, "確定"),
        "z" if ctrl => ed.undo(k.modifiers.shift),
        "y" if ctrl => ed.undo(true),
        "f4" => ed.core_menu = !ed.core_menu,
        "enter" if ctrl => action(s, "確定"),
        "enter" if ed.focus == Body => ed.edit("", "\n"),
        "enter" if ed.focus == Path => action(s, "重新載入"),
        "enter" => action(s, "確定"),
        "tab" => {
            let fields = if ed.outbound {
                vec![Name, Path, Body]
            } else {
                vec![Name, Path, Port, Body]
            };
            let i = fields.iter().position(|f| *f == ed.focus).unwrap_or(0);
            ed.focus(
                fields[(i + if k.modifiers.shift {
                    fields.len() - 1
                } else {
                    1
                }) % fields.len()],
            );
        }
        "a" if ctrl => ed.selected = true,
        "home" if ctrl => {
            ed.cursor = 0;
            ed.selected = false
        }
        "end" if ctrl => {
            ed.cursor = ed.value(ed.focus).len();
            ed.selected = false
        }
        "v" if ctrl => {
            if let Some(t) = cx.read_from_clipboard().and_then(|v| v.text()) {
                ed.edit("", &t.replace("\r\n", "\n"))
            }
        }
        "x" if ctrl && ed.selected => {
            cx.write_to_clipboard(gpui::ClipboardItem::new_string(
                ed.value(ed.focus).to_owned(),
            ));
            ed.edit("delete", "");
        }
        "c" if ctrl && ed.selected => cx.write_to_clipboard(gpui::ClipboardItem::new_string(
            ed.value(ed.focus).to_owned(),
        )),
        _ if ctrl || k.modifiers.alt => return,
        "space" => ed.edit("", " "),
        key => ed.edit(key, k.key_char.as_deref().unwrap_or_default()),
    }
    cx.notify()
}
fn chip(label: &'static str, active: bool, cx: &mut Context<Panel>) -> impl IntoElement + 'static {
    div()
        .id(label)
        .cursor_pointer()
        .px_3()
        .py_1()
        .rounded_md()
        .bg(rgb(if active { BLUE } else { 0xeef3fb }))
        .text_color(rgb(if active { 0xffffff } else { 0x29476d }))
        .hover(|s| s.opacity(0.8))
        .child(label)
        .on_click(cx.listener(move |s, _, _, cx| {
            action(s, label);
            cx.notify()
        }))
}
fn input(
    ed: &Custom,
    f: Field,
    label: &'static str,
    cx: &mut Context<Panel>,
) -> impl IntoElement + 'static {
    let active = f == ed.focus;
    let (from, to) = if f == Body {
        let page = ed.page();
        (
            ed.body.ceil_char_boundary(page * PAGE),
            ed.body
                .ceil_char_boundary(((page + 1) * PAGE).min(ed.body.len())),
        )
    } else {
        (0, ed.value(f).len())
    };
    let mut value = ed.value(f)[from..to].to_owned();
    if active && !ed.selected {
        value.insert(ed.cursor - from, '│')
    }
    if f == Body && value.is_empty() {
        value = "從檔案載入，或在這裡貼上 JSON".into()
    }
    let mut field = div()
        .id(label)
        .cursor_text()
        .bg(rgb(if active && ed.selected {
            0xe3effe
        } else {
            0xf5f8fc
        }))
        .border_1()
        .border_color(rgb(if active { BLUE } else { 0xdce4f0 }))
        .p_2()
        .rounded_md()
        .on_click(cx.listener(move |s, _, _, cx| {
            if let Some(e) = s.custom.as_mut() {
                if f != Body || e.focus != Body {
                    e.focus(f);
                }
                if f == Body {
                    e.selected = false
                };
                cx.notify()
            }
        }));
    if f == Body {
        field = field.h(px(182.)).overflow_y_scroll().text_xs().child(value)
    } else {
        field = field.child(div().truncate().child(value))
    }
    div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap_1()
        .child(div().text_xs().text_color(rgb(0x526b8a)).child(label))
        .child(field)
}
pub(super) fn render(s: &Panel, cx: &mut Context<Panel>) -> impl IntoElement + 'static {
    let ed = s.custom.as_ref().unwrap();
    let sing = matches!(ed.engine, Engine::Sing);
    let mut tools = div()
        .flex()
        .items_center()
        .gap_2()
        .child(chip("核心 ▾", ed.core_menu, cx))
        .child(ed.engine.name().to_owned());
    if !ed.outbound {
        tools = tools.child(chip("顯示日誌", ed.display, cx))
    }
    if ed.outbound && sing {
        tools = tools.child(chip("Endpoint", ed.endpoint, cx))
    }
    let mut names = div().flex().gap_3().child(input(ed, Name, "節點名稱", cx));
    if !ed.outbound {
        names = names.child(input(ed, Port, "前置 SOCKS 埠（選填）", cx))
    }
    let card=div().id("custom-edit-card").overflow_y_scroll().w(px(750.)).max_w_full().max_h_full().rounded_xl().shadow_xl().bg(rgb(0xffffff)).p_5().flex().flex_col().gap_3()
 .child(div().flex().items_center().justify_between().child(div().text_xl().font_weight(gpui::FontWeight::BOLD).child(if ed.outbound{"自訂出站"}else{"自訂核心設定"})).child(tools))
 .when(ed.core_menu,|v|v.child(div().flex().gap_2().child(chip("Xray",!sing,cx)).child(chip("sing-box",sing,cx))))
 .child(names)
 .child(div().flex().items_end().gap_2().child(input(ed,Path,"來源檔案 · 儲存時保留副本，不修改原檔",cx)).child(chip("瀏覽",false,cx)).child(chip("重新載入",false,cx)))
 .child(div().flex().flex_wrap().items_center().gap_2().child(chip("復原",false,cx)).child(chip("重做",false,cx)).child(chip("檢查 JSON",false,cx)).child(chip("編輯",ed.focus==Body,cx)).child(chip("格式化",false,cx)).when(ed.body.len()>PAGE,|v|v.child(chip("上頁",false,cx)).child(format!("{} / {}",ed.page()+1,ed.body.len().div_ceil(PAGE))).child(chip("下頁",false,cx))).child(div().text_xs().child("Ctrl+O 開啟　Ctrl+S 儲存")))
 .child(input(ed,Body,"JSON 設定",cx))
 .when_some(s.edit_notice(s.editing),|v,message|v.child(div().text_xs().text_color(rgb(0x835313)).child(message)))
 .child(div().rounded_md().p_2().bg(rgb(0xfff5df)).text_color(rgb(0x835313)).text_xs().child("自訂設定可讀寫本機檔案、開啟網路服務或改變流量路徑。請先確認來源和內容。完整設定的 SOCKS 入站須監聽 127.0.0.1，埠與本機或前置埠一致。"))
 .child(div().flex().items_center().justify_between().child(chip("我已檢查並信任此設定",ed.trusted,cx)).child(div().flex().gap_2().child(chip("取消",false,cx)).child(chip("確定",true,cx))))
 .when_some(ed.syntax.clone(),|v,status|v.child(div().text_xs().child(status)))
 .when_some(ed.warning,|v,err|v.child(div().text_color(rgb(0xb52939)).child(err)));
    div()
        .absolute()
        .inset_0()
        .occlude()
        .bg(rgba(0x0f203a70))
        .flex()
        .items_center()
        .justify_center()
        .p_4()
        .text_sm()
        .text_color(rgb(0x162942))
        .child(card)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unicode_page_navigation() {
        let mut ed = Custom::new(None, true);
        ed.body = "甲".repeat(3000);
        ed.move_page(true);
        assert_eq!(ed.page(), 1);
        assert!(ed.body.is_char_boundary(ed.cursor));
        ed.move_page(false);
        assert_eq!(ed.cursor, 0);
        ed.body = "甲\n乙\n丙".into();
        ed.edit("right", "");
        ed.edit("down", "");
        assert_eq!(&ed.body[..ed.cursor], "甲\n乙");
        ed.edit("up", "");
        assert_eq!(&ed.body[..ed.cursor], "甲");
    }
    #[test]
    fn import_edit_and_consent() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("server.json");
        let input = "\u{feff}{\r\n \"type\":\"direct\"\r\n}";
        std::fs::write(&path, input).unwrap();
        let mut ed = Custom::new(None, true);
        ed.path = path.to_string_lossy().into_owned();
        ed.load().unwrap();
        assert!(ed.profile(17808).is_err());
        assert!(ed.body.starts_with('{'));
        ed.trusted = true;
        ed.edit("", "測試");
        assert!(!ed.trusted);
        ed.edit("backspace", "");
        assert_eq!(ed.body, "測");
        assert_eq!(std::fs::read_to_string(path).unwrap(), input);
    }
    #[test]
    #[ignore = "requires installed cores; point V2RAYN_TEST_CORES to the cores directory"]
    fn custom_live() {
        use std::net::TcpListener;
        for e in [Engine::Xray, Engine::Sing] {
            let mut ed = Custom::new(None, true);
            ed.source.name = "local demo".into();
            ed.engine = e;
            ed.trusted = true;
            ed.body = match e {
                Engine::Sing => r#"{"type":"direct"}"#,
                Engine::Xray => r#"{"protocol":"freedom"}"#,
            }
            .into();
            ed.profile(17808).unwrap();
            if matches!(e, Engine::Sing) {
                ed.endpoint = true;
                ed.body=r#"{"type":"wireguard","address":["10.0.0.2/32"],"private_key":"ISEhISEhISEhISEhISEhISEhISEhISEhISEhISEhISE=","peers":[{"address":"127.0.0.1","port":1234,"public_key":"LCwsLCwsLCwsLCwsLCwsLCwsLCwsLCwsLCwsLCwsLCw=","allowed_ips":["0.0.0.0/0"]}]}"#.into();
                ed.profile(17808).unwrap();
            }
            let a = TcpListener::bind("127.0.0.1:0").unwrap();
            let b = TcpListener::bind("127.0.0.1:0").unwrap();
            let (local, pre) = (a.local_addr().unwrap(), b.local_addr().unwrap());
            ed.outbound = false;
            ed.endpoint = false;
            ed.body = e
                .configured(&Profile::demo(4), pre.port(), &Value::Null)
                .unwrap()
                .to_string();
            ed.port = pre.port().to_string();
            drop((a, b));
            let p = ed.profile(local.port()).unwrap();
            let cfg = e.configured(&p, local.port(), &Value::Null).unwrap();
            let mut session = e.spawn_profile(&p, &cfg).unwrap();
            for _ in 0..30 {
                if std::net::TcpStream::connect_timeout(
                    &local,
                    std::time::Duration::from_millis(100),
                )
                .is_ok()
                {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            assert!(session.alive());
            assert!(std::net::TcpStream::connect(local).is_ok());
            drop(session);
            assert!(TcpListener::bind(local).is_ok());
            assert!(TcpListener::bind(pre).is_ok());
        }
    }
}
