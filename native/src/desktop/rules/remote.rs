use super::*;
use std::{
    io::{Read, Write},
    process::{Command, Stdio},
};
#[derive(Default)]
pub(super) struct Remote {
    pub(super) visible: bool,
    pub(super) url: String,
    pub(super) pending: Option<uuid::Uuid>,
}
const MAX: usize = 4 * 1024 * 1024;
fn parse(raw: &str) -> Result<url::Url> {
    if raw.len() > 8192
        || raw
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || matches!(c, '"' | '\\'))
    {
        return Err("網址含有無效字元或過長");
    }
    let url = url::Url::parse(raw).map_err(|_| "請提供完整 HTTPS 網址")?;
    if url.scheme() != "https"
        || !url.username().is_empty()
        || url.password().is_some()
        || url.fragment().is_some()
        || !url.has_host()
    {
        return Err("需要 HTTPS 網址，不能包含帳密或片段");
    }
    Ok(url)
}
fn decode(data: &[u8]) -> Result<Vec<Value>> {
    let body = data
        .strip_suffix(b"200")
        .ok_or("需要 HTTP 200，不跟隨重新導向")?;
    if body.len() > MAX {
        return Err("規則下載超過 4 MiB");
    }
    import(std::str::from_utf8(body).map_err(|_| "規則下載需為 UTF-8 JSON")?)
}
fn fetch(url: url::Url) -> Result<Vec<Value>> {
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
    let mut child = cmd
        .args([
            "-q",
            "--silent",
            "--globoff",
            "--fail",
            "--proto",
            "=https",
            "--max-time",
            "20",
            "--max-filesize",
            "4194304",
            "--noproxy",
            "*",
            "--write-out",
            "%{http_code}",
            "--config",
            "-",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "找不到系統 curl")?;
    let mut data = vec![];
    let result = (|| {
        let mut stdin = child.stdin.take().ok_or("無法傳送網址")?;
        writeln!(stdin, "url = \"{url}\"").map_err(|_| "傳送下載請求失敗")?;
        drop(stdin);
        child
            .stdout
            .take()
            .ok_or("無法讀取回應")?
            .take((MAX + 4) as u64)
            .read_to_end(&mut data)
            .map_err(|_| "下載失敗")?;
        if data.len() > MAX + 3 {
            return Err("規則下載超過 4 MiB");
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = child.kill();
    }
    let status = child.wait().map_err(|_| "無法確認下載結果")?;
    result?;
    if !status.success() {
        return Err("下載失敗，請確認 HTTPS 網址、憑證及檔案大小");
    }
    decode(&data)
}
pub(super) fn start(s: &mut Rules, cx: &mut Context<Panel>) -> Result<()> {
    if s.remote.pending.is_some() {
        return Err("正在下載");
    }
    let url = parse(s.remote.url.trim())?;
    let id = uuid::Uuid::new_v4();
    s.remote.pending = Some(id);
    s.field = "";
    let task = cx.background_executor().spawn(async move { fetch(url) });
    cx.spawn(async move |this, cx| {
        let result = task.await;
        let _ = this.update(cx, |p, cx| {
            let s = &mut p.rules;
            if s.remote.pending != Some(id) {
                return;
            }
            s.remote.pending = None;
            if p.page != "rules" {
                return;
            }
            match result {
                Ok(items) => {
                    s.incoming = items;
                    s.remote = Remote::default();
                }
                Err(e) => p.status = e.into(),
            }
            cx.notify();
        });
    })
    .detach();
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn strict_transport_and_bounded_response() {
        for bad in [
            "http://example.org",
            "https://user:pass@example.org",
            "https://a.example/#bad",
            "https://a.example/\nurl=bad",
            "https://a.example/\\",
            "https://a.example/\"",
        ] {
            assert!(parse(bad).is_err())
        }
        assert!(parse("https://example.org/rules?v=3").is_ok());
        let data = br#"[{"network":"tcp","outboundTag":"proxy"}]200"#;
        assert_eq!(decode(data).unwrap().len(), 1);
        assert!(decode(b"[]302").is_err());
        let mut large = vec![b' '; MAX];
        large.extend_from_slice(data);
        assert!(decode(&large).is_err());
    }
}
