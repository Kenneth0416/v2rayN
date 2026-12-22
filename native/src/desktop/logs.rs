use super::*;
use std::{
    collections::BTreeSet,
    io::{Read, Seek, SeekFrom},
    time::Instant,
};

const PRESETS: [&str; 4] = ["proxy", "direct", "block", ""];

#[derive(serde::Serialize, serde::Deserialize, Debug, PartialEq)]
struct Preferences {
    query: String,
    paused: bool,
}
fn settings_path() -> Option<std::path::PathBuf> {
    if matches!(
        std::env::args().nth(1).as_deref(),
        Some("--demo" | "--ui-smoke")
    ) {
        return None;
    }
    options::log_path(Engine::Xray).map(|path| path.with_file_name("messages.json"))
}
impl Preferences {
    fn load(path: &std::path::Path) -> Option<Self> {
        let mut data = vec![];
        std::fs::File::open(path)
            .ok()?
            .take(4097)
            .read_to_end(&mut data)
            .ok()?;
        if data.len() > 4096 {
            return None;
        }
        let prefs: Self = serde_json::from_slice(&data).ok()?;
        (prefs.query.chars().count() <= 256 && matcher(&prefs.query).is_ok()).then_some(prefs)
    }
    fn save(&self, path: &std::path::Path) -> std::io::Result<()> {
        if self.query.chars().count() > 256 || matcher(&self.query).is_err() {
            return Err(std::io::Error::other("無效的日誌篩選條件"));
        }
        let dir = path
            .parent()
            .ok_or_else(|| std::io::Error::other("無效路徑"))?;
        std::fs::create_dir_all(dir)?;
        let temp = tempfile::NamedTempFile::new_in(dir)?;
        serde_json::to_writer(temp.as_file(), self)?;
        temp.as_file().sync_all()?;
        temp.persist(path)?;
        Ok(())
    }
}
pub(super) fn stage_import(
    json: &serde_json::Value,
    dir: &std::path::Path,
) -> Result<(), &'static str> {
    let Some(ui) = json
        .get("MsgUIItem")
        .or_else(|| json.get("msgUIItem"))
        .or_else(|| json.get("msgUiItem"))
    else {
        return Ok(());
    };
    let query = ui
        .get("MainMsgFilter")
        .or_else(|| ui.get("mainMsgFilter"))
        .and_then(|v| v.as_str())
        .unwrap_or_default();
    let paused = !ui
        .get("AutoRefresh")
        .or_else(|| ui.get("autoRefresh"))
        .and_then(|v| v.as_bool())
        .unwrap_or(true);
    let query = if query.chars().count() <= 256 && matcher(query).is_ok() {
        query.to_owned()
    } else {
        String::new()
    };
    Preferences { query, paused }
        .save(&dir.join("messages.json"))
        .map_err(|_| "無法儲存日誌偏好")
}

fn matcher(query: &str) -> Result<regex::Regex, regex::Error> {
    regex::RegexBuilder::new(query)
        .case_insensitive(true)
        .size_limit(256 * 1024)
        .build()
}

#[derive(Default)]
pub(super) struct Logs {
    source: usize,
    paused: bool,
    detached: bool,
    editing: bool,
    loaded: bool,
    menu: bool,
    focused: bool,
    presets: bool,
    committed: String,
    query: String,
    caret: usize,
    replace_query: bool,
    drag_start: Option<(usize, usize)>,
    text_anchor: Option<(usize, usize)>,
    range: Option<((usize, usize), (usize, usize))>,
    rows: Vec<String>,
    visible: Vec<usize>,
    invalid: bool,
    selected: BTreeSet<usize>,
    anchor: Option<usize>,
    last: Option<Instant>,
    offsets: [u64; 3],
    scroll: gpui::ScrollHandle,
}
impl Logs {
    fn load_once(&mut self) {
        if !self.loaded {
            self.loaded = true;
            if let Some(prefs) = settings_path().and_then(|path| Preferences::load(&path)) {
                self.query = prefs.query;
                self.committed = self.query.clone();
                self.paused = prefs.paused;
                self.refresh();
            }
        }
    }
    fn save(&self) -> bool {
        settings_path().is_none_or(|path| {
            Preferences {
                query: self.committed.clone(),
                paused: self.paused,
            }
            .save(&path)
            .is_ok()
        })
    }
    fn commit(&mut self) -> bool {
        if self.invalid {
            return false;
        }
        self.committed = self.query.clone();
        self.editing = false;
        self.save()
    }
    fn query_replace(&mut self, s: &str) {
        if self.replace_query {
            self.query.clear();
            self.caret = 0;
            self.replace_query = false;
        }
        let accepted: String = s
            .chars()
            .filter(|c| !c.is_control())
            .take(256usize.saturating_sub(self.query.chars().count()))
            .collect();
        self.query.insert_str(self.caret, &accepted);
        self.caret += accepted.len();
    }
    fn begin_drag(&mut self, i: usize, offset: usize, ctrl: bool, shift: bool) {
        self.select(i, ctrl, shift);
        if !ctrl && !shift {
            let line = &self.rows[self.visible[i]];
            self.text_anchor = Some((i, line.floor_char_boundary(offset.min(line.len()))));
            self.drag_start = self.text_anchor;
        }
    }
    fn extend_drag(&mut self, i: usize, offset: usize) {
        let Some(start) = self.drag_start else {
            return;
        };
        let line = &self.rows[self.visible[i]];
        let end = (i, line.floor_char_boundary(offset.min(line.len())));
        if start == end && self.range.is_none() {
            return;
        }
        self.select_text(start, end);
    }
    fn select_text(&mut self, start: (usize, usize), end: (usize, usize)) {
        let lo = start.min(end);
        let hi = start.max(end);
        self.range = Some((lo, hi));
        self.selected = (lo.0..=hi.0).collect();
    }
    fn extend_selection(&mut self, key: &str) -> bool {
        let Some(start) = self.text_anchor else {
            return false;
        };
        let (i, at) = match self.range {
            Some((lo, hi)) if lo == start => hi,
            Some((lo, _)) => lo,
            None => start,
        };
        let line = &self.rows[self.visible[i]];
        let end = match key {
            "home" => (i, 0),
            "end" => (i, line.len()),
            "left" if at > 0 => (i, line.floor_char_boundary(at - 1)),
            "right" if at < line.len() => (i, line.ceil_char_boundary(at + 1)),
            "left" if i > 0 => (i - 1, self.rows[self.visible[i - 1]].len()),
            "right" if i + 1 < self.visible.len() => (i + 1, 0),
            "left" | "right" => (i, at),
            _ => return false,
        };
        self.select_text(start, end);
        self.scroll.scroll_to_item(end.0);
        true
    }
    fn row_range(&self, index: usize) -> Option<std::ops::Range<usize>> {
        let ((first, start), (last, end)) = self.range?;
        if !(first..=last).contains(&index) {
            return None;
        }
        let text = &self.rows[*self.visible.get(index)?];
        let safe = |at: usize| text.floor_char_boundary(at.min(text.len()));
        let a = if index == first { safe(start) } else { 0 };
        let b = if index == last { safe(end) } else { text.len() };
        Some(a..b)
    }
    fn refresh(&mut self) {
        self.text_anchor = None;
        self.drag_start = None;
        self.range = None;
        self.selected.clear();
        self.anchor = None;
        let matcher = matcher(&self.query);
        self.invalid = matcher.is_err();
        self.visible = self
            .rows
            .iter()
            .enumerate()
            .filter_map(|(i, s)| matcher.as_ref().is_ok_and(|r| r.is_match(s)).then_some(i))
            .collect();
        if !self.detached {
            self.scroll.scroll_to_bottom()
        }
    }
    fn context_row(&mut self, i: usize) {
        if !self.selected.contains(&i) && i < self.visible.len() {
            self.select(i, false, false);
        }
        self.focused = true;
        self.menu = true;
        self.presets = false;
    }
    fn blur(&mut self) {
        self.drag_start = None;
        self.menu = false;
        self.presets = false;
        self.focused = false;
    }
    fn focus_active(&self, page: &str, tab: u8, typing: bool) -> bool {
        page == "logs" || (page == "nodes" && tab == 0 && self.focused && !typing)
    }
    fn select(&mut self, i: usize, ctrl: bool, shift: bool) {
        self.text_anchor = None;
        self.range = None;
        self.drag_start = None;
        if !ctrl {
            self.selected.clear()
        }
        if shift && let Some(a) = self.anchor {
            self.selected.extend(a.min(i)..=a.max(i));
        } else {
            self.anchor = Some(i);
            if !self.selected.insert(i) {
                self.selected.remove(&i);
            }
        }
    }
    fn text(&self, all: bool) -> String {
        self.visible
            .iter()
            .enumerate()
            .filter(|(i, _)| all || self.selected.contains(i))
            .map(|(i, k)| {
                let row = self.rows[*k].as_str();
                if !all && let Some(span) = self.row_range(i) {
                    &row[span]
                } else {
                    row
                }
            })
            .collect::<Vec<_>>()
            .join("\n")
    }
    fn path(&self) -> Option<std::path::PathBuf> {
        options::log_path(if self.source == 1 {
            Engine::Xray
        } else {
            Engine::Sing
        })
    }
}
fn tail(path: &std::path::Path, offset: &mut u64) -> std::io::Result<Vec<String>> {
    let mut f = std::fs::File::open(path)?;
    let len = f.metadata()?.len();
    if len < *offset {
        *offset = 0;
    }
    let start = len.saturating_sub(96 * 1024).max(*offset);
    f.seek(SeekFrom::Start(start))?;
    let mut bytes = vec![];
    f.take(96 * 1024).read_to_end(&mut bytes)?;
    let text = String::from_utf8_lossy(&bytes);
    let mut lines = text.lines();
    if start > *offset {
        lines.next();
    }
    let mut lines = lines
        .rev()
        .take(500)
        .map(|s| s.chars().filter(|c| !c.is_control()).take(2048).collect())
        .collect::<Vec<_>>();
    lines.reverse();
    Ok(lines)
}
pub(super) fn poll(p: &mut Panel) -> bool {
    let l = &mut p.logs;
    if !(p.page == "logs" || p.page == "nodes" && p.tab == 0)
        || p.editor.is_some()
        || !p.popup.is_empty()
    {
        return false;
    }
    let was_loaded = l.loaded;
    l.load_once();
    if l.paused {
        return !was_loaded;
    }
    let next = if l.source == 0 {
        if l.rows == p.history {
            return false;
        }
        p.history.clone()
    } else {
        if l.last.is_some_and(|t| t.elapsed() < Duration::from_secs(1)) {
            return false;
        }
        l.last = Some(Instant::now());
        l.path()
            .and_then(|path| tail(&path, &mut l.offsets[l.source]).ok())
            .unwrap_or_default()
    };
    if next == l.rows {
        return false;
    }
    // New lines at the end must not discard a pending multi-line selection.
    let same_prefix = next.starts_with(&l.rows);
    let selection = std::mem::take(&mut l.selected);
    let anchor = l.anchor;
    let range = l.range;
    let drag = l.drag_start;
    let text_anchor = l.text_anchor;
    l.rows = next;
    l.refresh();
    if same_prefix {
        l.selected = selection;
        l.anchor = anchor;
        l.range = range;
        l.drag_start = drag;
        l.text_anchor = text_anchor;
    }
    true
}
fn action(p: &mut Panel, id: &str, cx: &mut Context<Panel>) {
    let l = &mut p.logs;
    l.load_once();
    l.focused = true;
    p.typing = false;
    l.menu = false;
    let presets = l.presets;
    l.presets = false;
    if l.editing && id != "logs-filter" {
        l.editing = false;
        l.query = l.committed.clone();
        l.refresh()
    }
    match id {
        "logs-source" => {
            l.source = (l.source + 1) % 3;
            l.rows.clear();
            l.last = None;
            l.refresh();
            poll(p);
        }
        "logs-copy" | "logs-copy-all" => {
            let text = l.text(id == "logs-copy-all");
            if !text.is_empty() {
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(text))
            }
        }
        "logs-all" => {
            l.text_anchor = None;
            l.range = None;
            l.drag_start = None;
            l.selected = (0..l.visible.len()).collect()
        }
        "logs-clear" => {
            if l.source == 0 {
                p.history.clear();
                p.status = "日誌已清空".into()
            } else {
                l.offsets[l.source] = l
                    .path()
                    .and_then(|path| std::fs::metadata(path).ok())
                    .map(|m| m.len())
                    .unwrap_or(0);
            }
            l.rows.clear();
            l.refresh()
        }
        "logs-follow" => {
            l.detached = !l.detached;
            if !l.detached {
                l.scroll.scroll_to_bottom()
            }
        }
        "logs-pause" => {
            l.paused = !l.paused;
            if !l.save() {
                p.status = "無法儲存日誌偏好".into()
            }
            l.last = None;
            poll(p);
        }
        "logs-filter" => {
            p.typing = false;
            l.editing = true;
            l.caret = l.query.len();
            l.replace_query = !l.query.is_empty();
        }
        "logs-preset" => l.presets = !presets,
        "logs-proxy" | "logs-direct" | "logs-block" | "logs-reset" => {
            let choice = match id {
                "logs-proxy" => 0,
                "logs-direct" => 1,
                "logs-block" => 2,
                _ => 3,
            };
            l.query = PRESETS[choice].into();
            l.refresh();
            if !l.commit() {
                p.status = "無法儲存日誌偏好".into()
            }
        }
        _ => {}
    }
    cx.notify();
}
pub(super) fn key(p: &mut Panel, ev: &gpui::KeyDownEvent, cx: &mut Context<Panel>) -> bool {
    if p.editor.is_none()
        && p.popup.is_empty()
        && (p.page == "logs" || p.page == "nodes" && p.tab == 0)
        && (p.logs.menu || p.logs.presets)
        && ev.keystroke.key == "escape"
    {
        p.logs.menu = false;
        p.logs.presets = false;
        cx.notify();
        return true;
    }
    if p.editor.is_some() || !p.popup.is_empty() || !p.logs.focus_active(p.page, p.tab, p.typing) {
        return false;
    }
    let k = &ev.keystroke;
    let l = &mut p.logs;
    if l.editing {
        match k.key.as_str() {
            "escape" => {
                l.query = l.committed.clone();
                l.editing = false;
            }
            "enter" => {
                if !l.commit() {
                    p.status = if l.invalid {
                        "正規表示式無效，按 Esc 還原"
                    } else {
                        "無法儲存日誌偏好"
                    }
                    .into()
                }
            }
            "a" if k.modifiers.control => l.replace_query = true,
            "c" if k.modifiers.control && l.replace_query => {
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(l.query.clone()))
            }
            "left" | "right" | "home" | "end" => {
                l.caret = match k.key.as_str() {
                    "home" => 0,
                    "end" => l.query.len(),
                    "left" => l.query.floor_char_boundary(l.caret.saturating_sub(1)),
                    _ => l.query.ceil_char_boundary((l.caret + 1).min(l.query.len())),
                };
                l.replace_query = false;
            }
            "backspace" | "delete" if l.replace_query => l.query_replace(""),
            "backspace" if l.caret > 0 => {
                let prev = l.query.floor_char_boundary(l.caret - 1);
                l.query.replace_range(prev..l.caret, "");
                l.caret = prev;
            }
            "delete" if l.caret < l.query.len() => {
                l.query.remove(l.caret);
            }
            "v" if k.modifiers.control => {
                if let Some(text) = cx.read_from_clipboard().and_then(|v| v.text()) {
                    l.query_replace(text.trim());
                }
            }
            "space" if !k.modifiers.control => l.query_replace(" "),
            _ if !k.modifiers.control && !k.modifiers.alt => {
                if let Some(c) = k
                    .key_char
                    .as_deref()
                    .or_else(|| (k.key.chars().count() == 1).then_some(k.key.as_str()))
                {
                    l.query_replace(c)
                }
            }
            _ => {}
        }
        l.refresh();
        cx.notify();
        return true;
    }
    if k.modifiers.shift && !k.modifiers.control && !k.modifiers.alt && l.extend_selection(&k.key) {
        cx.notify();
        return true;
    }
    if k.key == "escape" && p.page == "nodes" {
        p.logs.blur();
        cx.notify();
        return true;
    }
    // While the embedded log owns keyboard focus, never forward profile commands.
    let embedded = p.page == "nodes";
    if !k.modifiers.control || k.modifiers.alt || k.modifiers.shift {
        return embedded && k.key != "f5";
    }
    match k.key.as_str() {
        "a" => action(p, "logs-all", cx),
        "c" => action(p, "logs-copy", cx),
        "f" => action(p, "logs-filter", cx),
        _ => return embedded,
    }
    true
}
pub(super) fn render(p: &Panel, cx: &Context<Panel>) -> gpui::Div {
    let l = &p.logs;
    let full = p.page == "logs";
    let compact = !full && p.layout == 1;
    let button = |id: &'static str, title: String, active: bool| {
        div()
            .id(id)
            .cursor_pointer()
            .rounded_md()
            .px_2()
            .py_1()
            .text_xs()
            .truncate()
            .bg(rgb(if active { 0x1464ea } else { 0xeaf1fb }))
            .text_color(rgb(if active { 0xffffff } else { 0x153c72 }))
            .hover(|e| e.opacity(0.8))
            .child(title)
            .on_click(cx.listener(move |p, _, _, cx| action(p, id.trim_end_matches("-menu"), cx)))
    };
    let bar = div()
        .flex()
        .items_center()
        .flex_wrap()
        .gap_1()
        .px_2()
        .py_1()
        .child(button(
            "logs-source",
            ["應用", "Xray", "sing-box"][l.source].into(),
            l.source != 0,
        ))
        .when(full || l.editing, |v| {
            v.child(
                button(
                    "logs-filter",
                    if l.editing {
                        if l.replace_query {
                            format!("[{}]", l.query)
                        } else {
                            format!("{}│{}", &l.query[..l.caret], &l.query[l.caret..])
                        }
                    } else if l.query.is_empty() {
                        "正規表示式  Ctrl+F".into()
                    } else {
                        l.query.clone()
                    },
                    l.editing,
                )
                .max_w(px(240.)),
            )
        })
        .child(
            button(
                "logs-preset",
                if full {
                    "預設 ▾".into()
                } else if l.query.is_empty() {
                    "篩選 ▾".into()
                } else {
                    l.query.clone()
                },
                !l.query.is_empty(),
            )
            .max_w(px(110.)),
        )
        .child(button(
            "logs-pause",
            if l.paused { "繼續" } else { "暫停" }.into(),
            l.paused,
        ))
        .child(button("logs-follow", "跟隨".into(), !l.detached))
        .when(!compact, |v| {
            v.child(button("logs-all", "全選".into(), false))
        })
        .when(!l.selected.is_empty(), |v| {
            v.child(button("logs-copy", "複製".into(), true))
        })
        .child(button("logs-copy-all", "複製所有".into(), false))
        .child(button("logs-clear", "清除所有".into(), false));
    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .min_w_0()
        .on_mouse_down_out(cx.listener(|p, _, _, cx| {
            if p.logs.focused || p.logs.presets || p.logs.menu {
                p.logs.blur();
                cx.notify();
            }
        }))
        .child(bar)
        .when(l.menu, |v| {
            v.child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_1()
                    .px_2()
                    .child(button("logs-all-menu", "全選  Ctrl+A".into(), false))
                    .child(button("logs-copy-menu", "複製  Ctrl+C".into(), false))
                    .child(button("logs-copy-all-menu", "複製所有".into(), false))
                    .child(button("logs-clear-menu", "清除所有".into(), false))
                    .child(button("logs-dismiss", "關閉".into(), false)),
            )
        })
        .when(l.presets, |v| {
            v.child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_1()
                    .px_2()
                    .children(
                        ["logs-proxy", "logs-direct", "logs-block", "logs-reset"]
                            .into_iter()
                            .zip(PRESETS)
                            .map(|(id, q)| {
                                button(
                                    id,
                                    if q.is_empty() { "不限" } else { q }.into(),
                                    q == l.query,
                                )
                            }),
                    )
                    .when(!full, |v| {
                        v.child(button("logs-filter", "自訂…".into(), false))
                    }),
            )
        })
        .child(
            div()
                .id("logs-body")
                .on_mouse_up(
                    gpui::MouseButton::Left,
                    cx.listener(|s, _, _, _| s.logs.drag_start = None),
                )
                .on_mouse_up_out(
                    gpui::MouseButton::Left,
                    cx.listener(|s, _, _, _| s.logs.drag_start = None),
                )
                .on_mouse_down(
                    gpui::MouseButton::Right,
                    cx.listener(|p, _, _, cx| {
                        p.logs.focused = true;
                        p.typing = false;
                        p.logs.menu = true;
                        p.logs.presets = false;
                        cx.notify()
                    }),
                )
                .overflow_y_scroll()
                .track_scroll(&l.scroll)
                .min_h_0()
                .flex_1()
                .px_2()
                .text_xs()
                .when(l.visible.is_empty(), |v| {
                    v.child(if l.invalid {
                        "正規表示式無效"
                    } else if l.source > 0 {
                        "無符合的日誌，請確認已啟用核心日誌"
                    } else {
                        "沒有符合的記錄"
                    })
                })
                .children(l.visible.iter().enumerate().map(|(i, k)| {
                    let span = l.row_range(i);
                    let highlight = span.clone().filter(|r| !r.is_empty()).map(|r| {
                        (
                            r,
                            gpui::HighlightStyle {
                                background_color: Some(rgb(0xb6d8ff).into()),
                                color: Some(rgb(0x172943).into()),
                                ..Default::default()
                            },
                        )
                    });
                    let text = gpui::StyledText::new(l.rows[*k].clone()).with_highlights(highlight);
                    let press = text.layout().clone();
                    let moving = press.clone();
                    div()
                        .id(("log-row", i))
                        .cursor_text()
                        .py_1()
                        .px_2()
                        .rounded_sm()
                        .bg(rgb(if span.is_none() && l.selected.contains(&i) {
                            0xdceafe
                        } else {
                            0xffffff
                        }))
                        .text_color(rgb(0x172943))
                        .child(text)
                        .on_mouse_down(
                            gpui::MouseButton::Right,
                            cx.listener(move |p, _, _, cx| {
                                p.logs.context_row(i);
                                p.typing = false;
                                cx.notify()
                            }),
                        )
                        .on_mouse_down(
                            gpui::MouseButton::Left,
                            cx.listener(move |p, ev: &gpui::MouseDownEvent, _, cx| {
                                p.logs.focused = true;
                                p.typing = false;
                                p.logs.menu = false;
                                p.logs.presets = false;
                                if p.logs.editing {
                                    p.logs.editing = false;
                                    if !p.logs.commit() {
                                        p.logs.query = p.logs.committed.clone();
                                        p.logs.refresh();
                                        cx.notify();
                                        return;
                                    }
                                }
                                let at = press
                                    .index_for_position(ev.position)
                                    .unwrap_or_else(|at| at);
                                p.logs
                                    .begin_drag(i, at, ev.modifiers.control, ev.modifiers.shift);
                                cx.notify()
                            }),
                        )
                        .on_mouse_move(cx.listener(move |p, ev: &gpui::MouseMoveEvent, _, cx| {
                            if ev.dragging() && p.logs.drag_start.is_some() {
                                let at = moving
                                    .index_for_position(ev.position)
                                    .unwrap_or_else(|at| at);
                                p.logs.extend_drag(i, at);
                                cx.notify()
                            }
                        }))
                })),
        )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn context_selection_preserves_click_inside_range() {
        let mut l = Logs {
            rows: vec!["a".into(), "b".into(), "c".into()],
            ..Default::default()
        };
        l.refresh();
        l.select(0, false, false);
        l.select(1, false, true);
        l.context_row(1);
        assert_eq!(l.text(false), "a\nb");
        l.context_row(2);
        assert_eq!(l.text(false), "c");
        assert!(l.menu);
        l.blur();
        assert!(!l.menu);
    }
    #[test]
    fn monitor_shortcuts_require_log_focus() {
        let mut l = Logs::default();
        assert!(!l.focus_active("nodes", 0, false));
        l.context_row(0);
        assert!(l.focus_active("nodes", 0, false));
        assert!(!l.focus_active("nodes", 0, true));
        assert!(!l.focus_active("nodes", 1, false));
        l.blur();
        assert!(!l.focus_active("nodes", 0, false));
        assert!(l.focus_active("logs", 0, false));
    }
    #[test]
    fn selection_and_filter() {
        let mut l = Logs {
            rows: vec![
                "direct".into(),
                "PROXY".into(),
                "block".into(),
                "proxy 2".into(),
            ],
            query: "^proxy".into(),
            ..Default::default()
        };
        l.refresh();
        assert_eq!(l.text(true), "PROXY\nproxy 2");
        l.select(0, false, false);
        l.select(1, false, true);
        assert_eq!(l.text(false), l.text(true));
        l.select(0, true, false);
        assert_eq!(l.text(false), "proxy 2");
        l.query = "[".into();
        l.refresh();
        assert!(l.invalid && l.text(true).is_empty());
    }
    #[test]
    fn preferences_roundtrip_and_invalid_rejection() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("nested/messages.json");
        let prefs = Preferences {
            query: "^proxy".into(),
            paused: true,
        };
        prefs.save(&file).unwrap();
        assert_eq!(Preferences::load(&file), Some(prefs));
        for query in ["[".into(), "a".repeat(257)] {
            assert!(
                Preferences {
                    query,
                    paused: false
                }
                .save(&file)
                .is_err()
            );
        }
        assert!(Preferences::load(&file).unwrap().paused);
        std::fs::write(&file, vec![b' '; 4097]).unwrap();
        assert!(Preferences::load(&file).is_none());
    }
    #[test]
    fn tail_clear_and_rotation() {
        let d = tempfile::tempdir().unwrap();
        let file = d.path().join("test.log");
        std::fs::write(&file, "old\nnew\n").unwrap();
        let mut offset = 4;
        assert_eq!(tail(&file, &mut offset).unwrap(), ["new"]);
        std::fs::write(&file, "x\n").unwrap();
        assert_eq!(tail(&file, &mut offset).unwrap(), ["x"]);
        assert_eq!(offset, 0);
    }
}

#[cfg(test)]
mod text_tests {
    use super::*;
    #[test]
    fn keyboard_selection_reverses_and_skips_filtered_lines() {
        let mut l = Logs {
            rows: vec!["台北".into(), "hidden".into(), "東京".into()],
            query: "台|東".into(),
            ..Default::default()
        };
        l.refresh();
        l.begin_drag(0, 3, false, false);
        l.drag_start = None;
        assert!(l.extend_selection("left"));
        assert_eq!(l.text(false), "台");
        l.extend_selection("right");
        assert_eq!(l.text(false), "");
        l.extend_selection("end");
        l.extend_selection("right");
        l.extend_selection("right");
        assert_eq!(l.text(false), "北\n東");
        l.extend_selection("home");
        assert_eq!(l.text(false), "北\n");
        l.extend_selection("left");
        assert_eq!(l.text(false), "北");
        l.refresh();
        assert!(!l.extend_selection("right"));
    }
    #[test]
    fn selection_across_filtered_rows() {
        let mut l = Logs {
            rows: vec!["台北proxy".into(), "hidden".into(), "direct 東京".into()],
            query: "proxy|direct".into(),
            ..Default::default()
        };
        l.refresh();
        l.begin_drag(1, 6, false, false);
        l.extend_drag(0, 6);
        assert_eq!(l.text(false), "proxy\ndirect");
        assert_eq!(l.text(true), "台北proxy\ndirect 東京");
        l.context_row(1);
        assert_eq!(l.text(false), "proxy\ndirect");
        l.begin_drag(0, 1, false, false);
        l.extend_drag(0, 6);
        assert_eq!(l.text(false), "台北");
        l.refresh();
        assert_eq!(l.text(false), "");
    }
    #[test]
    fn import_filter_and_change_query() {
        let dir = tempfile::tempdir().unwrap();
        stage_import(
            &serde_json::json!({"msgUIItem":{"autoRefresh":false,"mainMsgFilter":"proxy"}}),
            dir.path(),
        )
        .unwrap();
        let pref = Preferences::load(&dir.path().join("messages.json")).unwrap();
        assert!(pref.paused);
        let mut l = Logs {
            query: pref.query,
            caret: 3,
            ..Default::default()
        };
        l.query_replace("台");
        assert_eq!(l.query, "pro台xy");
        l.replace_query = true;
        l.query_replace("block");
        assert_eq!(l.query, "block");
    }
}
