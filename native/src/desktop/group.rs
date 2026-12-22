use super::view::btn;
use super::*;
#[derive(Default)]
pub(super) struct Group {
    pub(super) rows: Vec<Profile>,
    edit: Option<usize>,
    chosen: std::collections::BTreeSet<usize>,
    name: String,
    mode: usize,
    xray: bool,
    source: usize,
    typing: bool,
}
const MODES: [&str; 8] = [
    "chain",
    "urltest",
    "selector",
    "leastPing",
    "fallback",
    "random",
    "roundRobin",
    "leastLoad",
];
const LABELS: [&str; 8] = [
    "代理鏈 · 第一個為入口",
    "自動測速 · 每五分鐘",
    "手動選擇 · 預設首項",
    "最低延遲 · 每三分鐘",
    "故障切換 · 每五分鐘",
    "隨機",
    "輪詢",
    "最低負載 · 每五分鐘",
];
impl Group {
    fn toggle_core(&mut self) {
        self.xray = !self.xray;
        if self.mode != 0 {
            self.mode = if self.xray { 3 } else { 1 }
        }
    }
    fn cycle_mode(&mut self) {
        self.mode = match (self.xray, self.mode) {
            (true, 0) => 3,
            (true, 7) | (false, 2) => 0,
            (_, n) => n + 1,
        }
    }
    fn build(&self, all: &[Profile]) -> Result<Profile, &'static str> {
        let kind = if self.mode == 0 { 102 } else { 101 };
        let mut p = if self.source == 0 {
            crate::groups::create(&self.name, kind, MODES[self.mode], &self.rows)?
        } else {
            let mut p = Profile::demo(kind);
            p.host.clear();
            p.port = 0;
            p.network = MODES[self.mode].into();
            p.name = self.name.trim().to_string();
            let manual = self
                .rows
                .iter()
                .filter(|r| r.group != self.source)
                .collect::<Vec<_>>();
            p.extra = serde_json::json!({"source":self.source,"manual":manual});
            crate::groups::resolve(&p, all)?
        };
        if let Some(index) = self.edit
            && let Some(old) = all.get(index)
        {
            p.group = old.group;
            p.group_name = old.group_name.clone();
            p.manual = old.manual;
        }
        p.extra["engine"] = serde_json::json!(if self.xray { "Xray" } else { "sing-box" });
        Ok(p)
    }
}
fn eligible(p: &Profile) -> bool {
    p.kind < 100 && p.kind != 2 && !p.advanced && p.extra["endpoint"] != true
}

pub(super) fn open(s: &mut Panel, mode: usize, edit: Option<usize>) {
    let mut g = Group {
        mode,
        xray: mode == 0 && matches!(s.engine, Engine::Xray),
        name: ["代理鏈", "自動測速群組", "手動選擇群組"][mode].to_string(),
        edit,
        ..Default::default()
    };
    if let Some(i) = edit {
        let p = &s.rows[i];
        let Ok(rows) = crate::groups::members(p) else {
            s.status = "此原版群組尚未匯入成員".into();
            return;
        };
        g.source = p.extra["source"].as_u64().unwrap_or_default() as usize;
        g.rows = if g.source == 0 {
            rows
        } else {
            serde_json::from_value(p.extra["manual"].clone()).unwrap_or_default()
        };
        g.xray = p.extra["engine"] == "Xray"
            || (p.extra["engine"].is_null() && p.kind == 102 && matches!(s.engine, Engine::Xray));
        g.name = p.name.clone();
        g.mode = MODES.iter().position(|m| *m == p.network).unwrap_or(0)
    } else {
        g.rows = s
            .visible
            .iter()
            .filter(|i| s.marked.contains(i) || s.selected == Some(**i))
            .map(|i| s.rows[*i].clone())
            .filter(eligible)
            .collect()
    }
    s.builder = g;
    s.page = "builder"
}
fn run(s: &mut Panel, a: &str) {
    let g = &mut s.builder;
    g.typing = false;
    match a {
        "挑選成員" => picker::open(s, false),
        "名稱" => g.typing = true,
        "模式" => g.cycle_mode(),
        "核心" => g.toggle_core(),
        "訂閱來源" => {
            g.source = s
                .rows
                .iter()
                .filter(|p| eligible(p) && p.group > g.source)
                .map(|p| p.group)
                .min()
                .unwrap_or_default()
        }
        "全選" => g.chosen = (0..g.rows.len()).collect(),
        "加入全部候選" => {
            for i in &s.visible {
                let p = &s.rows[*i];
                if eligible(p)
                    && !g
                        .rows
                        .iter()
                        .any(|v| v.name == p.name && v.host == p.host && v.port == p.port)
                {
                    g.rows.push(p.clone());
                }
            }
        }
        "移除" => {
            for i in g.chosen.iter().rev() {
                g.rows.remove(*i);
            }
            g.chosen.clear()
        }
        "置頂" | "上移" | "下移" | "置底" => {
            if let Some(&i) = g.chosen.first() {
                let dest = match a {
                    "置頂" => 0,
                    "上移" => i.saturating_sub(1),
                    "下移" => (i + 1).min(g.rows.len() - 1),
                    _ => g.rows.len() - 1,
                };
                let item = g.rows.remove(i);
                g.rows.insert(dest, item);
                g.chosen.clear();
                g.chosen.insert(dest);
            }
        }
        "取消" => s.page = "nodes",
        "儲存" => {
            if s.session.is_some() && g.edit.is_none() {
                s.status = "先停止核心再儲存".into();
                return;
            }
            let e = if g.xray { Engine::Xray } else { Engine::Sing };
            match g.build(&s.rows).and_then(|p| {
                let cfg = e.configured(&p, s.options.port(), &s.policy())?;
                e.validate(&cfg)?;
                Ok(p)
            }) {
                Ok(p) => {
                    if s.session.is_none() {
                        s.engine = e;
                    }
                    s.editing = s.builder.edit;
                    s.finish_edit(p)
                }
                Err(e) => s.status = e.into(),
            }
        }
        _ => {}
    }
}
pub(super) fn key(s: &mut Panel, ev: &gpui::KeyDownEvent, cx: &mut Context<Panel>) {
    let k = &ev.keystroke;
    if s.builder.typing {
        match k.key.as_str() {
            "escape" | "enter" => s.builder.typing = false,
            "backspace" => {
                s.builder.name.pop();
            }
            "v" if k.modifiers.control => {
                s.builder.name = cx
                    .read_from_clipboard()
                    .and_then(|c| c.text())
                    .unwrap_or_default()
                    .chars()
                    .take(100)
                    .collect()
            }
            _ => {
                if let Some(v) = &k.key_char {
                    s.builder.name.push_str(v)
                }
            }
        }
    } else {
        run(
            s,
            match (k.modifiers.control, k.key.as_str()) {
                (true, "a") => "全選",
                (false, "t") => "置頂",
                (false, "u") => "上移",
                (false, "d") => "下移",
                (false, "b") => "置底",
                (_, "delete" | "backspace") => "移除",
                (_, "escape") => "取消",
                (_, "enter") => "儲存",
                _ => "",
            },
        )
    }
    cx.notify()
}
pub(super) fn render(s: &Panel, cx: &Context<Panel>) -> gpui::Div {
    let g = &s.builder;
    let button = |id: &'static str| {
        div()
            .id(id)
            .rounded_md()
            .px_3()
            .py_2()
            .bg(rgb(0xe4eefc))
            .cursor_pointer()
            .child(id)
            .on_click(cx.listener(move |s, _, _, cx| {
                run(s, id);
                cx.notify()
            }))
    };
    div()
        .flex()
        .flex_col()
        .gap_3()
        .flex_1()
        .min_h_0()
        .when_some(s.edit_notice(g.edit), |v, message| {
            v.child(div().text_xs().text_color(rgb(0x835313)).child(message))
        })
        .child(
            div()
                .flex()
                .gap_2()
                .items_center()
                .child(button("名稱"))
                .child(format!("{}{}", g.name, if g.typing { "│" } else { "" }))
                .child(button("核心"))
                .child(if g.xray { "Xray" } else { "sing-box" })
                .child(button("模式"))
                .child(LABELS[g.mode]),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(button("訂閱來源"))
                .child(if g.source == 0 {
                    "僅手動加入".to_owned()
                } else {
                    let mut matching = s.rows.iter().filter(|p| eligible(p) && p.group == g.source);
                    let name = matching
                        .next()
                        .map(|r| r.group_name.as_str())
                        .unwrap_or("來源遺失");
                    let count = s
                        .rows
                        .iter()
                        .filter(|p| eligible(p) && p.group == g.source)
                        .count();
                    format!("{name} · {count} 個節點，啟用時重新載入")
                }),
        )
        .child(
            div().flex().gap_2().children(
                [
                    "全選", "移除", "置頂", "上移", "下移", "置底", "取消", "儲存",
                ]
                .into_iter()
                .map(button),
            ),
        )
        .child("手動成員保存副本，訂閱來源的節點依最新清單追加。自動測速將請求 www.gstatic.com。")
        .child(div().id("members").overflow_y_scroll().flex_1().children(
            g.rows.iter().enumerate().map(|(i, p)| {
                div()
                    .id(("member", i))
                    .py_2()
                    .px_3()
                    .cursor_pointer()
                    .bg(rgb(if g.chosen.contains(&i) {
                        0xdceaff
                    } else {
                        0xf7faff
                    }))
                    .child(format!("{}    {}    {}", i + 1, p.protocol(), p.name))
                    .on_click(cx.listener(move |s, ev: &gpui::ClickEvent, _, cx| {
                        if !ev.modifiers().control {
                            s.builder.chosen.clear()
                        }
                        if !s.builder.chosen.insert(i) {
                            s.builder.chosen.remove(&i);
                        }
                        cx.notify()
                    }))
            }),
        ))
        .child(
            div()
                .flex()
                .gap_2()
                .child("候選節點")
                .child(btn("filter", "切換協定", false, cx))
                .child(button("挑選成員"))
                .child(button("加入全部候選")),
        )
        .child(
            div()
                .id("candidates")
                .overflow_y_scroll()
                .flex_1()
                .children(
                    s.visible
                        .iter()
                        .copied()
                        .filter(|i| eligible(&s.rows[*i]))
                        .map(|i| {
                            div()
                                .id(("candidate", i))
                                .py_1()
                                .cursor_pointer()
                                .child(format!(
                                    "＋   {}    {}",
                                    s.rows[i].protocol(),
                                    s.rows[i].name
                                ))
                                .on_click(cx.listener(move |s, _, _, cx| {
                                    s.builder.rows.push(s.rows[i].clone());
                                    cx.notify()
                                }))
                        }),
                ),
        )
}

#[test]
fn editing_a_group_keeps_its_subscription_origin() {
    let mut original = Profile::demo(102);
    original.group = 8;
    original.group_name = "local".into();
    let editor = Group {
        edit: Some(0),
        name: "updated".into(),
        rows: vec![Profile::demo(4), Profile::demo(6)],
        ..Default::default()
    };
    for manual in [true, false] {
        original.manual = manual;
        let updated = editor.build(std::slice::from_ref(&original)).unwrap();
        assert_eq!(updated.name, "updated");
        assert_eq!(updated.group, 8);
        assert_eq!(updated.group_name, "local");
        assert_eq!(updated.manual, manual);
    }
}

#[test]
fn strategy_switches_and_dynamic_members() {
    let mut group = Group {
        mode: 1,
        name: "test".into(),
        source: 7,
        ..Default::default()
    };
    group.toggle_core();
    assert_eq!(group.mode, 3);
    let mut all = [Profile::demo(4), Profile::demo(6)];
    for p in &mut all {
        p.group = 7
    }
    for mode in &MODES[3..] {
        let p = group.build(&all).unwrap();
        assert_eq!(p.network, *mode);
        assert_eq!(p.extra["engine"], "Xray");
        group.cycle_mode();
    }
    assert_eq!(group.mode, 0);
    group.toggle_core();
    group.cycle_mode();
    assert_eq!(group.mode, 1);
}
