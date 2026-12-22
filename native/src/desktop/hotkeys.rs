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
    worker: Option<std::thread::JoinHandle<()>>,
    spec: String,
}
impl Drop for Hotkeys {
    fn drop(&mut self) {
        let _ = self.stop.send(());
        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
        }
    }
}
fn parse(s: &str) -> Option<(u32, u32)> {
    let mut mods = MOD_NOREPEAT;
    let mut key = None;
    for item in s.to_ascii_lowercase().split('+') {
        match item.trim() {
            "ctrl" | "control" if mods & MOD_CONTROL == 0 => mods |= MOD_CONTROL,
            "alt" if mods & MOD_ALT == 0 => mods |= MOD_ALT,
            "shift" if mods & MOD_SHIFT == 0 => mods |= MOD_SHIFT,
            k if k.starts_with('f') && k.len() > 1 && key.is_none() => {
                let n = k[1..].parse::<u32>().ok()?;
                if !(1..=24).contains(&n) || n == 12 {
                    return None;
                }
                key = Some(u32::from(VK_F1) + n - 1);
            }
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
    let (tx, events) = mpsc::sync_channel(8);
    let (stop, rx) = mpsc::channel();
    let (ready, ok) = mpsc::sync_channel(1);
    let worker = std::thread::Builder::new()
        .name("v2rayn-hotkeys".into())
        .spawn(move || {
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
                        let _ = tx.try_send(msg.wParam);
                    }
                }
                for (i, _) in pairs.into_iter().take(count) {
                    UnregisterHotKey(std::ptr::null_mut(), i);
                }
            }
        })
        .map_err(|_| "無法啟動全域熱鍵服務")?;
    if ok.recv() != Ok(true) {
        let _ = worker.join();
        return Err("熱鍵衝突，未啟用");
    }
    Ok(Hotkeys {
        events,
        stop,
        worker: Some(worker),
        spec: text.to_owned(),
    })
}
#[test]
fn only_explicit_chords() {
    assert!(parse("alt+ctrl+x").is_some());
    assert!(parse("X").is_none());
    assert!(parse("alt+x+y").is_none());
}
pub fn capture(ev: &gpui::KeyDownEvent) -> Result<String, &'static str> {
    chord(&ev.keystroke.key, ev.keystroke.modifiers)
}
fn chord(key: &str, mods: gpui::Modifiers) -> Result<String, &'static str> {
    if matches!(key, "backspace" | "delete") && mods == gpui::Modifiers::default() {
        return Ok(String::new());
    }
    if mods.platform || mods.function {
        return Err("不支援 Windows 或 Fn 組合鍵");
    }
    let mut text = String::new();
    if mods.control {
        text.push_str("Ctrl+")
    }
    if mods.shift {
        text.push_str("Shift+")
    }
    if mods.alt {
        text.push_str("Alt+")
    }
    text.push_str(&key.to_ascii_uppercase());
    parse(&text).ok_or("請搭配 Ctrl 或 Alt，使用英數字或 F1 至 F24（F12 除外）")?;
    Ok(text)
}

fn validate(spec: &[String; 5]) -> Result<(), &'static str> {
    let mut used = std::collections::HashSet::new();
    for field in spec.iter().filter(|f| !f.is_empty()) {
        if field.len() > 48 {
            return Err("熱鍵格式過長");
        }
        let pair = parse(field).ok_or("熱鍵組合無效")?;
        if !used.insert(pair) {
            return Err("同一組熱鍵不可指派給多個動作");
        }
    }
    Ok(())
}

pub fn parse_list(text: &str) -> Result<[String; 5], &'static str> {
    if text.len() > 256 || !matches!(text.split(',').count(), 3 | 5) {
        return Err("需要三組或五組以逗號隔開的熱鍵");
    }
    let mut spec: [String; 5] = Default::default();
    for (slot, s) in spec.iter_mut().zip(text.split(',')) {
        *slot = s.trim().to_owned()
    }
    if spec.iter().all(String::is_empty) {
        return Err("未提供任何熱鍵");
    }
    validate(&spec)?;
    Ok(spec)
}
fn path() -> Result<std::path::PathBuf, &'static str> {
    std::env::var_os("LOCALAPPDATA")
        .map(|root| std::path::PathBuf::from(root).join("v2rayN-rs/hotkeys.json"))
        .ok_or("找不到全域熱鍵設定目錄")
}

fn save_to(path: &std::path::Path, spec: &[String; 5]) -> Result<(), &'static str> {
    validate(spec)?;
    let dir = path.parent().ok_or("熱鍵設定目錄無效")?;
    std::fs::create_dir_all(dir).map_err(|_| "無法建立熱鍵設定目錄")?;
    let file = tempfile::NamedTempFile::new_in(dir).map_err(|_| "無法建立熱鍵暫存檔")?;
    serde_json::to_writer(file.as_file(), spec).map_err(|_| "無法寫入熱鍵設定")?;
    file.as_file().sync_all().map_err(|_| "熱鍵設定無法儲存")?;
    file.persist(path).map_err(|_| "無法更新熱鍵設定")?;
    Ok(())
}

fn load_from(path: &std::path::Path) -> Result<[String; 5], &'static str> {
    use std::io::Read;
    let mut bytes = Vec::new();
    match std::fs::File::open(path) {
        Ok(f) => f
            .take(1025)
            .read_to_end(&mut bytes)
            .map_err(|_| "無法讀取熱鍵設定")?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Default::default()),
        Err(_) => return Err("無法開啟熱鍵設定"),
    };
    if bytes.len() > 1024 {
        return Err("熱鍵設定檔過大");
    }
    let spec = serde_json::from_slice(&bytes).map_err(|_| "熱鍵設定格式不符")?;
    validate(&spec)?;
    Ok(spec)
}

fn demo() -> bool {
    matches!(
        std::env::args().nth(1).as_deref(),
        Some("--ui-smoke" | "--demo" | "--import-config")
    )
}

fn activate(spec: &[String; 5]) -> Result<Option<Hotkeys>, &'static str> {
    if spec.iter().all(String::is_empty) {
        Ok(None)
    } else {
        register(&spec.join(",")).map(Some)
    }
}

// WPF serializes System.Windows.Input.Key ordinals, not Win32 virtual keys.
fn wpf_key(n: u64) -> Option<String> {
    match n {
        34..=43 => Some((n - 34).to_string()),
        44..=69 => Some(char::from(b'A' + (n - 44) as u8).to_string()),
        90..=113 => Some(format!("F{}", n - 89)),
        _ => None,
    }
}

pub(super) fn stage_import(
    config: &serde_json::Value,
    dir: &std::path::Path,
) -> Result<(usize, usize), &'static str> {
    let mut spec: [String; 5] = Default::default();
    let mut used = std::collections::HashSet::new();
    let mut skipped = 0;
    let Some(items) = config
        .get("GlobalHotkeys")
        .or_else(|| config.get("globalHotkeys"))
        .and_then(|v| v.as_array())
    else {
        return Ok((0, 0));
    };
    for item in items {
        let field = |a: &str, b: &str| item.get(a).unwrap_or(&item[b]);
        let key = field("KeyCode", "keyCode");
        if key.is_null() || key == 0 {
            continue;
        }
        let decode = || {
            let action = field("EGlobalHotkey", "eGlobalHotkey");
            let i = action
                .as_u64()
                .and_then(|n| usize::try_from(n).ok())
                .or_else(|| {
                    [
                        "ShowForm",
                        "SystemProxyClear",
                        "SystemProxySet",
                        "SystemProxyUnchanged",
                        "SystemProxyPac",
                    ]
                    .iter()
                    .position(|s| action == *s)
                })?;
            let mut text = String::new();
            for (a, b, prefix) in [
                ("Control", "control", "Ctrl+"),
                ("Shift", "shift", "Shift+"),
                ("Alt", "alt", "Alt+"),
            ] {
                let v = field(a, b);
                if !v.is_null() && v.as_bool()? {
                    text.push_str(prefix);
                }
            }
            text.push_str(&wpf_key(key.as_u64()?)?);
            Some((i, text))
        };
        if let Some((i, text)) = decode()
            && let Some(slot) = spec.get_mut(i)
            && slot.is_empty()
            && let Some(pair) = parse(&text)
            && used.insert(pair)
        {
            *slot = text;
        } else {
            skipped += 1;
        }
    }
    if !used.is_empty() {
        save_to(&dir.join("hotkeys.json"), &spec)?
    }
    Ok((used.len(), skipped))
}

// Existing imports have a draft. Only an explicit Save writes an active profile.
fn active_file(path: &std::path::Path) -> std::path::PathBuf {
    if path.with_file_name("original.dpapi").exists() {
        path.with_file_name("hotkeys-enabled.json")
    } else {
        path.to_owned()
    }
}
fn startup(path: &std::path::Path) -> Result<([String; 5], bool), &'static str> {
    let active = active_file(path);
    if active != path && !active.try_exists().map_err(|_| "無法檢查已啟用的熱鍵")? {
        return Ok((load_from(path)?, false));
    }
    Ok((load_from(&active)?, true))
}
#[test]
fn migration_is_inert_until_saved() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("hotkeys.json");
    std::fs::write(dir.path().join("original.dpapi"), []).unwrap();
    let cfg = serde_json::json!({"globalHotkeys":[
        {"eGlobalHotkey":2,"keyCode":59,"control":true},
        {"EGlobalHotkey":"ShowForm","KeyCode":65,"Alt":true},
        {"EGlobalHotkey":1,"KeyCode":34,"Control":true},
        {"EGlobalHotkey":3,"KeyCode":90,"Alt":true},
        {"EGlobalHotkey":4,"KeyCode":113,"Alt":true},
        {"EGlobalHotkey":6,"KeyCode":70,"Alt":true},
        {"EGlobalHotkey":3,"KeyCode":101,"Alt":true},
        {"EGlobalHotkey":4,"KeyCode":null}
    ]});
    assert_eq!(stage_import(&cfg, dir.path()).unwrap(), (5, 2));
    let (spec, enabled) = startup(&path).unwrap();
    assert!(!enabled);
    assert_eq!(spec, ["Alt+V", "Ctrl+0", "Ctrl+P", "Alt+F1", "Alt+F24"]);
    save_to(&active_file(&path), &spec).unwrap();
    assert_eq!(startup(&path).unwrap(), (spec, true));
    save_to(&active_file(&path), &Default::default()).unwrap();
    assert_eq!(startup(&path).unwrap(), (Default::default(), true));
}

pub fn restore() -> Result<([String; 5], Option<Hotkeys>), &'static str> {
    if demo() {
        return Ok((Default::default(), None));
    }
    let path = path()?;
    let (spec, enabled) = startup(&path)?;
    let keys = if enabled { activate(&spec)? } else { None };
    Ok((spec, keys))
}

pub fn apply(keys: &mut Option<Hotkeys>, spec: &[String; 5]) -> Result<(), &'static str> {
    if demo() {
        return Err("示範模式不會註冊全域熱鍵");
    }
    validate(spec)?;
    let path = path()?;
    let previous = keys.take().map(|k| k.spec.clone());
    match activate(spec).and_then(|next| {
        save_to(&active_file(&path), spec)?;
        Ok(next)
    }) {
        Ok(next) => {
            *keys = next;
            Ok(())
        }
        Err(e) => {
            if let Some(text) = previous {
                *keys = Some(register(&text).map_err(|_| "新熱鍵套用失敗，原熱鍵亦無法重新註冊")?);
            }
            Err(e)
        }
    }
}
#[test]
fn recording_and_storage() {
    let mods = gpui::Modifiers {
        control: true,
        shift: true,
        ..Default::default()
    };
    assert_eq!(chord("f11", mods).unwrap(), "Ctrl+Shift+F11");
    assert!(chord("f12", mods).is_err());
    assert_eq!(chord("backspace", Default::default()).unwrap(), "");
    assert!(parse_list("alt+x,ALT+X,Ctrl+Y").is_err());
    assert!(parse_list("ctrl+ctrl+q,,").is_err());
    let spec = parse_list("Ctrl+Alt+Q,Ctrl+Alt+Y,Ctrl+Alt+U").unwrap();
    assert_eq!(spec[3], "");
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("hotkeys.json");
    save_to(&file, &spec).unwrap();
    assert_eq!(load_from(&file).unwrap(), spec);
    let duplicate = std::array::from_fn(|_| "Ctrl+X".to_owned());
    assert!(save_to(&file, &duplicate).is_err());
    assert_eq!(load_from(&file).unwrap(), spec);
    save_to(&file, &Default::default()).unwrap();
    assert!(load_from(&file).unwrap().iter().all(String::is_empty));
    std::fs::write(&file, b"[]").unwrap();
    assert!(load_from(&file).is_err());
}
