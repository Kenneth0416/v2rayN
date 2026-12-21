mod batch;
#[cfg(windows)]
mod tray;
use crate::{Engine, Profile, engine::Session, profile};
use gpui::{
    App, Application, Bounds, Context, Window, WindowBounds, WindowOptions, div, prelude::*, px,
    rgb, size, uniform_list,
};
use std::collections::HashMap;
use std::time::Duration;
fn tun() -> bool {
    crate::OPTIONS.get().is_some_and(|o| o["tun"] == true)
}
struct Panel {
    rows: Vec<Profile>,
    selected: Option<usize>,
    engine: Engine,
    session: Option<Session>,
    status: String,
    batch: Option<batch::Batch>,
    latency: HashMap<usize, Option<u64>>,
    visible: Vec<usize>,
    filter: Option<i64>,
    #[cfg(windows)]
    _tray: Option<tray_icon::TrayIcon>,
}
impl Panel {
    fn refresh(&mut self) {
        self.visible = (0..self.rows.len())
            .filter(|i| self.filter.is_none_or(|k| self.rows[*i].kind == k))
            .collect();
        if self.selected.is_some_and(|i| !self.visible.contains(&i)) {
            self.selected = None
        }
    }
    fn append(&mut self, list: Vec<Profile>) {
        self.batch = None;
        self.filter = None;
        self.status = format!("已加入 {} 筆節點，本次變更只保留至關閉視窗。", list.len());
        self.rows.extend(list);
        self.refresh()
    }
    fn import(&mut self, text: &str) {
        match batch::parse_text(text) {
            Ok(rows) => self.append(rows),
            Err(err) => self.status = err.into(),
        }
    }
    fn filter_next(&mut self) {
        let mut kinds = self.rows.iter().map(|p| p.kind).collect::<Vec<_>>();
        kinds.sort_unstable();
        kinds.dedup();
        self.filter = kinds.into_iter().find(|k| Some(*k) > self.filter);
        self.refresh()
    }
    fn remove(&mut self) {
        if let Some(i) = self.selected.take() {
            self.batch = None;
            self.rows.remove(i);
            self.latency.clear();
            self.filter = None;
            self.refresh();
            self.status = "已從清單移除，原始檔案未變更。".into()
        } else {
            self.status = "請先選擇要移除的節點".into()
        }
    }
    fn probe(&mut self) {
        if self.batch.take().is_some() {
            self.status = "已取消延遲測試".into();
            return;
        }
        if self.visible.is_empty() {
            self.status = "沒有可測試的節點".into();
            return;
        }
        for i in &self.visible {
            self.latency.remove(i);
        }
        self.batch = Some(batch::Batch::start(&self.rows, &self.visible));
        self.status = "正在測試目前清單的 TCP 連線延遲".into()
    }
    fn poll(&mut self, cx: &mut Context<Self>) {
        if let Some(batch) = &mut self.batch {
            let before = batch.done;
            if batch.poll(&mut self.latency) {
                self.status = format!("完成 {} 筆 TCP 延遲測試，未驗證代理認證。", batch.done);
                self.batch = None;
                cx.notify()
            } else if batch.done != before {
                cx.notify()
            }
        }
    }
    #[cfg(windows)]
    fn save(&mut self) {
        if self.rows.is_empty() {
            self.status = "清單是空的，請先加入節點。".into();
            return;
        }
        if let Some(mut path) = rfd::FileDialog::new()
            .set_title("加密儲存全部節點（限目前 Windows 使用者）")
            .add_filter("加密節點清單", &["v2vault"])
            .set_file_name("profiles.v2vault")
            .save_file()
        {
            path.set_extension("v2vault");
            if path.exists() {
                self.status = "檔案已存在，請另選新名稱。".into();
                return;
            }
            self.status = match crate::vault::save(&path, &self.rows) {
                Ok(()) => format!("已加密儲存全部 {} 筆節點。", self.rows.len()),
                Err(msg) => msg.into(),
            }
        }
    }
    fn open(&mut self) {
        #[cfg(windows)]
        let dialog = rfd::FileDialog::new().add_filter("節點資料庫或加密清單", &["db", "v2vault"]);
        #[cfg(not(windows))]
        let dialog = rfd::FileDialog::new().add_filter("節點資料庫", &["db"]);
        if let Some(path) = dialog.pick_file() {
            #[cfg(windows)]
            if path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("v2vault"))
            {
                match crate::vault::load(&path) {
                    Ok(list) => self.append(list),
                    Err(msg) => self.status = msg.into(),
                }
                return;
            }
            match profile::load(&path) {
                Ok(list) => self.append(list),
                Err(_) => self.status = "讀取失敗，請確認資料庫版本。原清單保留。".into(),
            }
        }
    }
    fn file(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("訂閱文字", &["txt", "conf", "sub"])
            .pick_file()
        {
            match batch::parse_file(&path) {
                Ok(text) => self.import(&text),
                Err(_) => self.status = "請選擇 UTF-8 文字檔".into(),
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
                                #[cfg(windows)]
                                let bar = bar.child(button("儲存", false).on_click(cx.listener(
                                    |s, _, _, cx| {
                                        s.save();
                                        cx.notify()
                                    },
                                )));
                                bar.child(button("貼上節點", false).on_click(cx.listener(
                                    |s, _, _, cx| {
                                        if let Some(text) =
                                            cx.read_from_clipboard().and_then(|c| c.text())
                                        {
                                            s.import(&text)
                                        } else {
                                            s.status = "剪貼簿沒有文字".into()
                                        }
                                        cx.notify()
                                    },
                                )))
                                .child(button("訂閱檔", false).on_click(cx.listener(
                                    |s, _, _, cx| {
                                        s.file();
                                        cx.notify()
                                    },
                                )))
                                .child(
                                    button("開啟", false).on_click(cx.listener(|s, _, _, cx| {
                                        s.open();
                                        cx.notify()
                                    })),
                                )
                            })
                            .child(button(self.engine.name(), false).on_click(cx.listener(
                                |s, _, _, cx| {
                                    if s.session.is_none() {
                                        if tun() {
                                            s.status = "TUN 模式限定 sing-box".into();
                                            cx.notify();
                                            return;
                                        }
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
                    .items_center()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .when(!running, |bar| {
                                bar.child(button("切換協定", false).on_click(cx.listener(
                                    |s, _, _, cx| {
                                        s.filter_next();
                                        cx.notify()
                                    },
                                )))
                                .child(
                                    button("移除所選", false).on_click(cx.listener(
                                        |s, _, _, cx| {
                                            s.remove();
                                            cx.notify()
                                        },
                                    )),
                                )
                            })
                            .child(
                                button(
                                    if self.batch.is_some() {
                                        "取消測試"
                                    } else {
                                        "測試延遲"
                                    },
                                    false,
                                )
                                .on_click(cx.listener(
                                    |s, _, _, cx| {
                                        s.probe();
                                        cx.notify()
                                    },
                                )),
                            )
                            .child(if let Some(b) = &self.batch {
                                format!("TCP   {} / {}", b.done, b.total)
                            } else {
                                format!(
                                    "{}   ·   {} 筆",
                                    self.filter
                                        .and_then(|_| self.visible.first())
                                        .map(|i| self.rows[*i].protocol())
                                        .unwrap_or_else(|| "全部".into()),
                                    self.visible.len()
                                )
                            }),
                    )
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
                                .child("加入節點")
                                .child(div().text_sm().text_color(rgb(0x52756a)).child(
                                    "開啟節點清單或 guiNDB.db，也可貼上分享連結與訂閱內容。",
                                )),
                        )
                    })
                    .when(!self.rows.is_empty(), |el| {
                        el.child(
                            uniform_list(
                                "profiles",
                                self.visible.len(),
                                cx.processor(|s, range: std::ops::Range<usize>, _, cx| {
                                    range
                                        .map(|ix| {
                                            let i = s.visible[ix];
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
                                                .child(div().w(px(160.)).truncate().child(format!(
                                                    "{}   /   {}",
                                                    p.network, p.port
                                                )))
                                                .child(div().w(px(88.)).child(
                                                    match s.latency.get(&i) {
                                                        Some(Some(ms)) => format!("{ms} ms"),
                                                        Some(None) => "失敗".into(),
                                                        None => "—".into(),
                                                    },
                                                ))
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
                    .child(if tun() {
                        "自訂網路政策 · 啟動時啟用 TUN 路由"
                    } else if crate::OPTIONS.get().is_some() {
                        "已載入自訂網路政策"
                    } else {
                        "本機清單 · 不寫入資料庫"
                    }),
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
        let bounds = Bounds::centered(None, size(px(1020.), px(640.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            |window, cx| {
                cx.new(|cx: &mut Context<Panel>| {
                    cx.on_app_quit(|s, _| {
                        s.session.take();
                        async {}
                    })
                    .detach();
                    cx.spawn_in(window, async move |this, cx| {
                        loop {
                            cx.background_executor()
                                .timer(Duration::from_millis(200))
                                .await;
                            if this
                                .update_in(cx, |s, _window, cx| {
                                    s.poll(cx);
                                    #[cfg(windows)]
                                    tray::poll(s, _window, cx);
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
                        batch: None,
                        latency: HashMap::new(),
                        visible: if std::env::args().nth(1).as_deref() == Some("--ui-smoke") {
                            vec![0, 1]
                        } else {
                            vec![]
                        },
                        filter: None,
                        #[cfg(windows)]
                        _tray: tray::build(),
                        engine: if tun() { Engine::Sing } else { Engine::Xray },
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn filtering_removal_and_reset_keep_selection_consistent() {
        let mut panel = Panel {
            rows: vec![],
            selected: None,
            engine: Engine::Xray,
            session: None,
            status: String::new(),
            batch: None,
            latency: HashMap::new(),
            visible: vec![],
            filter: None,
            #[cfg(windows)]
            _tray: None,
        };
        panel.append(vec![Profile::demo(4), Profile::demo(6), Profile::demo(4)]);
        panel.selected = Some(1);
        panel.filter_next();
        assert_eq!(panel.visible, vec![0, 2]);
        assert!(panel.selected.is_none());
        panel.filter_next();
        assert_eq!(panel.visible, vec![1]);
        panel.selected = Some(1);
        panel.remove();
        assert_eq!(panel.visible, vec![0, 1]);
        assert!(panel.rows.iter().all(|p| p.kind == 4));
        panel.filter_next();
        panel.filter_next();
        assert!(panel.filter.is_none());
    }
}
