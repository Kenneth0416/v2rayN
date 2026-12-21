use super::*;
use std::collections::{BTreeMap, BTreeSet};
#[derive(Default)]
pub(super) struct Picker {
    query: String,
    typing: bool,
    group: usize,
    chosen: BTreeSet<usize>,
    moving: bool,
    fit: bool,
}
fn groups(rows: &[Profile]) -> BTreeMap<usize, String> {
    let mut list = BTreeMap::from([(0, "未分組".into())]);
    for p in rows.iter().filter(|p| p.group != 0) {
        list.entry(p.group).or_insert_with(|| {
            if p.group_name.is_empty() {
                format!("訂閱 {}", p.group)
            } else {
                p.group_name.clone()
            }
        });
    }
    list
}
impl Picker {
    fn matches(&self, rows: &[Profile]) -> Vec<usize> {
        let q = self.query.to_lowercase();
        rows.iter()
            .enumerate()
            .filter(|(_, p)| {
                p.kind < 100
                    && !p.advanced
                    && (self.group == 0 || p.group == self.group)
                    && (q.is_empty()
                        || format!("{} {} {}", p.name, p.protocol(), p.host)
                            .to_lowercase()
                            .contains(&q))
            })
            .map(|(i, _)| i)
            .collect()
    }
}
pub(super) fn open(s: &mut Panel, moving: bool) {
    s.picker = Picker {
        moving,
        ..Default::default()
    };
    s.page = "pick"
}
fn run(s: &mut Panel, id: &str) {
    let p = &mut s.picker;
    match id {
        "取消" => s.page = if p.moving { "nodes" } else { "builder" },
        "搜尋" => p.typing = true,
        "調整列寬" => p.fit = !p.fit,
        "分組" => {
            p.group = groups(&s.rows)
                .into_keys()
                .find(|v| *v > p.group)
                .unwrap_or(0);
            p.chosen.clear()
        }
        "全選" => p.chosen = p.matches(&s.rows).into_iter().collect(),
        "確定" if p.moving => {
            if s.session.is_some() {
                s.status = "請先停止核心".into();
                return;
            }
            let name = groups(&s.rows).remove(&p.group).unwrap_or_default();
            for (i, node) in s.rows.iter_mut().enumerate() {
                if s.marked.contains(&i) || s.selected == Some(i) {
                    node.group = p.group;
                    node.group_name = if p.group == 0 {
                        String::new()
                    } else {
                        name.clone()
                    }
                }
            }
            s.group = p.group;
            s.page = "nodes";
            s.refresh();
            s.status = "已移動，更新訂閱時會替換該組節點".into()
        }
        "確定" => {
            if p.chosen.len() + s.builder.rows.len() > 128 {
                s.status = "群組上限為 128 個成員".into();
                return;
            }
            s.builder
                .rows
                .extend(p.chosen.iter().filter_map(|i| s.rows.get(*i).cloned()));
            s.page = "builder"
        }
        _ => {}
    }
}
pub(super) fn key(s: &mut Panel, ev: &gpui::KeyDownEvent, cx: &mut Context<Panel>) {
    let k = &ev.keystroke;
    let p = &mut s.picker;
    if p.typing {
        match k.key.as_str() {
            "escape" | "enter" => p.typing = false,
            "backspace" => {
                p.query.pop();
            }
            "v" if k.modifiers.control => {
                p.query = cx
                    .read_from_clipboard()
                    .and_then(|v| v.text())
                    .unwrap_or_default()
                    .chars()
                    .take(128)
                    .collect()
            }
            _ => {
                if let Some(v) = &k.key_char {
                    p.query.push_str(v)
                }
            }
        }
        p.chosen.clear()
    } else {
        run(
            s,
            match k.key.as_str() {
                "escape" => "取消",
                "enter" => "確定",
                "a" if k.modifiers.control => "全選",
                _ => "",
            },
        )
    }
    cx.notify()
}
pub(super) fn render(s: &Panel, cx: &Context<Panel>) -> gpui::Div {
    let p = &s.picker;
    let button = |id: &'static str| {
        div()
            .id(id)
            .cursor_pointer()
            .rounded_md()
            .bg(rgb(0xe2edff))
            .px_3()
            .py_2()
            .child(id)
            .on_click(cx.listener(move |s, _, _, cx| {
                run(s, id);
                cx.notify()
            }))
    };
    let list = groups(&s.rows);
    let body = div().flex().flex_col().gap_2().flex_1().min_h_0().child(
        div()
            .flex()
            .gap_2()
            .child(button("取消"))
            .child(button("確定"))
            .when(!p.moving, |row| {
                row.child(button("全選"))
                    .child(button("調整列寬"))
                    .child(button("分組"))
                    .child(button("搜尋"))
                    .child(format!(
                        "{}   {}{}    已選 {}",
                        if p.group == 0 {
                            "全部"
                        } else {
                            &list[&p.group]
                        },
                        p.query,
                        if p.typing { "│" } else { "" },
                        p.chosen.len()
                    ))
            }),
    );
    if p.moving {
        return body
            .child("選擇目標分組。下次訂閱更新會替換該組的節點。")
            .child(
                div()
                    .id("destinations")
                    .overflow_y_scroll()
                    .flex_1()
                    .children(list.into_iter().map(|(id, name)| {
                        div()
                            .id(("dest", id))
                            .py_2()
                            .px_3()
                            .bg(rgb(if id == p.group { 0xdbeafe } else { 0xf7faff }))
                            .cursor_pointer()
                            .child(name)
                            .on_click(cx.listener(move |s, _, _, cx| {
                                s.picker.group = id;
                                cx.notify()
                            }))
                    })),
            );
    }
    let ids = p.matches(&s.rows);
    let w = if p.fit {
        (ids.iter()
            .map(|i| s.rows[*i].name.chars().count())
            .max()
            .unwrap_or(8)
            * 15)
            .clamp(100, 500)
    } else {
        230
    };
    body.child(
        uniform_list(
            "available",
            ids.len(),
            cx.processor(move |s, range: std::ops::Range<usize>, _, cx| {
                range
                    .map(|ix| {
                        let i = ids[ix];
                        let node = &s.rows[i];
                        div()
                            .id(("pick", i))
                            .cursor_pointer()
                            .py_2()
                            .px_3()
                            .flex()
                            .gap_3()
                            .bg(rgb(if s.picker.chosen.contains(&i) {
                                0xdbeafe
                            } else {
                                0xf7faff
                            }))
                            .child(div().w(px(w as f32)).truncate().child(node.name.clone()))
                            .child(node.protocol())
                            .child(node.host.clone())
                            .on_click(cx.listener(move |s, _, _, cx| {
                                if !s.picker.chosen.insert(i) {
                                    s.picker.chosen.remove(&i);
                                }
                                cx.notify()
                            }))
                    })
                    .collect()
            }),
        )
        .flex_1()
        .min_h_0(),
    )
}
pub(super) fn generate(s: &mut Panel, region: bool) {
    if s.session.is_some() {
        s.status = "請先停止核心".into();
        return;
    }
    let rows = s
        .rows
        .iter()
        .filter(|p| p.group == s.group || s.group == 0)
        .filter(|p| p.kind < 100 && !p.advanced && Engine::Sing.outbound(p).is_ok())
        .collect::<Vec<_>>();
    let mut saved = vec![];
    let mut add = |name: &str, filter: &regex::Regex| {
        let members = rows
            .iter()
            .filter(|p| filter.is_match(&p.name))
            .take(129)
            .map(|p| (**p).clone())
            .collect::<Vec<_>>();
        if let Ok(p) = crate::groups::create(name, 101, "urltest", &members) {
            saved.push(p)
        }
    };
    if region {
        for line in include_str!("regions.tsv").lines() {
            if let Some((label, pattern)) = line.split_once('\t') {
                add(label, &regex::Regex::new(pattern).unwrap())
            }
        }
    } else {
        add("所有節點", &regex::Regex::new("").unwrap())
    }
    let n = saved.len();
    if n > 0 {
        s.append(saved);
        s.group = 0;
        s.engine = Engine::Sing;
        s.refresh()
    }
    s.status = format!("建立 {n} 組，僅包含 2–128 個相容成員的群組")
}
#[test]
fn filters() {
    let mut a = Profile::demo(4);
    a.name = "London".into();
    a.group = 2;
    let items = [a, Profile::demo(6)];
    let mut p = Picker {
        group: 2,
        query: "LONDON".into(),
        ..Default::default()
    };
    assert_eq!(p.matches(&items), [0]);
    p.group = 1;
    assert!(p.matches(&items).is_empty());
    let patterns = include_str!("regions.tsv")
        .lines()
        .map(|l| regex::Regex::new(l.split_once('\t').unwrap().1).unwrap())
        .collect::<Vec<_>>();
    assert_eq!(patterns.len(), 17);
    assert!(patterns[0].is_match("東京 🇯🇵"))
}
