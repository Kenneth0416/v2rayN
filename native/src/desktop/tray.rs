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
            _ => {}
        }
    }
}
