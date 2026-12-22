use super::*;

pub(super) struct Input {
    field: &'static str,
    label: &'static str,
    private: bool,
    text: Vec<char>,
    start: usize,
    end: usize,
    undo: Vec<Vec<char>>,
}
pub(super) fn begin(t: &mut Tools, act: &str) -> bool {
    let Some(p) = &t.draft else { return false };
    let (field, label, private, text) = match act {
        "suburl" => ("suburl", "訂閱網址", true, t.draft_url.clone()),
        "subconvert" => ("subconvert", "轉換服務", true, p.converter.clone()),
        "subport" => ("subport", "前置 SOCKS 埠", false, p.pre_port.to_string()),
        "subprev" => ("subprev", "前置名稱", false, p.prev.clone()),
        "subnext" => ("subnext", "後置名稱", false, p.next.clone()),
        "subtitle" => ("subtitle", "名稱", false, p.title.clone()),
        "submemo" => ("submemo", "備註", false, p.memo.clone()),
        "subfilter" => ("subfilter", "節點名稱正則", false, p.filter.clone()),
        "submore" => ("submore", "附加網址", true, p.more.clone()),
        "subua" => ("subua", "User-Agent", false, p.ua.clone()),
        "subheaders" => (
            "subheaders",
            "請求標頭（JSON 或每行一項）",
            true,
            p.headers.clone(),
        ),
        "subminutes" => (
            "subminutes",
            "更新間隔（分鐘）",
            false,
            p.minutes.to_string(),
        ),
        "suborder" => ("suborder", "排序", false, p.order.to_string()),
        _ => return false,
    };
    let text: Vec<_> = text.chars().collect();
    t.feed_input = Some(Input {
        field,
        label,
        private,
        end: text.len(),
        start: 0,
        text,
        undo: vec![],
    });
    true
}

pub(super) fn commit(t: &mut Tools) -> Result<(), &'static str> {
    let (Some(i), Some(p)) = (&t.feed_input, &mut t.draft) else {
        return Ok(());
    };
    let value = i.text.iter().collect::<String>();
    let v = value.trim();
    let number = if v.is_empty() { "0" } else { v };
    match i.field {
        "suburl" => {
            if !v.is_empty() && !valid(v) {
                return Err("請輸入有效的 HTTPS 訂閱網址");
            }
            t.draft_url = v.into()
        }
        "subconvert" => {
            if !v.is_empty() && !valid(v) {
                return Err("請輸入有效的 HTTPS 轉換服務");
            }
            p.converter = v.into()
        }
        "subport" => p.pre_port = number.parse().map_err(|_| "請輸入埠號，0 代表停用")?,
        "subprev" => p.prev = v.into(),
        "subnext" => p.next = v.into(),
        "subtitle" => p.title = v.into(),
        "submemo" => p.memo = v.into(),
        "subfilter" => p.filter = v.into(),
        "submore" => p.more = v.into(),
        "subua" => p.ua = v.into(),
        "subheaders" => p.headers = v.into(),
        "subminutes" => p.minutes = number.parse().map_err(|_| "間隔請輸入非負整數")?,
        "suborder" => p.order = number.parse().map_err(|_| "順序請輸入整數")?,
        _ => return Err("未知欄位"),
    }
    t.feed_input = None;
    Ok(())
}

impl Input {
    fn span(&self) -> std::ops::Range<usize> {
        self.start.min(self.end)..self.start.max(self.end)
    }
    fn replace(&mut self, text: &str) -> Result<(), &'static str> {
        let r = self.span();
        let inserted = text.chars().count();
        if inserted + self.text.len() - r.len() > 16384 {
            return Err("欄位超過 16384 字元，未修改");
        }
        if self.undo.len() >= 16 {
            self.undo.remove(0);
        }
        self.undo.push(self.text.clone());
        self.start = r.start + inserted;
        self.end = self.start;
        self.text.splice(r, text.chars());
        Ok(())
    }
    fn display(&self) -> String {
        let r = self.span();
        let mut out = String::new();
        let offset = self.end.saturating_sub(45);
        let stop = (offset + 65).min(self.text.len());
        if offset > 0 {
            out.push('…')
        }
        for n in offset..=stop {
            if n == r.start {
                out.push(if r.is_empty() { '│' } else { '[' });
            }
            if !r.is_empty() && n == r.end {
                out.push(']');
            }
            if n < stop {
                out.push(if self.private {
                    '•'
                } else if self.text[n].is_control() {
                    '↵'
                } else {
                    self.text[n]
                })
            }
        }
        if stop < self.text.len() {
            out.push('…')
        }
        out
    }
    pub(super) fn render(&self) -> gpui::Div {
        div()
            .flex_none()
            .flex()
            .flex_col()
            .p_2()
            .gap_1()
            .bg(rgb(0xeaf2ff))
            .text_color(rgb(0x182640))
            .child(format!("{}　{}", self.label, self.display()))
            .child(div().text_xs().child(
                "Ctrl+A 全選　Ctrl+V 貼上　Ctrl+Z 復原　Shift+Enter 換行　Enter 套用　Esc 放棄欄位",
            ))
    }
    fn edit(&mut self, k: &gpui::Keystroke, cx: &mut Context<Panel>) -> Result<(), &'static str> {
        let ctrl = k.modifiers.control;
        let shift = k.modifiers.shift;
        let key = k.key.as_str();
        match key {
            "a" if ctrl => {
                self.start = 0;
                self.end = self.text.len();
            }
            "z" if ctrl => {
                if let Some(old) = self.undo.pop() {
                    self.text = old;
                    self.end = self.text.len();
                    self.start = self.end;
                }
            }
            "c" | "x" if ctrl && !self.private && !self.span().is_empty() => {
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(
                    self.text[self.span()].iter().collect::<String>(),
                ));
                if key == "x" {
                    self.replace("")?;
                }
            }
            "v" if ctrl => {
                if let Some(text) = cx.read_from_clipboard().and_then(|c| c.text()) {
                    self.replace(&text)?;
                }
            }
            "left" | "right" | "home" | "end" => {
                self.end = match key {
                    "home" => 0,
                    "end" => self.text.len(),
                    "left" if !shift && !self.span().is_empty() => self.span().start,
                    "right" if !shift && !self.span().is_empty() => self.span().end,
                    "left" => self.end.saturating_sub(1),
                    _ => (self.end + 1).min(self.text.len()),
                };
                if !shift {
                    self.start = self.end
                }
            }
            "backspace" | "delete" => {
                if self.start == self.end {
                    self.start = if key == "delete" {
                        (self.end + 1).min(self.text.len())
                    } else {
                        self.end.saturating_sub(1)
                    };
                }
                self.replace("")?;
            }
            "enter" if shift && matches!(self.field, "subheaders" | "submore" | "submemo") => {
                self.replace("\n")?
            }
            "space" if !ctrl => self.replace(" ")?,
            _ if !ctrl && !k.modifiers.alt => {
                if let Some(text) = k
                    .key_char
                    .as_deref()
                    .or_else(|| (key.chars().count() == 1).then_some(key))
                    && !text.chars().any(char::is_control)
                {
                    self.replace(text)?
                }
            }
            _ => {}
        }
        Ok(())
    }
}
impl Panel {
    pub(in crate::desktop) fn feed_key(
        &mut self,
        ev: &gpui::KeyDownEvent,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.page != "feeds"
            || self.editor.is_some()
            || !self.popup.is_empty()
            || self.tools.draft.is_none()
        {
            return false;
        }
        let k = &ev.keystroke;
        let key = k.key.as_str();
        if self.tools.pick_previous.is_some() {
            if key == "escape" {
                self.tools.pick_previous = None;
                cx.notify();
            }
            return true;
        }
        if self.tools.feed_input.is_none() {
            match key {
                "escape" => feeds::action(self, "subcancel", cx),
                "enter" => feeds::action(self, "subsave", cx),
                _ => return false,
            }
        } else if key == "escape" {
            self.tools.feed_input = None;
        } else if key == "enter" && !k.modifiers.shift {
            if let Err(e) = commit(&mut self.tools) {
                self.status = e.into();
            }
        } else if let Some(i) = &mut self.tools.feed_input
            && let Err(e) = i.edit(k, cx)
        {
            self.status = e.into();
        }
        cx.notify();
        true
    }
}

#[test]
fn private_input_and_invalid_commit() {
    let mut t = Tools {
        draft: Some(Default::default()),
        ..Default::default()
    };
    assert!(begin(&mut t, "suburl"));
    let i = t.feed_input.as_mut().unwrap();
    i.replace("https://example.invalid/secret").unwrap();
    assert!(!i.display().contains("secret"));
    commit(&mut t).unwrap();
    assert!(begin(&mut t, "subport"));
    t.feed_input.as_mut().unwrap().replace("99999").unwrap();
    assert!(commit(&mut t).is_err());
    assert!(t.feed_input.is_some());
    assert_eq!(t.draft.unwrap().pre_port, 0);
}
#[test]
fn unicode_edit() {
    let mut t = Tools {
        draft: Some(Default::default()),
        ..Default::default()
    };
    assert!(begin(&mut t, "subtitle"));
    let i = t.feed_input.as_mut().unwrap();
    i.replace("台北😀").unwrap();
    i.start = 2;
    i.end = 1;
    i.replace("中").unwrap();
    assert!(i.replace(&"a".repeat(16385)).is_err());
    commit(&mut t).unwrap();
    assert_eq!(t.draft.unwrap().title, "台中😀");
}
