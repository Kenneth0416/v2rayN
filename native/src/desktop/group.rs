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
    sources_open: bool,
    typing: bool,
    filter: String,
    filtering: bool,
}
const PRESETS: [&str; 4] = ["排除流量與到期", "低倍率", "專線", "日本"];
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
    fn load_source(&mut self, p: &Profile, rows: Vec<Profile>) -> Result<(), &'static str> {
        self.source = p.extra["source"].as_u64().unwrap_or_default() as usize;
        self.rows = if self.source == 0 {
            rows
        } else {
            self.filter = match &p.extra["filter"] {
                serde_json::Value::Null => String::new(),
                serde_json::Value::String(value) => value.clone(),
                _ => return Err("訂閱篩選條件格式錯誤"),
            };
            serde_json::from_value(p.extra["manual"].clone()).map_err(|_| "群組手動成員遺失")?
        };
        Ok(())
    }
    fn set_core(&mut self, xray: bool) {
        if self.xray == xray {
            return;
        }
        self.xray = xray;
        if self.mode != 0 {
            self.mode = if self.xray { 3 } else { 1 }
        }
    }
    fn strategies(&self) -> &'static [usize] {
        if self.xray {
            &[0, 3, 4, 5, 6, 7]
        } else {
            &[0, 1, 2]
        }
    }
    fn choose_strategy(&mut self, mode: usize) {
        if self.strategies().contains(&mode) {
            self.mode = mode;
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
            // Explicit picks remain snapshots even when their subscription is filtered.
            p.extra = serde_json::json!({"source":self.source,"manual":self.rows});
            if !self.filter.is_empty() {
                p.extra["filter"] = serde_json::json!(self.filter);
            }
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
fn sources(rows: &[Profile]) -> std::collections::BTreeMap<usize, (&str, usize)> {
    let mut items = std::collections::BTreeMap::new();
    for row in rows.iter().filter(|r| r.group != 0 && eligible(r)) {
        let item = items
            .entry(row.group)
            .or_insert((row.group_name.as_str(), 0));
        item.1 += 1;
    }
    items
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
        if let Err(error) = g.load_source(p, rows) {
            s.status = error.into();
            return;
        }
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
    g.filtering = false;
    if a != "訂閱來源" {
        g.sources_open = false;
    }
    match a {
        "挑選成員" => picker::open(s, false),
        "名稱" => g.typing = true,
        "名稱篩選" => g.filtering = true,
        "不限" => g.filter.clear(),
        "訂閱來源" => g.sources_open = !g.sources_open,
        "Xray" | "sing-box" => g.set_core(a == "Xray"),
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
        label => {
            if let Some(i) = LABELS.iter().position(|l| *l == label) {
                g.choose_strategy(i);
            } else if let Some(i) = PRESETS.iter().position(|l| *l == label) {
                g.filter = crate::groups::filter_presets()[i].clone();
            }
        }
    }
}
pub(super) fn key(s: &mut Panel, ev: &gpui::KeyDownEvent, cx: &mut Context<Panel>) {
    let k = &ev.keystroke;
    if s.builder.sources_open && k.key == "escape" {
        s.builder.sources_open = false;
    } else if s.builder.filtering {
        let g = &mut s.builder;
        match k.key.as_str() {
            "escape" | "enter" => g.filtering = false,
            "backspace" => {
                g.filter.pop();
            }
            "v" if k.modifiers.control => {
                if let Some(text) = cx.read_from_clipboard().and_then(|c| c.text()) {
                    if text.len() > 4096 {
                        s.status = "訂閱篩選條件超過 4096 位元組，未貼上".into();
                    } else {
                        g.filter = text;
                    }
                }
            }
            _ if !k.modifiers.control => {
                if let Some(v) = &k.key_char
                    && g.filter.len() + v.len() <= 4096
                {
                    g.filter.push_str(v);
                }
            }
            _ => {}
        }
    } else if s.builder.typing {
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
    let sources = sources(&s.rows);
    let core = if g.xray { "Xray" } else { "sing-box" };
    let presets = crate::groups::filter_presets();
    let preset = presets
        .iter()
        .position(|p| *p == g.filter)
        .map(|i| PRESETS[i]);
    let button = |id: &'static str| {
        div()
            .id(id)
            .rounded_md()
            .px_3()
            .py_2()
            .bg(rgb(
                if id == LABELS[g.mode]
                    || id == core
                    || Some(id) == preset
                    || (id == "不限" && g.filter.is_empty())
                {
                    0xb6d8ff
                } else {
                    0xe4eefc
                },
            ))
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
                .child("核心")
                .child(button("Xray"))
                .child(button("sing-box")),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_2()
                .child("模式")
                .children(g.strategies().iter().map(|&i| button(LABELS[i]))),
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
                    let (name, count) = sources.get(&g.source).copied().unwrap_or(("來源遺失", 0));
                    format!("#{} {name} · {count} 個節點，啟用時重新載入", g.source)
                }),
        )
        .when(g.source != 0 && !g.sources_open, |v| {
            let preview = match crate::groups::source_filter(&g.filter) {
                Ok(test) => {
                    let count = s
                        .rows
                        .iter()
                        .filter(|p| p.group == g.source && eligible(p) && test(&p.name))
                        .count();
                    format!("符合 {count} 個訂閱節點")
                }
                Err(error) => error.to_string(),
            };
            let value = if g.filter.is_empty() && !g.filtering {
                "點選名稱篩選以輸入正規表示式，Ctrl+V 貼上取代。手動成員不受影響。".into()
            } else {
                format!("{}{}", g.filter, if g.filtering { "│" } else { "" })
            };
            v.child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(button("名稱篩選"))
                    .child(button("不限"))
                    .children(PRESETS.into_iter().map(button))
                    .child(preview),
            )
            .child(
                div()
                    .id("group-filter")
                    .overflow_x_scroll()
                    .whitespace_nowrap()
                    .text_xs()
                    .px_2()
                    .py_1()
                    .bg(rgb(0xf7faff))
                    .cursor_text()
                    .child(value)
                    .on_click(cx.listener(|s, _, _, cx| {
                        run(s, "名稱篩選");
                        cx.notify();
                    })),
            )
        })
        .when(g.sources_open, |v| {
            let options = std::iter::once((0, "僅手動加入".to_string())).chain(
                sources
                    .iter()
                    .map(|(id, (name, n))| (*id, format!("#{id} {name} · {n} 個節點"))),
            );
            v.child(
                div()
                    .id("group-sources")
                    .max_h(px(140.))
                    .overflow_y_scroll()
                    .children(options.map(|(id, title)| {
                        div()
                            .id(("group-source", id))
                            .py_1()
                            .px_2()
                            .cursor_pointer()
                            .bg(rgb(if g.source == id { 0xb6d8ff } else { 0xf7faff }))
                            .child(title)
                            .on_click(cx.listener(move |s, _, _, cx| {
                                s.builder.source = id;
                                s.builder.sources_open = false;
                                cx.notify();
                            }))
                    })),
            )
        })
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
    group.set_core(true);
    assert_eq!(group.mode, 3);
    let mut all = [Profile::demo(4), Profile::demo(6)];
    for p in &mut all {
        p.group = 7
    }
    for (index, mode) in MODES.iter().enumerate().skip(3) {
        group.choose_strategy(index);
        let p = group.build(&all).unwrap();
        assert_eq!(p.network, *mode);
        assert_eq!(p.extra["engine"], "Xray");
    }
    group.choose_strategy(2);
    assert_eq!(group.mode, 7);
    group.set_core(true);
    assert_eq!(group.mode, 7);
    group.set_core(false);
    assert_eq!(group.mode, 1);
    group.choose_strategy(2);
    assert_eq!(group.build(&all).unwrap().network, "selector");
    group.choose_strategy(0);
    group.set_core(true);
    assert_eq!(group.mode, 0);
}

#[test]
fn subscription_filter_survives_edit_and_refresh_without_filtering_manual_picks() {
    use crate::groups::{members, resolve};
    let mut rows = [Profile::demo(4), Profile::demo(6), Profile::demo(4)];
    for (row, name) in rows.iter_mut().zip(["manual", "JP old", "extra"]) {
        row.name = name.into();
        row.group = 7;
    }
    let editor = Group {
        mode: 1,
        name: "regional".into(),
        rows: vec![rows[0].clone()],
        source: 7,
        filter: "^JP ".into(),
        ..Default::default()
    };
    let saved = editor.build(&rows).unwrap();
    let snapshot = saved.extra.clone();
    let mut reopened = Group {
        name: saved.name.clone(),
        mode: 1,
        ..Default::default()
    };
    reopened
        .load_source(&saved, members(&saved).unwrap())
        .unwrap();
    assert_eq!(reopened.filter, editor.filter);
    assert_eq!(reopened.rows.len(), 1);
    assert_eq!(reopened.build(&rows).unwrap().extra, snapshot);
    rows[1].name = "changed".into();
    assert!(resolve(&saved, &rows).is_err());
    rows[2].name = "JP new".into();
    let latest = members(&resolve(&saved, &rows).unwrap()).unwrap();
    assert_eq!(latest.len(), 2);
    assert_eq!(latest[0].name, "manual");
    assert_eq!(latest[1].name, "JP new");
    reopened.filter = "[".into();
    assert!(reopened.build(&rows).is_err());
    assert_eq!(saved.extra, snapshot);
    reopened.filter.clear();
    let legacy = reopened.build(&rows).unwrap();
    assert!(legacy.extra.get("filter").is_none());
    assert_eq!(members(&legacy).unwrap().len(), 3);
}

#[test]
fn source_choices_use_stable_ids_and_only_eligible_rows() {
    let mut rows = [
        Profile::demo(4),
        Profile::demo(6),
        Profile::demo(4),
        Profile::demo(4),
        Profile::demo(4),
    ];
    for (row, group) in rows.iter_mut().zip([7, 2, 7, 0, 3]) {
        row.group = group;
        row.group_name = "same".into();
    }
    rows[4].advanced = true;
    let options = sources(&rows);
    assert_eq!(
        options.into_iter().collect::<Vec<_>>(),
        vec![(2, ("same", 1)), (7, ("same", 2))]
    );
}
