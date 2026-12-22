use super::*;
use tray_icon::{
    Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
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
        .with_menu_on_left_click(false)
        .with_tooltip("v2rayN Rust")
        .with_icon(Icon::from_rgba(rgba, 32, 32).ok()?)
        .with_menu(Box::new(menu))
        .build()
        .ok()
}
pub fn poll(panel: &mut Panel, window: &mut Window, cx: &mut Context<Panel>) {
    while let Ok(event) = TrayIconEvent::receiver().try_recv() {
        if let TrayIconEvent::Click {
            id,
            button: MouseButton::Left,
            button_state: MouseButtonState::Up,
            ..
        } = event
            && panel._tray.as_ref().is_some_and(|tray| tray.id() == &id)
        {
            toggle_visibility(panel, window, cx);
        }
    }
    while let Ok(event) = MenuEvent::receiver().try_recv() {
        match event.id.0.as_str() {
            "show" => reveal(panel, window, cx),
            "toggle" => {
                panel.toggle();
                cx.notify()
            }
            "exit" => {
                // The quit hook performs the final save, proxy restore and core stop.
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

// Tray clicks can focus the invisible message window. Use the GPUI HWND.
pub(super) fn handle(window: &Window) -> Option<usize> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match HasWindowHandle::window_handle(window).ok()?.as_raw() {
        RawWindowHandle::Win32(h) => Some(h.hwnd.get() as usize),
        _ => None,
    }
}
use windows_sys::Win32::{Foundation::HWND, UI::WindowsAndMessaging::*};
fn owned(panel: &Panel) -> Option<HWND> {
    let hwnd = panel.hwnd? as HWND;
    let mut owner = 0;
    // SAFETY: validate ownership before every use.
    let thread = unsafe { GetWindowThreadProcessId(hwnd, &mut owner) };
    (thread != 0 && owner == std::process::id()).then_some(hwnd)
}
pub(super) fn hide(panel: &mut Panel) {
    if panel._tray.is_some()
        && let Some(hwnd) = owned(panel)
    {
        // SAFETY: HWND belongs to this process' GPUI window.
        unsafe {
            ShowWindow(hwnd, SW_HIDE);
        }
    }
}
fn reveal(panel: &mut Panel, window: &mut Window, cx: &mut Context<Panel>) {
    if let Some(hwnd) = owned(panel) {
        // SAFETY: validated above. Keep a maximized window maximized.
        unsafe {
            ShowWindow(
                hwnd,
                if IsIconic(hwnd) != 0 {
                    SW_RESTORE
                } else {
                    SW_SHOW
                },
            );
        }
    }
    cx.activate(true);
    window.activate_window();
}
fn visible(panel: &Panel) -> Option<bool> {
    // SAFETY: the queried window belongs to this application.
    owned(panel).map(|hwnd| unsafe { IsWindowVisible(hwnd) != 0 })
}
pub(super) fn toggle_visibility(panel: &mut Panel, window: &mut Window, cx: &mut Context<Panel>) {
    if panel._tray.is_some()
        && visible(panel) == Some(true)
        && owned(panel).is_some_and(|hwnd| unsafe { IsIconic(hwnd) == 0 })
    {
        hide(panel);
    } else {
        reveal(panel, window, cx);
    }
}
fn close_allowed(has_tray: bool, visible_after_hide: Option<bool>) -> bool {
    !has_tray || visible_after_hide != Some(false)
}
pub(super) fn allow_close(panel: &mut Panel) -> bool {
    hide(panel);
    close_allowed(panel._tray.is_some(), visible(panel))
}

#[test]
fn close_button_requires_recoverable_tray() {
    assert!(!close_allowed(true, Some(false)));
    assert!(close_allowed(false, Some(false)));
    assert!(close_allowed(true, None));
    assert!(close_allowed(true, Some(true)));
}
