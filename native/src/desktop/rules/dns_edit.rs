use super::*;

#[derive(Default)]
pub(super) struct Draft {
    value: String,
    cursor: usize,
    all: bool,
    field: &'static str,
}
impl Draft {
    pub(super) fn start(value: String, field: &'static str) -> Self {
        Self {
            value,
            field,
            ..Default::default()
        }
    }
    fn replace(&mut self, text: &str) -> Result<()> {
        let cap = if self.field == "edit-json" {
            262144
        } else {
            65536
        };
        let previous = if self.all { 0 } else { self.value.len() };
        if text.len() > cap - previous.min(cap) || previous > cap {
            return Err("內容超出大小限制");
        }
        if self.all {
            self.value.clear();
            self.cursor = 0;
            self.all = false;
        }
        self.value.insert_str(self.cursor, text);
        self.cursor += text.len();
        Ok(())
    }
    fn navigate(&mut self, k: &str) -> bool {
        let before = &self.value[..self.cursor];
        let after = &self.value[self.cursor..];
        let prev = before.char_indices().next_back().map_or(0, |(i, _)| i);
        let next = self.cursor + after.chars().next().map_or(0, char::len_utf8);
        match k {
            "left" => self.cursor = prev,
            "right" => self.cursor = next,
            "home" => self.cursor = before.rfind('\n').map_or(0, |i| i + 1),
            "end" => self.cursor += after.find('\n').unwrap_or(after.len()),
            "backspace" | "delete" if self.all => {
                self.value.clear();
                self.cursor = 0;
            }
            "backspace" => {
                self.value.replace_range(prev..self.cursor, "");
                self.cursor = prev;
            }
            "delete" => self.value.replace_range(self.cursor..next, ""),
            _ => return false,
        }
        self.all = false;
        true
    }
    pub(super) fn render(&self, view: Div, cx: &Context<Panel>) -> Div {
        let mut preview = self.value.clone();
        if !self.all {
            preview.insert(self.cursor, '│');
        }
        view.child(match self.field {
            "edit-json" => "編輯相容 DNS JSON",
            "domain" => "編輯網域 · 每行一筆",
            "ip" => "編輯 IP / CIDR · 每行一筆",
            "process" => "編輯程序名稱 · 每行一筆",
            _ => "編輯 Hosts",
        })
        .child("Enter 換行，Home / End 移至行首或行尾，Ctrl+A 全選，Ctrl+Enter 確認，Esc 取消")
        .child(
            div()
                .id("dns-edit")
                .flex_1()
                .p_2()
                .bg(rgb(if self.all { 0xddecff } else { 0xf5f8fd }))
                .overflow_y_scroll()
                .child(preview),
        )
        .child(
            div()
                .flex()
                .gap_2()
                .child(button(cx, "accept-dns", "確認", true))
                .child(button(cx, "cancel-dns", "取消", false)),
        )
    }
}

pub(super) fn accept(s: &mut Rules) -> Result<()> {
    let d = s.dns_edit.as_ref().ok_or("請先編輯欄位")?;
    match d.field {
        "edit-json" => s.compat.replace_text(&d.value)?,
        "edit-hosts" => s.hosts = d.value.clone(),
        field => s.editing.as_mut().ok_or("請先編輯規則")?[field] = json!(d.value),
    }
    s.dns_edit = None;
    Ok(())
}

pub(super) fn key(p: &mut Panel, ev: &KeyDownEvent, cx: &mut Context<Panel>) {
    let k = &ev.keystroke;
    let name = k.key.as_str();
    let Some(d) = p.rules.dns_edit.as_mut() else {
        return;
    };
    if name == "escape" {
        dispatch(p, "cancel-dns", cx);
        return;
    }
    if name == "enter" && k.modifiers.control {
        dispatch(p, "accept-dns", cx);
        return;
    }
    let mut text = None;
    if k.modifiers.control {
        match name {
            "a" => d.all = true,
            "c" | "x" if d.all => {
                cx.write_to_clipboard(ClipboardItem::new_string(d.value.clone()));
                if name == "x" {
                    d.navigate("delete");
                }
            }
            "v" => {
                text = cx
                    .read_from_clipboard()
                    .and_then(|c| c.text())
                    .map(|s| s.replace("\r\n", "\n"))
            }
            _ => return,
        }
    } else if !k.modifiers.alt && !d.navigate(name) {
        text = match name {
            "enter" => Some("\n".into()),
            "tab" => Some("  ".into()),
            _ => k.key_char.as_ref().map(|s| s.to_string()),
        };
    }
    if let Some(text) = text
        && let Err(e) = d.replace(&text)
    {
        p.status = e.into();
    }
    cx.notify();
}

#[test]
fn multiline_edit_preserves_unicode_and_rejects_oversize() {
    let mut d = Draft::start("測試\n地址".into(), "edit-hosts");
    d.navigate("end");
    d.navigate("backspace");
    d.replace("量").unwrap();
    assert_eq!(d.value, "測量\n地址");
    d.navigate("right");
    d.navigate("delete");
    assert_eq!(d.value, "測量\n址");
    d.all = true;
    assert!(d.replace(&"x".repeat(65537)).is_err());
    assert_eq!(d.value, "測量\n址");
    d.replace("example.invalid 127.0.0.1").unwrap();
    assert_eq!(d.value, "example.invalid 127.0.0.1");
}
