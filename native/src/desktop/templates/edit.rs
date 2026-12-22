use super::*;
#[derive(Default, Clone)]
pub(super) struct Edit {
    index: usize,
    pos: usize,
    all: bool,
}
impl Edit {
    pub(super) fn active(&self, i: usize) -> bool {
        self.index == i
    }
    pub(super) fn selected(&self, i: usize) -> bool {
        self.active(i) && self.all
    }
    pub(super) fn focus(&mut self, i: usize, n: usize) {
        self.index = i;
        self.pos = n;
        self.all = false;
    }
    fn caret(&self, text: &str) -> usize {
        text.floor_char_boundary(self.pos.min(text.len()))
    }
    pub(super) fn preview(&self, i: usize, text: &str) -> String {
        let mut value = text.to_string();
        if self.active(i) && !self.all {
            value.insert(self.caret(text), '│');
        }
        value
    }
    fn field<'a>(&self, t: &'a mut Template) -> &'a mut String {
        if self.index == 2 {
            &mut t.via
        } else {
            &mut t.data[self.index]
        }
    }
    fn insert(&mut self, t: &mut Template, text: &str) -> Result<()> {
        let field = self.field(t);
        let limit = if self.index == 2 { 256 } else { 2_000_000 };
        if (if self.all { 0 } else { field.len() }) + text.len() > limit
            || (self.index == 2 && text.chars().any(char::is_control))
        {
            return Err("欄位過長或上游標籤含換行");
        }
        if self.all {
            field.clear();
            self.all = false;
        }
        let pos = self.caret(field);
        field.insert_str(pos, text);
        self.pos = pos + text.len();
        Ok(())
    }
    fn move_key(&mut self, t: &mut Template, k: &str) -> bool {
        let field = self.field(t);
        let pos = self.caret(field);
        let (before, after) = field.split_at(pos);
        let prev = before.char_indices().next_back().map_or(0, |(n, _)| n);
        let next = pos + after.chars().next().map_or(0, char::len_utf8);
        self.pos = match k {
            "left" => prev,
            "right" => next,
            "home" => before.rfind('\n').map_or(0, |i| i + 1),
            "end" => pos + after.find('\n').unwrap_or(after.len()),
            "backspace" | "delete" if self.all => {
                field.clear();
                0
            }
            "backspace" => {
                field.replace_range(prev..pos, "");
                prev
            }
            "delete" => {
                field.replace_range(pos..next, "");
                pos
            }
            _ => return false,
        };
        self.all = false;
        true
    }
    pub(super) fn command(
        &mut self,
        t: &mut Template,
        k: &str,
        cx: &mut Context<Panel>,
    ) -> Result<()> {
        match k {
            "貼上" | "v" => {
                let text = cx
                    .read_from_clipboard()
                    .and_then(|c| c.text())
                    .ok_or("剪貼簿沒有文字")?;
                if k == "貼上" {
                    self.all = true;
                }
                self.insert(t, &text.replace("\r\n", "\n"))?;
            }
            "複製" | "c" | "x" => {
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(self.field(t).clone()));
                if k == "x" && self.all {
                    self.insert(t, "")?;
                }
            }
            "清除" => {
                self.all = true;
                self.insert(t, "")?;
            }
            "a" => self.all = true,
            _ => {}
        }
        Ok(())
    }
}
pub(in crate::desktop) fn key(p: &mut Panel, ev: &gpui::KeyDownEvent, cx: &mut Context<Panel>) {
    let k = &ev.keystroke;
    let name = k.key.as_str();
    let t = &mut p.templates;
    let draft = &mut t.draft[t.core];
    let result = match name {
        "escape" => act(p, "取消", cx),
        "s" if k.modifiers.control => act(p, "確認信任並儲存", cx),
        "tab" if k.modifiers.control => {
            t.core ^= 1;
            t.editor = Default::default();
            Ok(())
        }
        _ if k.modifiers.control => t.editor.command(draft, name, cx),
        _ if k.modifiers.alt => return,
        _ if t.editor.move_key(draft, name) => Ok(()),
        "enter" if t.editor.index == 2 => {
            t.editor.focus(0, 0);
            Ok(())
        }
        "enter" => t.editor.insert(draft, "\n"),
        "tab" => t.editor.insert(draft, "  "),
        _ => {
            if let Some(text) = k.key_char.as_deref().filter(|v| !v.is_empty()) {
                t.editor.insert(draft, text)
            } else {
                return;
            }
        }
    };
    if let Err(e) = result {
        p.status = e.into();
    }
}
#[test]
fn variants_edit_separately() {
    let mut d = Template::default();
    let mut e = Edit::default();
    e.insert(&mut d, "一般").unwrap();
    e.move_key(&mut d, "left");
    e.insert(&mut d, "X").unwrap();
    assert_eq!(d.data[0], "一X般");
    e.focus(1, 0);
    e.insert(&mut d, "{}").unwrap();
    e.focus(2, 0);
    assert!(e.insert(&mut d, "bad\ntag").is_err());
    assert_eq!(d.data[1], "{}");
    assert!(d.via.is_empty());
}
