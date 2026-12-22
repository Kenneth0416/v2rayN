use super::theme::color as rgb;
use super::*;
use gpui::{Div, FontWeight, rgba};
const BLUE: u32 = 0x1464ea;
const MUTED: u32 = 0x60728b;
const LINE: u32 = 0xe0e6f0;
fn row() -> Div {
    div().flex().items_center().gap_2()
}
fn col() -> Div {
    div().flex().flex_col()
}
fn hint(text: impl Into<gpui::SharedString>) -> Div {
    div().text_color(rgb(MUTED)).text_xs().child(text.into())
}
fn card() -> Div {
    col()
        .bg(rgb(0xffffff))
        .rounded_xl()
        .border_1()
        .border_color(rgb(LINE))
        .overflow_hidden()
}
pub(super) fn btn(
    id: &'static str,
    text: impl Into<gpui::SharedString>,
    active: bool,
    cx: &Context<Panel>,
) -> gpui::Stateful<Div> {
    click_smoke::target(row(), id)
        .id(id)
        .justify_center()
        .cursor_pointer()
        .px_3()
        .h(px(34.))
        .rounded_md()
        .text_sm()
        .font_weight(FontWeight::MEDIUM)
        .border_1()
        .border_color(rgb(if active { BLUE } else { LINE }))
        .bg(rgb(if active { BLUE } else { 0xffffff }))
        .text_color(if active {
            gpui::rgb(0xffffff)
        } else {
            rgb(0x30435e)
        })
        .hover(move |s| s.bg(rgb(if active { 0x1054c9 } else { 0xeaf1ff })))
        .child(theme::label(id, text.into()))
        .on_click(cx.listener(move |s, _, _, cx| s.action(id, cx)))
}
#[derive(Default, serde::Serialize, serde::Deserialize)]
pub(super) struct Split {
    // Monitor share of the two panels, independently for stacked and side-by-side layouts.
    ratio: [Option<f32>; 2],
    #[serde(skip)]
    drag: Option<(bool, f32, f32)>,
}
impl Split {
    fn path() -> Option<std::path::PathBuf> {
        if std::env::args().any(|v| matches!(v.as_str(), "--demo" | "--ui-smoke")) {
            return None;
        }
        Some(
            std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
                .join("v2rayN-rs/split.json"),
        )
    }
    pub(super) fn load() -> Self {
        Self::path()
            .and_then(|path| Self::read(&path))
            .unwrap_or_default()
    }
    fn read(path: &std::path::Path) -> Option<Self> {
        let bytes = std::fs::read(path).ok()?;
        let value: Self = serde_json::from_slice(&bytes).ok()?;
        value
            .ratio
            .iter()
            .flatten()
            .all(|r| *r > 0. && *r < 1.)
            .then_some(value)
    }
    fn save(&self, path: &std::path::Path) -> Option<()> {
        let dir = path.parent()?;
        std::fs::create_dir_all(dir).ok()?;
        let file = tempfile::NamedTempFile::new_in(dir).ok()?;
        serde_json::to_writer(file.as_file(), self).ok()?;
        file.persist(path).ok()?;
        Some(())
    }
    pub(super) fn import(
        json: &serde_json::Value,
        layout: u8,
        dir: &std::path::Path,
    ) -> Result<(), &'static str> {
        let Some(ui) = json.get("UiItem").or_else(|| json.get("uiItem")) else {
            return Ok(());
        };
        let weight = |key: &str, camel: &str| {
            ui.get(key)
                .or_else(|| ui.get(camel))?
                .as_u64()
                .filter(|n| *n > 0 && *n <= i32::MAX as u64)
                .map(|n| n as f64)
        };
        if layout < 2
            && let (Some(first), Some(second)) = (
                weight("MainGirdHeight1", "mainGirdHeight1"),
                weight("MainGirdHeight2", "mainGirdHeight2"),
            )
        {
            let mut split = Self::default();
            split.ratio[layout as usize] = Some((second / (first + second)) as f32);
            split
                .save(&dir.join("split.json"))
                .ok_or("分割比例儲存失敗")?;
        }
        Ok(())
    }
    fn extent(side: bool, window: f32) -> f32 {
        (window - if side { 32. } else { 170. }).max(1.)
    }
    pub(super) fn size(&self, side: bool, window: f32) -> f32 {
        let initial = if side { 348. } else { 196. };
        panel_size(
            side,
            self.ratio[side as usize].map_or(initial, |r| r * Self::extent(side, window)),
            window,
        )
    }
    fn resize(&mut self, side: bool, size: f32, window: f32) {
        let extent = Self::extent(side, window);
        let ratio = panel_size(side, size, window) / extent;
        if ratio > 0. && ratio < 1. {
            self.ratio[side as usize] = Some(ratio);
        }
    }
}
#[test]
fn original_split_weights_roundtrip() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("split.json");
    Split::import(
        &serde_json::json!({"UiItem":{"MainGirdHeight1":900,"MainGirdHeight2":300}}),
        1,
        temp.path(),
    )
    .unwrap();
    let mut split = Split::read(&path).unwrap();
    assert_eq!(split.size(true, 1232.), 300.);
    assert_eq!(split.size(true, 1632.), 400.);
    assert_eq!(split.size(false, 800.), 196.);
    split.resize(false, 250., 795.);
    split.drag = Some((false, 50., 300.));
    split.save(&path).unwrap();
    let saved = Split::read(&path).unwrap();
    assert!(saved.drag.is_none());
    assert_eq!(saved.size(false, 795.), 250.);
    assert_eq!(saved.size(true, 1232.), 300.);
    std::fs::write(&path, br#"{"ratio":[-1,null]}"#).unwrap();
    assert!(Split::read(&path).is_none());
}
fn panel_size(side: bool, size: f32, extent: f32) -> f32 {
    let available = (extent - if side { 550. } else { 332. }).max(72.);
    size.clamp(
        (if side { 220_f32 } else { 108_f32 }).min(available),
        available,
    )
}
#[test]
fn split_bounds() {
    assert_eq!(panel_size(true, 348., 1200.), 348.);
    assert_eq!(panel_size(false, 196., 800.), 196.);
    assert_eq!(panel_size(false, 600., 800.), 468.);
    assert_eq!(panel_size(true, 500., 800.), 250.);
    assert_eq!(panel_size(false, 0., 300.), 72.);
}
impl Panel {
    fn save_split(&mut self) {
        if let Some(path) = Split::path()
            && self.split.save(&path).is_none()
        {
            self.status = "分割比例儲存失敗，僅本次生效".into();
        }
    }
    fn splitter(&self, side: bool, extent: f32, cx: &Context<Self>) -> Div {
        click_smoke::target(div(), "splitter")
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .when(side, |v| {
                v.w(px(8.))
                    .h_full()
                    .cursor(gpui::CursorStyle::ResizeLeftRight)
            })
            .when(!side, |v| {
                v.h(px(8.)).w_full().cursor(gpui::CursorStyle::ResizeUpDown)
            })
            .child(
                div()
                    .bg(rgb(0xb3c2d5))
                    .rounded_full()
                    .w(px(if side { 3. } else { 42. }))
                    .h(px(if side { 42. } else { 3. })),
            )
            .on_mouse_down(
                gpui::MouseButton::Left,
                cx.listener(move |s, e: &gpui::MouseDownEvent, _, cx| {
                    if e.click_count == 2 {
                        s.split.ratio[side as usize] = None;
                        s.split.drag = None;
                        s.save_split();
                    } else {
                        let offset = if side { e.position.x } else { e.position.y };
                        let initial = s.split.size(side, extent);
                        s.split.drag =
                            Some((side, offset.into(), panel_size(side, initial, extent)))
                    }
                    cx.notify()
                }),
            )
    }
    fn nodes(&self, cx: &mut Context<Self>) -> Div {
        let host_width = options::width(self);
        let header = |label: &str, id: &'static str| {
            let arrow = match self.sorted {
                Some((k, true)) if k == id => " ↓",
                Some((k, false)) if k == id => " ↑",
                _ => "",
            };
            click_smoke::target(hint(format!("{label}{arrow}")), id)
                .id(id)
                .cursor_pointer()
                .hover(|v| v.text_color(rgb(BLUE)))
                .on_click(cx.listener(move |p, _, _, cx| p.action(id, cx)))
        };
        let controls =
            row()
                .p_3()
                .child(btn(
                    "groups",
                    if self.group == 0 {
                        format!("全部   {}", self.rows.len())
                    } else {
                        self.rows
                            .iter()
                            .find(|p| p.group == self.group && !p.group_name.is_empty())
                            .map(|p| p.group_name.chars().take(8).collect())
                            .unwrap_or_else(|| format!("訂閱 {}", self.group))
                    },
                    true,
                    cx,
                ))
                .when(self.group != 0, |r| {
                    r.child(btn("editgroup", "編輯組", false, cx))
                })
                .child(btn("group-add", "＋", false, cx))
                .justify_between()
                .child(
                    row()
                        .min_w_0()
                        .flex_1()
                        .child(
                            btn(
                                "find",
                                if self.typing {
                                    format!("{}│", self.query)
                                } else if self.query.is_empty() {
                                    "搜尋名稱、位址或協定".into()
                                } else {
                                    self.query.clone()
                                },
                                false,
                                cx,
                            )
                            .justify_start()
                            .w(px(if self.layout == 1 { 152. } else { 204. }))
                            .truncate()
                            .text_color(rgb(if self.typing { BLUE } else { MUTED })),
                        )
                        .child(btn(
                            "filter",
                            self.filter
                                .map(|k| Profile::demo(k).protocol())
                                .unwrap_or("全部協定".into()),
                            false,
                            cx,
                        ))
                        .when(!self.query.is_empty() || self.filter.is_some(), |r| {
                            r.child(btn("clear", "重設", false, cx))
                        }),
                )
                .child(
                    row()
                        .child(btn("edit", "編輯", false, cx))
                        .child(btn("qr", "分享", false, cx))
                        .child(if self.batch.is_some() || self.test.is_some() {
                            btn("cancel", "停止測試", true, cx)
                        } else {
                            btn("tcp", "TCP 延遲", false, cx)
                        })
                        .child(btn("more", "更多  ⋯", false, cx)),
                );

        card()
            .flex_1()
            .min_h_0()
            .child(self.group_chips(cx))
            .child(controls)
            .child(
                row()
                    .h(px(38.))
                    .px_4()
                    .bg(rgb(0xf7f9fc))
                    .border_y_1()
                    .border_color(rgb(LINE))
                    .child(hint("序號").w(px(44.)))
                    .child(header("協定", "by-kind").w(px(96.)))
                    .child(header("節點名稱", "by-name").flex_1())
                    .when(self.options.history(), |v| {
                        v.child(
                            div()
                                .id("usage-columns")
                                .cursor_pointer()
                                .text_xs()
                                .text_color(rgb(BLUE))
                                .child(if self.options.show_usage {
                                    "詳情"
                                } else {
                                    "流量"
                                })
                                .on_click(cx.listener(|p, _, _, cx| {
                                    p.options.show_usage = !p.options.show_usage;
                                    cx.notify()
                                })),
                        )
                    })
                    .child(options::fit_header(self, host_width, cx))
                    .child(header("連接埠", "by-port").w(px(60.)))
                    .when(self.options.show_usage, |v| {
                        v.child(options::usage::row(None))
                    })
                    .when(!self.options.show_usage, |v| {
                        v.child(header("傳輸", "by-net").w(px(56.)))
                            .child(header("TLS", "by-tls").w(px(72.)))
                            .child(header("訂閱", "by-group").w(px(56.)))
                            .child(header("延遲 / 速度", "sort").w(px(160.)))
                    }),
            )
            .when(self.visible.is_empty(), |el| {
                el.child(
                    col()
                        .flex_1()
                        .items_center()
                        .justify_center()
                        .gap_3()
                        .child(div().text_xl().font_weight(FontWeight::SEMIBOLD).child(
                            if self.rows.is_empty() {
                                "加入第一個節點"
                            } else {
                                "沒有符合的節點"
                            },
                        ))
                        .child(hint(
                            "可開啟 guiNDB.db 或加密清單，亦可按 Ctrl + V 匯入連結。",
                        ))
                        .child(
                            row()
                                .child(btn("file", "匯入節點與設定檔", false, cx))
                                .child(btn("image", "辨識 QR 圖片", false, cx)),
                        ),
                )
            })
            .when(!self.visible.is_empty(), |el| {
                el.child(
                    uniform_list(
                        "rows",
                        self.visible.len(),
                        cx.processor(move |s, range: std::ops::Range<usize>, _, cx| {
                            range
                                .map(|ix| {
                                    let i = s.visible[ix];
                                    let p = &s.rows[i];
                                    let selected = s.marked.contains(&i) || s.selected == Some(i);
                                    let value =
                                        s.results.get(&i).cloned().unwrap_or_else(|| {
                                            match s.latency.get(&i) {
                                                Some(Some(ms)) => format!("{ms} ms"),
                                                Some(None) => "失敗".into(),
                                                None => "—".into(),
                                            }
                                        });
                                    row()
                                        .when(i == 0, |v| click_smoke::target(v, "row-zero"))
                                        .w_full()
                                        .id(i)
                                        .when(
                                            s.options.drag()
                                                && s.session.is_none()
                                                && s.batch.is_none()
                                                && s.test.is_none(),
                                            |v| options::sortable(v, i, cx),
                                        )
                                        .cursor_pointer()
                                        .h(px(40.))
                                        .px_4()
                                        .border_b_1()
                                        .border_color(rgb(LINE))
                                        .bg(rgb(if selected { 0xe9f2ff } else { 0xffffff }))
                                        .hover(|s| s.bg(rgb(0xf0f6ff)))
                                        .child(
                                            hint(if s.active == Some(i) {
                                                "●".into()
                                            } else {
                                                format!("{:02}", i + 1)
                                            })
                                            .w(px(44.))
                                            .text_color(rgb(if s.active == Some(i) {
                                                0x059669
                                            } else {
                                                MUTED
                                            })),
                                        )
                                        .child(
                                            div()
                                                .w(px(96.))
                                                .text_color(rgb(BLUE))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .child(p.protocol()),
                                        )
                                        .child(div().flex_1().truncate().child(
                                            if p.name.is_empty() {
                                                "未命名".into()
                                            } else {
                                                p.name.clone()
                                            },
                                        ))
                                        .when(s.options.history(), |v| v.child(div().w(px(24.))))
                                        .child(
                                            hint(p.host.clone())
                                                .when_some(host_width, |v, n| v.w(px(n)))
                                                .when(host_width.is_none(), |v| v.flex_1())
                                                .truncate(),
                                        )
                                        .child(hint(p.port.to_string()).w(px(60.)))
                                        .when(s.options.show_usage, |v| {
                                            v.child(options::usage::row(Some(p)))
                                        })
                                        .when(!s.options.show_usage, |v| {
                                            v.child(
                                                hint(p.network.to_uppercase())
                                                    .w(px(56.))
                                                    .truncate(),
                                            )
                                            .child(
                                                hint(p.security.to_uppercase())
                                                    .w(px(72.))
                                                    .truncate(),
                                            )
                                            .child(
                                                hint(if p.group == 0 {
                                                    "—".into()
                                                } else {
                                                    if p.group_name.is_empty() {
                                                        p.group.to_string()
                                                    } else {
                                                        p.group_name.chars().take(4).collect()
                                                    }
                                                })
                                                .w(px(56.)),
                                            )
                                            .child(div().w(px(160.)).text_xs().child(value))
                                        })
                                        .on_click(cx.listener(
                                            move |s, ev: &gpui::ClickEvent, _, cx| {
                                                let m = ev.modifiers();
                                                s.select(i, m.control, m.shift);
                                                if ev.click_count() == 2 {
                                                    s.action(
                                                        if s.options.double_click() {
                                                            "activate"
                                                        } else {
                                                            "edit"
                                                        },
                                                        cx,
                                                    )
                                                }
                                                cx.notify()
                                            },
                                        ))
                                        .on_mouse_down(
                                            gpui::MouseButton::Right,
                                            cx.listener(move |s, _, _, cx| {
                                                if !s.marked.contains(&i) {
                                                    s.select(i, false, false)
                                                }
                                                s.action("more", cx)
                                            }),
                                        )
                                })
                                .collect::<Vec<_>>()
                        }),
                    )
                    .track_scroll(self.scroll.clone())
                    .flex_1()
                    .min_h_0(),
                )
            })
    }
    fn monitor(&self, cx: &Context<Self>) -> Div {
        let tabs = row()
            .px_3()
            .py_2()
            .border_b_1()
            .border_color(rgb(LINE))
            .when(self.layout == 2, |v| {
                v.child(btn("tabprofiles", "伺服器", self.tab == 3, cx))
            })
            .child(btn("messages", "資訊", self.tab == 0, cx))
            .child(btn("proxies", "代理", self.tab == 1, cx))
            .child(btn("connections", "連線", self.tab == 2, cx))
            .child(div().flex_1());
        let lines = match self.tab {
            0 => self.history.iter().rev().cloned().collect::<Vec<_>>(),
            1 => vec![
                format!(
                    "{}    ·    SOCKS5    127.0.0.1:{}",
                    self.engine.name(),
                    self.options.port()
                ),
                self.active
                    .and_then(|i| self.rows.get(i))
                    .map(|p| format!("{}    {}   {}", p.protocol(), p.name, p.port))
                    .unwrap_or("尚未啟動".into()),
            ],
            _ => {
                if self.session.is_some() {
                    self.connections.clone()
                } else {
                    vec![]
                }
            }
        };
        if matches!(self.tab, 1 | 2) && self.options.traffic.endpoint().is_some() {
            return card().child(tabs).child(
                col()
                    .flex_1()
                    .min_h_0()
                    .bg(gpui::rgb(0xffffff))
                    .text_color(gpui::rgb(0x172943))
                    .child(clash::render(self, cx)),
            );
        }
        if self.tab == 0 {
            return card().child(tabs).child(
                col()
                    .flex_1()
                    .min_h_0()
                    .bg(gpui::rgb(0xffffff))
                    .text_color(gpui::rgb(0x172943))
                    .child(logs::render(self, cx)),
            );
        }
        card().child(tabs).child(
            div()
                .id("details")
                .overflow_y_scroll()
                .flex_1()
                .px_4()
                .py_2()
                .when(lines.is_empty(), |el| el.child(hint("目前沒有記錄")))
                .children(lines.into_iter().map(|line| div().py_1().child(hint(line)))),
        )
    }
    fn secondary(&self, cx: &mut Context<Self>) -> Div {
        let mut view = card()
            .when(!matches!(self.page, "help" | "theme"), |v| {
                v.bg(gpui::rgb(0xffffff)).text_color(gpui::rgb(0x172943))
            })
            .p_6()
            .size_full()
            .gap_3()
            .child(
                div()
                    .text_xl()
                    .font_weight(FontWeight::BOLD)
                    .child(match self.page {
                        "feeds" => "訂閱管理",
                        "templates" => "完整配置範本",
                        "updates" => "檢查更新",
                        "dav" => "WebDAV 備份與還原",
                        "theme" => "外觀  ·  Appearance",
                        "network" => "網路設定",
                        "options" => "參數設定",
                        "pick" => "選擇節點或目標分組",
                        "builder" => "策略群組與代理鏈",
                        "rules" => "路由規則與 DNS",
                        "logs" => "活動日誌",
                        _ => "快捷鍵",
                    }),
            );
        match self.page {
            "templates" => view = view.child(templates::render(self, cx)),
            "updates" => view = view.child(updates::render(self, cx)),
            "dav" => view = view.child(dav::render(self, cx)),
            "theme" => view = view.child(theme::render(self, cx)),
            "options" => view = view.child(options::render(self, cx)),
            "pick" => view = view.child(picker::render(self, cx)),
            "builder" => view = view.child(group::render(self, cx)),
            "rules" => view = view.child(rules::render(self, cx)),
            "help" => {
                view = view.child(system::render(self, cx));
                view = view.child(
                    row()
                        .child(btn("updates", "檢查更新與核心網站", false, cx))
                        .child(btn("theme", "外觀", false, cx))
                        .child(btn("dav", "備份與還原", false, cx))
                        .child(btn("hide", "隱藏主視窗", false, cx)),
                );
                view = view.child(div().id("keys").overflow_y_scroll().flex_1().children(
                    actions::KEYS.iter().map(|(key, text, _)| {
                        row()
                            .border_b_1()
                            .border_color(rgb(LINE))
                            .py_2()
                            .justify_between()
                            .child(*text)
                            .child(hint(key.to_uppercase()))
                    }),
                ))
            }
            "logs" => view = view.child(logs::render(self, cx)),
            _ => view = view.child(self.service_view(cx)),
        }
        view
    }
}
impl Render for Panel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if click_smoke::enabled() {
            click_smoke::drive(window, cx, self.smoke_page);
        } else if std::env::args().nth(1).as_deref() == Some("--ui-smoke") {
            let panel = cx.entity();
            let step = self.smoke_page;
            window.on_next_frame(move |_, cx| {
                panel.update(cx, |s, cx| {
                    if s.smoke_page != step {
                        return;
                    }
                    println!("GPUI frame OK · {} · {}", step, s.page);
                    s.smoke_page += 1;
                    match step {
                        0 => s.layout = 1,
                        1 => {
                            s.layout = 2;
                            s.tab = 3
                        }
                        2 => s.tab = 1,
                        3 => s.tab = 2,
                        4 => {
                            s.layout = 0;
                            s.tab = 0;
                            s.popup = "servers"
                        }
                        5 => s.popup = "more",
                        6 => {
                            s.popup = "";
                            s.editor = Some(editor::Editor::new(None))
                        }
                        7 => {
                            s.editor = None;
                            s.custom = Some(custom::Custom::new(None, false))
                        }
                        8 => {
                            s.custom = None;
                            s.page = "network"
                        }
                        9 => s.page = "feeds",
                        10 => s.page = "options",
                        11 => {
                            rules::open(s);
                            s.page = "rules"
                        }
                        12 => s.page = "templates",
                        13 => s.page = "updates",
                        14 => s.page = "dav",
                        15 => s.page = "theme",
                        16 => s.page = "help",
                        17 => {
                            s.selected = Some(0);
                            group::open(s, 0, None)
                        }
                        18 => picker::open(s, false),
                        19 => s.page = "logs",
                        20 => {
                            s.page = "nodes";
                            s.theme = theme::Theme::test_dark()
                        }
                        _ => {
                            println!("GPUI suite OK");
                            cx.quit();
                            return;
                        }
                    }
                    cx.notify()
                });
            });
        }
        self.theme.apply(window);
        let nav = row()
            .flex_none()
            .h(px(60.))
            .px_4()
            .bg(rgb(0xffffff))
            .border_b_1()
            .border_color(rgb(LINE))
            .child(
                row()
                    .mr_3()
                    .child(
                        div()
                            .rounded_md()
                            .bg(rgb(BLUE))
                            .text_color(gpui::rgb(0xffffff))
                            .font_weight(FontWeight::BOLD)
                            .px_2()
                            .py_1()
                            .child("V²"),
                    )
                    .child(
                        div()
                            .text_lg()
                            .font_weight(FontWeight::BOLD)
                            .child("v2rayN"),
                    ),
            )
            .children(
                [
                    ("nodes", "設定檔"),
                    ("menu-feeds", "訂閱分組 ▾"),
                    ("menu-options", "設定 ▾"),
                    ("network", "網路"),
                    ("rules", "路由"),
                    ("logs", "日誌"),
                    ("menu-help", "說明 ▾"),
                    ("reload", "重啟服務"),
                ]
                .into_iter()
                .map(|(id, l)| {
                    btn(
                        id,
                        l,
                        self.page == id.strip_prefix("menu-").unwrap_or(id) || self.popup == id,
                        cx,
                    )
                    .border_0()
                }),
            )
            .child(div().flex_1())
            .child(btn("open", "開啟", false, cx))
            .child(btn("remember", "記住工作區", false, cx))
            .child(btn("paste", "貼上", false, cx))
            .child(btn(
                "layout",
                ["上下分割", "左右分割", "頁籤"][self.layout as usize],
                false,
                cx,
            ));
        let width: f32 = window.viewport_size().width.into();
        let height: f32 = window.viewport_size().height.into();
        let page = if self.page != "nodes" {
            self.secondary(cx)
        } else {
            match self.layout {
                0 => col()
                    .size_full()
                    .child(self.nodes(cx))
                    .child(self.splitter(false, height, cx))
                    .child(
                        self.monitor(cx)
                            .h(px(self.split.size(false, height)))
                            .flex_none(),
                    ),
                1 => div()
                    .flex()
                    .size_full()
                    .child(self.nodes(cx).min_w_0())
                    .child(self.splitter(true, width, cx))
                    .child(
                        self.monitor(cx)
                            .w(px(self.split.size(true, width)))
                            .flex_none(),
                    ),
                _ => col()
                    .size_full()
                    .gap_2()
                    .child(
                        self.monitor(cx)
                            .when(self.tab == 3, |v| v.h(px(52.)))
                            .when(self.tab != 3, |v| v.flex_1()),
                    )
                    .when(self.tab == 3, |v| v.child(self.nodes(cx))),
            }
        };
        let status = row()
            .h(px(50.))
            .px_4()
            .flex_none()
            .bg(rgb(0xffffff))
            .border_t_1()
            .border_color(rgb(LINE))
            .child(
                div()
                    .size(px(9.))
                    .rounded_full()
                    .bg(rgb(if self.session.is_some() {
                        0x10ad83
                    } else {
                        0x92a3ba
                    })),
            )
            .child(hint(format!(
                "混合代理   127.0.0.1:{}",
                self.options.port()
            )))
            .child(btn("engine", self.engine.name(), false, cx))
            .child(btn(
                "toggle-tun",
                if tun() { "TUN 開啟" } else { "TUN 關閉" },
                tun(),
                cx,
            ))
            .child(btn("quick-routes", rules::quick_label(self), false, cx))
            .when_some(self.options.lan_label(), |r, text| r.child(hint(text)))
            .when_some(self.options.traffic.label(), |row, text| {
                row.child(hint(text))
            })
            .child(btn("sysproxy", self.proxy_label(), false, cx))
            .child(
                hint(
                    self.active
                        .and_then(|i| self.rows.get(i))
                        .map(|p| p.name.clone())
                        .unwrap_or("核心已停止".into()),
                )
                .flex_1()
                .truncate(),
            )
            .child(btn(
                "toggle",
                if self.session.is_some() {
                    "停止"
                } else {
                    "啟動"
                },
                true,
                cx,
            ));
        let mut root = col()
            .relative()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .on_mouse_move(cx.listener(move |s, e: &gpui::MouseMoveEvent, _, cx| {
                if let Some((side, start, initial)) = s.split.drag {
                    if e.pressed_button != Some(gpui::MouseButton::Left) {
                        s.split.drag = None;
                        s.save_split();
                        return;
                    }
                    if side {
                        s.split
                            .resize(true, initial + start - f32::from(e.position.x), width)
                    } else {
                        s.split
                            .resize(false, initial + start - f32::from(e.position.y), height)
                    }
                    cx.notify()
                }
            }))
            .on_mouse_up(
                gpui::MouseButton::Left,
                cx.listener(|s, _, _, cx| {
                    if s.split.drag.take().is_some() {
                        s.save_split();
                        cx.notify()
                    }
                }),
            )
            .size_full()
            .bg(rgb(0xf1f4fa))
            .font_family(self.options.font())
            .text_sm()
            .text_color(rgb(0x172943))
            .child(nav)
            .child(
                col()
                    .p_3()
                    .gap_2()
                    .flex_1()
                    .min_h_0()
                    .child(div().flex_1().min_h_0().child(page))
                    .child(hint(self.status.clone()).truncate()),
            )
            .child(status);
        if !self.popup.is_empty() {
            let mut inner = card().w(px(420.)).p_5().gap_2();
            inner = match self.popup {
                "menu-feeds" | "menu-options" | "menu-help" => {
                    let items: &[(&str, &str)] = match self.popup {
                        "menu-feeds" => &[
                            ("feeds", "訂閱分組設定"),
                            ("subupdateall", "更新全部訂閱"),
                            ("subupdateallvia", "透過代理更新全部訂閱"),
                            ("subupdategroup", "更新目前分組"),
                            ("subupdategroupvia", "透過代理更新目前分組"),
                            ("workflow-page", "訂閱工作流程"),
                        ],
                        "menu-options" => &[
                            ("options", "參數設定"),
                            ("rules", "路由設定"),
                            ("dns-page", "DNS 設定"),
                            ("templates", "完整配置範本"),
                            ("hot-page", "全域熱鍵"),
                            ("elevate", "以管理員身分重新啟動"),
                            ("uwp-page", "UWP 回環設定"),
                            ("clear-usage", "清除流量統計"),
                            ("region-page", "區域預置"),
                            ("dav", "備份與還原"),
                            ("folder", "開啟檔案位置"),
                        ],
                        _ => &[
                            ("updates", "檢查更新與核心網站"),
                            ("help", "快捷鍵與說明"),
                            ("theme", "外觀"),
                        ],
                    };
                    inner
                        .w(px(304.))
                        .p_2()
                        .gap_1()
                        .on_mouse_down_out(cx.listener(|s, _, _, cx| {
                            if s.popup.starts_with("menu-") {
                                s.popup = "";
                                cx.notify()
                            }
                        }))
                        .child(
                            div()
                                .id("nav-items")
                                .max_h(px((height - 174.).max(120.)))
                                .overflow_y_scroll()
                                .child(col().gap_1().children(items.iter().map(
                                    |&(key, label)| {
                                        btn(key, label, false, cx)
                                            .justify_start()
                                            .border_0()
                                            .flex_none()
                                    },
                                ))),
                        )
                }
                "uwp-page" => inner.child(system::render(self, cx)).w(px(648.)),
                "clear-usage" => inner.child("確定永久清除所有本機用量統計？").child(btn(
                    "confirm-clear-usage",
                    "確認清除",
                    true,
                    cx,
                )),
                "quick-routes" => inner.child(rules::quick_view(self, cx)),
                "groups" => inner.child(self.group_picker(cx)),
                "sysproxy" => inner.child("系統代理").children(
                    [
                        ("clear", "清除系統代理"),
                        ("enable", "自動設定系統代理"),
                        ("unchanged", "不變更系統代理"),
                        ("pac", "PAC 模式"),
                        ("restore", "還原先前設定"),
                        ("network", "更多網路設定"),
                    ]
                    .into_iter()
                    .map(|(key, title)| btn(key, title, self.proxy_action() == Some(key), cx)),
                ),
                "servers" => inner.w(px((width - 32.).clamp(320., 704.))).child(
                    div()
                        .id("server-actions")
                        .max_h(px((height - 148.).max(120.)))
                        .overflow_y_scroll()
                        .child(
                            col()
                                .gap_2()
                                .child(hint("匯入設定檔"))
                                .child(
                                    row()
                                        .child(btn("paste", "剪貼簿   Ctrl+V", false, cx).flex_1())
                                        .child(btn("scan", "掃描螢幕   Ctrl+S", false, cx).flex_1())
                                        .child(btn("image", "從圖片匯入", false, cx).flex_1()),
                                )
                                .child(hint("自訂設定及代理群組"))
                                .child(
                                    row()
                                        .child(btn("custom", "自訂完整設定", false, cx).flex_1())
                                        .child(btn("urltest", "測速策略群組", false, cx).flex_1())
                                        .child(btn("selector", "固定順序群組", false, cx).flex_1()),
                                )
                                .child(
                                    row()
                                        .child(btn("chain", "新增代理鏈", false, cx).flex_1())
                                        .child(btn("outbound", "自訂出站", false, cx).flex_1()),
                                )
                                .child(hint("新增節點"))
                                .children(editor::ADD.chunks(3).map(|chunk| {
                                    row().children(
                                        chunk
                                            .iter()
                                            .map(|&(id, _)| btn(id, id, false, cx).flex_1()),
                                    )
                                }))
                                .child(hint("檔案與工作區"))
                                .child(
                                    row()
                                        .child(btn("file", "匯入節點與設定檔", false, cx).flex_1())
                                        .child(
                                            btn("open", "開啟資料庫或加密清單", false, cx).flex_1(),
                                        )
                                        .child(btn("save", "另存加密清單", false, cx).flex_1()),
                                )
                                .child(btn(
                                    "import-config",
                                    "匯入原版 guiConfigs 至獨立視窗",
                                    false,
                                    cx,
                                )),
                        ),
                ),
                "qr" => inner
                    .bg(gpui::rgb(0xffffff))
                    .text_color(gpui::rgb(0x172943))
                    .items_center()
                    .w(px(442.))
                    .child(if self.page == "feeds" {
                        "分享訂閱 · 內含憑證"
                    } else {
                        "分享節點 · 內含憑證"
                    })
                    .child(diagnostic::code(
                        self.qr.clone(),
                        (height - 230.).clamp(164., 400.),
                    ))
                    .child(
                        div()
                            .id("share-text")
                            .w_full()
                            .h(px(60.))
                            .overflow_y_scroll()
                            .text_xs()
                            .child(self.qr.clone()),
                    )
                    .child(btn("copyqr", "複製分享內容", false, cx)),
                "confirm" => inner
                    .child(format!(
                        "確定從清單移除 {} 個所選節點？",
                        self.marked.len().max(1)
                    ))
                    .child(btn("remove", "確認移除", true, cx)),
                _ => inner.child("節點操作").child(
                    div()
                        .id("options")
                        .max_h(px(420.))
                        .overflow_y_scroll()
                        .children(
                            [
                                ("activate", "設為使用中 · Enter"),
                                ("duplicate", "複製節點"),
                                ("moveto", "移至訂閱分組"),
                                ("genall", "生成策略組 · 全組"),
                                ("genregion", "生成策略組 · 按地區"),
                                ("copy", "複製分享連結 · Ctrl+C"),
                                ("base64", "複製 Base64"),
                                ("inner", "複製 v2rayN 內部連結（含憑證）"),
                                ("export", "複製核心設定（含憑證）"),
                                ("exportfile", "另存核心設定 JSON（含憑證）"),
                                ("failed", "選取測試失敗的節點"),
                                ("insecure", "檢查並移除不安全節點…"),
                                ("fast", "快速測試清單真實延遲"),
                                ("folder", "開啟程式目錄"),
                                ("proxycmd", "複製代理環境變數"),
                                ("save", "另存加密清單"),
                                ("file", "匯入訂閱檔"),
                                ("scan", "掃描螢幕 QR · Ctrl+S"),
                                ("image", "載入 QR 圖片"),
                                ("real", "真實延遲 · Ctrl+R"),
                                ("udp", "UDP 連線測試"),
                                ("ipinfo", "向外部服務查詢出口 IP"),
                                ("speed", "下載測速 · Ctrl+T"),
                                ("mixed", "綜合測試 · Ctrl+E"),
                                ("sort", "依 TCP 延遲排序"),
                                ("dedup", "合併重複節點"),
                                ("previous", "附加上一份快照"),
                                ("delete", "移除所選 · Delete"),
                            ]
                            .into_iter()
                            .map(|(id, text)| btn(id, text, false, cx).w_full().mb_1()),
                        ),
                ),
            };
            root = root.child(
                div()
                    .absolute()
                    .inset_0()
                    .occlude()
                    .bg(rgba(0x10203b77))
                    .flex()
                    .items_center()
                    .justify_center()
                    .when(self.popup.starts_with("menu-"), |v| {
                        v.items_start()
                            .justify_start()
                            .pt(px(54.))
                            .pl(px(match self.popup {
                                "menu-feeds" => 200_f32,
                                "menu-options" => 306.,
                                _ => 550.,
                            }
                            .min((width - 318.).max(0.))))
                    })
                    .child(inner.child(btn("close", "關閉", false, cx))),
            );
        }
        if self.custom.is_some() {
            root = root.child(
                div()
                    .absolute()
                    .inset_0()
                    .text_color(gpui::rgb(0x172943))
                    .child(custom::render(self, cx)),
            )
        } else if self.editor.is_some() {
            root = root.child(
                div()
                    .absolute()
                    .inset_0()
                    .text_color(gpui::rgb(0x172943))
                    .child(editor::render(self, cx)),
            )
        }
        root
    }
}
