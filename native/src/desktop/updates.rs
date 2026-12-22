use super::view::btn;
use super::*;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::{
    process::{Command, Stdio},
    sync::mpsc,
    time::Instant,
};
const ITEMS: [(&str, &str); 5] = [
    ("v2rayN", "2dust/v2rayN"),
    ("Xray", "XTLS/Xray-core"),
    ("mihomo", "MetaCubeX/mihomo"),
    ("sing_box", "SagerNet/sing-box"),
    ("GeoFiles", ""),
];
const GEO: usize = 4;
#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, PartialEq, Eq)]
struct Prefs {
    selected: [bool; 5],
    beta: [bool; 2],
    via: bool,
}
impl Default for Prefs {
    fn default() -> Self {
        Self {
            selected: [true; 5],
            beta: [false; 2],
            via: true,
        }
    }
}
fn isolated() -> bool {
    cfg!(test)
        || matches!(
            std::env::args().nth(1).as_deref(),
            Some("--demo" | "--ui-smoke")
        )
}
fn location() -> Option<PathBuf> {
    if isolated() {
        return None;
    }
    Some(
        PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
            .join("v2rayN-rs")
            .join("updates.json"),
    )
}
fn save(path: &Path, prefs: &Prefs) -> std::io::Result<()> {
    let dir = path.parent().ok_or(std::io::ErrorKind::NotFound)?;
    std::fs::create_dir_all(dir)?;
    let file = tempfile::NamedTempFile::new_in(dir)?;
    serde_json::to_writer(file.as_file(), prefs)?;
    file.as_file().sync_all()?;
    file.persist(path)?;
    Ok(())
}
fn load(path: &Path) -> Option<Prefs> {
    use std::io::Read;
    serde_json::from_reader(std::fs::File::open(path).ok()?.take(4096)).ok()
}
pub(super) struct Updates {
    prefs: Prefs,
    auto: bool,
    rows: [String; 5],
    rx: Option<mpsc::Receiver<(usize, String)>>,
    last: Option<Instant>,
    review: bool,
    local: [String; 5],
}
impl Default for Updates {
    fn default() -> Self {
        Self {
            prefs: location().as_deref().and_then(load).unwrap_or_default(),
            auto: false,
            rx: None,
            last: None,
            rows: std::array::from_fn(|_| "尚未查詢".into()),
            review: false,
            local: local_status(),
        }
    }
}
fn local_status() -> [String; 5] {
    let locks = manifest();
    let tag = |i: usize| {
        locks
            .iter()
            .find(|m| m["repo"] == ITEMS[i].1)
            .and_then(|m| m["tag"].as_str())
            .unwrap_or("未知")
    };
    let pinned = |i, e: Engine| {
        format!(
            "{} · {}",
            tag(i),
            if e.binary().is_ok() {
                "已找到"
            } else {
                "缺少核心"
            }
        )
    };
    let count = Engine::Xray.binary().ok().map_or(0, |exe| {
        ["geoip.dat", "geosite.dat"]
            .iter()
            .filter(|n| exe.with_file_name(n).is_file())
            .count()
    });
    [
        format!("上游基準 {}", tag(0)),
        pinned(1, Engine::Xray),
        "未隨附".into(),
        pinned(3, Engine::Sing),
        format!("Xray 資料檔 {count} / 2"),
    ]
}
fn manifest() -> Vec<Value> {
    serde_json::from_str(include_str!("../../compatibility.json")).unwrap()
}
fn latest(raw: &[u8], beta: bool) -> Option<String> {
    let v: Vec<Value> = serde_json::from_slice(raw).ok()?;
    v.iter()
        .filter(|r| r["draft"] == false && (beta || r["prerelease"] == false))
        .filter_map(|r| r["tag_name"].as_str())
        .find(|s| {
            s.len() < 64
                && !s.is_empty()
                && s.bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b".-_+".contains(&c))
        })
        .map(String::from)
}
fn query(repo: &str, beta: bool, proxy: Option<u16>) -> Option<String> {
    #[cfg(windows)]
    let mut cmd = {
        use std::os::windows::process::CommandExt;
        let mut c = Command::new(
            std::path::PathBuf::from(std::env::var_os("SystemRoot")?).join("System32/curl.exe"),
        );
        c.creation_flags(0x08000000);
        c
    };
    #[cfg(not(windows))]
    let mut cmd = Command::new("curl");
    cmd.args([
        "-q",
        "--silent",
        "--fail",
        "--max-time",
        "12",
        "--max-filesize",
        "8388608",
        "--proto",
        "=https",
        "--user-agent",
        "v2rayN-rs",
    ]);
    if let Some(port) = proxy {
        cmd.args([
            "--noproxy",
            "",
            "--proxy",
            &format!("socks5h://127.0.0.1:{port}"),
        ]);
    } else {
        cmd.args(["--noproxy", "*"]);
    }
    let response = cmd
        .arg(format!(
            "https://api.github.com/repos/{repo}/releases?per_page=10"
        ))
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !response.status.success() {
        return None;
    }
    latest(&response.stdout, beta)
}
type Job = (usize, bool, Option<u16>);
fn plan(prefs: &Prefs, port: Option<u16>) -> Result<Vec<Job>, &'static str> {
    if !prefs.selected.iter().any(|v| *v) {
        return Err("請先勾選要檢查的項目");
    }
    let proxy = if prefs.via && prefs.selected[..GEO].iter().any(|v| *v) {
        Some(port.ok_or("請先啟動代理，未改用直連")?)
    } else {
        None
    };
    Ok((0..ITEMS.len())
        .rev()
        .filter(|i| prefs.selected[*i])
        .map(|i| (i, prefs.beta.get(i).copied().unwrap_or(false), proxy))
        .collect())
}
fn check(s: &mut Panel, review: bool) {
    let u = &mut s.updates;
    if u.rx.is_some() {
        return;
    }
    u.last = Some(Instant::now());
    let jobs = match plan(&u.prefs, s.session.as_ref().map(|_| s.options.port())) {
        Ok(list) => list,
        Err(e) => {
            s.status = e.into();
            return;
        }
    };
    if isolated() {
        s.status = "示範模式不查詢外部服務".into();
        return;
    }
    u.local = local_status();
    u.review = review;
    for (i, _, _) in &jobs {
        u.rows[*i] = "查詢中…".into();
    }
    let (tx, rx) = mpsc::channel();
    u.rx = Some(rx);
    std::thread::spawn(move || {
        let locks = manifest();
        for (i, beta, proxy) in jobs {
            let repo = ITEMS[i].1;
            let result = if i == GEO {
                if review {
                    "請在設定中手動更新規則來源"
                } else {
                    "不支援僅檢查"
                }
                .into()
            } else {
                let pinned = locks
                    .iter()
                    .find(|m| m["repo"] == repo)
                    .and_then(|m| m["tag"].as_str());
                match query(repo, beta, proxy) {
                    Some(v) if pinned == Some(v.as_str()) => "與鎖定版一致".into(),
                    Some(v) => format!("發行版本 {v}"),
                    None => "查詢失敗".into(),
                }
            };
            if tx.send((i, result)).is_err() {
                return;
            }
        }
    });
}
pub(super) fn poll(s: &mut Panel) -> bool {
    let u = &mut s.updates;
    if let Some(rx) = u.rx.as_ref() {
        match rx.try_recv() {
            Err(mpsc::TryRecvError::Empty) => return false,
            Ok((i, msg)) => u.rows[i] = msg,
            Err(_) => {
                for row in &mut u.rows {
                    if row == "查詢中…" {
                        *row = "查詢已中斷".into();
                    }
                }
                u.rx = None;
                s.status = if u.review {
                    "已完成更新檢查，請核對發行頁。未下載或安裝。"
                } else {
                    "已結束版本查詢，請查看各項結果"
                }
                .into();
            }
        }
        return true;
    }
    if u.auto
        && s.page == "updates"
        && u.last
            .is_none_or(|t| t.elapsed() >= Duration::from_secs(3600))
    {
        check(s, false);
        return true;
    }
    false
}
#[derive(Clone, Copy)]
enum Action {
    Select(usize),
    Beta(usize),
    All,
    Via,
    Auto,
    Refresh,
    Check(bool),
}
fn act(s: &mut Panel, a: Action) {
    if s.updates.rx.is_some() {
        s.status = "請等待查詢完成".into();
        return;
    }
    let u = &mut s.updates;
    let prefs = &mut u.prefs;
    match a {
        Action::Check(review) => {
            check(s, review);
            return;
        }
        Action::Select(i) => prefs.selected[i] = !prefs.selected[i],
        Action::Beta(i) => {
            prefs.beta[i] = !prefs.beta[i];
            u.rows[i] = "尚未查詢".into();
        }
        Action::All => {
            let enabled = !prefs.selected.iter().all(|v| *v);
            prefs.selected.fill(enabled);
        }
        Action::Via => prefs.via = !prefs.via,
        Action::Auto => {
            u.auto = !u.auto;
            return;
        }
        Action::Refresh => {
            u.local = local_status();
            s.status = "已重新檢查本機檔案".into();
            return;
        }
    }
    u.review = false;
    if let Some(path) = location()
        && save(&path, prefs).is_err()
    {
        s.status = "偏好僅本次有效，無法寫入更新設定".into();
    }
}
pub(super) fn render(s: &Panel, cx: &Context<Panel>) -> gpui::Div {
    let u = &s.updates;
    let toggle = |i: usize, id: &'static str, action: Action, label: &'static str, active: bool| {
        super::click_smoke::target(div(), id)
            .id((id, i))
            .cursor_pointer()
            .rounded_md()
            .px_3()
            .py_2()
            .text_sm()
            .bg(rgb(if active { 0x1464ea } else { 0xeaf1fb }))
            .text_color(rgb(if active { 0xffffff } else { 0x153c72 }))
            .child(label)
            .on_click(cx.listener(move |p, _, _, cx| {
                act(p, action);
                cx.notify();
            }))
    };
    let row = || div().flex().items_center().gap_2();
    let all = u.prefs.selected.iter().all(|v| *v);
    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .gap_3()
        .child(
            row()
                .child(toggle(
                    0,
                    "update-all",
                    Action::All,
                    if all { "取消全選" } else { "全選" },
                    false,
                ))
                .child(toggle(
                    0,
                    "update-local",
                    Action::Refresh,
                    "重新整理本機狀態",
                    false,
                ))
                .child(toggle(
                    0,
                    "update-auto",
                    Action::Auto,
                    "本頁每小時檢查",
                    u.auto,
                ))
                .child(format!(
                    "Rust {} · 已選 {} / 5",
                    env!("CARGO_PKG_VERSION"),
                    u.prefs.selected.iter().filter(|v| **v).count()
                )),
        )
        .child(
            div()
                .id("lstCheckUpdates")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .children(ITEMS.iter().enumerate().map(|(i, &(name, repo))| {
                    let selected = u.prefs.selected[i];
                    row()
                        .p_2()
                        .border_b_1()
                        .border_color(rgb(0xe2e9f4))
                        .child(toggle(
                            i,
                            "togAutoRefresh",
                            Action::Select(i),
                            if selected { "✓ 已選" } else { "未選" },
                            selected,
                        ))
                        .child(div().w(px(110.)).when(i < 2, |v| {
                            v.child(toggle(
                                i,
                                "IsCheckPreRelease",
                                Action::Beta(i),
                                "含預發行版",
                                u.prefs.beta[i],
                            ))
                        }))
                        .child(div().w(px(100.)).child(name))
                        .child(div().w(px(190.)).truncate().child(u.local[i].clone()))
                        .child(div().flex_1().truncate().child(u.rows[i].clone()))
                        .when(i != GEO, |v| {
                            v.child(
                                div()
                                    .id(("release", i))
                                    .text_color(rgb(0x1464ea))
                                    .cursor_pointer()
                                    .child("發行頁 ↗")
                                    .on_click(cx.listener(move |_, _, _, cx| {
                                        cx.open_url(&format!("https://github.com/{repo}/releases"))
                                    })),
                            )
                        })
                })),
        )
        .child(if u.review {
            "更新預覽 · 請到各發行頁核對版本。鎖定核心需經雜湊及相容性驗證，此頁不安裝。"
        } else {
            "本機欄顯示鎖定版本與檔案是否存在。僅檢查所選項目最近 10 個 GitHub 發行版本。"
        })
        .child(
            row()
                .child(btn("help", "返回說明", false, cx))
                .child(div().flex_1())
                .child(toggle(
                    0,
                    "togEnableUpdateViaProxy",
                    Action::Via,
                    "透過代理",
                    u.prefs.via,
                ))
                .child(toggle(
                    0,
                    "btnCheckOnly",
                    Action::Check(false),
                    if u.rx.is_some() {
                        "查詢中…"
                    } else {
                        "僅檢查"
                    },
                    false,
                ))
                .child(toggle(
                    0,
                    "btnCheckUpdate",
                    Action::Check(true),
                    "檢查並更新（預覽）",
                    true,
                )),
        )
}
#[test]
fn stable_and_prerelease() {
    let raw=br#"[{"tag_name":"draft","prerelease":false,"draft":true},{"tag_name":"v2-rc","prerelease":true,"draft":false},{"tag_name":"v1","prerelease":false,"draft":false}]"#;
    assert_eq!(latest(raw, true).as_deref(), Some("v2-rc"));
    assert_eq!(latest(raw, false).as_deref(), Some("v1"));
    assert!(latest(b"not json", false).is_none());
    assert_eq!(manifest().len(), 3)
}

#[cfg(any(windows, test))]
pub(super) fn stage_import(config: &Value, dir: &Path) -> Result<(), &'static str> {
    fn get<'a>(obj: &'a Value, key: &str) -> &'a Value {
        obj.as_object()
            .and_then(|map| map.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)))
            .map(|(_, v)| v)
            .unwrap_or(&Value::Null)
    }
    let item = get(config, "CheckUpdateItem");
    if !item.is_object() {
        return Ok(());
    }
    let selected = get(item, "SelectedCoreTypes");
    let beta = get(item, "CheckPreReleaseCoreTypes");
    let has = |v: &Value, i: usize, default: bool| {
        v.as_array().map_or(default, |rows| {
            rows.iter()
                .filter_map(Value::as_str)
                .any(|s| s.eq_ignore_ascii_case(ITEMS[i].0))
        })
    };
    let prefs = Prefs {
        via: get(item, "UpdateViaProxy").as_bool().unwrap_or(true),
        selected: std::array::from_fn(|i| has(selected, i, true)),
        beta: std::array::from_fn(|i| has(beta, i, false)),
    };
    save(&dir.join("updates.json"), &prefs).map_err(|_| "無法保存更新偏好")
}

#[test]
fn respects_selection_and_proxy() {
    let mut prefs = Prefs {
        selected: [false, true, false, true, false],
        beta: [false, true],
        via: true,
    };
    assert!(plan(&prefs, None).is_err());
    assert_eq!(
        plan(&prefs, Some(12080)).unwrap(),
        vec![(3, false, Some(12080)), (1, true, Some(12080))]
    );
    prefs.via = false;
    assert_eq!(
        plan(&prefs, Some(12080)).unwrap(),
        vec![(3, false, None), (1, true, None)]
    );
    prefs.selected.fill(false);
    assert!(plan(&prefs, Some(12080)).is_err());
    prefs.via = true;
    prefs.selected[GEO] = true;
    assert_eq!(plan(&prefs, None).unwrap(), vec![(GEO, false, None)]);
}
#[test]
fn import_and_replace_update_preferences() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("updates.json");
    let input = serde_json::json!({"checkUpdateItem":{"updateViaProxy":false,"selectedCoreTypes":["Xray","sing_box","GeoFiles"],"checkPreReleaseCoreTypes":["Xray","mihomo"]}});
    stage_import(&input, dir.path()).unwrap();
    let prefs = load(&path).unwrap();
    assert_eq!(prefs.selected, [false, true, false, true, true]);
    assert_eq!(prefs.beta, [false, true]);
    assert!(!prefs.via);
    save(&path, &Prefs::default()).unwrap();
    assert_eq!(load(&path).unwrap(), Prefs::default());
    stage_import(
        &serde_json::json!({"CheckUpdateItem":{"SelectedCoreTypes":[]}}),
        dir.path(),
    )
    .unwrap();
    assert_eq!(load(&path).unwrap().selected, [false; 5]);
}
