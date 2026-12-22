mod actions;
mod batch;
mod clash;
mod click_smoke;
mod custom;
mod dav;
mod diagnostic;
mod editor;
mod group;
#[cfg(windows)]
pub(crate) mod handoff;
#[cfg(windows)]
mod hotkeys;
mod logs;
#[cfg(windows)]
pub(crate) mod migration;
mod options;
mod picker;
mod rules;
mod system;
mod templates;
mod theme;
mod tools;
#[cfg(windows)]
mod tray;
mod tun_mode;
mod updates;
mod view;
mod workspace;
use crate::{Engine, Profile, engine::Session, profile};
use gpui::{
    App, Application, Bounds, Context, Window, WindowBounds, WindowOptions, div, prelude::*, px,
    rgb, size, uniform_list,
};
use std::collections::HashMap;
use std::time::Duration;
fn tun() -> bool {
    crate::engine::tun_authorized()
}
struct Panel {
    autosave: workspace::Autosave,
    smoke_page: usize,
    sorted: Option<(&'static str, bool)>,
    split: view::Split,
    rules: rules::Rules,
    options: options::Options,
    #[cfg(windows)]
    keys: Option<hotkeys::Hotkeys>,
    group: usize,
    layout: u8,
    tab: u8,
    connections: Vec<String>,
    last_check: std::time::Instant,
    picker: picker::Picker,
    builder: group::Group,
    templates: templates::Templates,
    updates: updates::Updates,
    theme: theme::Theme,
    tools: tools::Tools,
    focus: gpui::FocusHandle,
    marked: std::collections::BTreeSet<usize>,
    active: Option<usize>,
    editing: Option<usize>,
    custom: Option<custom::Custom>,
    dav: dav::Dav,
    editor: Option<editor::Editor>,
    test: Option<diagnostic::Test>,
    results: HashMap<usize, String>,
    query: String,
    typing: bool,
    scroll: gpui::UniformListScrollHandle,
    qr: String,
    popup: &'static str,
    page: &'static str,
    clash: clash::Clash,
    logs: logs::Logs,
    history: Vec<String>,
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
    hwnd: Option<usize>,
    #[cfg(windows)]
    _tray: Option<tray::Tray>,
}
impl Panel {
    fn refresh(&mut self) {
        self.visible = (0..self.rows.len())
            .filter(|i| {
                (self.group == 0 || self.group == self.rows[*i].group)
                    && self.filter.is_none_or(|k| self.rows[*i].kind == k)
                    && (self.query.is_empty()
                        || format!(
                            "{} {} {}",
                            self.rows[*i].name,
                            self.rows[*i].host,
                            self.rows[*i].protocol()
                        )
                        .to_lowercase()
                        .contains(&self.query.to_lowercase()))
            })
            .collect();
        self.marked
            .retain(|v| self.visible.binary_search(v).is_ok());
        if self.selected.is_some_and(|i| !self.visible.contains(&i)) {
            self.selected = None
        }
        self.autosave();
    }
    fn append(&mut self, list: Vec<Profile>) {
        self.batch = None;
        self.filter = None;
        self.status = format!("已加入 {} 筆節點。", list.len());
        self.page = "nodes";
        self.query.clear();
        self.group = 0;
        self.rows.extend(list);
        self.refresh()
    }
    fn import(&mut self, text: &str) {
        self.import_manual(text)
    }
    fn filter_next(&mut self) {
        let mut kinds = self.rows.iter().map(|p| p.kind).collect::<Vec<_>>();
        kinds.sort_unstable();
        kinds.dedup();
        self.filter = kinds.into_iter().find(|k| Some(*k) > self.filter);
        self.refresh()
    }
    fn poll(&mut self, cx: &mut Context<Self>) {
        self.service_poll(cx);
        self.flush_autosave();
        if options::poll(self) {
            cx.notify()
        }
        if updates::poll(self) {
            cx.notify()
        }
        if logs::poll(self) {
            cx.notify()
        }
        if self.options.traffic.poll(self.session.is_some()) {
            cx.notify()
        }
        if clash::poll(self) {
            cx.notify()
        }
        if self.tab == 2
            && self.options.traffic.endpoint().is_none()
            && self.last_check.elapsed() >= Duration::from_secs(2)
        {
            self.last_check = std::time::Instant::now();
            self.connections = self
                .session
                .as_ref()
                .map(|p| p.connections())
                .unwrap_or_default();
            cx.notify()
        }
        if self.history.last() != Some(&self.status) {
            self.history.push(self.status.clone());
            if self.history.len() > 500 {
                self.history.remove(0);
            }
            cx.notify()
        }
        if let Some(t) = &self.test {
            loop {
                match t.rx.try_recv() {
                    Ok((i, msg)) => {
                        self.results.insert(i, msg);
                        cx.notify()
                    }
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        self.test = None;
                        self.status = "測試已完成".into();
                        cx.notify();
                        break;
                    }
                    Err(_) => break,
                }
            }
        }
        if let Some(batch) = &mut self.batch {
            let before = batch.done;
            if batch.poll(&mut self.latency) {
                self.status = format!("完成 {} 筆 TCP 延遲測試，未驗證代理認證。", batch.done);
                self.batch = None;
                cx.notify()
            } else if batch.done != before {
                self.status = format!("延遲測試   {} / {}", batch.done, batch.total);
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
                    Ok(list) => self.append_import(list),
                    Err(msg) => self.status = msg.into(),
                }
                return;
            }
            match profile::load(&path) {
                Ok(list) => self.append_import(list),
                Err(_) => self.status = "讀取失敗，請確認資料庫版本。原清單保留。".into(),
            }
        }
    }
    fn file(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("節點、WireGuard 或 SIP008", &["txt", "conf", "sub", "json"])
            .pick_file()
        {
            match batch::parse_file(&path) {
                Ok(text) => self.import(&text),
                Err(_) => self.status = "請選擇 UTF-8 節點、WireGuard 或 SIP008 設定檔".into(),
            }
        }
    }
    fn toggle(&mut self) {
        if self.session.is_some() && !self.restore_proxy() {
            return;
        }
        if self.session.take().is_some() {
            self.active = None;
            self.status = "核心已停止".into();
            return;
        }
        let Some(i) = self.selected else {
            self.status = "請先選擇節點".into();
            return;
        };
        self.sources();
        if !tun() {
            let p = &self.rows[i];
            self.engine = if matches!(p.extra["engine"].as_str(), Some("Xray" | "sing-box")) {
                if p.extra["engine"] == Engine::Sing.name() {
                    Engine::Sing
                } else {
                    Engine::Xray
                }
            } else if p.kind == 101 {
                Engine::Sing
            } else if p.kind == 14 {
                self.options.preferred(14, self.engine)
            } else if crate::protocols::xray_only(p) {
                Engine::Xray
            } else {
                self.source_pref(i).map_or_else(
                    || self.options.preferred(p.kind, self.engine),
                    |pref| pref.core(self.options.preferred(p.kind, self.engine)),
                )
            };
        }
        if self.rows[i].kind == 14 && matches!(self.engine, Engine::Sing) {
            self.status =
                "內附 sing-box 不支援 masque-client，請到「設定 → 核心類型 → MASQUE」選擇 Xray"
                    .into();
            return;
        }
        match self.start_node(i) {
            Ok(session) => {
                self.active = self.selected;
                self.session = Some(session);
                self.autosave();
                self.status = "核心執行中，尚未驗證遠端連線".into()
            }
            Err(msg) => self.status = msg.into(),
        }
    }
}
fn core_exit_status(proxy_restored: bool, restore_status: &str) -> String {
    if proxy_restored {
        "核心已退出，請檢查連接埠與設定".into()
    } else {
        format!("核心已退出，{restore_status}")
    }
}

#[test]
fn core_exit_keeps_proxy_recovery_failure_visible() {
    let failure = "系統代理還原失敗，請確認 Windows 設定";
    assert_eq!(
        core_exit_status(false, failure),
        format!("核心已退出，{failure}")
    );
    assert_eq!(
        core_exit_status(true, "核心執行中"),
        "核心已退出，請檢查連接埠與設定"
    );
}

pub fn run() {
    #[cfg(windows)]
    {
        let warp = options::software_rendering();
        gpui::USE_WARP.store(warp, std::sync::atomic::Ordering::Relaxed);
        if warp {
            println!("Windows WARP requested")
        }
    }
    Application::new().run(|cx: &mut App| {
        cx.on_window_closed(|cx| {
            if cx.windows().is_empty() {
                cx.quit()
            }
        })
        .detach();
        let bounds = Bounds::centered(None, size(px(1200.), px(800.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(gpui::TitlebarOptions {
                    title: Some("v2rayN Rust".into()),
                    ..Default::default()
                }),
                ..Default::default()
            },
            |window, cx| {
                cx.new(|cx: &mut Context<Panel>| {
                    let focus = cx.focus_handle();
                    window.focus(&focus);
                    #[cfg(windows)]
                    {
                        let weak = cx.weak_entity();
                        window.on_window_should_close(cx, move |_, cx| {
                            weak.update(cx, |s, _| tray::allow_close(s)).unwrap_or(true)
                        });
                    }
                    cx.on_app_quit(|s, _| {
                        s.autosave();
                        s.flush_autosave();
                        s.restore_proxy();
                        s.session.take();
                        async {}
                    })
                    .detach();
                    cx.spawn_in(window, async move |this, cx| {
                        #[cfg(windows)]
                        let mut initial = true;
                        loop {
                            cx.background_executor()
                                .timer(Duration::from_millis(200))
                                .await;
                            if this
                                .update_in(cx, |s, _window, cx| {
                                    #[cfg(windows)]
                                    if initial {
                                        initial = false;
                                        if s.options.hide_startup()
                                            && s._tray.is_some()
                                            && !std::env::args().any(|v| {
                                                matches!(v.as_str(), "--demo" | "--ui-smoke")
                                            })
                                        {
                                            tray::hide(s)
                                        }
                                    }
                                    s.poll(cx);
                                    #[cfg(windows)]
                                    tray::poll(s, _window, cx);
                                    #[cfg(windows)]
                                    if let Some(mask) =
                                        s.keys.as_ref().and_then(|h| h.events.try_recv().ok())
                                    {
                                        if s.hot_editing() {
                                            if _window.is_window_active() {
                                                s.record_registered(mask);
                                            }
                                        } else {
                                            for idx in hotkeys::actions(mask) {
                                                if idx == 0 {
                                                    tray::toggle_visibility(s, _window, cx)
                                                } else {
                                                    s.service_action(hotkeys::ACTIONS[idx].1, cx)
                                                }
                                            }
                                        }
                                        cx.notify()
                                    }
                                    if s.session.as_mut().is_some_and(|a| !a.alive()) {
                                        let restored = s.restore_proxy();
                                        s.session = None;
                                        s.active = None;
                                        s.status = core_exit_status(restored, &s.status);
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
                    let mut panel = Panel {
                        autosave: Default::default(),
                        smoke_page: 0,
                        sorted: None,
                        split: view::Split::load(),
                        #[cfg(windows)]
                        keys: None,
                        picker: Default::default(),
                        builder: Default::default(),
                        templates: Default::default(),
                        updates: Default::default(),
                        theme: theme::Theme::load(),
                        tools: tools::Tools::default(),
                        rules: Default::default(),
                        options: Default::default(),
                        group: 0,
                        layout: 0,
                        tab: 0,
                        connections: vec![],
                        last_check: std::time::Instant::now(),
                        focus,
                        marked: Default::default(),
                        active: None,
                        editing: None,
                        custom: None,
                        dav: Default::default(),
                        editor: None,
                        test: None,
                        results: Default::default(),
                        query: String::new(),
                        typing: false,
                        scroll: Default::default(),
                        qr: String::new(),
                        popup: "",
                        page: "nodes",
                        clash: Default::default(),
                        logs: Default::default(),
                        history: vec![],
                        rows: if matches!(
                            std::env::args().nth(1).as_deref(),
                            Some("--ui-smoke" | "--demo")
                        ) {
                            crate::protocols::samples()
                        } else {
                            vec![]
                        },
                        selected: None,
                        batch: None,
                        latency: HashMap::new(),
                        visible: if matches!(
                            std::env::args().nth(1).as_deref(),
                            Some("--ui-smoke" | "--demo")
                        ) {
                            vec![0, 1, 2, 3]
                        } else {
                            vec![]
                        },
                        filter: None,
                        #[cfg(windows)]
                        hwnd: tray::handle(window),
                        #[cfg(windows)]
                        _tray: tray::build(),
                        engine: if tun()
                            && !crate::OPTIONS
                                .get()
                                .is_some_and(|o| o["tun_engine"] == "xray")
                        {
                            Engine::Sing
                        } else {
                            Engine::Xray
                        },
                        session: None,
                        status: "待命".into(),
                    };
                    panel.layout = panel.options.layout();
                    if panel.layout == 2 {
                        panel.tab = 3
                    }
                    panel.resume(false);
                    panel.sources();
                    rules::resume_quick(&mut panel);
                    #[cfg(windows)]
                    panel.restore_hotkeys();
                    #[cfg(windows)]
                    if std::env::args().nth(1).as_deref() == Some("--start-selected")
                        && panel.selected.is_some()
                    {
                        panel.toggle();
                    }
                    panel
                })
            },
        )
        .unwrap();
        cx.activate(true);
    });
}
