use super::*;
use tray_icon::{
    Icon, TrayIcon, TrayIconBuilder,
    menu::{Menu, MenuEvent, MenuItem},
};

pub fn build() -> Option<TrayIcon> {
    let mut rgba = Vec::with_capacity(32 * 32 * 4);
    for y in 0i32..32 {
        for x in 0i32..32 {
            let v = (6..25).contains(&y) && ((x - 16).abs() * 2 + y - 24).abs() <= 4;
            rgba.extend_from_slice(if v {
                &[255, 255, 255, 255]
            } else if (x - 16).pow(2) + (y - 16).pow(2) < 240 {
                &[20, 105, 84, 255]
            } else {
                &[0, 0, 0, 0]
            });
        }
    }
    let menu = Menu::new();
    for (id, label) in [
        ("show", "顯示主視窗"),
        ("toggle", "啟動或停止核心"),
        ("paste", "從剪貼簿加入節點"),
        ("scan", "掃描螢幕 QR 碼"),
        ("update", "直接更新選取的訂閱"),
        ("via", "透過代理更新選取的訂閱"),
        ("clear", "清除系統代理"),
        ("enable", "自動設定系統代理"),
        ("unchanged", "不變更系統代理"),
        ("pac", "PAC 模式"),
        ("restore", "還原系統代理"),
        ("proxycmd", "複製代理環境變數"),
        ("folder", "開啟程式目錄"),
        ("exit", "結束 v2rayN Rust"),
    ] {
        menu.append(&MenuItem::with_id(id, label, true, None))
            .ok()?;
    }
    TrayIconBuilder::new()
        .with_tooltip("v2rayN Rust")
        .with_icon(Icon::from_rgba(rgba, 32, 32).ok()?)
        .with_menu(Box::new(menu))
        .build()
        .ok()
}
pub fn poll(panel: &mut Panel, window: &mut Window, cx: &mut Context<Panel>) {
    while let Ok(event) = MenuEvent::receiver().try_recv() {
        match event.id.0.as_str() {
            "show" => {
                show(panel);
                cx.activate(true);
                window.activate_window()
            }
            "toggle" => {
                panel.toggle();
                cx.notify()
            }
            "exit" => {
                panel.restore_proxy();
                panel.session.take();
                cx.quit();
                break;
            }
            id => {
                if panel.editor.is_none()
                    && panel.custom.is_none()
                    && !matches!(panel.page, "pick" | "builder")
                    && panel.popup.is_empty()
                    && let Some(act) = [
                        "paste",
                        "scan",
                        "update",
                        "via",
                        "enable",
                        "clear",
                        "unchanged",
                        "pac",
                        "restore",
                        "proxycmd",
                        "folder",
                    ]
                    .into_iter()
                    .find(|k| *k == id)
                {
                    if matches!(act, "update" | "via") {
                        panel.sources()
                    }
                    panel.action(act, cx)
                }
            }
        }
    }
}

// GPUI's Windows hide implementation is a no-op. Keep the owning thread's HWND.
pub(super) fn hide(panel: &mut Panel) {
    if panel._tray.is_none() || panel.hidden.is_some() {
        return;
    }
    use windows_sys::Win32::UI::{
        Input::KeyboardAndMouse::GetActiveWindow, WindowsAndMessaging::*,
    };
    // SAFETY: only change a top-level window on this GUI thread in our own process.
    unsafe {
        let hwnd = GetActiveWindow();
        let mut owner = 0;
        if hwnd.is_null()
            || GetWindowThreadProcessId(hwnd, &mut owner) == 0
            || owner != std::process::id()
        {
            return;
        }
        if ShowWindow(hwnd, SW_HIDE) != 0 {
            panel.hidden = Some(hwnd as usize)
        }
    }
}
pub(super) fn show(panel: &mut Panel) {
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    if let Some(id) = panel.hidden.take() {
        // SAFETY: validate ownership again, in case the window was destroyed.
        unsafe {
            let hwnd = id as windows_sys::Win32::Foundation::HWND;
            let mut owner = 0;
            if GetWindowThreadProcessId(hwnd, &mut owner) != 0 && owner == std::process::id() {
                ShowWindow(hwnd, SW_RESTORE);
            }
        }
    }
}
