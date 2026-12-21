use super::view::btn;
use super::*;
#[derive(Default)]
pub(super) struct Group {
    pub(super) rows: Vec<Profile>,
    edit: Option<usize>,
    chosen: std::collections::BTreeSet<usize>,
    name: String,
    mode: usize,
    typing: bool,
}
const MODES: [&str; 3] = ["chain", "urltest", "selector"];
pub(super) fn open(s: &mut Panel, mode: usize, edit: Option<usize>) {
    let mut g = Group {
        mode,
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
        g.rows = rows;
        g.name = p.name.clone();
        g.mode = MODES.iter().position(|m| *m == p.network).unwrap_or(0)
    } else {
        g.rows = s
            .visible
            .iter()
            .filter(|i| s.marked.contains(i) || s.selected == Some(**i))
            .map(|i| s.rows[*i].clone())
            .filter(|p| p.kind < 100)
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
        "模式" => g.mode = (g.mode + 1) % 3,
        "全選" => g.chosen = (0..g.rows.len()).collect(),
        "加入全部候選" => {
            for i in &s.visible {
                let p = &s.rows[*i];
                if p.kind < 100
                    && !p.advanced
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
            if s.session.is_some() {
                s.status = "先停止核心再儲存".into();
                return;
            }
            let kind = if g.mode == 0 { 102 } else { 101 };
            let e = if kind == 101 { Engine::Sing } else { s.engine };
            match crate::groups::create(&g.name, kind, MODES[g.mode], &g.rows).and_then(|p| {
                let cfg = e.configured(&p, s.options.port(), &s.policy())?;
                e.validate(&cfg)?;
                Ok(p)
            }) {
                Ok(p) => {
                    s.engine = e;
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
        .child(
            div()
                .flex()
                .gap_2()
                .items_center()
                .child(button("名稱"))
                .child(format!("{}{}", g.name, if g.typing { "│" } else { "" }))
                .child(button("模式"))
                .child(
                    [
                        "代理鏈 · 第一個為入口",
                        "sing-box 自動測速 · 每 5 分鐘請求 gstatic",
                        "sing-box 固定首項",
                    ][g.mode],
                ),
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
        .child("成員為建立時的副本。點擊名稱後可貼上文字。點擊下方候選節點以加入。")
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
                        .filter(|i| s.rows[*i].kind < 100 && !s.rows[*i].advanced)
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
