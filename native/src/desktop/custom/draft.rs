use super::*;
use std::collections::VecDeque;
// Keep the complete editable text, including the source path, together so
// an undo cannot leave a snapshot associated with a different file.
struct Snapshot {
    name: String,
    path: String,
    port: String,
    body: String,
    focus: Field,
    cursor: usize,
    selected: bool,
}
impl Snapshot {
    fn bytes(&self) -> usize {
        self.name.len() + self.path.len() + self.port.len() + self.body.len()
    }
}
#[derive(Default)]
pub(super) struct History {
    past: VecDeque<Snapshot>,
    future: VecDeque<Snapshot>,
}
fn push(queue: &mut VecDeque<Snapshot>, entry: Snapshot) {
    queue.push_back(entry);
    while queue.len() > 48 || queue.iter().map(Snapshot::bytes).sum::<usize>() > 4 * LIMIT {
        queue.pop_front();
    }
}
impl Custom {
    fn snapshot(&self) -> Snapshot {
        Snapshot {
            name: self.source.name.clone(),
            path: self.path.clone(),
            port: self.port.clone(),
            body: self.body.clone(),
            focus: self.focus,
            cursor: self.cursor,
            selected: self.selected,
        }
    }
    pub(super) fn remember(&mut self) {
        self.syntax = None;
        let current = self.snapshot();
        self.history.future.clear();
        push(&mut self.history.past, current);
    }
    pub(super) fn undo(&mut self, redo: bool) {
        let h = &mut self.history;
        let entry = if redo {
            h.future.pop_back()
        } else {
            h.past.pop_back()
        };
        let Some(entry) = entry else { return };
        let current = self.snapshot();
        push(
            if redo {
                &mut self.history.past
            } else {
                &mut self.history.future
            },
            current,
        );
        self.source.name = entry.name;
        self.path = entry.path;
        self.body = entry.body;
        self.port = entry.port;
        self.focus = entry.focus;
        self.cursor = entry.cursor;
        self.selected = entry.selected;
        self.warning = None;
        self.syntax = None;
        self.trusted = false;
    }
    pub(super) fn inspect(&mut self) {
        self.syntax = Some(match serde_json::from_str::<Value>(&self.body) {
            Ok(Value::Object(_)) => "JSON 物件語法正確，尚未交給核心檢查".into(),
            Ok(_) => "請提供單一 JSON 物件".into(),
            Err(e) => format!("JSON 語法錯誤 · 第 {} 行，第 {} 欄", e.line(), e.column()),
        });
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn browse_is_transactional() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("節點.json");
        std::fs::write(&path, "{}").unwrap();
        let mut ed = Custom::new(None, false);
        ed.load_from(path.to_string_lossy().into_owned()).unwrap();
        assert_eq!(ed.source.name, "節點");
        ed.trusted = true;
        assert!(ed.load_from("bad".into()).is_err());
        assert_eq!(ed.body, "{}");
        assert!(!ed.trusted);
        ed.edit("", "新文字");
        ed.undo(false);
        assert_eq!(ed.body, "{}");
        ed.undo(false);
        assert!(ed.source.name.is_empty() && ed.path.is_empty());
        ed.undo(true);
        assert_eq!(ed.body, "{}");
        assert!(!ed.trusted);
        assert_eq!(std::fs::read_to_string(path).unwrap(), "{}");
    }
    #[test]
    fn inspection_and_history_are_not_consent() {
        let mut ed = Custom::new(None, true);
        ed.focus(Body);
        ed.edit("", "{");
        ed.inspect();
        assert!(ed.syntax.as_ref().unwrap().contains("錯誤"));
        ed.edit("", "}");
        ed.inspect();
        assert!(!ed.trusted);
        assert!(ed.profile(1234).is_err());
        ed.trusted = true;
        assert_eq!(ed.profile(1234).err(), Some("請填寫節點名稱"));
        for _ in 0..60 {
            ed.edit("", " ");
        }
        assert_eq!(ed.history.past.len(), 48);
        ed.undo(false);
        ed.edit("", "a");
        assert!(ed.history.future.is_empty());
    }
}
