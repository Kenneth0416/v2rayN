use super::view::btn;
use super::*;
use std::{
    io::Write,
    path::PathBuf,
    process::{Command, Stdio},
    sync::mpsc,
    time::Instant,
};
mod feed_input;
pub(super) mod feeds;
mod manual;
mod pac;
mod subgroups;
mod workflow;
type FeedResult = Result<(String, Vec<Profile>), &'static str>;
#[derive(Default)]
pub(super) struct Tools {
    pub(super) policy: Option<serde_json::Value>,
    pub(super) temporary_tun_dns: bool,
    unchanged: bool,
    proxy: bool,
    cleared: bool,
    pac: Option<pac::Pac>,
    pac_path: Option<PathBuf>,
    hot: Option<[String; 5]>,
    recording: Option<usize>,
    saved: [String; 5],
    feed: Option<mpsc::Receiver<FeedResult>>,
    feed_cancel: std::sync::Arc<std::sync::atomic::AtomicBool>,
    sources: Vec<String>,
    prefs: HashMap<String, feeds::Prefs>,
    draft: Option<feeds::Prefs>,
    draft_url: String,
    editing_from_group: bool,
    move_rows: Vec<usize>,
    feed_input: Option<feed_input::Input>,
    pick_previous: Option<bool>,
    draft_origin: Option<(usize, String)>,
    feed_menu: bool,
    pending_delete: Vec<(usize, String)>,
    feed_selection: Vec<usize>,
    feed_anchor: Option<usize>,
    share_request: Option<(usize, String)>,
    flow: feeds::Flow,
    flow_open: bool,
    workflow: workflow::Workflow,
    index: usize,
    next: Option<Instant>,
    scheduled_at: Option<i64>,
    loaded: bool,
}
fn unix_seconds() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}

fn remaining_interval(interval: Duration, updated_at: i64, now: i64) -> Duration {
    // A future timestamp from another machine must not stall the schedule.
    let elapsed = now.saturating_sub(updated_at.max(0)).max(0) as u64;
    interval.saturating_sub(Duration::from_secs(elapsed))
}

#[test]
fn scheduled_refresh_uses_last_update_seconds() {
    let interval = Duration::from_secs(120);
    assert_eq!(remaining_interval(interval, 0, 1000), Duration::ZERO);
    assert_eq!(remaining_interval(interval, 880, 1000), Duration::ZERO);
    assert_eq!(
        remaining_interval(interval, 940, 1000),
        Duration::from_secs(60)
    );
    assert_eq!(remaining_interval(interval, i64::MAX, 1000), interval);
    assert_eq!(remaining_interval(interval, i64::MIN, 1000), Duration::ZERO);
}
impl Tools {
    fn schedule_due(&self, now: Instant) -> bool {
        self.draft.is_none()
            && self.pending_delete.is_empty()
            && self.share_request.is_none()
            && !self.flow_open
            && self.next.is_some_and(|v| now >= v)
    }
}
#[test]
fn draft_only_pauses_scheduled_refresh() {
    let now = Instant::now();
    let mut t = Tools {
        next: Some(now),
        draft: Some(Default::default()),
        ..Default::default()
    };
    assert!(!t.schedule_due(now));
    t.draft = None;
    assert!(t.schedule_due(now));
}
fn command(name: &str) -> Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let mut cmd = Command::new(name);
        cmd.creation_flags(0x08000000);
        cmd
    }
    #[cfg(not(windows))]
    Command::new(name)
}
fn verified_mixed_input(p: &Profile, port: u16) -> bool {
    p.extra["trusted"] == true
        && p.extra["engine"] == "Xray"
        && p.extra["prePort"] == 0
        && p.extra["snapshot"]["inbounds"]
            .as_array()
            .is_some_and(|inputs| {
                inputs.iter().any(|input| {
                    input["listen"] == "127.0.0.1"
                        && input["port"] == port
                        && input["protocol"] == "mixed"
                        && input["settings"]["auth"] == "noauth"
                })
            })
}
fn proxy(action: &str, port: u64) -> bool {
    apply_proxy(action, port, None, None)
}
fn apply_proxy(action: &str, port: u64, pac: Option<&pac::Pac>, pid: Option<u32>) -> bool {
    let Ok(path) = std::env::current_exe() else {
        return false;
    };
    let script = path.with_file_name("scripts").join("network-proxy.ps1");
    let mut cmd = command("pwsh");
    cmd.args(["-NoProfile", "-NonInteractive", "-File"])
        .arg(script)
        .args(["-Action", action, "-Port", &port.to_string()]);
    if let Some(id) = pid {
        cmd.args(["-CorePid", &id.to_string()]);
    }
    if action == "Enable" {
        options::current().proxy_args(&mut cmd);
    }
    if let Some(p) = pac {
        cmd.args(["-PacPort", &p.port.to_string(), "-Token", &p.token]);
    }
    cmd.stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|v| v.success())
}
fn location() -> Option<PathBuf> {
    Some(
        PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
            .join("v2rayN-rs")
            .join("sources.v2vault"),
    )
}
fn save_sources(
    urls: &[String],
    prefs: &HashMap<String, feeds::Prefs>,
) -> Result<(), &'static str> {
    let path = location().ok_or("需要 Windows")?;
    persist_sources(&path, urls, prefs)
}
pub(super) fn persist_sources(
    path: &std::path::Path,
    urls: &[String],
    prefs: &HashMap<String, feeds::Prefs>,
) -> Result<(), &'static str> {
    if urls.len() > 100000 || read_sources(path)?.len() > urls.len() {
        return Err("來源清單已變動");
    }
    let dir = path.parent().ok_or("無效路徑")?;
    std::fs::create_dir_all(dir).map_err(|_| "目錄無法建立")?;
    let tmp = tempfile::tempdir_in(dir).map_err(|_| "無法寫入")?;
    let file = tmp.path().join("sources");
    let rows = urls
        .iter()
        .map(|url| {
            let mut p = Profile::demo(0);
            p.password = url.clone();
            p.extra = serde_json::to_value(prefs.get(url)).unwrap();
            p
        })
        .collect::<Vec<_>>();
    crate::vault::save(&file, &rows)?;
    std::fs::rename(file, path).map_err(|_| "無法更新訂閱清單")
}
pub(super) fn valid(url: &str) -> bool {
    !url.chars()
        .any(|c| c.is_control() || c.is_whitespace() || matches!(c, '"' | '\\'))
        && url::Url::parse(url).is_ok_and(|u| {
            u.scheme() == "https"
                && u.host().is_some()
                && u.username().is_empty()
                && u.password().is_none()
                && u.fragment().is_none()
        })
}
fn fetch(url: String, proxied: bool, port: u16, p: &feeds::Prefs) -> FeedResult {
    if !valid(&url) {
        return Err("需要 HTTPS 訂閱網址");
    }
    let input = p.input(&url)?;
    let mut cmd = command("curl.exe");
    cmd.args([
        "-q",
        "--silent",
        "--globoff",
        "--fail",
        "--proto",
        "=https",
        "--max-time",
        "30",
        "--max-filesize",
        "8388608",
        "--config",
        "-",
        "--write-out",
        "%{http_code}",
    ]);
    if proxied {
        cmd.args([
            "--proxy",
            &format!("socks5h://127.0.0.1:{port}"),
            "--noproxy",
            "",
        ]);
    } else {
        cmd.args(["--noproxy", "*"]);
    }
    let mut child = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "找不到 curl.exe")?;
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .map_err(|_| "輸入失敗")?;
    let res = child.wait_with_output().map_err(|_| "訂閱失敗")?;
    if !res.status.success() || !res.stdout.ends_with(b"200") {
        return Err("無法下載訂閱，原有節點保留");
    }
    let text = std::str::from_utf8(&res.stdout[..res.stdout.len() - 3]).map_err(|_| "編碼不符")?;
    let list = batch::parse_text(text)?;
    Ok((url, list))
}
impl Panel {
    pub(super) fn editing_feed(&self) -> bool {
        self.tools.draft.is_some()
    }
    pub(super) fn proxy_action(&self) -> Option<&'static str> {
        if self.tools.unchanged {
            Some("unchanged")
        } else if self.tools.cleared {
            Some("clear")
        } else if self.tools.pac.is_some() {
            Some("pac")
        } else if self.tools.proxy {
            Some("enable")
        } else {
            None
        }
    }
    pub(super) fn proxy_label(&self) -> &'static str {
        match self.proxy_action() {
            Some("clear") => "代理 · 已清除",
            Some("pac") => "代理 · PAC",
            Some("enable") => "代理 · 自動",
            Some("unchanged") => "代理 · 不變更",
            _ => match options::current().imported_proxy {
                Some(0) => "代理 ▾ 原設定清除（未套用）",
                Some(1) => "代理 ▾ 原設定自動（未套用）",
                Some(2) => "代理 ▾ 原設定不變更",
                Some(3) => "代理 ▾ 原設定 PAC（未套用）",
                _ => "系統代理 ▾",
            },
        }
    }
    pub(super) fn restore_proxy(&mut self) -> bool {
        if self.tools.proxy && !proxy("Restore", 17809) {
            self.status = "系統代理還原失敗，請確認 Windows 設定".into();
            return false;
        }
        self.tools.proxy = false;
        self.tools.cleared = false;
        self.tools.pac = None;
        true
    }
    pub(super) fn policy(&self) -> serde_json::Value {
        self.tools
            .policy
            .clone()
            .or_else(|| crate::OPTIONS.get().cloned())
            .unwrap_or_default()
    }
    pub(super) fn apply_profile_options(
        &self,
        i: usize,
        cfg: &mut serde_json::Value,
    ) -> Result<(), &'static str> {
        let p = self.effective(i)?;
        if p.kind == 2 && p.extra["prePort"].as_u64().unwrap_or_default() == 0 {
            return Ok(());
        }
        self.options.apply(cfg, self.engine)?;
        self.templates.apply(self.engine, cfg)
    }
    pub(super) fn source_pref(&self, i: usize) -> Option<&feeds::Prefs> {
        self.rows[i]
            .group
            .checked_sub(1)
            .and_then(|id| self.tools.sources.get(id))
            .and_then(|url| self.tools.prefs.get(url))
    }
    fn effective(&self, i: usize) -> Result<Profile, &'static str> {
        let mut p = crate::groups::resolve(&self.rows[i], &self.rows)?;
        if let Some(pref) = self.source_pref(i) {
            p = pref.chain(p, &self.rows)?
        }
        Ok(p)
    }
    pub(super) fn node_config(&self, i: usize) -> Result<serde_json::Value, &'static str> {
        self.engine
            .configured(&self.effective(i)?, self.options.port(), &self.policy())
    }
    pub(super) fn start_node(&mut self, i: usize) -> Result<Session, &'static str> {
        if tun() && matches!(self.engine, Engine::Xray) && self.options.legacy() {
            let profile = self.effective(i)?;
            return options::start_legacy(self, &profile);
        }
        let mut cfg = self.node_config(i)?;
        self.apply_profile_options(i, &mut cfg)?;
        if self.rows[i].kind != 2 {
            self.options.apply_lan(&mut cfg, self.engine)?;
        } else if self.options.lan_label().is_some() {
            return Err("使用完整自訂設定時請關閉 LAN");
        }
        self.options
            .traffic
            .configure(&mut cfg, self.engine, &self.rows[i])?;
        self.engine.validate(&cfg)?;
        self.engine.spawn_profile(&self.effective(i)?, &cfg)
    }
    fn interval(&self) -> Duration {
        self.tools
            .sources
            .get(self.tools.index)
            .and_then(|u| self.tools.prefs.get(u))
            .cloned()
            .unwrap_or_default()
            .interval()
    }
    fn feed_start(&mut self, url: String, proxied: bool) {
        self.feed_work(url, proxied, feeds::Flow::default())
    }
    fn feed_work(&mut self, url: String, proxied: bool, flow: feeds::Flow) {
        self.sources();
        if !self.tools.loaded {
            return;
        }
        let prefs = self.tools.prefs.get(&url).cloned().unwrap_or_default();
        let engine = prefs.core(self.engine);
        if self.tools.feed.is_some() {
            self.status = "更新進行中".into();
            return;
        }
        if !valid(&url) {
            self.status = "請將 HTTPS 訂閱網址放到剪貼簿".into();
            return;
        }
        if proxied && self.session.is_none() {
            self.status = "請先啟用節點".into();
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.tools.feed = Some(rx);
        self.tools.feed_cancel = Default::default();
        let cancel = self.tools.feed_cancel.clone();
        self.status = "正在下載訂閱".into();
        let port = self.options.port();
        std::thread::spawn(move || {
            let _ = tx.send(feeds::run(url, proxied, port, prefs, flow, engine, &cancel));
        });
    }
    pub(super) fn service_poll(&mut self, cx: &mut Context<Self>) {
        if self.tools.schedule_due(Instant::now())
            && self.session.is_none()
            && self.tools.feed.is_none()
        {
            self.tools.next = Some(Instant::now() + self.interval());
            if let Some(url) = self.tools.sources.get(self.tools.index) {
                self.feed_start(url.clone(), false);
                if self.tools.feed.is_some() {
                    self.tools.scheduled_at = Some(unix_seconds());
                }
            }
        }
        if self.editor.is_none()
            && self.custom.is_none()
            && !matches!(self.page, "builder" | "pick")
            && self.popup.is_empty()
            && let Some(res) = self.tools.feed.as_ref().and_then(|rx| match rx.try_recv() {
                Ok(res) => Some(res),
                Err(mpsc::TryRecvError::Empty) => None,
                Err(mpsc::TryRecvError::Disconnected) => Some(Err("更新程序已中斷，保留原節點")),
            })
        {
            self.tools.feed = None;
            let scheduled_at = self.tools.scheduled_at.take();
            if self
                .tools
                .feed_cancel
                .load(std::sync::atomic::Ordering::Relaxed)
            {
                self.status = "已取消更新，未套用目前來源及剩餘工作".into();
                cx.notify();
                return;
            }
            let result = self.apply_feed(res, scheduled_at);
            let failed = result.is_err();
            if let Err(e) = result {
                self.status = e;
            }
            self.advance_workflow(failed);
            cx.notify()
        }
    }
    fn apply_feed(&mut self, res: FeedResult, scheduled_at: Option<i64>) -> Result<(), String> {
        let (url, mut list) = res.map_err(String::from)?;
        let mut sources = self.tools.sources.clone();
        if !sources.contains(&url) {
            sources.push(url.clone())
        }
        let n = sources.iter().position(|x| x == &url).unwrap() + 1;
        let old = self
            .rows
            .iter()
            .filter(|p| manual::replace_on_refresh(p, n))
            .cloned()
            .collect::<Vec<_>>();
        let saved = backup_group(n, &old).and_then(|_| {
            if let Some(timestamp) = scheduled_at {
                let mut prefs = self.tools.prefs.clone();
                prefs.entry(url.clone()).or_default().updated_at = timestamp;
                save_sources(&sources, &prefs)?;
                self.tools.prefs = prefs;
                Ok(())
            } else {
                save_sources(&sources, &self.tools.prefs)
            }
        });
        if let Err(e) = saved {
            return Err(format!("更新取消，原有節點保留 · {e}"));
        }
        self.tools.sources = sources;
        self.tools.draft = None;
        self.tools.feed_input = None;
        self.tools.feed_selection.clear();
        self.tools.feed_anchor = None;
        self.tools.share_request = None;
        if !self.tools.workflow.running() {
            self.tools.index = n - 1;
        }
        for p in &mut list {
            p.manual = false;
            p.group = n;
            if let Some(pref) = self.tools.prefs.get(&url) {
                p.group_name = pref.title.clone()
            }
        }
        let count = list.len();
        let current = self.active.and_then(|i| self.rows.get(i)).cloned();
        self.rows.retain(|p| !manual::replace_on_refresh(p, n));
        if self.tools.workflow.running() {
            self.batch = None;
            self.rows.extend(list);
        } else {
            self.append(list);
        }
        self.active = current.and_then(|active| {
            self.rows.iter().position(|p| {
                p.group == active.group
                    && p.host == active.host
                    && p.port == active.port
                    && p.name == active.name
            })
        });
        self.reset_metrics();
        self.selected = None;
        if !self.tools.workflow.running() {
            self.group = n;
        }
        self.refresh();
        self.status = if old.is_empty() {
            format!("訂閱 {n} 已更新，共 {count} 筆")
        } else {
            format!(
                "訂閱 {n} 已更新，共 {count} 筆 · 舊節點已備份至 subscription-{n}.previous.v2vault"
            )
        };
        Ok(())
    }
    #[cfg(windows)]
    pub(super) fn restore_hotkeys(&mut self) {
        match hotkeys::restore(&mut self.tools.saved) {
            Ok(keys) => self.keys = keys,
            Err(e) => self.status = e.into(),
        }
    }
    #[cfg(windows)]
    pub(super) fn hot_editing(&self) -> bool {
        self.page == "network"
            && self.tools.hot.is_some()
            && self.popup.is_empty()
            && self.editor.is_none()
            && self.custom.is_none()
    }
    #[cfg(windows)]
    pub(super) fn hot_draft(&self) -> Option<&[String; 5]> {
        self.tools.hot.as_ref()
    }
    #[cfg(windows)]
    pub(super) fn record_registered(&mut self, mask: usize) {
        if let Some(source) = hotkeys::actions(mask).next()
            && let Some(dst) = self.tools.recording.take()
            && let Some(draft) = self.tools.hot.as_mut()
        {
            draft[dst] = self.tools.saved[source].clone();
            self.status = "按儲存套用熱鍵".into();
        }
    }
    #[cfg(windows)]
    pub(super) fn record_hotkey(
        &mut self,
        ev: &gpui::KeyDownEvent,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.hot_editing() {
            return false;
        }
        if ev.keystroke.key == "escape" && ev.keystroke.modifiers == gpui::Modifiers::default() {
            if self.tools.recording.take().is_none() {
                self.tools.hot = None;
            }
        } else if let Some(i) = self.tools.recording {
            match hotkeys::capture(ev) {
                Ok(text) => {
                    self.tools.hot.as_mut().unwrap()[i] = text;
                    self.tools.recording = None;
                    self.status = "按儲存套用熱鍵".into();
                }
                Err(e) => self.status = e.into(),
            }
        }
        cx.notify();
        true
    }
    pub(super) fn open_workflow(&mut self) {
        self.sources();
        self.page = "feeds";
        if self.tools.draft.is_some() {
            self.status = "請先儲存或取消訂閱草稿".into();
        } else if !self.tools.flow_open {
            workflow::toggle(self);
        }
    }
    pub(super) fn service_action(&mut self, act: &str, cx: &mut Context<Self>) {
        if act == "subcancelqueue" {
            if self.tools.feed.is_some() {
                self.tools
                    .feed_cancel
                    .store(true, std::sync::atomic::Ordering::Relaxed);
                self.tools.workflow.cancel();
                self.status = "已停止佇列，等候目前請求結束".into();
            } else {
                self.status = "沒有進行中的訂閱更新".into();
            }
            return;
        }
        if matches!(
            act,
            "subupdateall" | "subupdateallvia" | "subupdategroup" | "subupdategroupvia"
        ) {
            self.start_subscription_update(act);
            return;
        }
        if act.starts_with("sub") && act != "subscribe" {
            feeds::action(self, act, cx);
            return;
        }
        match act {
            #[cfg(windows)]
            "hot" => {
                self.tools.recording = None;
                self.tools.hot = Some(self.tools.saved.clone());
            }
            "hotcancel" => {
                self.status = "已取消熱鍵編輯".into();
                self.tools.recording = None;
                self.tools.hot = None;
            }
            "hotreset" => {
                self.tools.recording = None;
                self.tools.hot = Some(Default::default());
            }
            "hot0" | "hot1" | "hot2" | "hot3" | "hot4" => {
                self.tools.recording = Some((act.as_bytes()[3] - b'0') as usize)
            }
            #[cfg(windows)]
            "hotsave" | "keys" => {
                let spec = if act == "hotsave" {
                    self.tools.hot.clone().ok_or("尚未編輯熱鍵")
                } else if self.keys.is_some() {
                    Ok(Default::default())
                } else {
                    let text = cx
                        .read_from_clipboard()
                        .and_then(|v| v.text())
                        .unwrap_or_default();
                    hotkeys::parse_list(&text)
                };
                self.status = match spec.and_then(|h| hotkeys::apply(&mut self.keys, &h).map(|_| h))
                {
                    Ok(h) => {
                        self.tools.saved = h;
                        self.tools.hot = None;
                        self.tools.recording = None;
                        if self.keys.is_some() {
                            "已儲存並啟用全域熱鍵"
                        } else {
                            "已清除全域熱鍵"
                        }
                    }
                    Err(e) => e,
                }
                .into()
            }
            "forget" if self.tools.feed.is_none() => {
                self.status = feeds::remove_selected(&mut self.tools, save_sources)
                    .err()
                    .unwrap_or("已刪除訂閱，保留原有節點")
                    .into();
            }
            "changefeed" if self.tools.feed.is_none() => {
                let value = cx
                    .read_from_clipboard()
                    .and_then(|v| v.text())
                    .unwrap_or_default()
                    .trim()
                    .to_owned();
                if !valid(&value) || self.tools.sources.contains(&value) {
                    self.status = "請複製有效且未重複的 HTTPS 網址".into()
                } else if let Some(source) = self.tools.sources.get_mut(self.tools.index) {
                    let old = std::mem::replace(source, value.clone());
                    let mut prefs = self.tools.prefs.clone();
                    if let Some(pref) = prefs.remove(&old) {
                        prefs.insert(value, pref);
                    }
                    if save_sources(&self.tools.sources, &prefs).is_ok() {
                        self.tools.prefs = prefs;
                        self.tools.next = None;
                        self.status = "已更換來源，請手動更新".into()
                    } else {
                        self.tools.sources[self.tools.index] = old;
                        self.status = "儲存失敗".into()
                    }
                }
            }
            "dns" | "block" | "direct" | "reset_rules" if self.session.is_none() && !tun() => {
                let mut v = self.policy();
                let text = cx
                    .read_from_clipboard()
                    .and_then(|c| c.text())
                    .unwrap_or_default();
                if act == "reset_rules" {
                    v = serde_json::json!({})
                } else if act == "dns" {
                    v["dns"] = serde_json::json!(text.trim())
                } else {
                    let items = text
                        .split(|c: char| c.is_whitespace() || c == ',')
                        .filter(|s| !s.is_empty())
                        .collect::<Vec<_>>();
                    if items.is_empty() {
                        self.status = "請先複製網域清單".into();
                        return;
                    }
                    v[act] = serde_json::json!(items);
                }
                if self
                    .engine
                    .configured(&Profile::demo(6), self.options.port(), &v)
                    .is_ok()
                {
                    self.tools.policy = Some(v);
                    self.status = "本次網路設定已更新，啟動時生效".into()
                } else {
                    self.status = "設定內容無效，保留原規則".into()
                }
            }
            "subscribe" => self.feed_start(
                cx.read_from_clipboard()
                    .and_then(|v| v.text())
                    .unwrap_or_default()
                    .trim()
                    .into(),
                false,
            ),
            "editgroup" => {
                self.sources();
                if self.tools.draft.is_some() {
                    self.page = "feeds";
                    self.status = "請先儲存或取消訂閱編輯".into();
                    return;
                }
                if self.tools.feed.is_some() {
                    self.status = "請等候更新完成".into();
                    return;
                }
                if let Some(index) = self
                    .group
                    .checked_sub(1)
                    .filter(|i| self.tools.sources.get(*i).is_some_and(|u| !u.is_empty()))
                {
                    let previous = self.tools.index;
                    self.tools.index = index;
                    self.page = "feeds";
                    feeds::action(self, "subedit", cx);
                    self.tools.index = previous;
                    self.tools.editing_from_group = self.tools.draft.is_some();
                } else {
                    self.status = "請選擇一個可編輯來源".into()
                }
            }
            "cycle" => {
                self.tools.next = None;
                if !self.tools.sources.is_empty() {
                    let n = self.tools.sources.len();
                    self.tools.feed_selection.clear();
                    self.tools.feed_anchor = None;
                    self.tools.share_request = None;
                    self.tools.index = (1..=n)
                        .map(|v| (v + self.tools.index) % n)
                        .find(|i| !self.tools.sources[*i].is_empty())
                        .unwrap_or(0)
                }
            }
            "update" | "via" => {
                if let Some(url) = self.tools.sources.get(self.tools.index) {
                    self.feed_start(url.clone(), act == "via")
                }
            }
            "auto" => {
                self.tools.next = if self.tools.next.is_some() {
                    None
                } else {
                    let interval = self.interval();
                    if interval.is_zero()
                        || self.tools.sources.get(self.tools.index).is_none_or(|s| {
                            !valid(s)
                                || self
                                    .tools
                                    .prefs
                                    .get(s)
                                    .is_some_and(|p| p.disabled || p.local)
                        })
                    {
                        self.status = "請先啟用訂閱，並設定大於零的更新間隔".into();
                        None
                    } else {
                        let url = &self.tools.sources[self.tools.index];
                        let updated_at = self.tools.prefs.get(url).map_or(0, |p| p.updated_at);
                        Some(
                            Instant::now()
                                + remaining_interval(interval, updated_at, unix_seconds()),
                        )
                    }
                }
            }
            "http" if self.session.is_none() => {
                let mut v = self.policy();
                if v["http_port"].is_number() {
                    v.as_object_mut().unwrap().remove("http_port");
                } else {
                    v["http_port"] = serde_json::json!(17809)
                }
                self.tools.policy = Some(v)
            }
            "load_policy" if self.session.is_none() => {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("JSON", &["json"])
                    .pick_file()
                {
                    match std::fs::read(path)
                        .ok()
                        .and_then(|v| serde_json::from_slice::<serde_json::Value>(&v).ok())
                    {
                        Some(v)
                            if v["tun"] != true
                                && !tun()
                                && self
                                    .engine
                                    .configured(&Profile::demo(6), self.options.port(), &v)
                                    .is_ok() =>
                        {
                            self.tools.policy = Some(v);
                            self.status = "規則已載入，啟動時生效".into()
                        }
                        _ => {
                            self.status =
                                "設定無效，請先關閉 TUN 並載入不含 TUN 的網路設定，再用狀態列開啟"
                                    .into()
                        }
                    }
                }
            }
            "pacfile" => {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("PAC", &["pac", "js"])
                    .pick_file()
                {
                    self.tools.pac_path = Some(path)
                }
            }
            "pacdefault" => self.tools.pac_path = None,
            "unchanged" => {
                self.tools.unchanged = true;
                self.status = "保留目前代理設定。停止核心仍會還原本程式的代理。".into()
            }
            "clear" | "enable" | "pac" => {
                if act != "clear" && self.session.is_none() {
                    self.toggle();
                    if self.session.is_none() {
                        return;
                    }
                }
                if act != "clear"
                    && self.active.is_some_and(|i| {
                        let p = &self.rows[i];
                        p.kind == 2 && !verified_mixed_input(p, self.options.port())
                    })
                    && self.policy()["http_port"].as_u64().is_none()
                {
                    self.status = "完整自訂設定需先確認 HTTP 入口".into();
                    return;
                }
                let port = self.policy()["http_port"]
                    .as_u64()
                    .unwrap_or(self.options.port().into());
                let next = if act == "pac" {
                    match pac::serve(port as u16, self.tools.pac_path.as_deref()) {
                        Ok(p) => Some(p),
                        Err(e) => {
                            self.status = e.into();
                            return;
                        }
                    }
                } else {
                    None
                };
                if !self.restore_proxy() {
                    return;
                }
                self.tools.unchanged = false;
                let action = match act {
                    "clear" => "Clear",
                    "pac" => "Pac",
                    _ => "Enable",
                };
                if apply_proxy(
                    action,
                    port,
                    next.as_ref(),
                    self.session.as_ref().map(Session::pid),
                ) {
                    self.tools.pac = next;
                    self.tools.proxy = true;
                    self.tools.cleared = act == "clear";
                    self.status = match act {
                        "clear" => "已清除系統代理，可還原先前設定",
                        "pac" => "本機 PAC 已啟動",
                        _ => "已自動設定系統代理",
                    }
                    .into();
                } else {
                    self.status = "代理設定失敗，請檢查核心入口、備份與 PowerShell 7".into()
                }
            }
            "restore" => {
                self.tools.unchanged = false;
                if proxy("Restore", 17809) {
                    self.tools.proxy = false;
                    self.tools.cleared = false;
                    self.tools.pac = None;
                    self.status = "已還原系統代理".into()
                } else {
                    self.status = "找不到可還原備份，或代理已被其他程式修改".into()
                }
            }
            _ => self.status = "請先停止核心或加入訂閱".into(),
        }
    }
    pub(super) fn service_view(&self, cx: &mut Context<Self>) -> gpui::Div {
        let row = || div().flex().gap_2().items_center();
        let body = div().flex().flex_col().flex_1().min_h_0().gap_2();
        if self.page == "feeds" {
            if self.tools.draft.is_some() || self.tools.flow_open {
                return feeds::render(self, cx);
            }
            if let Some((i, url)) = &self.tools.share_request {
                let host = url::Url::parse(url)
                    .ok()
                    .and_then(|u| u.host_str().map(String::from))
                    .unwrap_or_default();
                return body
                    .child(format!("分享訂閱 {} · {}", i + 1, host))
                    .child("完整網址與 QR 碼可能包含私人憑證。請確認周圍無人觀看。")
                    .child(
                        row()
                            .child(btn("subreveal", "顯示網址與 QR 碼", true, cx))
                            .child(btn("subcopyurl", "複製私密網址", false, cx))
                            .child(btn("subdismiss", "取消", false, cx)),
                    );
            }
            if !self.tools.pending_delete.is_empty() {
                return body
                    .child(format!(
                        "確定刪除 {} 個訂閱？已匯入的節點會保留。",
                        self.tools.pending_delete.len()
                    ))
                    .child(
                        row()
                            .child(btn("subconfirm", "確定刪除", true, cx))
                            .child(btn("subdismiss", "取消", false, cx)),
                    );
            }
            let label = self
                .tools
                .sources
                .get(self.tools.index)
                .and_then(|s| url::Url::parse(s).ok())
                .map(|u| {
                    format!(
                        "訂閱 {}    {}",
                        self.tools.index + 1,
                        u.host_str().unwrap_or("")
                    )
                })
                .unwrap_or("尚未新增訂閱".into());
            let body = body
                .child("複製 HTTPS 訂閱網址後加入。來源會以 Windows 帳號加密儲存。")
                .child(
                    row()
                        .child(btn("subadd", "新增", true, cx))
                        .child(btn("subscribe", "從剪貼簿加入", false, cx))
                        .child(btn("file", "匯入訂閱檔", false, cx)),
                )
                .child(label);
            if self.tools.sources.iter().all(String::is_empty) {
                return body.child(row().child(btn("feeds-back", "返回", false, cx)));
            }
            body.child(
                row()
                    .child(btn("changefeed", "用剪貼簿更換網址", false, cx))
                    .child(btn("subdelete", "刪除", false, cx)),
            )
            .child(
                row()
                    .child(btn("cycle", "切換來源", false, cx))
                    .child(btn("update", "直接更新", false, cx))
                    .when(self.tools.feed.is_some(), |row| {
                        row.child(btn("subcancelqueue", "取消更新", false, cx))
                    })
                    .child(btn("via", "透過代理更新", false, cx))
                    .child(btn(
                        "auto",
                        if self.tools.next.is_some() {
                            "停止自動更新"
                        } else {
                            "按間隔自動更新"
                        },
                        false,
                        cx,
                    )),
            )
            .child("自動更新只在本次執行、核心停止時更新選取的來源。")
            .child(feeds::render(self, cx))
        } else {
            if let Some(h) = &self.tools.hot {
                return body
                    .child("點選後按組合鍵或功能鍵。Delete 清空，Esc 取消。同一熱鍵會由上而下執行多個動作。")
                    .children(
                        [
                            ("hot0", "顯示視窗"),
                            ("hot1", "清除代理"),
                            ("hot2", "自動設定代理"),
                            ("hot3", "不變更代理"),
                            ("hot4", "PAC 模式"),
                        ]
                        .into_iter()
                        .enumerate()
                        .map(|(i, (id, label))| {
                            row()
                                .child(btn(id, label, self.tools.recording == Some(i), cx))
                                .child(if self.tools.recording == Some(i) {
                                    "請按下組合鍵…".into()
                                } else {
                                    h[i].clone()
                                })
                        }),
                    )
                    .child(
                        row()
                            .child(btn("hotreset", "重設", false, cx))
                            .child(btn("hotcancel", "取消", false, cx))
                            .child(btn("hotsave", "儲存", true, cx)),
                    );
            }
            body.child(format!(
                "本機 SOCKS5    127.0.0.1:{}      HTTP    {}",self.options.port(),
                self.policy()["http_port"]
                    .as_u64()
                    .map(|v| v.to_string())
                    .unwrap_or("共用混合埠".into())
            ))
            .child(
                row()
                    .child(btn("http", "切換獨立 HTTP 入口", false, cx))
                    .child(btn("load_policy", "載入 DNS 與路由 JSON", false, cx)).child(btn("templates","完整配置範本",false,cx)),
            )
            .child(format!("DNS  {}     直連 {} 條     封鎖 {} 條    ·    複製 IP 或換行分隔網域後按下列按鈕替換",self.policy()["dns"].as_str().unwrap_or("預設"),self.policy()["direct"].as_array().map_or(0,Vec::len),self.policy()["block"].as_array().map_or(0,Vec::len)))
.child(row().child(btn("dns","貼上 DNS",false,cx)).child(btn("direct","直連規則",false,cx)).child(btn("block","封鎖規則",false,cx)).child(btn("reset_rules","重設網路設定",false,cx)))
.child("系統代理會影響其他應用程式。選取節點後可直接啟用自動代理或 PAC。")
            .child(
                row()
                    .child(btn("clear","清除系統代理",self.tools.cleared,cx)).child(btn("enable", "自動設定", true, cx))
                    .child(btn("restore", "還原原有代理", false, cx)).child(btn("unchanged","不變更",self.tools.unchanged,cx)).child(btn("pac","啟用 PAC",false,cx)),
            )
            .child(row().child(btn("pacfile","選擇可信 PAC",false,cx)).child(btn("pacdefault","使用內建 PAC",false,cx)).child(self.tools.pac_path.as_ref().map(|v|v.display().to_string()).unwrap_or_else(||"內建 · 本機直連".into())))
.child("需 PowerShell 7。若程式異常退出，請重開後按還原。")
            .child("全域熱鍵   ·   顯示視窗、清除、自動設定、不變更與 PAC")
            .child("可複製三組或五組按鍵，例如 Ctrl+Alt+V, Ctrl+Alt+P, Ctrl+Alt+R")
            .child(row().child(btn("hot","設定全域熱鍵",false,cx)).child(btn("keys", "從剪貼簿儲存 ／ 清除", false, cx)))
        }
    }
    pub(super) fn append_import(&mut self, mut list: Vec<Profile>) {
        detach_groups(&mut list, &self.rows);
        self.append(list);
    }
    pub(super) fn sources(&mut self) {
        if self.tools.loaded
            || matches!(
                std::env::args().nth(1).as_deref(),
                Some("--demo" | "--ui-smoke")
            )
        {
            return;
        }
        if let Some(path) = location() {
            let rows = match read_sources(&path) {
                Ok(v) => v,
                Err(e) => {
                    self.status = format!("來源庫讀取失敗 · {e}");
                    return;
                }
            };
            self.tools.loaded = true;
            for p in &rows {
                if let Ok(prefs) = serde_json::from_value(p.extra.clone()) {
                    self.tools.prefs.insert(p.password.clone(), prefs);
                }
            }
            self.tools.sources = rows.into_iter().map(|p| p.password).collect();
            self.tools.index = self
                .tools
                .sources
                .iter()
                .position(|s| !s.is_empty())
                .unwrap_or_default();
        }
    }
}
#[test]
fn feed_url() {
    assert!(valid("https://example.invalid/sub"));
    assert!(!valid("http://example.invalid"));
    assert!(!valid("https://example.invalid/\n"))
}

fn backup_group(n: usize, old: &[Profile]) -> Result<(), &'static str> {
    if old.is_empty() {
        return Ok(());
    }
    let path = location()
        .ok_or("需要 Windows")?
        .with_file_name(format!("subscription-{n}.previous.v2vault"));
    let dir = path.parent().ok_or("目錄無效")?;
    std::fs::create_dir_all(dir).map_err(|_| "無法建立目錄")?;
    let tmp = tempfile::tempdir_in(dir).map_err(|_| "無法建立暫存檔")?;
    let file = tmp.path().join("backup");
    crate::vault::save(&file, old)?;
    std::fs::rename(file, path).map_err(|_| "無法備份原有節點")
}
fn read_sources(path: &std::path::Path) -> Result<Vec<Profile>, &'static str> {
    if !path.try_exists().map_err(|_| "來源庫無法存取")? {
        return Ok(vec![]);
    }
    let rows = crate::vault::load(path)?;
    if rows.iter().any(|r| {
        r.kind != 0
            || !(r.password.is_empty()
                || valid(&r.password)
                || feeds::is_local_key(&r.password) && r.extra["local"] == true)
            || (!r.extra.is_null()
                && serde_json::from_value::<feeds::Prefs>(r.extra.clone()).is_err())
    }) {
        return Err("來源庫異常，未覆寫");
    }
    Ok(rows)
}
fn detach_groups(rows: &mut [Profile], existing: &[Profile]) {
    let mut used = existing
        .iter()
        .map(|r| r.group)
        .collect::<std::collections::HashSet<_>>();
    let mut mapping = HashMap::new();
    let mut next = 100001usize;
    for p in rows.iter().filter(|p| p.group != 0) {
        mapping.entry(p.group).or_insert_with(|| {
            while used.contains(&next) {
                next += 1
            }
            used.insert(next);
            next
        });
    }
    for p in rows {
        if let Some(group) = mapping.get(&p.group) {
            p.group = *group
        }
        if matches!(p.kind, 101 | 102)
            && let Some(source) = p.extra["source"].as_u64()
        {
            p.extra["source"] = serde_json::json!(mapping.get(&(source as usize)));
        }
    }
}
#[test]
fn imported_groups_never_alias_live_sources() {
    let mut existing = Profile::demo(4);
    existing.group = 100001;
    let mut node = Profile::demo(5);
    node.group = 1;
    let mut group = Profile::demo(101);
    group.extra = serde_json::json!({"source":1});
    let mut imported = [node, group];
    detach_groups(&mut imported, &[existing]);
    assert_eq!(imported[0].group, 100002);
    assert_eq!(imported[1].extra["source"], 100002);
    assert_eq!(imported[1].group, 0);
}
#[test]
fn damaged_source_file_is_not_overwritten() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("sources.v2vault");
    std::fs::write(&p, b"damaged").unwrap();
    assert!(persist_sources(&p, &["https://example.invalid".into()], &HashMap::new()).is_err());
    assert_eq!(std::fs::read(&p).unwrap(), b"damaged");
}
