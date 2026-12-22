//! User-initiated Windows actions. No system action runs during rendering or startup.
use super::*;

const PROMOTION: &str = "https://9.234456.xyz/abc.html";

fn confirm(title: &str, body: &str) -> bool {
    rfd::MessageDialog::new()
        .set_title(title)
        .set_description(body)
        .set_level(rfd::MessageLevel::Warning)
        .set_buttons(rfd::MessageButtons::OkCancel)
        .show()
        == rfd::MessageDialogResult::Ok
}

#[cfg(any(windows, test))]
fn loopback_args(family: &str, add: bool) -> Option<String> {
    let (name, publisher) = family.split_once('_')?;
    if !(3..=50).contains(&name.len())
        || publisher.len() != 13
        || !name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'-'))
        || !publisher.bytes().all(|c| c.is_ascii_alphanumeric())
    {
        return None;
    }
    Some(format!(
        "LoopbackExempt -{} -n={family}",
        if add { "a" } else { "d" }
    ))
}

#[cfg(windows)]
mod windows {
    use super::*;
    use std::{
        os::windows::ffi::OsStrExt,
        path::{Path, PathBuf},
    };
    #[link(name = "shell32")]
    unsafe extern "system" {
        fn ShellExecuteW(
            owner: *mut std::ffi::c_void,
            operation: *const u16,
            file: *const u16,
            parameters: *const u16,
            directory: *const u16,
            show: i32,
        ) -> isize;
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetSystemDirectoryW(buffer: *mut u16, size: u32) -> u32;
    }

    fn system_tool() -> Option<PathBuf> {
        let mut buf = [0u16; 32768];
        // SAFETY: the API receives the exact writable capacity in WCHARs.
        let n = unsafe { GetSystemDirectoryW(buf.as_mut_ptr(), buf.len() as u32) } as usize;
        if n == 0 || n >= buf.len() {
            return None;
        }
        let root = String::from_utf16(&buf[..n]).ok()?;
        Some(PathBuf::from(root).join("CheckNetIsolation.exe"))
    }
    fn run_as(file: &Path, args: &str) -> bool {
        if !file.is_absolute() || !file.is_file() {
            return false;
        }
        let file: Vec<u16> = file.as_os_str().encode_wide().chain([0]).collect();
        let args: Vec<u16> = args.encode_utf16().chain([0]).collect();
        let verb: Vec<u16> = "runas".encode_utf16().chain([0]).collect();
        // SAFETY: pointers refer to live NUL-terminated buffers throughout the call.
        // No interpreter or untrusted executable path is used.
        unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                verb.as_ptr(),
                file.as_ptr(),
                args.as_ptr(),
                std::ptr::null(),
                1,
            ) > 32
        }
    }
    pub(super) fn admin(s: &mut Panel, cx: &mut Context<Panel>) {
        if s.session.is_some() || s.batch.is_some() || s.test.is_some() {
            s.status = "請先停止核心及測試，再以管理員身分重新啟動".into();
            return;
        }
        if !confirm(
            "以管理員身分重新啟動",
            "即將要求 Windows 提權。新視窗將載入上次儲存的工作區，未儲存的變更與命令列網路設定不會保留。確定已儲存並繼續？",
        ) {
            return;
        }
        if std::env::current_exe().is_ok_and(|path| run_as(&path, "")) {
            cx.quit();
        } else {
            s.status = "未啟動管理員視窗，已保留目前視窗".into()
        }
    }
    pub(super) fn loopback(s: &mut Panel, cx: &mut Context<Panel>, add: bool) {
        let input = cx
            .read_from_clipboard()
            .and_then(|c| c.text())
            .unwrap_or_default();
        let family = input.trim();
        let Some(args) = loopback_args(family, add) else {
            s.status="請先複製套件系列名稱。可在 PowerShell 執行 Get-AppxPackage | Select-Object Name, PackageFamilyName 查詢".into();
            return;
        };
        let what = if add {
            "允許此應用程式存取本機回環服務"
        } else {
            "移除此應用程式的回環豁免"
        };
        if !confirm(
            "UWP 回環設定",
            &format!(
                "將要求 Windows 管理員權限並{what}。此變更持續有效。\n\n{family}\n\n確認套件名稱正確再繼續。"
            ),
        ) {
            return;
        }
        s.status = if system_tool().is_some_and(|path| run_as(&path, &args)) {
            "已啟動 Windows 回環工具，可執行 CheckNetIsolation LoopbackExempt -s 核對結果"
        } else {
            "操作已取消或找不到 Windows 回環工具"
        }
        .into()
    }
}

#[cfg(windows)]
pub(super) fn admin(p: &mut Panel, cx: &mut Context<Panel>) {
    windows::admin(p, cx)
}
pub(super) fn render(_p: &Panel, cx: &Context<Panel>) -> gpui::Div {
    let button = |title: &'static str| {
        div()
            .id(title)
            .cursor_pointer()
            .rounded_md()
            .px_3()
            .py_2()
            .bg(theme::color(0xeaf1ff))
            .text_color(theme::color(0x30435e))
            .child(title)
            .on_click(cx.listener(move |s, _, _, cx| {
                match title {
                    #[cfg(windows)]
                    "管理員重啟" => windows::admin(s, cx),
                    #[cfg(windows)]
                    "允許 UWP 回環" | "撤銷 UWP 回環" => {
                        windows::loopback(s, cx, title == "允許 UWP 回環")
                    }
                    "原版推廣 ↗" => {
                        if confirm(
                            "開啟外部推廣頁",
                            &format!(
                                "此為原版提供的第三方連結，將由預設瀏覽器開啟。\n\n{PROMOTION}"
                            ),
                        ) {
                            cx.open_url(PROMOTION)
                        }
                    }
                    _ => s.status = "僅適用於 Windows".into(),
                }
                cx.notify()
            }))
    };
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div().flex().flex_wrap().gap_2().children(
                ["管理員重啟", "允許 UWP 回環", "撤銷 UWP 回環", "原版推廣 ↗"]
                    .into_iter()
                    .map(button),
            ),
        )
        .child(
            div()
                .text_xs()
                .text_color(theme::color(0x60728b))
                .child("UWP 操作前請複製應用程式的 PackageFamilyName，確認後才會要求提權。"),
        )
}

#[test]
fn loopback_arguments_are_restricted_to_one_family() {
    let sample = "Microsoft.WindowsCalculator_8wekyb3d8bbwe";
    assert_eq!(
        loopback_args(sample, true),
        Some(format!("LoopbackExempt -a -n={sample}"))
    );
    assert_eq!(
        loopback_args(sample, false),
        Some(format!("LoopbackExempt -d -n={sample}"))
    );
    for value in [
        "",
        "example_123",
        "abc_0123456789012 -c",
        "abc_0123456789012\n",
        "abc&exe_0123456789012",
        "../abc_0123456789012",
    ] {
        assert!(loopback_args(value, true).is_none());
    }
}
