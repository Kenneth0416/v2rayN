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
}
const ACCENTS: [u32; 5] = [0x1464ea, 0x007565, 0x7242c4, 0xb03858, 0x2f526f];
const SIZES: [f32; 4] = [16., 17., 18., 15.];
thread_local! {static CURRENT:std::cell::Cell<Theme>=const{std::cell::Cell::new(Theme{mode:0,accent:0,size:0,language:0,dark:false})};}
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
        if t.mode > 2 || t.size >= SIZES.len() || t.accent >= ACCENTS.len() || t.language > 2 {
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
        let p = path()?;
        let root = p.parent()?;
        std::fs::create_dir_all(root).ok()?;
        let mut f = tempfile::NamedTempFile::new_in(root).ok()?;
        serde_json::to_writer(&mut f, self).ok()?;
        f.persist(p).ok()?;
        Some(())
    }
    pub fn cycle(&mut self, id: &str) -> bool {
        match id {
            "theme-mode" => self.mode = (self.mode + 1) % 3,
            "theme-color" => self.accent = (self.accent + 1) % ACCENTS.len(),
            "theme-size" => self.size = (self.size + 1) % SIZES.len(),
            "theme-lang" => self.language = (self.language + 1) % 3,
            _ => *self = Self::default(),
        }
        self.save().is_some()
    }
}
pub(super) fn label(id: &str, fallback: gpui::SharedString) -> gpui::SharedString {
    let lang = CURRENT.get().language;
    if lang == 0 {
        return fallback;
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
    let row = |title: &'static str, id: &'static str, text: String| {
        div()
            .flex()
            .items_center()
            .justify_between()
            .py_2()
            .border_b_1()
            .border_color(color(0xe0e6f0))
            .child(title)
            .child(btn(id, text, false, cx))
    };
    div()
        .flex()
        .flex_col()
        .gap_2()
        .max_w(px(670.))
        .child(row(
            "主視窗外觀",
            "theme-mode",
            ["淺色", "深色", "跟隨系統"][t.mode].into(),
        ))
        .child(row(
            "強調色",
            "theme-color",
            ["湖藍", "松綠", "紫羅蘭", "莓紅", "石板"][t.accent].into(),
        ))
        .child(row(
            "介面字級",
            "theme-size",
            format!("{} px", SIZES[t.size]),
        ))
        .child(row(
            "導覽語言 · Navigation",
            "theme-lang",
            ["繁體中文", "简体中文", "English"][t.language].into(),
        ))
        .child("設定自動儲存。詳細設定與訊息保留繁體中文。")
        .child(
            div()
                .flex()
                .gap_2()
                .child(btn("theme-reset", "還原預設", false, cx))
                .child(btn("nodes", "伺服器", true, cx)),
        )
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
