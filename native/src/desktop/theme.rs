mod labels;
use super::view::btn;
use super::*;
use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Default, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Theme {
    mode: usize,
    accent: usize,
    size: usize,
    language: usize,
    #[serde(skip)]
    dark: bool,
    #[serde(skip)]
    dropdown: Option<&'static str>,
}
// Preserve existing on-disk indices for the first five colours and first four sizes.
const ACCENTS: [u32; 24] = [
    0x1464ea, 0x007565, 0x7242c4, 0xb03858, 0x2f526f, 0xc62828, 0xad1457, 0x7b1fa2, 0x512da8,
    0x303f9f, 0x1565c0, 0x0277bd, 0x006978, 0x00695c, 0x2e7d32, 0x476b19, 0x626900, 0x805e00,
    0x8a5600, 0xaf4b00, 0xbf360c, 0x5d4037, 0x555555, 0x455a64,
];
const NAMES: [&str; 24] = [
    "湖藍",
    "松綠",
    "紫羅蘭",
    "莓紅",
    "石板",
    "Red",
    "Pink",
    "Purple",
    "Deep Purple",
    "Indigo",
    "Blue",
    "Light Blue",
    "Cyan",
    "Teal",
    "Green",
    "Light Green",
    "Lime",
    "Yellow",
    "Amber",
    "Orange",
    "Deep Orange",
    "Brown",
    "Grey",
    "Blue Grey",
];
const SIZES: [f32; 13] = [
    16., 17., 18., 15., 8., 9., 10., 11., 12., 13., 14., 19., 20.,
];
const LANGS: [&str; 10] = [
    "繁體中文",
    "简体中文",
    "English",
    "فارسی",
    "Français",
    "Русский",
    "Magyar",
    "Bahasa Indonesia",
    "Azərbaycan dili",
    "العربية",
];
const CODES: [&str; 10] = [
    "zh-Hant", "zh-Hans", "en", "fa", "fr", "ru", "hu", "id", "az", "ar",
];
const MODES: [&str; 3] = ["淺色 · Light", "深色 · Dark", "跟隨系統 · FollowSystem"];
thread_local! {static CURRENT:std::cell::Cell<Theme>=const{std::cell::Cell::new(Theme{mode:0,accent:0,size:0,language:0,dark:false,dropdown:None})};}
fn path() -> Option<std::path::PathBuf> {
    Some(
        std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
            .join("v2rayN-rs/appearance.json"),
    )
}
impl Theme {
    pub fn test_dark() -> Self {
        Self {
            mode: 1,
            ..Default::default()
        }
    }
    pub fn load() -> Self {
        let t: Self = path()
            .and_then(|p| std::fs::read(p).ok())
            .and_then(|d| serde_json::from_slice(&d).ok())
            .unwrap_or_default();
        if t.mode > 2
            || t.size >= SIZES.len()
            || t.accent >= ACCENTS.len()
            || t.language >= LANGS.len()
        {
            return Self::default();
        }
        t
    }
    pub fn apply(&mut self, window: &mut Window) {
        self.dark = self.mode == 1
            || (self.mode == 2
                && matches!(
                    window.appearance(),
                    gpui::WindowAppearance::Dark | gpui::WindowAppearance::VibrantDark
                ));
        CURRENT.set(*self);
        window.set_rem_size(px(SIZES[self.size]))
    }
    fn save(&self) -> Option<()> {
        if matches!(
            std::env::args().nth(1).as_deref(),
            Some("--ui-smoke" | "--demo")
        ) {
            return Some(());
        }
        let p = path()?;
        let root = p.parent()?;
        std::fs::create_dir_all(root).ok()?;
        let mut f = tempfile::NamedTempFile::new_in(root).ok()?;
        serde_json::to_writer(&mut f, self).ok()?;
        f.persist(p).ok()?;
        Some(())
    }
    pub(super) fn selection(&self) -> (usize, Option<&'static str>) {
        (self.mode, self.dropdown)
    }
    pub fn cycle(&mut self, id: &str) -> bool {
        let field = match id {
            "theme-mode" => "theme-mode",
            "theme-color" => "theme-color",
            "theme-size" => "theme-size",
            "theme-lang" => "theme-lang",
            _ => {
                *self = Self::default();
                return self.save().is_some();
            }
        };
        self.dropdown = (self.dropdown != Some(field)).then_some(field);
        true
    }
    fn set(&mut self, id: &str, n: usize) {
        match id {
            "theme-mode" if n < MODES.len() => self.mode = n,
            "theme-color" if n < ACCENTS.len() => self.accent = n,
            "theme-size" if n < SIZES.len() => self.size = n,
            "theme-lang" if n < LANGS.len() => self.language = n,
            _ => {}
        }
        self.dropdown = None;
    }
}
pub(super) fn stage_import(
    json: &serde_json::Value,
    dir: &std::path::Path,
) -> Result<(), &'static str> {
    let Some(ui) = json.get("UiItem").or_else(|| json.get("uiItem")) else {
        return Ok(());
    };
    let field = |key: &str| {
        ui.as_object()
            .and_then(|o| o.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)))
            .map(|(_, v)| v)
    };
    let string = |k: &str| field(k).and_then(|v| v.as_str()).unwrap_or_default();
    let norm = |v: &str| {
        v.to_ascii_lowercase()
            .replace([' ', '-', '_'], "")
            .replace("gray", "grey")
    };
    let lang = string("CurrentLanguage");
    let accent = norm(string("ColorPrimaryName"));
    let size = field("CurrentFontSize")
        .and_then(|v| v.as_u64())
        .unwrap_or(16);
    let t = Theme {
        mode: match norm(string("CurrentTheme")).as_str() {
            "dark" => 1,
            "followsystem" => 2,
            _ => 0,
        },
        language: CODES
            .iter()
            .position(|c| c.eq_ignore_ascii_case(lang))
            .unwrap_or_default(),
        size: SIZES
            .iter()
            .position(|&s| s == size as f32)
            .unwrap_or_default(),
        accent: NAMES
            .iter()
            .position(|c| norm(c) == accent)
            .unwrap_or_default(),
        ..Default::default()
    };
    let mut file = tempfile::NamedTempFile::new_in(dir).map_err(|_| "無法建立外觀設定")?;
    serde_json::to_writer(&mut file, &t).map_err(|_| "無法儲存外觀設定")?;
    file.persist_noclobber(dir.join("appearance.json"))
        .map_err(|_| "外觀設定已存在或無法寫入")?;
    Ok(())
}
pub(super) fn label(id: &str, fallback: gpui::SharedString) -> gpui::SharedString {
    let id = if id == "theme-back" { "nodes" } else { id };
    let lang = CURRENT.get().language;
    if lang == 0 {
        return fallback;
    }
    if id.starts_with("theme-") && id != "theme-reset" {
        return fallback;
    }
    if id == "menu-feeds" {
        return [
            "訂閱分組 ▾",
            "订阅分组 ▾",
            "Feeds ▾",
            "اشتراک ▾",
            "Abonn. ▾",
            "Подписки ▾",
            "Források ▾",
            "Langganan ▾",
            "Abunələr ▾",
            "الاشتراك ▾",
        ][lang]
            .into();
    }
    if let Some(text) = labels::translated(id, lang)
        && (!matches!(id, "nodes" | "feeds") || lang > 2)
    {
        return text.into();
    }
    if lang > 2 {
        let titles = match id {
            "open" => ["باز", "Ouvrir", "Открыть", "Megnyitás", "Buka", "Aç", "فتح"],
            "remember" => [
                "ذخیره",
                "Enregistrer",
                "Сохранить",
                "Mentés",
                "Simpan",
                "Saxla",
                "حفظ",
            ],
            "toggle" if fallback.as_ref() == "停止" => [
                "توقف",
                "Arrêter",
                "Стоп",
                "Leállítás",
                "Hentikan",
                "Dayandır",
                "إيقاف",
            ],
            "toggle" => [
                "شروع",
                "Démarrer",
                "Старт",
                "Indítás",
                "Mulai",
                "Başla",
                "تشغيل",
            ],
            _ => return fallback,
        };
        return titles[lang - 3].into();
    }
    let names = match id {
        "nodes" => ["服务器", "Servers"],
        "feeds" => ["订阅", "Feeds"],
        "options" => ["设置", "Settings"],
        "network" => ["网络", "Network"],
        "rules" => ["路由", "Routes"],
        "logs" => ["日志", "Logs"],
        "help" => ["帮助", "Help"],
        "reload" => ["重载", "Reload"],
        "open" => ["打开", "Open"],
        "remember" => ["保存工作区", "Save"],
        "paste" => ["粘贴", "Paste"],
        "messages" => ["信息", "Messages"],
        "proxies" => ["代理", "Proxies"],
        "connections" => ["连接", "Connections"],
        "sysproxy" => ["系统代理", "Proxy"],
        "updates" => ["检查更新", "Updates"],
        "dav" => ["备份与恢复", "Backup"],
        "hide" => ["隐藏", "Hide"],
        "theme" => ["外观", "Appearance"],
        "toggle" if fallback.as_ref() == "停止" => ["停止", "Stop"],
        "toggle" => ["启动", "Start"],
        "tabprofiles" => ["服务器", "Servers"],
        "layout" => match fallback.as_ref() {
            "上下分割" => ["上下分割", "Stacked"],
            "左右分割" => ["左右分割", "Split"],
            _ => ["页签", "Tabs"],
        },
        _ => return fallback,
    };
    names[lang - 1].into()
}
pub(super) fn color(v: u32) -> gpui::Rgba {
    let t = CURRENT.get();
    let value = match v {
        0x1464ea | 0x1054c9 => ACCENTS[t.accent],
        _ if !t.dark => v,
        0xffffff => 0x192538,
        0xf1f4fa => 0x101a29,
        0xe0e6f0 => 0x324159,
        0x60728b => 0xb2c3da,
        0x30435e | 0x172943 => 0xe4ecf8,
        0xf7f9fc => 0x213149,
        0xe9f2ff => 0x294b73,
        0xf0f6ff | 0xeaf1ff => 0x243b57,
        _ => v,
    };
    gpui::rgb(value)
}
pub(super) fn render(p: &Panel, cx: &Context<Panel>) -> gpui::Div {
    let t = p.theme;
    let row = |id: &'static str, fallback: &'static str, selected: usize, order: Vec<usize>| {
        let text = move |n: usize| match id {
            "theme-mode" => MODES[n].to_string(),
            "theme-lang" => LANGS[n].to_string(),
            "theme-color" => NAMES[n].to_string(),
            _ => format!("{} px", SIZES[n]),
        };
        let title = labels::translated(id, t.language).unwrap_or(fallback);
        let open = t.dropdown == Some(id);
        let swatch = move |n: usize| div().size(px(16.)).rounded_full().bg(gpui::rgb(ACCENTS[n]));
        div()
            .flex()
            .flex_col()
            .gap_1()
            .flex_none()
            .border_b_1()
            .border_color(color(0xe0e6f0))
            .py_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().flex_1().child(title))
                    .when(id == "theme-color", |v| v.child(swatch(selected)))
                    .child(
                        btn(
                            id,
                            format!("{}  {}", text(selected), if open { "▴" } else { "▾" }),
                            open,
                            cx,
                        )
                        .min_w(px(204.)),
                    ),
            )
            .when(open, |v| {
                v.child(
                    div()
                        .id(gpui::SharedString::from(format!("theme-list-{id}")))
                        .max_h(px(if id == "theme-color" { 300. } else { 210. }))
                        .overflow_y_scroll()
                        .flex()
                        .flex_wrap()
                        .gap_1()
                        .children(order.into_iter().map(move |n| {
                            div()
                                .when(id == "theme-mode" && n == 1, |d| {
                                    super::click_smoke::target(d, "theme-dark")
                                })
                                .id((id, n))
                                .flex_none()
                                .w(px(if id == "theme-size" { 83. } else { 174. }))
                                .flex()
                                .gap_2()
                                .items_center()
                                .py_2()
                                .px_2()
                                .rounded_md()
                                .cursor_pointer()
                                .text_sm()
                                .bg(if n == selected {
                                    color(0x1464ea)
                                } else {
                                    color(0xf7f9fc)
                                })
                                .text_color(if n == selected {
                                    gpui::rgb(0xffffff)
                                } else {
                                    color(0x172943)
                                })
                                .when(id == "theme-color", |v| v.child(swatch(n)))
                                .child(text(n))
                                .on_click(cx.listener(move |p, _, _, cx| {
                                    p.theme.set(id, n);
                                    p.status = if p.theme.save().is_some() {
                                        "外觀已儲存"
                                    } else {
                                        "外觀暫時套用，儲存失敗"
                                    }
                                    .into();
                                    cx.notify();
                                }))
                        })),
                )
            })
    };
    let mut sizes = (0..SIZES.len()).collect::<Vec<_>>();
    sizes.sort_by_key(|&n| SIZES[n] as usize);
    div()
        .flex()
        .flex_col()
        .min_h_0()
        .flex_1()
        .max_w(px(770.))
        .gap_2()
        .child(
            div()
                .id("theme-scroll")
                .overflow_y_scroll()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .child(row("theme-mode", "外觀", t.mode, vec![2, 1, 0]))
                .child(row(
                    "theme-color",
                    "強調色",
                    t.accent,
                    (0..ACCENTS.len()).collect(),
                ))
                .child(row("theme-size", "介面字級", t.size, sizes))
                .child(row(
                    "theme-lang",
                    "語言",
                    t.language,
                    vec![1, 0, 2, 3, 4, 5, 6, 7, 8, 9],
                ))
                .child(
                    div()
                        .pt_3()
                        .text_sm()
                        .text_color(color(0x60728b))
                        .child("切換語言會更新導覽與常用選單。部分面板及訊息保留繁體中文。"),
                ),
        )
        .child(
            div()
                .flex()
                .gap_2()
                .child(btn("theme-reset", "還原預設", false, cx))
                .child(btn("theme-back", "設定檔", true, cx)),
        )
}
#[test]
fn original_appearance() {
    let dir = tempfile::tempdir().unwrap();
    stage_import(&serde_json::json!({"uiItem":{"currentTheme":"FollowSystem","ColorPrimaryName":"bluegrey","CurrentLanguage":"ru","CurrentFontSize":8}}),dir.path()).unwrap();
    let t: Theme =
        serde_json::from_slice(&std::fs::read(dir.path().join("appearance.json")).unwrap())
            .unwrap();
    assert_eq!(
        (t.mode, LANGS[t.language], NAMES[t.accent], SIZES[t.size]),
        (2, "Русский", "Blue Grey", 8.)
    );
    for i in 0..LANGS.len() {
        CURRENT.set(Theme {
            language: i,
            ..Default::default()
        });
        assert!(!label("menu-feeds", "訂閱".into()).is_empty());
        assert!(!label("layout", "上下分割".into()).is_empty());
    }
    CURRENT.set(Theme::default());
}
#[test]
fn contrast() {
    let t = Theme {
        mode: 1,
        dark: true,
        language: 2,
        ..Default::default()
    };
    CURRENT.set(t);
    assert!(color(0xffffff).r < 0.2 && color(0x172943).r > 0.8);
    assert_eq!(label("nodes", "".into()).as_ref(), "Servers");
    CURRENT.set(Theme::default())
}
