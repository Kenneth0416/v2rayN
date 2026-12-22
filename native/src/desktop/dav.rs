//! Optional WebDAV copy of the DPAPI workspace. Credentials are never included
//! in command arguments, filenames, the vault, or operation messages.
use super::{Engine, Panel, Profile, workspace};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use gpui::{Context, KeyDownEvent, div, prelude::*, rgb};
use std::{
    io::{Read, Write},
    path::Path,
    process::{Command, Stdio},
};

mod local;
type Result<T> = std::result::Result<T, &'static str>;
type Snapshot = (Vec<Profile>, u8, Engine);
const MAX: usize = 32 * 1024 * 1024;
const FILE: &str = "workspace.v2vault";
#[derive(Copy, Clone, Eq, PartialEq)]
enum Method {
    Check,
    Backup,
    Restore,
}
impl Method {
    fn verb(self) -> &'static str {
        match self {
            Self::Check => "PROPFIND",
            Self::Backup => "PUT",
            Self::Restore => "GET",
        }
    }
    fn limit(self) -> usize {
        if self == Self::Restore {
            MAX
        } else {
            128 * 1024
        }
    }
}
#[derive(Default)]
pub(super) struct Dav {
    fields: [String; 4],
    active: Option<usize>,
    message: String,
    busy: bool,
    local: Option<local::Pending>,
    confirm: Option<Method>,
    preview: Option<Snapshot>,
}
struct Request {
    method: Method,
    url: url::Url,
    authorization: String,
}
impl Request {
    fn new(fields: &[String; 4], method: Method) -> Result<Self> {
        let [address, user, pass, dir] = fields;
        if fields
            .iter()
            .any(|v| v.len() > 4096 || v.chars().any(char::is_control))
            || address.contains(['"', '\\'])
            || address.chars().any(char::is_whitespace)
        {
            return Err("請檢查網址與輸入字元");
        }
        let mut url = url::Url::parse(address).map_err(|_| "請填入 HTTPS 網址")?;
        if url.scheme() != "https"
            || !url.has_host()
            || url.query().is_some()
            || url.fragment().is_some()
            || !url.username().is_empty()
            || url.password().is_some()
        {
            return Err("僅限 HTTPS，網址不能包含帳密、查詢或片段");
        }
        if user.is_empty() || user.contains(':') || pass.is_empty() {
            return Err("需要帳號和密碼，帳號不能包含冒號");
        }
        {
            let mut path = url.path_segments_mut().map_err(|_| "無效的 WebDAV 路徑")?;
            path.pop_if_empty();
            for part in dir.split('/').filter(|s| !s.is_empty()) {
                if matches!(part, "." | "..") || part.contains(['\\', '%', '?', '#']) {
                    return Err("請使用相對目錄名稱，不支援跳轉或編碼字元");
                }
                path.push(part);
            }
            path.push(if method == Method::Check { "" } else { FILE });
        }
        Ok(Self {
            url,
            method,
            authorization: STANDARD.encode(format!("{user}:{pass}")),
        })
    }
    fn config(&self) -> String {
        format!(
            "url = \"{}\"\nheader = \"Authorization: Basic {}\"\n",
            self.url, self.authorization
        )
    }
    fn response(&self, mut bytes: Vec<u8>) -> Result<Vec<u8>> {
        if bytes.len() < 3 || bytes.len() > self.method.limit() + 3 {
            return Err("伺服器回應為空或過大");
        }
        let code = bytes.split_off(bytes.len() - 3);
        match (self.method, code.as_slice()) {
            (Method::Check, b"207")
            | (Method::Backup, b"200" | b"201" | b"204")
            | (Method::Restore, b"200") => Ok(bytes),
            (_, b"401" | b"403") => Err("認證失敗或權限不足"),
            (_, b"404" | b"409") => Err("請確認遠端目錄或工作區檔案存在"),
            _ => Err("WebDAV 回應異常，不跟隨重新導向"),
        }
    }
}
fn curl(req: &Request, upload: Option<&Path>) -> Result<Vec<u8>> {
    #[cfg(windows)]
    let mut cmd = {
        use std::os::windows::process::CommandExt;
        let root = std::env::var_os("SystemRoot").ok_or("無法取得系統目錄")?;
        let mut c = Command::new(std::path::PathBuf::from(root).join("System32/curl.exe"));
        c.creation_flags(0x08000000);
        c
    };
    #[cfg(not(windows))]
    let mut cmd = Command::new("curl");
    cmd.args([
        "-q",
        "--silent",
        "--globoff",
        "--proto",
        "=https",
        "--noproxy",
        "*",
        "--connect-timeout",
        "8",
        "--max-time",
        "45",
        "--max-filesize",
        &req.method.limit().to_string(),
        "--request",
        req.method.verb(),
        "--write-out",
        "%{http_code}",
        "--config",
        "-",
    ]);
    if req.method == Method::Check {
        cmd.args(["--header", "Depth: 0", "--header", "Content-Length: 0"]);
    }
    if let Some(path) = upload {
        cmd.arg("--upload-file").arg(path);
    }
    let mut child = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "無法啟動系統 curl")?;
    let mut data = vec![];
    let result = (|| {
        child
            .stdin
            .take()
            .ok_or("無法建立輸入管道")?
            .write_all(req.config().as_bytes())
            .map_err(|_| "無法送出請求")?;
        child
            .stdout
            .take()
            .ok_or("無法接收回應")?
            .take((req.method.limit() + 4) as u64)
            .read_to_end(&mut data)
            .map_err(|_| "無法接收資料")?;
        if data.len() > req.method.limit() + 3 {
            return Err("WebDAV 回應過大");
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = child.kill();
    }
    let status = child.wait().map_err(|_| "無法確認操作結果")?;
    result?;
    if !status.success() {
        return Err("WebDAV 連線、憑證、傳輸或檔案大小異常");
    }
    Ok(data)
}
fn transfer(
    req: Request,
    backup: Option<Snapshot>,
    send: impl FnOnce(&Request, Option<&Path>) -> Result<Vec<u8>>,
) -> Result<Option<Snapshot>> {
    let temp = tempfile::tempdir().map_err(|_| "無法建立暫存目錄")?;
    let file = temp.path().join(FILE);
    let upload = if req.method == Method::Backup {
        let (rows, layout, engine) = backup.ok_or("缺少工作區")?;
        if rows.is_empty() {
            return Err("不允許上傳空白工作區");
        }
        workspace::write(&file, &rows, layout, engine, None)?;
        Some(file.as_path())
    } else {
        None
    };
    let data = req.response(send(&req, upload)?)?;
    if req.method == Method::Restore {
        std::fs::write(&file, data).map_err(|_| "暫存工作區失敗")?;
        let snapshot = workspace::read(&file)?;
        if snapshot.0.is_empty() || snapshot.0.len() > 20_000 {
            return Err("工作區須為 1 至 20,000 筆");
        }
        Ok(Some((snapshot.0, snapshot.1, snapshot.2)))
    } else {
        Ok(None)
    }
}

fn launch(p: &mut Panel, cx: &mut Context<Panel>) -> Result<()> {
    let method = p.dav.confirm.take().ok_or("未選擇操作")?;
    let req = Request::new(&p.dav.fields, method)?;
    let snapshot = (method == Method::Backup).then(|| (p.rows.clone(), p.layout, p.engine));
    p.dav.fields[2].clear();
    p.dav.busy = true;
    p.dav.message = "傳輸中，逾時上限 45 秒".into();
    let task = cx
        .background_executor()
        .spawn(async move { transfer(req, snapshot, curl) });
    cx.spawn(async move |this, cx| {
        let result = task.await;
        let _ = this.update(cx, |p, cx| {
            p.dav.busy = false;
            p.dav.message = match result {
                Ok(Some(s)) => {
                    p.dav.preview = Some(s);
                    "已完成解密及格式檢查，尚未變更工作區".into()
                }
                Ok(None) if method == Method::Check => "WebDAV 目錄可存取".into(),
                Ok(None) => "已備份加密的工作區副本".into(),
                Err(e) => e.into(),
            };
            cx.notify();
        });
    })
    .detach();
    Ok(())
}
fn run(p: &mut Panel, key: &str, cx: &mut Context<Panel>) -> Result<()> {
    if p.dav.busy {
        return Ok(());
    }
    p.dav.active = None;
    match key {
        "local-save" | "local-open" | "local-apply" => return local::action(p, key, cx),
        "check" | "backup" | "restore" => {
            let method = match key {
                "check" => Method::Check,
                "backup" => Method::Backup,
                _ => Method::Restore,
            };
            let req = Request::new(&p.dav.fields, method)?;
            if method == Method::Backup && p.rows.is_empty() {
                return Err("沒有節點可備份");
            }
            p.dav.message = format!("{}  {}", method.verb(), req.url);
            p.dav.confirm = Some(method);
        }
        "confirm" => launch(p, cx)?,
        "cancel" => {
            p.dav.local = None;
            p.dav.confirm = None;
            p.dav.preview = None;
            p.dav.message = "已取消".into()
        }
        "apply" => {
            if p.session.is_some() || p.test.is_some() {
                return Err("請先停止核心及測試");
            }
            let (rows, layout, engine) = p.dav.preview.take().ok_or("尚無可還原的工作區")?;
            p.layout = layout;
            if layout == 2 {
                p.tab = 3
            }
            if !super::tun() {
                p.engine = engine
            }
            p.append_import(rows);
            p.dav = Dav::default();
            p.status = "已附加工作區，未覆寫本地快照或啟動核心".into()
        }
        "leave" => {
            p.dav = Dav::default();
            p.page = "nodes"
        }
        _ => {}
    }
    Ok(())
}
fn act(p: &mut Panel, key: &str, cx: &mut Context<Panel>) {
    if let Err(e) = run(p, key, cx) {
        p.dav.message = e.into()
    }
    cx.notify();
}
pub(super) fn key(p: &mut Panel, event: &KeyDownEvent, cx: &mut Context<Panel>) {
    let k = &event.keystroke;
    let d = &mut p.dav;
    if d.busy {
        return;
    }
    if k.key == "escape" {
        let action = if d.confirm.is_some() || d.preview.is_some() || d.local.is_some() {
            "cancel"
        } else {
            "leave"
        };
        act(p, action, cx);
        return;
    }
    if d.confirm.is_some() || d.preview.is_some() || d.local.is_some() {
        return;
    }
    if k.key == "tab" {
        d.active = Some(d.active.map_or(0, |i| (i + 1) % 4));
        cx.notify();
        return;
    }
    let Some(i) = d.active else { return };
    let text = &mut d.fields[i];
    match k.key.as_str() {
        "backspace" => {
            text.pop();
        }
        "delete" => text.clear(),
        "enter" => d.active = None,
        "v" if k.modifiers.control => {
            if let Some(s) = cx
                .read_from_clipboard()
                .and_then(|c| c.text())
                .filter(|v| v.len() <= 4096)
            {
                *text = s;
            }
        }
        _ if !k.modifiers.control && !k.modifiers.alt => {
            if let Some(value) = &k.key_char
                && text.len() + value.len() <= 4096
            {
                text.push_str(value)
            }
        }
        _ => return,
    }
    cx.notify();
}
pub(super) fn render(p: &Panel, cx: &mut Context<Panel>) -> impl IntoElement + 'static {
    let d = &p.dav;
    let button = |k: &'static str, label: &'static str, primary: bool| {
        div()
            .id(k)
            .rounded_md()
            .px_3()
            .py_2()
            .cursor_pointer()
            .bg(rgb(if primary { 0x1464ea } else { 0xe8f0fd }))
            .text_color(rgb(if primary { 0xffffff } else { 0x173351 }))
            .hover(|r| r.opacity(0.86))
            .child(label)
            .on_click(cx.listener(move |p, _, _, cx| act(p, k, cx)))
    };
    let row = || div().flex().gap_2().items_center();
    let page = div()
        .p_3()
        .size_full()
        .flex()
        .flex_col()
        .gap_2()
        .rounded_lg()
        .bg(rgb(0xffffff))
        .child(
            div()
                .rounded_md()
                .bg(rgb(0xeaf3ff))
                .p_2()
                .child(d.message.clone()),
        );
    if d.local.is_some() {
        return page
            .child("請使用相同 Windows 帳號及 DPAPI 金鑰。還原不會覆寫既有資料。")
            .child(
                row()
                    .child(button("local-apply", "確認還原並另開視窗", true))
                    .child(button("cancel", "取消", false)),
            );
    }
    if d.busy {
        return page;
    }
    if let Some(method) = d.confirm {
        let detail = match method {
            Method::Check => "將傳送帳密以查詢此 WebDAV 目錄。".to_owned(),
            Method::Backup => format!(
                "將傳送帳密，並以 {} 筆節點的加密副本覆蓋遠端 workspace.v2vault。",
                p.rows.len()
            ),
            Method::Restore => "將傳送帳密並下載加密檔案。解密後仍需確認才會附加。".to_owned(),
        };
        return page.child(detail).child(
            row()
                .child(button("confirm", "確認傳送", true))
                .child(button("cancel", "取消", false)),
        );
    }
    if let Some((rows, layout, engine)) = &d.preview {
        return page
            .child(format!(
                "{} 筆節點   ·   {}   ·   版面 {}",
                rows.len(),
                engine.name(),
                layout + 1
            ))
            .child("將附加到現有清單並載入版面和核心，不覆寫本地快照。TUN 模式保留目前核心。")
            .child(
                row()
                    .child(button("apply", "確認附加並還原", true))
                    .child(button("cancel", "取消", false)),
            );
    }
    page.child(
        row()
            .child(button("local-save", "備份到本地", true))
            .child(button("local-open", "從本地恢復", false)),
    )
    .child(
        "同一 Windows 帳號的加密備份，包含節點、設定、訂閱、路由與本機規則集。只還原至新工作區。",
    )
    .child("WebDAV · HTTPS 直接連線。遠端副本僅包含節點、版面與核心。")
    .children(
        [
            "WebDAV 網址",
            "使用者名稱",
            "應用程式密碼",
            "既有子目錄（選填）",
        ]
        .into_iter()
        .enumerate()
        .map(|(i, label)| {
            let active = d.active == Some(i);
            let mut value = if i == 2 && !d.fields[i].is_empty() {
                "••••••••".into()
            } else {
                d.fields[i].clone()
            };
            if active {
                value.push('│')
            }
            row()
                .id(i)
                .p_2()
                .rounded_md()
                .cursor_pointer()
                .bg(rgb(if active { 0xd8eaff } else { 0xf2f6fa }))
                .child(div().w(gpui::px(190.)).child(label))
                .child(div().flex_1().truncate().child(value))
                .on_click(cx.listener(move |p, _, _, cx| {
                    p.dav.active = Some(i);
                    cx.notify()
                }))
        }),
    )
    .child("Tab 切換，Ctrl+V 取代欄位，Delete 清空。送出後密碼欄位會清空。")
    .child(
        row()
            .child(button("check", "檢查連線", false))
            .child(button("backup", "備份至遠端", true))
            .child(button("restore", "從遠端還原", false))
            .child(button("leave", "清除並離開", false)),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    fn fields() -> [String; 4] {
        [
            "https://example.invalid/remote.php/dav/",
            "user",
            "demo:pass",
            "資料 備份/backup",
        ]
        .map(String::from)
    }
    #[test]
    fn restrict_requests() {
        let mut f = fields();
        let check = Request::new(&f, Method::Check).unwrap();
        assert!(check.url.as_str().ends_with("/backup/"));
        assert!(!check.url.as_str().contains("demo:pass"));
        assert!(check.config().contains(&STANDARD.encode("user:demo:pass")));
        assert!(check.response(b"body207".to_vec()).is_ok());
        for status in ["307", "401", "404", "500", "200"] {
            assert!(check.response(status.as_bytes().to_vec()).is_err())
        }
        f[3] = "../bad".into();
        assert!(Request::new(&f, Method::Backup).is_err());
        f = fields();
        for bad in [
            "http://test.invalid/",
            "https://u:p@test.invalid",
            "https://test.invalid/#a",
            "https://test.invalid/a?q=2",
            "https://test.invalid/\nurl = other",
        ] {
            f[0] = bad.into();
            assert!(Request::new(&f, Method::Restore).is_err());
        }
    }
    #[cfg(windows)]
    #[test]
    fn mock_dav_roundtrip() {
        let mut object = vec![];
        transfer(
            Request::new(&fields(), Method::Check).unwrap(),
            None,
            |req, path| {
                assert_eq!(req.method.verb(), "PROPFIND");
                assert!(path.is_none());
                Ok(b"mock207".to_vec())
            },
        )
        .unwrap();
        transfer(
            Request::new(&fields(), Method::Backup).unwrap(),
            Some((vec![Profile::demo(6)], 1, Engine::Sing)),
            |req, path| {
                assert_eq!(req.method.verb(), "PUT");
                assert!(req.url.path().ends_with("/workspace.v2vault"));
                object = std::fs::read(path.unwrap()).unwrap();
                assert!(object.starts_with(b"V2RN-DPAPI"));
                assert!(!object.windows(9).any(|v| v == b"test-only"));
                Ok(b"201".to_vec())
            },
        )
        .unwrap();
        let (rows, layout, engine) = transfer(
            Request::new(&fields(), Method::Restore).unwrap(),
            None,
            |req, path| {
                assert_eq!(req.method.verb(), "GET");
                assert!(path.is_none());
                object.extend_from_slice(b"200");
                Ok(object)
            },
        )
        .unwrap()
        .unwrap();
        assert_eq!(rows[0].kind, 6);
        assert_eq!(layout, 1);
        assert_eq!(engine.name(), "sing-box");
        assert!(
            transfer(
                Request::new(&fields(), Method::Restore).unwrap(),
                None,
                |_, _| Ok(b"broken200".to_vec())
            )
            .is_err()
        );
    }
}
