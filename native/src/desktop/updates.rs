use super::view::btn;
use super::*;
use serde_json::Value;
use std::{
    process::{Command, Stdio},
    sync::mpsc,
    time::Instant,
};
#[derive(Default)]
pub(super) struct Updates {
    via: bool,
    beta: bool,
    auto: bool,
    rows: Vec<String>,
    rx: Option<mpsc::Receiver<Vec<String>>>,
    last: Option<Instant>,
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
fn check(s: &mut Panel) {
    let u = &mut s.updates;
    if u.rx.is_some() {
        return;
    }
    u.last = Some(Instant::now());
    if u.via && s.session.is_none() {
        s.status = "請先啟動代理".into();
        return;
    }
    let proxy = u.via.then_some(s.options.port());
    let beta = u.beta;
    let (tx, rx) = mpsc::channel();
    u.rx = Some(rx);
    std::thread::spawn(move || {
        let rows = manifest()
            .into_iter()
            .map(|m| {
                let repo = m["repo"].as_str().unwrap();
                let tag = m["tag"].as_str().unwrap();
                match query(repo, beta, proxy) {
                    Some(v) if v == tag => "與鎖定版一致".into(),
                    Some(v) => format!("可比較 {v}"),
                    None => "查詢失敗".into(),
                }
            })
            .collect();
        let _ = tx.send(rows);
    });
}
pub(super) fn poll(s: &mut Panel) -> bool {
    let u = &mut s.updates;
    if let Some(result) = u.rx.as_ref().map(|rx| rx.try_recv()) {
        match result {
            Err(mpsc::TryRecvError::Empty) => return false,
            Ok(rows) => u.rows = rows,
            Err(_) => s.status = "更新查詢中斷".into(),
        }
        u.rx = None;
        return true;
    }
    if u.auto
        && s.page == "updates"
        && u.last
            .is_none_or(|t| t.elapsed() >= Duration::from_secs(3600))
    {
        check(s);
        return true;
    }
    false
}
pub(super) fn render(s: &Panel, cx: &Context<Panel>) -> gpui::Div {
    let u = &s.updates;
    let toggle = |id: &'static str, active: bool| {
        div()
            .id(id)
            .cursor_pointer()
            .rounded_md()
            .px_3()
            .py_2()
            .bg(rgb(if active { 0xc8e0ff } else { 0xf2f6fe }))
            .child(id)
            .on_click(cx.listener(move |s, _, _, cx| {
                let u = &mut s.updates;
                match id {
                    "透過代理" => u.via = !u.via,
                    "預發行版" => u.beta = !u.beta,
                    "每小時更新列表" => u.auto = !u.auto,
                    _ => check(s),
                }
                cx.notify()
            }))
    };
    div().flex().flex_col().gap_3().child(format!("Rust {}    ·    檢查原版與核心的 GitHub 發行記錄",env!("CARGO_PKG_VERSION")))
 .child(div().flex().gap_2().child(toggle("透過代理",u.via)).child(toggle("預發行版",u.beta)).child(toggle("每小時更新列表",u.auto)).child(toggle(if u.rx.is_some(){"查詢中"}else{"立即檢查"},true)))
 .children(manifest().into_iter().enumerate().map(|(i,m)|{
 let repo=m["repo"].as_str().unwrap();let url=format!("https://github.com/{repo}/releases");
 div().flex().items_center().gap_3().p_3().bg(rgb(0xf5f8fe)).rounded_lg()
 .child(div().w(px(210.)).child(repo.to_string())).child(div().flex_1().child(format!("鎖定 {}    {}",m["tag"].as_str().unwrap(),u.rows.get(i).map_or("尚未查詢",String::as_str))))
 .child(div().id(("release",i)).text_color(rgb(0x1464ea)).cursor_pointer().child("查看版本 ↗").on_click(cx.listener(move|_,_,_,cx|cx.open_url(&url))))
 }))
 .child("僅比較最近 10 個發行版本。開啟自動更新時，只在本頁查詢。核心升級須通過雜湊及相容性測試。")
 .child(btn("help","返回說明",false,cx))
}
#[test]
fn stable_and_prerelease() {
    let raw=br#"[{"tag_name":"draft","prerelease":false,"draft":true},{"tag_name":"v2-rc","prerelease":true,"draft":false},{"tag_name":"v1","prerelease":false,"draft":false}]"#;
    assert_eq!(latest(raw, true).as_deref(), Some("v2-rc"));
    assert_eq!(latest(raw, false).as_deref(), Some("v1"));
    assert!(latest(b"not json", false).is_none());
    assert_eq!(manifest().len(), 3)
}
