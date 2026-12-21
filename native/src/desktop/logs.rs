use super::*;
use std::{
    collections::BTreeSet,
    io::{Read, Seek, SeekFrom},
    time::Instant,
};

const PRESETS: [&str; 4] = ["", "proxy", "direct", "block"];
#[derive(Default)]
pub(super) struct Logs {
    source: usize,
    paused: bool,
    detached: bool,
    editing: bool,
    query: String,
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
    fn refresh(&mut self) {
        self.selected.clear();
        self.anchor = None;
        let matcher = regex::RegexBuilder::new(&self.query)
            .case_insensitive(true)
            .size_limit(256 * 1024)
            .build();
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
    fn select(&mut self, i: usize, ctrl: bool, shift: bool) {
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
            .map(|(_, k)| self.rows[*k].as_str())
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
        .take(300)
        .map(|s| s.chars().filter(|c| !c.is_control()).take(2048).collect())
        .collect::<Vec<_>>();
    lines.reverse();
    Ok(lines)
}
pub(super) fn poll(p: &mut Panel) -> bool {
    let l = &mut p.logs;
    if l.paused || !(p.page == "logs" || p.page == "nodes" && p.tab == 0) {
        return false;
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
    l.rows = next;
    l.refresh();
    true
}
fn action(p: &mut Panel, id: &str, cx: &mut Context<Panel>) {
    let l = &mut p.logs;
    l.editing = false;
    match id {
        "logs-source" => {
            l.source = (l.source + 1) % 3;
            l.rows.clear();
            l.paused = false;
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
        "logs-all" => l.selected = (0..l.visible.len()).collect(),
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
            l.last = None;
            poll(p);
        }
        "logs-filter" => l.editing = true,
        "logs-preset" => {
            let i = PRESETS
                .iter()
                .position(|s| *s == l.query)
                .map(|n| (n + 1) % PRESETS.len())
                .unwrap_or(0);
            l.query = PRESETS[i].into();
            l.refresh()
        }
        _ => {}
    }
    cx.notify();
}
pub(super) fn key(p: &mut Panel, ev: &gpui::KeyDownEvent, cx: &mut Context<Panel>) -> bool {
    if p.editor.is_some() || !p.popup.is_empty() || p.page != "logs" {
        return false;
    }
    let k = &ev.keystroke;
    let l = &mut p.logs;
    if l.editing {
        match k.key.as_str() {
            "escape" | "enter" => l.editing = false,
            "backspace" => {
                l.query.pop();
            }
            "delete" => l.query.clear(),
            "v" if k.modifiers.control => {
                if let Some(text) = cx.read_from_clipboard().and_then(|v| v.text()) {
                    l.query.extend(
                        text.trim()
                            .chars()
                            .take(256usize.saturating_sub(l.query.chars().count())),
                    )
                }
            }
            _ if !k.modifiers.control && !k.modifiers.alt && l.query.chars().count() < 256 => {
                if let Some(c) = k
                    .key_char
                    .as_deref()
                    .or_else(|| (k.key.chars().count() == 1).then_some(k.key.as_str()))
                {
                    l.query.push_str(c)
                }
            }
            _ => {}
        }
        l.refresh();
        cx.notify();
        return true;
    }
    if !k.modifiers.control {
        return false;
    }
    match k.key.as_str() {
        "a" => action(p, "logs-all", cx),
        "c" => action(p, "logs-copy", cx),
        "f" => action(p, "logs-filter", cx),
        _ => return false,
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
            .on_click(cx.listener(move |p, _, _, cx| action(p, id, cx)))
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
        .when(full, |v| {
            v.child(
                button(
                    "logs-filter",
                    if l.editing {
                        format!("{}│", l.query)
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
        .when(!compact, |v| {
            v.child(
                button(
                    "logs-preset",
                    if full {
                        "切換預設".into()
                    } else if l.query.is_empty() {
                        "篩選".into()
                    } else {
                        l.query.clone()
                    },
                    !l.query.is_empty(),
                )
                .max_w(px(110.)),
            )
        })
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
        .child(button("logs-copy-all", "全複製".into(), false))
        .child(button("logs-clear", "清空".into(), false));
    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .min_w_0()
        .child(bar)
        .child(
            div()
                .id("logs-body")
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
                    div()
                        .id(("log-row", i))
                        .cursor_pointer()
                        .py_1()
                        .px_2()
                        .rounded_sm()
                        .bg(rgb(if l.selected.contains(&i) {
                            0xdceafe
                        } else {
                            0xffffff
                        }))
                        .child(l.rows[*k].clone())
                        .on_click(cx.listener(move |p, ev: &gpui::ClickEvent, _, cx| {
                            p.logs.editing = false;
                            p.logs
                                .select(i, ev.modifiers().control, ev.modifiers().shift);
                            cx.notify()
                        }))
                })),
        )
}
#[cfg(test)]
mod tests {
    use super::*;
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
