use super::*;
use base64::Engine as _;
pub const KEYS: [(&str, &str, &str); 19] = [
    ("ctrl-v", "貼上節點", "paste"),
    ("ctrl-s", "掃描螢幕 QR 碼", "scan"),
    ("f5", "重新載入核心", "reload"),
    ("ctrl-a", "全選", "all"),
    ("ctrl-c", "複製分享連結", "copy"),
    ("ctrl-d", "編輯節點", "edit"),
    ("ctrl-f", "分享 QR 碼", "qr"),
    ("ctrl-o", "TCP 延遲", "tcp"),
    ("ctrl-r", "真實延遲", "real"),
    ("ctrl-t", "下載測速", "speed"),
    ("ctrl-e", "綜合測試", "mixed"),
    ("enter", "設為使用中", "activate"),
    ("delete", "刪除", "delete"),
    ("backspace", "刪除", "delete"),
    ("t", "移到最上", "top"),
    ("u", "向上移動", "up"),
    ("d", "向下移動", "down"),
    ("b", "移到最下", "bottom"),
    ("escape", "停止測試", "cancel"),
];
fn proxy_command(socks: u16, http: u16) -> String {
    let mut output = String::new();
    let addresses = [
        ("http_proxy", format!("http://127.0.0.1:{http}")),
        ("https_proxy", format!("http://127.0.0.1:{http}")),
        ("all_proxy", format!("socks5://127.0.0.1:{socks}")),
    ];
    for case in 0..3 {
        if case != 0 {
            output.push_str("\r\n");
        }
        for (name, value) in &addresses {
            output.push_str(&match case {
                0 => format!("set {name}={value}\r\n"),
                1 => format!("set {}={value}\r\n", name.to_ascii_uppercase()),
                _ => format!("$env:{name}=\"{value}\"\r\n"),
            });
        }
    }
    output
}
#[test]
fn shell_command_uses_loopback() {
    let text = proxy_command(19090, 19091);
    let lines: Vec<_> = text.split_terminator("\r\n").collect();
    assert_eq!(lines.len(), 11);
    assert_eq!(lines[0], "set http_proxy=http://127.0.0.1:19091");
    assert_eq!(lines[5], "set HTTPS_PROXY=http://127.0.0.1:19091");
    assert_eq!(lines[6], "set ALL_PROXY=socks5://127.0.0.1:19090");
    assert_eq!(lines[10], r#"$env:all_proxy="socks5://127.0.0.1:19090""#);
    assert!(proxy_command(18080, 18080).ends_with("\r\n"));
}
fn lookup(key: &str, ctrl: bool) -> Option<&'static str> {
    let key = if ctrl {
        format!("ctrl-{key}")
    } else {
        key.into()
    };
    KEYS.iter().find(|x| x.0 == key).map(|x| x.2)
}
fn probe_targets<'a>(action: &str, visible: &'a [usize], selected: &'a [usize]) -> &'a [usize] {
    if matches!(action, "mixed" | "fast") {
        visible
    } else {
        selected
    }
}

// ProfilesViewModel.Export2ShareUrlAsync skips unshareable rows, using
// StringBuilder.AppendLine for each successful Windows clipboard entry.
fn share_lines(
    items: impl IntoIterator<Item = Result<String, &'static str>>,
) -> Result<(String, usize), &'static str> {
    let mut out = String::new();
    let mut count = 0;
    let mut failure = "沒有可分享的節點";
    for item in items {
        match item {
            Ok(link) if !link.is_empty() => {
                out.push_str(&link);
                out.push_str("\r\n");
                count += 1;
            }
            Err(msg) => failure = msg,
            _ => {}
        }
    }
    if count == 0 {
        Err(failure)
    } else {
        Ok((out, count))
    }
}

// MainWindow_PreviewKeyDown handles clipboard imports unless a text box owns
// paste. Ctrl+S remains available even when the profile filter has focus.
fn main_import(key: &str, typing: bool, held: bool) -> Option<&'static str> {
    if held {
        return None;
    }
    match key {
        "s" => Some("scan"),
        "v" if !typing => Some("paste"),
        _ => None,
    }
}
fn active_edit(running: bool, active: Option<usize>, edit: Option<usize>) -> Option<&'static str> {
    (running && edit.is_some() && edit == active)
        .then_some("目前連線沿用原設定，變更將於下次啟動此節點時生效。")
}
fn clipboard_payload(raw: Option<String>) -> Option<String> {
    raw.filter(|s| !s.trim().is_empty())
}
fn refresh_filter(key: &str, query: &str) -> bool {
    key == "enter" || query.is_empty()
}

impl Panel {
    pub(super) fn key(&mut self, ev: &gpui::KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        #[cfg(windows)]
        if self.record_hotkey(ev, cx) {
            return;
        }
        if self.page == "dav"
            && self.custom.is_none()
            && self.editor.is_none()
            && self.popup.is_empty()
        {
            dav::key(self, ev, cx);
            cx.notify();
            return;
        }
        if self.page == "templates"
            && self.custom.is_none()
            && self.editor.is_none()
            && self.popup.is_empty()
        {
            templates::key(self, ev, cx);
            cx.notify();
            return;
        }
        if self.custom.is_some() {
            custom::key(self, ev, cx);
            cx.notify();
            return;
        }
        let k = &ev.keystroke;
        if self.page == "nodes"
            && self.editor.is_none()
            && self.popup.is_empty()
            && k.modifiers.control
            && !k.modifiers.alt
            && k.key == "s"
        {
            if let Some(act) = main_import("s", self.typing, ev.is_held) {
                self.action(act, cx)
            }
            return;
        }
        if clash::key(self, ev, cx) {
            return;
        }
        if self.feed_key(ev, cx) {
            return;
        }
        if logs::key(self, ev, cx) {
            return;
        }
        if self.page == "pick" && self.popup.is_empty() && self.editor.is_none() {
            picker::key(self, ev, cx);
            return;
        }
        if self.page == "builder" && self.popup.is_empty() && self.editor.is_none() {
            group::key(self, ev, cx);
            return;
        }
        if self.page == "rules" && self.popup.is_empty() && self.editor.is_none() {
            rules::key(self, ev, cx);
            return;
        }
        if self.page == "options" && self.popup.is_empty() && self.editor.is_none() {
            options::key(self, ev, cx);
            return;
        }
        let k = &ev.keystroke;
        let key = k.key.as_str();
        if self.editor.is_some() {
            editor::key(self, ev, cx);
            cx.notify();
            return;
        }
        if !self.popup.is_empty() {
            if key == "escape" {
                self.popup = "";
                self.qr.clear();
            } else if self.popup == "qr" && key == "c" && k.modifiers.control {
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(self.qr.clone()));
                self.status = "已複製含憑證的分享內容".into();
            } else if key == "enter" && self.popup == "confirm" {
                self.action("remove", cx)
            }
            cx.notify();
            return;
        }
        if k.modifiers.control
            && !k.modifiers.alt
            && matches!(self.page, "nodes" | "network" | "help" | "logs")
            && let Some(act) = main_import(key, self.typing, ev.is_held)
        {
            self.action(act, cx);
            return;
        }
        if self.typing {
            match key {
                "escape" => self.typing = false,
                "enter" => {}
                "backspace" => {
                    self.query.pop();
                }
                "v" if k.modifiers.control => self.query.push_str(
                    &cx.read_from_clipboard()
                        .and_then(|c| c.text())
                        .unwrap_or_default(),
                ),
                _ => {
                    if !k.modifiers.control && !k.modifiers.alt {
                        if let Some(text) = &k.key_char {
                            self.query.push_str(text)
                        } else if key.chars().count() == 1 {
                            self.query.push_str(key)
                        }
                    }
                }
            }
            if refresh_filter(key, &self.query) {
                self.refresh();
            }
            cx.notify();
            return;
        }
        if self.page != "nodes" && !matches!(key, "f5" | "escape") {
            return;
        }
        if k.modifiers.alt || k.modifiers.shift {
            return;
        }
        if matches!(key, "up" | "down") && !self.visible.is_empty() {
            let ix = self
                .selected
                .and_then(|i| self.visible.iter().position(|a| *a == i))
                .map(|i| {
                    if key == "up" {
                        i.saturating_sub(1)
                    } else {
                        (i + 1).min(self.visible.len() - 1)
                    }
                })
                .unwrap_or(0);
            self.scroll.scroll_to_item(ix, gpui::ScrollStrategy::Center);
            self.select(self.visible[ix], false, false);
        } else if !ev.is_held
            && let Some(act) = lookup(key, k.modifiers.control)
        {
            self.action(act, cx)
        }
        cx.notify()
    }
    pub(super) fn select(&mut self, i: usize, ctrl: bool, shift: bool) {
        self.typing = false;
        if shift
            && let Some(a) = self
                .selected
                .and_then(|v| self.visible.iter().position(|n| *n == v))
            && let Some(b) = self.visible.iter().position(|n| *n == i)
        {
            self.marked = self.visible[a.min(b)..=a.max(b)].iter().copied().collect();
        } else if ctrl {
            if !self.marked.insert(i) {
                self.marked.remove(&i);
                self.selected = self.marked.last().copied();
                return;
            }
        } else {
            self.marked.clear();
            self.marked.insert(i);
        }
        self.selected = Some(i)
    }
    fn indices(&self) -> Vec<usize> {
        self.visible
            .iter()
            .copied()
            .filter(|i| self.marked.contains(i) || Some(*i) == self.selected)
            .collect()
    }
    pub(super) fn reset_metrics(&mut self) {
        self.batch = None;
        self.test = None;
        self.latency.clear();
        self.results.clear();
        self.marked.clear();
    }
    pub(super) fn edit_notice(&self, index: Option<usize>) -> Option<&'static str> {
        active_edit(self.session.is_some(), self.active, index)
    }
    pub(super) fn finish_edit(&mut self, mut p: Profile) {
        // The running core owns its launch configuration. Keep the active slot,
        // session and system proxy intact until an explicit restart.
        let notice = self.edit_notice(self.editing);
        self.custom = None;
        self.editor = None;
        self.reset_metrics();
        let i = if let Some(i) = self.editing.take() {
            self.rows[i] = p;
            i
        } else {
            p.manual = true;
            if self.group != 0 {
                p.group = self.group;
                p.group_name = self
                    .rows
                    .iter()
                    .find(|r| r.group == self.group)
                    .map(|r| r.group_name.clone())
                    .unwrap_or_default();
            }
            self.rows.push(p);
            self.rows.len() - 1
        };
        self.refresh();
        if self.visible.contains(&i) {
            self.select(i, false, false);
            self.status = "已更新節點".into();
        } else {
            self.status = "已更新節點，當前篩選未顯示此項".into();
        }
        if let Some(message) = notice {
            self.status.push('。');
            self.status.push_str(message);
        }
        if self.layout == 2 {
            self.tab = 3
        }
        self.page = "nodes"
    }
    pub(super) fn action(&mut self, act: &'static str, cx: &mut Context<Self>) {
        if matches!(act, "feeds" | "exportfile" | "export") {
            self.sources()
        }
        self.typing = false;
        self.popup = "";
        if let Some(editor) = editor::direct(act) {
            if self.session.is_some() {
                self.status = "請先停止核心再新增節點".into()
            } else {
                self.editing = None;
                self.editor = Some(editor);
            }
            cx.notify();
            return;
        }
        let ids = self.indices();
        let i = self.selected;
        if self.session.is_some()
            && matches!(
                act,
                "remove" | "delete" | "new" | "custom" | "outbound" | "dedup" | "engine"
            )
        {
            self.status = "請先停止目前的核心再修改節點或切換核心".into();
            cx.notify();
            return;
        }
        if i.is_none()
            && matches!(
                act,
                "edit"
                    | "delete"
                    | "qr"
                    | "duplicate"
                    | "copy"
                    | "base64"
                    | "inner"
                    | "exportfile"
                    | "export"
                    | "activate"
                    | "top"
                    | "up"
                    | "down"
                    | "bottom"
            )
        {
            self.status = "請先選取節點".into();
            cx.notify();
            return;
        }
        match act {
            "menu-options" | "menu-feeds" | "menu-help" | "clear-usage" => self.popup = act,
            "confirm-clear-usage" => {
                self.status = if self.session.is_some() {
                    "請先停止核心再清除用量"
                } else {
                    options::usage::clear().err().unwrap_or("用量統計已清除")
                }
                .into()
            }
            "dns-page" | "region-page" => {
                if self.page != "rules" {
                    rules::open(self);
                }
                self.page = "rules";
                rules::open_section(self, act, cx);
            }
            "hot-page" => {
                self.page = "network";
                self.service_action("hot", cx);
            }
            "workflow-page" => self.open_workflow(),
            "uwp-page" => self.popup = "uwp-page",
            #[cfg(windows)]
            "elevate" => system::admin(self, cx),
            "feeds-back" | "theme-back" => self.page = "nodes",
            "nodes" if self.page == "nodes" => self.popup = "servers",
            "options" | "nodes" | "feeds" | "network" | "help" | "logs" => {
                if self.layout == 2 {
                    self.tab = 3
                }
                self.page = act
            }
            "templates" => {
                self.status = self.templates.begin().into();
                self.page = "templates"
            }
            "dav" => self.page = "dav",
            "theme" => self.page = "theme",
            "theme-mode" | "theme-color" | "theme-lang" | "theme-size" | "theme-reset" => {
                if !self.theme.cycle(act) {
                    self.status = "無法儲存外觀，本次仍生效".into()
                }
            }
            "updates" => self.page = "updates",
            #[cfg(windows)]
            "hide" if self._tray.is_some() => tray::hide(self),
            "remember" => self.remember(),
            "previous" => self.resume(true),
            "open" => self.open(),
            #[cfg(windows)]
            "import-config" => migration::choose(self),
            "file" => self.file(),
            #[cfg(windows)]
            "save" => self.save(),
            "paste" => {
                if let Some(text) =
                    clipboard_payload(cx.read_from_clipboard().and_then(|c| c.text()))
                {
                    self.import(&text);
                }
            }
            "scan" => {
                #[cfg(windows)]
                let text = tray::scan_hidden(self, diagnostic::screen);
                #[cfg(not(windows))]
                let text = diagnostic::screen();
                if text.trim().is_empty() {
                    self.status = "未找到有效 QR Code".into()
                } else {
                    self.import(&text)
                }
            }
            "image" => {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("QR Code 圖片", &["png", "jpg", "jpeg", "bmp", "gif"])
                    .pick_file()
                {
                    match diagnostic::decode_file(&path) {
                        Ok(text) => self.import(&text),
                        Err(e) => self.status = e.into(),
                    }
                }
            }
            "find" => self.typing = true,
            "clear" => {
                self.query.clear();
                self.group = 0;
                self.filter = None;
                self.refresh()
            }
            "filter" => self.filter_next(),
            "quick-routes" => rules::quick_open(self),
            "toggle-tun" => self.toggle_tun(cx),
            "sysproxy" => self.popup = "sysproxy",
            "policy" | "rules" => {
                rules::open(self);
                self.page = "rules"
            }
            "toggle" => self.toggle(),
            "layout" => {
                self.layout = (self.layout + 1) % 3;
                if self.layout == 2 {
                    self.tab = 3
                }
                self.page = "nodes";
                self.tab = if self.layout == 2 { 3 } else { 0 };
                self.autosave();
            }
            "messages" => self.tab = 0,
            "proxies" => self.tab = 1,
            "connections" => self.tab = 2,
            "tabprofiles" => self.tab = 3,
            "copylog" => {
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(self.history.join("\n")))
            }
            "clearlog" => {
                self.history.clear();
                self.status = "日誌已清空".into()
            }
            "group-add" => {
                self.sources();
                self.page = "feeds";
                self.service_action("subadd", cx);
                self.status = "新增訂閱分組".into();
            }
            "groups" => {
                self.sources();
                self.popup = "groups";
            }
            "engine" => {
                if tun() {
                    self.status = "使用 TUN 時核心由啟動設定指定".into();
                    cx.notify();
                    return;
                }
                self.engine = if matches!(self.engine, Engine::Xray) {
                    Engine::Sing
                } else {
                    Engine::Xray
                };
                self.autosave();
            }
            "reload" | "activate" => {
                if act == "reload" && self.active.is_some() {
                    self.selected = self.active
                }
                let mode = self.proxy_action();
                if self.selected.is_some() && self.restore_proxy() {
                    self.session.take();
                    self.active = None;
                    self.toggle();
                    if self.session.is_some()
                        && let Some(action) = mode
                    {
                        self.service_action(action, cx)
                    }
                }
            }
            "moveto" => self.open_move_group(&ids),
            "genall" | "genregion" => picker::generate(self, act == "genregion"),
            "chain" => group::open(self, 0, None),
            "urltest" => group::open(self, 1, None),
            "selector" => group::open(self, 2, None),
            "edit" if i.is_some_and(|n| matches!(self.rows[n].kind, 101 | 102)) => {
                group::open(self, 0, i)
            }
            "custom" | "outbound" => {
                self.editing = None;
                self.custom = Some(custom::Custom::new(None, act == "outbound"))
            }
            "edit" if i.is_some_and(|n| matches!(self.rows[n].kind, 2 | 13)) => {
                self.editing = i;
                let p = &self.rows[i.unwrap()];
                self.custom = Some(custom::Custom::new(Some(p), p.kind == 13))
            }
            "new" | "edit" => {
                self.editing = if act == "edit" { i } else { None };
                self.editor = Some(editor::Editor::new(self.editing.map(|n| &self.rows[n])))
            }
            "duplicate" => {
                let mut p = self.rows[i.unwrap()].clone();
                p.group = 0;
                p.group_name.clear();
                p.name.push_str(" 副本");
                self.append(vec![p]);
            }
            "all" => {
                self.marked = self.visible.iter().copied().collect();
                self.selected = self.visible.first().copied()
            }
            "insecure" if self.session.is_none() => {
                self.marked = self
                    .visible
                    .iter()
                    .copied()
                    .filter(|i| {
                        let p = &self.rows[*i];
                        diagnostic::insecure(p, self.options.preferred(p.kind, self.engine))
                    })
                    .collect();
                self.selected = self.marked.first().copied();
                self.status = format!("找到 {} 個可見的未加密公網節點", self.marked.len());
                if self.selected.is_some() {
                    self.popup = "confirm"
                }
            }
            "delete" => self.popup = "confirm",
            "remove" => {
                let count = ids.len();
                for n in ids.into_iter().rev() {
                    self.rows.remove(n);
                }
                self.selected = None;
                self.reset_metrics();
                self.refresh();
                self.status = format!("已從清單移除 {count} 筆，來源檔未變動")
            }
            "dedup" => {
                let mut set = std::collections::HashSet::new();
                let old = self.rows.len();
                if !self.options.keep_older() {
                    self.rows.reverse()
                }
                self.rows.retain(|p| {
                    let mut r = p.clone();
                    r.name.clear();
                    p.advanced
                        || !matches!(r.kind, 1 | 3 | 4 | 5 | 6 | 7 | 8 | 10 | 11)
                        || set.insert(serde_json::to_vec(&r).unwrap())
                });
                if !self.options.keep_older() {
                    self.rows.reverse()
                }
                self.selected = None;
                self.reset_metrics();
                self.refresh();
                self.status = format!("已合併 {} 個相同節點", old - self.rows.len())
            }
            "sort" | "by-name" | "by-host" | "by-port" | "by-kind" | "by-tls" | "by-net"
            | "by-group" | "top" | "up" | "down" | "bottom" => {
                let sorting = act == "sort" || act.starts_with("by-");
                let desc = self.sorted == Some((act, false));
                let order = if act.starts_with("by-") {
                    column_order(&self.rows, &self.visible, act, desc)
                } else {
                    visible_order(&self.visible, act, self.selected, &self.latency, desc)
                };
                if self.test.is_some() || self.batch.is_some() {
                    self.status = "請等測試結束或按 Esc 停止，再調整順序".into();
                } else if let Some(order) = order {
                    let dest = apply_order(&mut self.rows, &self.visible, &order);
                    remap_metrics(&mut self.latency, &dest);
                    remap_metrics(&mut self.results, &dest);
                    self.selected = self.selected.map(|i| dest[i]);
                    self.active = self.active.map(|i| dest[i]);
                    self.marked = self.marked.iter().map(|&i| dest[i]).collect();
                    self.refresh();
                    self.sorted = sorting.then_some((act, desc));
                    if sorting {
                        self.status = if desc {
                            "可見節點已降序排列"
                        } else {
                            "可見節點已升序排列"
                        }
                        .into();
                    }
                    if let Some(ix) = self
                        .selected
                        .and_then(|i| self.visible.binary_search(&i).ok())
                    {
                        self.scroll.scroll_to_item(ix, gpui::ScrollStrategy::Center)
                    }
                }
            }
            "exportfile" | "export" => match self.node_config(i.unwrap()) {
                Ok(mut cfg) => {
                    if let Err(err) = self
                        .apply_profile_options(i.unwrap(), &mut cfg)
                        .and_then(|_| self.engine.validate(&cfg))
                    {
                        self.status = err.into();
                        cx.notify();
                        return;
                    }
                    if let Some(map) = cfg.as_object_mut() {
                        map.remove("__region_assets");
                    }
                    if act == "exportfile" {
                        if let Some(path) = rfd::FileDialog::new()
                            .set_title("儲存含明文憑證的設定")
                            .set_file_name("config.json")
                            .save_file()
                        {
                            self.status = match std::fs::OpenOptions::new()
                                .create_new(true)
                                .write(true)
                                .open(path)
                            {
                                Ok(file) if serde_json::to_writer_pretty(&file, &cfg).is_ok() => {
                                    "已儲存核心設定，請保護檔案".into()
                                }
                                _ => "無法寫入或同名檔案已存在".into(),
                            }
                        }
                        cx.notify();
                        return;
                    }
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(cfg.to_string()));
                    self.status = "已複製核心設定，內含憑證".into()
                }
                Err(e) => self.status = e.into(),
            },
            "inner" => match ids
                .iter()
                .map(|n| crate::protocols::inner_uri(&self.rows[*n]))
                .collect::<Result<Vec<_>, _>>()
            {
                Ok(list) => {
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(list.join("\n")));
                    self.status = format!("已複製 {} 個內部連結，內容含憑證", list.len())
                }
                Err(e) => self.status = e.into(),
            },
            "qr" => match crate::protocols::share(&self.rows[i.unwrap()]) {
                Ok(text) if qrcode::QrCode::new(&text).is_ok() => {
                    self.qr = text;
                    self.popup = "qr";
                }
                Ok(_) => self.status = "分享內容過長".into(),
                Err(e) => self.status = e.into(),
            },
            "copy" | "base64" => {
                match share_lines(ids.iter().map(|i| crate::protocols::share(&self.rows[*i]))) {
                    Ok((mut text, count)) => {
                        if act == "base64" {
                            text = base64::engine::general_purpose::STANDARD.encode(text)
                        }
                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
                        self.status = format!("已複製 {count} 個節點，含憑證");
                        if count < ids.len() {
                            self.status.push_str(&format!(
                                "，略過 {} 個無法分享的節點",
                                ids.len() - count
                            ));
                        }
                    }
                    Err(e) => self.status = e.into(),
                }
            }
            "tcp" | "real" | "speed" | "mixed" | "udp" | "ipinfo" | "fast"
                if probe_targets(act, &self.visible, &ids).is_empty() =>
            {
                self.status = "請先選取節點".into();
            }
            "tcp" => {
                self.test = None;
                self.batch = Some(batch::Batch::start(&self.rows, &ids));
                self.status = "TCP 測試中".into()
            }
            "real" | "speed" | "mixed" | "udp" | "ipinfo" | "fast" => {
                self.batch = None;
                let list = probe_targets(act, &self.visible, &ids);
                self.results.clear();
                self.test = Some(diagnostic::background(
                    list.iter().map(|&n| (n, self.rows[n].clone())).collect(),
                    self.engine,
                    act,
                ));
                self.status = "經代理測試中 · Esc 停止".into()
            }
            "cancel" => {
                self.batch = None;
                self.test = None;
                self.status = "測試已取消".into()
            }
            "more" => self.popup = "more",
            "copyqr" => {
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(std::mem::take(
                    &mut self.qr,
                )));
                self.status = "已複製含憑證的分享內容".into()
            }
            "failed" => {
                self.marked = self
                    .visible
                    .iter()
                    .copied()
                    .filter(|i| {
                        self.latency.get(i) == Some(&None)
                            || self.results.get(i).is_some_and(|v| v == "失敗")
                    })
                    .collect();
                self.selected = self.marked.first().copied();
                self.status = format!(
                    "已選 {} 筆失敗節點，按 Delete 可確認移除",
                    self.marked.len()
                )
            }
            "folder" => {
                if let Ok(exe) = std::env::current_exe()
                    && let Some(dir) = exe.parent()
                {
                    cx.open_url(url::Url::from_directory_path(dir).unwrap().as_str())
                }
            }
            "proxycmd" => {
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(proxy_command(
                    self.options.port(),
                    self.policy()["http_port"]
                        .as_u64()
                        .and_then(|v| u16::try_from(v).ok())
                        .filter(|p| *p != 0)
                        .unwrap_or(self.options.port()),
                )));
                self.status = "已複製 CMD 與 PowerShell 代理設定".into()
            }
            "close" => self.qr.clear(),
            _ => self.service_action(act, cx),
        }
        cx.notify()
    }
}
#[test]
fn original_keys() {
    assert_eq!(lookup("d", true), Some("edit"));
    assert_eq!(lookup("d", false), Some("down"));
    assert_eq!(lookup("s", true), Some("scan"));
    assert_eq!(lookup("f", true), Some("qr"));
    assert_eq!(KEYS.len(), 19);
}

// WPF moves the focused profile within ProfileItems. The global vector can
// contain unrelated subscriptions or rows hidden by a filter in between.
fn visible_order(
    visible: &[usize],
    action: &str,
    selected: Option<usize>,
    latency: &HashMap<usize, Option<u64>>,
    descending: bool,
) -> Option<Vec<usize>> {
    if visible.len() < 2 {
        return None;
    }
    let mut order = visible.to_vec();
    if action == "sort" {
        order.sort_by_key(
            |i| match latency.get(i).copied().flatten().filter(|ms| *ms > 0) {
                Some(ms) => (false, if descending { u64::MAX - ms } else { ms }),
                None => (true, 0),
            },
        );
    } else {
        let from = visible.binary_search(&selected?).ok()?;
        let last = visible.len() - 1;
        let to = match action {
            "top" => 0,
            "up" => from.saturating_sub(1),
            "down" => (from + 1).min(last),
            "bottom" => last,
            _ => return None,
        };
        if to == from {
            return None;
        }
        let id = order.remove(from);
        order.insert(to, id);
    }
    Some(order)
}

// old index -> new index. Hidden rows map to themselves. Apply the permutation
// with swaps so moving nodes never duplicates credentials or resets diagnostics.
fn apply_order<T>(rows: &mut [T], visible: &[usize], order: &[usize]) -> Vec<usize> {
    let mut dest = (0..rows.len()).collect::<Vec<_>>();
    for (&from, &to) in order.iter().zip(visible) {
        dest[from] = to
    }
    let mut remaining = dest.clone();
    for &i in visible {
        while remaining[i] != i {
            let j = remaining[i];
            rows.swap(i, j);
            remaining.swap(i, j);
        }
    }
    dest
}
fn remap_metrics<T>(values: &mut HashMap<usize, T>, dest: &[usize]) {
    *values = values
        .drain()
        .filter_map(|(i, value)| dest.get(i).map(|&j| (j, value)))
        .collect()
}

#[test]
fn move_shortcuts_keep_hidden_rows_and_metrics() {
    let visible = [1, 3, 4, 7];
    for (key, expected) in [
        ("t", [0, 4, 2, 1, 3, 5, 6, 7]),
        ("u", [0, 1, 2, 4, 3, 5, 6, 7]),
        ("d", [0, 1, 2, 3, 7, 5, 6, 4]),
        ("b", [0, 1, 2, 3, 7, 5, 6, 4]),
    ] {
        let mut rows = [0, 1, 2, 3, 4, 5, 6, 7];
        let mut latency = HashMap::from([(4, Some(45)), (2, Some(22))]);
        let order = visible_order(
            &visible,
            lookup(key, false).unwrap(),
            Some(4),
            &latency,
            false,
        )
        .unwrap();
        let dest = apply_order(&mut rows, &visible, &order);
        remap_metrics(&mut latency, &dest);
        assert_eq!(rows, expected);
        for (id, new) in dest.iter().enumerate() {
            assert_eq!(rows[*new], id)
        }
        assert_eq!(latency[&dest[4]], Some(45));
        assert_eq!(latency[&2], Some(22));
    }
    let latency = HashMap::new();
    assert!(visible_order(&visible, "up", Some(1), &latency, false).is_none());
    assert!(visible_order(&visible, "down", Some(7), &latency, false).is_none());
    assert!(visible_order(&visible, "top", Some(2), &latency, false).is_none());
}

#[test]
fn filtered_sort_keeps_failed_tests_last_and_ties_stable() {
    let latency = HashMap::from([
        (0, Some(1)),
        (1, Some(51)),
        (2, None),
        (3, Some(10)),
        (5, Some(0)),
        (6, Some(10)),
    ]);
    let visible = [1, 2, 3, 5, 6, 7];
    assert_eq!(
        visible_order(&visible, "sort", None, &latency, false).unwrap(),
        [3, 6, 1, 2, 5, 7]
    );
    assert_eq!(
        visible_order(&visible, "sort", None, &latency, true).unwrap(),
        [1, 3, 6, 2, 5, 7]
    );
}

fn column_order(
    rows: &[Profile],
    visible: &[usize],
    action: &str,
    desc: bool,
) -> Option<Vec<usize>> {
    if visible.len() < 2 {
        return None;
    }
    let mut order = visible.to_vec();
    order.sort_by(|a, b| {
        let (x, y) = (&rows[*a], &rows[*b]);
        let result = match action {
            "by-name" => x.name.cmp(&y.name),
            "by-port" => x.port.cmp(&y.port),
            "by-host" => x.host.cmp(&y.host),
            "by-kind" => x.kind.cmp(&y.kind),
            "by-net" => x.network.cmp(&y.network),
            "by-tls" => x.security.cmp(&y.security),
            "by-group" => x.group_name.cmp(&y.group_name).then(x.group.cmp(&y.group)),
            _ => std::cmp::Ordering::Equal,
        };
        if desc { result.reverse() } else { result }
    });
    Some(order)
}
#[test]
fn column_sort_is_numeric_stable_and_filtered() {
    let mut rows = vec![Profile::demo(5); 4];
    for (i, r) in rows.iter_mut().enumerate() {
        r.port = [443, 12, 80, 443][i];
        r.name = format!("row{i}");
    }
    assert_eq!(
        column_order(&rows, &[0, 2, 3], "by-port", false).unwrap(),
        [2, 0, 3]
    );
    assert_eq!(
        column_order(&rows, &[0, 2, 3], "by-port", true).unwrap(),
        [0, 3, 2]
    );
    assert_eq!(
        column_order(&rows, &[0, 2, 3], "by-name", true).unwrap(),
        [3, 2, 0]
    );
}

#[test]
fn shortcut_test_scope_matches_profiles_viewmodel() {
    let visible = [2, 5, 6];
    for key in ["o", "r", "t"] {
        let act = lookup(key, true).unwrap();
        assert!(probe_targets(act, &visible, &[]).is_empty());
        assert_eq!(probe_targets(act, &visible, &[2, 6]), [2, 6]);
    }
    for act in [lookup("e", true).unwrap(), "fast"] {
        assert_eq!(probe_targets(act, &visible, &[2]), visible);
        assert_eq!(probe_targets(act, &visible, &[]), visible);
    }
}
#[test]
fn shortcut_copy_skips_unsupported_preserving_order() {
    let (text, count) = share_lines([
        Ok("first".into()),
        Err("unsupported"),
        Ok(String::new()),
        Ok("last".into()),
    ])
    .unwrap();
    assert_eq!(text, "first\r\nlast\r\n");
    assert_eq!(count, 2);
    assert_eq!(share_lines([Err("unsupported")]), Err("unsupported"));
}
#[test]
fn filter_submission_matches_profiles_view() {
    assert!(!refresh_filter("a", "a"));
    assert!(refresh_filter("enter", "a"));
    assert!(refresh_filter("backspace", ""));
}

#[test]
fn main_window_import_focus() {
    assert_eq!(main_import("v", true, false), None);
    assert_eq!(main_import("v", false, false), Some("paste"));
    assert_eq!(main_import("s", true, false), Some("scan"));
    assert_eq!(main_import("s", false, true), None);
    assert!(clipboard_payload(None).is_none());
    assert!(clipboard_payload(Some("  ".into())).is_none());
    assert_eq!(
        clipboard_payload(Some("payload".into())).as_deref(),
        Some("payload")
    );
}
#[test]
fn edit_notice_only_defers_changes_to_a_running_profile() {
    assert_eq!(lookup("d", true), Some("edit"));
    assert!(
        active_edit(true, Some(3), Some(3))
            .unwrap()
            .contains("下次啟動")
    );
    assert_eq!(active_edit(true, Some(3), Some(2)), None);
    assert_eq!(active_edit(false, Some(3), Some(3)), None);
    assert_eq!(active_edit(true, None, None), None);
}
