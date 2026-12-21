use crate::{Engine, Profile, engine::Session, profile};
use gpui::{
    App, Application, Bounds, Context, Window, WindowBounds, WindowOptions, div, prelude::*, px,
    rgb, size, uniform_list,
};
use std::time::Duration;
struct Panel {
    rows: Vec<Profile>,
    selected: Option<usize>,
    engine: Engine,
    session: Option<Session>,
    status: String,
}
impl Panel {
    fn open(&mut self) {
        if self.session.is_some() {
            return;
        }
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("v2rayN", &["db"])
            .pick_file()
        {
            match profile::load(&path) {
                Ok(list) => {
                    self.rows = list;
                    self.selected = None;
                    self.status = "已唯讀載入，請選擇節點".into()
                }
                Err(_) => self.status = "讀取失敗，請確認資料庫版本。原清單保留。".into(),
            }
        }
    }
    fn toggle(&mut self) {
        if self.session.take().is_some() {
            self.status = "核心已停止".into();
            return;
        }
        let Some(i) = self.selected else {
            self.status = "請先選擇節點".into();
            return;
        };
        match self.engine.start(&self.rows[i], 17808) {
            Ok(session) => {
                self.session = Some(session);
                self.status = "核心執行中，尚未驗證遠端連線".into()
            }
            Err(msg) => self.status = msg.into(),
        }
    }
}
fn button(label: &'static str, primary: bool) -> gpui::Stateful<gpui::Div> {
    div()
        .id(label)
        .cursor_pointer()
        .rounded_md()
        .px_4()
        .py_2()
        .text_sm()
        .bg(rgb(if primary { 0x146954 } else { 0xe2eae8 }))
        .text_color(rgb(if primary { 0xffffff } else { 0x17352f }))
        .hover(|s| s.opacity(0.8))
        .child(label)
}
impl Render for Panel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if std::env::args().nth(1).as_deref() == Some("--ui-smoke") {
            window.on_next_frame(|_, cx| {
                println!("GPUI frame OK");
                cx.quit()
            });
        }
        let running = self.session.is_some();
        div()
            .size_full()
            .flex()
            .flex_col()
            .p_6()
            .gap_4()
            .bg(rgb(0xf3f6f5))
            .text_color(rgb(0x18342f))
            .font_family("Microsoft JhengHei UI")
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_xl()
                            .font_weight(gpui::FontWeight::BOLD)
                            .child("v2rayN  /  Rust"),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .when(!running, |bar| {
                                bar.child(button("開啟 guiNDB.db", false).on_click(cx.listener(
                                    |s, _, _, cx| {
                                        s.open();
                                        cx.notify()
                                    },
                                )))
                            })
                            .child(button(self.engine.name(), false).on_click(cx.listener(
                                |s, _, _, cx| {
                                    if s.session.is_none() {
                                        s.engine = match s.engine {
                                            Engine::Xray => Engine::Sing,
                                            Engine::Sing => Engine::Xray,
                                        };
                                        cx.notify()
                                    }
                                },
                            )))
                            .child(
                                button(if running { "停止" } else { "啟動" }, true).on_click(
                                    cx.listener(|s, _, _, cx| {
                                        s.toggle();
                                        cx.notify()
                                    }),
                                ),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .justify_between()
                    .text_sm()
                    .text_color(rgb(0x45645d))
                    .child(format!("節點清單   ·   {} 筆", self.rows.len()))
                    .child("本機 SOCKS5    127.0.0.1 : 17808"),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .bg(rgb(0xffffff))
                    .rounded_lg()
                    .overflow_hidden()
                    .when(self.rows.is_empty(), |el| {
                        el.child(
                            div()
                                .size_full()
                                .flex()
                                .flex_col()
                                .items_center()
                                .justify_center()
                                .gap_3()
                                .child("開啟 v2rayN 節點資料庫")
                                .child(
                                    div().text_sm().text_color(rgb(0x52756a)).child(
                                        "請從 guiConfigs 選擇 guiNDB.db。程式只會讀取資料。",
                                    ),
                                ),
                        )
                    })
                    .when(!self.rows.is_empty(), |el| {
                        el.child(
                            uniform_list(
                                "profiles",
                                self.rows.len(),
                                cx.processor(|s, range: std::ops::Range<usize>, _, cx| {
                                    range
                                        .map(|i| {
                                            let p = &s.rows[i];
                                            div()
                                                .id(i)
                                                .h(px(46.))
                                                .px_4()
                                                .flex()
                                                .items_center()
                                                .gap_3()
                                                .cursor_pointer()
                                                .text_sm()
                                                .border_b_1()
                                                .border_color(rgb(0xeaf0ef))
                                                .bg(rgb(if s.selected == Some(i) {
                                                    0xd4eee4
                                                } else {
                                                    0xffffff
                                                }))
                                                .hover(|style| style.bg(rgb(0xe5f2ed)))
                                                .child(
                                                    div().w(px(46.)).child(format!("{:03}", i + 1)),
                                                )
                                                .child(
                                                    div()
                                                        .w(px(120.))
                                                        .text_color(rgb(0x146954))
                                                        .child(p.protocol()),
                                                )
                                                .child(div().flex_1().truncate().child(
                                                    if p.name.is_empty() {
                                                        "未命名".into()
                                                    } else {
                                                        p.name.clone()
                                                    },
                                                ))
                                                .child(format!("{}   /   {}", p.network, p.port))
                                                .on_click(cx.listener(move |s, _, _, cx| {
                                                    if s.session.is_none() {
                                                        s.selected = Some(i);
                                                        s.status =
                                                            "已選取節點。點擊核心名稱可切換核心。"
                                                                .into();
                                                        cx.notify()
                                                    }
                                                }))
                                        })
                                        .collect::<Vec<_>>()
                                }),
                            )
                            .size_full(),
                        )
                    }),
            )
            .child(
                div()
                    .flex()
                    .justify_between()
                    .text_sm()
                    .child(self.status.clone())
                    .child("不變更系統代理"),
            )
    }
}
pub fn run() {
    Application::new().run(|cx: &mut App| {
        cx.on_window_closed(|cx| {
            if cx.windows().is_empty() {
                cx.quit()
            }
        })
        .detach();
        let bounds = Bounds::centered(None, size(px(900.), px(570.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            |_, cx| {
                cx.new(|cx: &mut Context<Panel>| {
                    cx.on_app_quit(|s, _| {
                        s.session.take();
                        async {}
                    })
                    .detach();
                    cx.spawn(async move |this, cx| {
                        loop {
                            cx.background_executor()
                                .timer(Duration::from_millis(500))
                                .await;
                            if this
                                .update(cx, |s, cx| {
                                    if s.session.as_mut().is_some_and(|a| !a.alive()) {
                                        s.session = None;
                                        s.status = "核心已退出，請檢查連接埠與設定".into();
                                        cx.notify()
                                    }
                                })
                                .is_err()
                            {
                                break;
                            }
                        }
                    })
                    .detach();
                    Panel {
                        rows: if std::env::args().nth(1).as_deref() == Some("--ui-smoke") {
                            vec![Profile::demo(4), Profile::demo(6)]
                        } else {
                            vec![]
                        },
                        selected: None,
                        engine: Engine::Xray,
                        session: None,
                        status: "待命".into(),
                    }
                })
            },
        )
        .unwrap();
        cx.activate(true);
    });
}
