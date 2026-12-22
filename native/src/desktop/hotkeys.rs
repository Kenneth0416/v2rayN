//! Register only explicit user-selected commands. No keyboard hook.
use std::{sync::mpsc, time::Duration};
use windows_sys::Win32::UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*};
pub const ACTIONS: [(&str, &str); 5] = [
    ("顯示視窗", "show"),
    ("清除代理", "clear"),
    ("自動設定代理", "enable"),
    ("不變更代理", "unchanged"),
    ("PAC 模式", "pac"),
];
#[test]
fn original_action_order() {
    let original = include_str!("../../../v2rayN/ServiceLib/Enums/EGlobalHotkey.cs");
    for (i, (name, action)) in [
        ("ShowForm", "show"),
        ("SystemProxyClear", "clear"),
        ("SystemProxySet", "enable"),
        ("SystemProxyUnchanged", "unchanged"),
        ("SystemProxyPac", "pac"),
    ]
    .iter()
    .enumerate()
    {
        assert!(original.contains(&format!("{name} = {i}")));
        assert_eq!(ACTIONS[i].1, *action);
    }
}
pub struct Hotkeys {
    pub events: mpsc::Receiver<usize>,
    stop: mpsc::Sender<()>,
}
impl Drop for Hotkeys {
    fn drop(&mut self) {
        let _ = self.stop.send(());
    }
}
fn parse(s: &str) -> Option<(u32, u32)> {
    let mut mods = MOD_NOREPEAT;
    let mut key = None;
    for item in s.to_ascii_lowercase().split('+') {
        match item.trim() {
            "ctrl" => mods |= MOD_CONTROL,
            "alt" => mods |= MOD_ALT,
            "shift" => mods |= MOD_SHIFT,
            k if k.len() == 1 && k.as_bytes()[0].is_ascii_alphanumeric() && key.is_none() => {
                key = Some(k.as_bytes()[0].to_ascii_uppercase() as u32)
            }
            _ => return None,
        }
    }
    if mods & (MOD_ALT | MOD_CONTROL) == 0 {
        return None;
    }
    Some((mods, key?))
}
pub fn register(text: &str) -> Result<Hotkeys, &'static str> {
    let pairs = text
        .split(',')
        .enumerate()
        .filter(|(_, s)| !s.trim().is_empty())
        .map(|(i, s)| Some((i as i32 + 1, parse(s)?)))
        .collect::<Option<Vec<_>>>()
        .filter(|v| !v.is_empty() && matches!(text.split(',').count(), 3 | 5))
        .ok_or("需要三組或五組以逗號隔開的熱鍵，例如 Ctrl+Alt+V, Ctrl+Alt+P, Ctrl+Alt+R")?;
    let (tx, events) = mpsc::channel();
    let (stop, rx) = mpsc::channel();
    let (ready, ok) = mpsc::sync_channel(1);
    std::thread::spawn(move || {
        // SAFETY: NULL hwnd registers thread-local hotkeys. Only this thread owns those ids.
        unsafe {
            let mut msg = MSG::default();
            let mut count = 0;
            for (i, (mods, key)) in &pairs {
                if RegisterHotKey(std::ptr::null_mut(), *i, *mods, *key) == 0 {
                    break;
                }
                count += 1;
            }
            let _ = ready.send(count == pairs.len());
            while count == pairs.len()
                && matches!(
                    rx.recv_timeout(Duration::from_millis(50)),
                    Err(mpsc::RecvTimeoutError::Timeout)
                )
            {
                while PeekMessageW(
                    &mut msg,
                    std::ptr::null_mut(),
                    WM_HOTKEY,
                    WM_HOTKEY,
                    PM_REMOVE,
                ) != 0
                {
                    let _ = tx.send(msg.wParam);
                }
            }
            for (i, _) in pairs.into_iter().take(count) {
                UnregisterHotKey(std::ptr::null_mut(), i);
            }
        }
    });
    if ok.recv() != Ok(true) {
        return Err("熱鍵衝突，未啟用");
    }
    Ok(Hotkeys { events, stop })
}
#[test]
fn only_explicit_chords() {
    assert!(parse("alt+ctrl+x").is_some());
    assert!(parse("X").is_none());
    assert!(parse("alt+x+y").is_none());
}
