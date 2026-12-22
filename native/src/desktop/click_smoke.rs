//! Synthetic clicks remain inside GPUI. No OS mouse input or proxy commands.
use super::*;
use gpui::{Div, MouseButton, MouseDownEvent, MouseUpEvent, Pixels, PlatformInput, Point};
use std::{cell::RefCell, sync::OnceLock};

const STEPS: [&str; 150] = [
    "row-zero",
    "layout",
    "nodes",
    "close",
    "sysproxy",
    "close",
    "quick-routes",
    "close",
    "ctrl-a",
    "ctrl-d",
    "escape",
    "groups",
    "close",
    "by-name",
    "by-name",
    "logs",
    "menu-feeds",
    "feeds",
    "subadd",
    "subcancel",
    "feeds-back",
    "menu-options",
    "options",
    "network",
    "hot",
    "hot0",
    "ctrl-j",
    "hotcancel",
    "rules",
    "dns-options",
    "custom-view",
    "custom-view",
    "dns-options",
    "menu-help",
    "help",
    "nodes",
    "ctrl-f",
    "escape",
    "splitter",
    "splitter",
    "menu-feeds",
    "feeds",
    "subadd",
    "suburl",
    "q",
    "enter",
    "escape",
    "subcancel",
    "feeds-back",
    "group-add",
    "subcancel",
    "feeds-back",
    "nodes",
    "VMess",
    "escape",
    "nodes",
    "VLESS",
    "escape",
    "nodes",
    "Shadowsocks",
    "escape",
    "nodes",
    "Trojan",
    "escape",
    "nodes",
    "Hysteria2",
    "escape",
    "nodes",
    "WireGuard",
    "escape",
    "nodes",
    "MASQUE",
    "escape",
    "nodes",
    "SOCKS",
    "escape",
    "nodes",
    "HTTP",
    "escape",
    "nodes",
    "TUIC",
    "escape",
    "nodes",
    "AnyTLS",
    "escape",
    "nodes",
    "NaïveProxy",
    "escape",
    "menu-options",
    "dns-page",
    "nodes",
    "menu-options",
    "hot-page",
    "hotcancel",
    "nodes",
    "menu-options",
    "clear-usage",
    "escape",
    "nodes",
    "custom",
    "escape",
    "nodes",
    "outbound",
    "escape",
    "more",
    "moveto",
    "close",
    "menu-options",
    "templates",
    "ctrl-tab",
    "ctrl-tab",
    "escape",
    "hot",
    "hot0",
    "ctrl-j",
    "hot2",
    "ctrl-j",
    "hotreset",
    "hot3",
    "f8",
    "hotcancel",
    "nodes",
    "menu-options",
    "dav",
    "tab",
    "tab",
    "tab",
    "q",
    "shift-tab",
    "escape",
    "menu-help",
    "updates",
    "menu-help",
    "theme",
    "theme-mode",
    "theme-dark",
    "theme-color",
    "theme-color",
    "theme-reset",
    "nodes",
    "menu-options",
    "options",
    "tab-app",
    "font",
    "home",
    "pageup",
    "pagedown",
    "enter",
    "escape",
    "nodes",
];

thread_local! {
    static POINTS: RefCell<HashMap<&'static str, Point<Pixels>>> = RefCell::default();
}

fn requested(args: impl Iterator<Item = String>) -> bool {
    args.eq(["--ui-smoke", "--clicks"])
}

pub(super) fn enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| requested(std::env::args().skip(1)))
}

// Sample actual child geometry at prepaint, so scale and fonts can vary.
pub(super) fn target(div: Div, id: &'static str) -> Div {
    if !enabled() || !STEPS.contains(&id) {
        return div;
    }
    div.on_children_prepainted(move |bounds, _, _| {
        if let Some(first) = bounds.first() {
            POINTS.with_borrow_mut(|p| p.insert(id, first.center()));
        }
    })
}

pub(super) fn drive(window: &mut Window, cx: &mut Context<Panel>, step: usize) {
    // Pause on rendered frames for the optional visual review run.
    let preview = std::env::var("V2RAYN_QA_PREVIEW").ok();
    if preview.as_deref().and_then(|v| v.parse::<usize>().ok()) == Some(step) {
        thread_local! {static LAST:RefCell<Option<(usize,std::time::Instant)>>=const{RefCell::new(None)};}
        let wait = LAST.with_borrow_mut(|last| {
            if last.is_none_or(|(s, _)| s != step) {
                *last = Some((step, std::time::Instant::now()));
            }
            let seconds = std::env::var("V2RAYN_QA_SECONDS")
                .ok()
                .and_then(|v| v.parse::<u64>().ok())
                .unwrap_or(25)
                .clamp(1, 300);
            last.unwrap().1.elapsed() < Duration::from_secs(seconds)
        });
        if wait {
            cx.spawn(async move |this, cx| {
                cx.background_executor()
                    .timer(Duration::from_millis(200))
                    .await;
                let _ = this.update(cx, |_, cx| cx.notify());
            })
            .detach();
            return;
        }
    }
    let panel = cx.entity();

    POINTS.with_borrow_mut(|p| p.clear());
    window.on_next_frame(move |window, cx| {
        if panel.read(cx).smoke_page != step {
            return;
        }
        if step == STEPS.len() {
            println!("GPUI click suite OK");
            cx.quit();
            return;
        }
        let id = STEPS[step];
        let keyboard = matches!(
            id,
            "ctrl-a"
                | "ctrl-d"
                | "escape"
                | "ctrl-j"
                | "tab"
                | "shift-tab"
                | "f8"
                | "ctrl-tab"
                | "ctrl-f"
                | "home"
                | "pageup"
                | "pagedown"
                | "q"
                | "enter"
        );
        if keyboard {
            let keystroke = gpui::Keystroke::parse(id).unwrap();
            window.dispatch_smoke_event(
                PlatformInput::KeyDown(gpui::KeyDownEvent {
                    keystroke: keystroke.clone(),
                    is_held: false,
                }),
                cx,
            );
            window.dispatch_smoke_event(PlatformInput::KeyUp(gpui::KeyUpEvent { keystroke }), cx);
        } else {
            let click_count = if step == 39 { 2 } else { 1 };
            let mut position = POINTS
                .with_borrow(|p| p.get(id).copied())
                .unwrap_or_else(|| panic!("Missing GPUI target {id}"));
            window.dispatch_smoke_event(
                PlatformInput::MouseDown(MouseDownEvent {
                    button: MouseButton::Left,
                    position,
                    click_count,
                    ..Default::default()
                }),
                cx,
            );
            if step == 38 {
                position.x -= px(32.);
                window.dispatch_smoke_event(
                    PlatformInput::MouseMove(gpui::MouseMoveEvent {
                        position,
                        pressed_button: Some(MouseButton::Left),
                        modifiers: Default::default(),
                    }),
                    cx,
                );
            }
            window.dispatch_smoke_event(
                PlatformInput::MouseUp(MouseUpEvent {
                    button: MouseButton::Left,
                    position,
                    click_count,
                    ..Default::default()
                }),
                cx,
            );
        }
        panel.update(cx, |s, cx| {
            if step < 13 {
                assert_eq!(s.selected, Some(0), "row selection after {id}");
            }
            if step >= 8 {
                assert!(s.visible.len() > 1);
                assert_eq!(s.marked.len(), s.visible.len());
                assert!(s.visible.iter().all(|i| s.marked.contains(i)));
            } else {
                assert!(s.marked.len() == 1 && s.marked.contains(&0));
            }
            let protocol = editor::ADD.iter().find(|(name, _)| *name == id);
            if let Some((_, kind)) = protocol {
                assert_eq!(
                    s.editor.as_ref().map(editor::Editor::protocol_id),
                    Some(*kind)
                );
                assert!(s.editing.is_none());
            } else {
                assert_eq!(s.editor.is_some(), id == "ctrl-d", "editor after {id}");
            }
            if id == "ctrl-d" {
                assert_eq!(s.editing, Some(0));
            }
            assert_eq!(s.layout, u8::from(step >= 1), "layout after {id}");
            assert_eq!(
                s.popup,
                match step {
                    2 | 98 | 101 => "servers",
                    104 => "more",
                    105 => "move-group",
                    n if (52..88).contains(&n) && id == "nodes" => "servers",
                    4 => "sysproxy",
                    6 => "quick-routes",
                    11 => "groups",
                    36 => "qr",
                    16 | 40 => "menu-feeds",
                    21 | 88 | 91 | 95 | 107 | 122 | 140 => "menu-options",
                    96 => "clear-usage",
                    33 | 130 | 132 => "menu-help",
                    _ => "",
                },
                "popup after {id}"
            );
            if id == "by-name" {
                assert_eq!(s.sorted, Some(("by-name", step == 14)));
                assert!(s.rows.windows(2).all(|pair| if step == 14 {
                    pair[0].name >= pair[1].name
                } else {
                    pair[0].name <= pair[1].name
                }));
            }
            assert_eq!(
                s.page,
                match step {
                    15..=16 => "logs",
                    17..=19 | 41..=47 | 49..=50 => "feeds",
                    22 | 141..=148 => "options",
                    23..=27 | 92..=93 => "network",
                    28..=33 | 89 => "rules",
                    34 => "help",
                    108..=110 => "templates",
                    111..=120 => "network",
                    123..=128 => "dav",
                    131..=132 => "updates",
                    133..=138 => "theme",
                    _ => "nodes",
                },
                "page after {id} step {step}"
            );
            assert_eq!(
                s.editing_feed(),
                matches!(step, 18 | 42..=46 | 49),
                "subscription draft after {id}"
            );
            assert_eq!(
                s.hot_editing(),
                matches!(step, 24..=26 | 92 | 112..=119),
                "hotkey editor after {id}"
            );
            if step == 45 {
                assert_eq!(s.status, "請輸入有效的 HTTPS 訂閱網址");
            }
            if id == "ctrl-j" {
                assert_eq!(s.status, "按儲存套用熱鍵");
            }
            assert_eq!(
                rules::dns_views(s),
                (matches!(step, 29..=31|89..), step == 30),
                "DNS after {id}"
            );
            if step == 36 {
                assert!(qrcode::QrCode::new(s.qr.as_bytes()).is_ok() && !s.qr.is_empty());
            }
            if step == 37 {
                assert!(s.qr.is_empty());
            }
            if id == "splitter" {
                let width: f32 = window.viewport_size().width.into();
                let expected = if step == 38 { 380. } else { 348. };
                assert!(
                    (s.split.size(true, width) - expected).abs() < 0.1,
                    "monitor width after drag/reset"
                );
            }
            assert_eq!(
                s.custom.is_some(),
                matches!(step, 99 | 102),
                "custom editor after {id}"
            );
            if step == 116 {
                let hot = s.hot_draft().unwrap();
                assert_eq!(hot[0], "Ctrl+J");
                assert_eq!(hot[0], hot[2]);
            }
            if step == 117 {
                assert!(s.hot_draft().unwrap().iter().all(String::is_empty));
            }
            if step == 119 {
                assert_eq!(s.hot_draft().unwrap()[3], "F8");
            }
            if step >= 108 {
                assert_eq!(s.templates.core, usize::from(step == 109));
            }
            if step >= 124 {
                assert_eq!(
                    s.dav.focused_field(),
                    match step {
                        124 => Some(0),
                        125 | 128 => Some(1),
                        126 | 127 => Some(2),
                        _ => None,
                    }
                );
            }
            if step >= 134 {
                let (mode, field) = s.theme.selection();
                assert_eq!(
                    field,
                    match step {
                        134 => Some("theme-mode"),
                        136 => Some("theme-color"),
                        _ => None,
                    }
                );
                assert_eq!(mode, usize::from(matches!(step, 135..=137)));
            }
            if step == 147 {
                options::check_font_draft(&s.options, Some(12));
            } else if step == 148 {
                options::check_font_draft(&s.options, None);
            }
            assert!(s.keys.is_none());
            assert!(s.session.is_none() && s.active.is_none());
            if keyboard {
                println!("GPUI key OK · {step} · {id}");
            } else {
                println!("GPUI click OK · {step} · {id}");
            }
            s.smoke_page += 1;
            cx.notify();
        });
    });
}

#[test]
fn every_protocol_has_a_click_cycle() {
    let original = include_str!("../../../v2rayN/v2rayN.Windows/Views/MainWindow.xaml");
    let mut offset = 0;
    for ((name, _), suffix) in editor::ADD.into_iter().zip([
        "Vmess",
        "Vless",
        "Shadowsocks",
        "Trojan",
        "Hysteria2",
        "Wireguard",
        "Masque",
        "Socks",
        "Http",
        "Tuic",
        "Anytls",
        "Naive",
    ]) {
        let index = original.find(&format!("menuAdd{suffix}Server")).unwrap();
        assert!(index > offset);
        offset = index;
        assert!(STEPS.windows(3).any(|w| w == ["nodes", name, "escape"]));
    }
}

#[test]
fn clicks_require_synthetic_mode() {
    for (args, expected) in [
        ("--ui-smoke --clicks", true),
        ("--clicks", false),
        ("--demo --clicks", false),
        ("--ui-smoke", false),
    ] {
        assert_eq!(
            requested(args.split_whitespace().map(str::to_string)),
            expected
        );
    }
}
