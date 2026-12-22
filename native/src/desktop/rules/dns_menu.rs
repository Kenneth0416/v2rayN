use super::*;
#[derive(Clone, Copy)]
pub(super) struct Menu {
    id: &'static str,
    labels: &'static [&'static str],
    cursor: usize,
}
const RESOLUTION: &[&str] = &["auto", "ipv4", "ipv6"];
impl Menu {
    pub(super) fn new(s: &Rules, id: &'static str) -> Option<Self> {
        let (labels, value): (&[&str], &str) = match id {
            "dns-presets" => (
                &[
                    "8.8.8.8",
                    "1.1.1.1",
                    "185.222.222.222",
                    "208.67.222.222",
                    "77.88.8.8",
                    "",
                ],
                &s.dns,
            ),
            "direct-presets" => (&["119.29.29.29", "223.5.5.5", ""], &s.direct_dns),
            "bootstrap-presets" => (&["119.29.29.29", "223.5.5.5", ""], &s.compat.bootstrap),
            "strategy" => (RESOLUTION, &s.strategy),
            "custom-direct" => (RESOLUTION, &s.compat.direct),
            "custom-dial" => (RESOLUTION, &s.compat.dial),
            "fake-range" => (&["198.18.0.0/15", "11.0.0.0/8"], &s.range4),
            "fake-range6" => (&["fc00::/18", "2001:2::/48"], &s.range6),
            "expected" => (&["geoip:cn", "geoip:ir", "geoip:ru", ""], &s.expected),
            _ => return None,
        };
        Some(Self {
            id,
            labels,
            cursor: labels.iter().position(|v| *v == value).unwrap_or(0),
        })
    }
    pub(super) fn toggle(s: &mut Rules, id: &'static str) -> bool {
        let previous = s.dns_menu.take();
        if let Some(menu) = Self::new(s, id) {
            s.field = "";
            if !previous.is_some_and(|m| m.id == id) {
                s.dns_menu = Some(menu);
            }
            true
        } else {
            false
        }
    }
    fn apply(self, s: &mut Rules, i: usize) {
        let field = match self.id {
            "dns-presets" => &mut s.dns,
            "direct-presets" => &mut s.direct_dns,
            "bootstrap-presets" => &mut s.compat.bootstrap,
            "strategy" => &mut s.strategy,
            "custom-direct" => &mut s.compat.direct,
            "custom-dial" => &mut s.compat.dial,
            "fake-range" => &mut s.range4,
            "fake-range6" => &mut s.range6,
            "expected" => &mut s.expected,
            _ => return,
        };
        *field = self.labels[i].into();
        s.dns_menu = None;
    }
    pub(super) fn key(mut self, s: &mut Rules, k: &str) {
        let n = self.labels.len();
        match k {
            "escape" => {
                s.dns_menu = None;
                return;
            }
            "enter" => {
                self.apply(s, self.cursor);
                return;
            }
            "left" | "up" => self.cursor = (self.cursor + n - 1) % n,
            "right" | "down" => self.cursor = (self.cursor + 1) % n,
            "home" => self.cursor = 0,
            "end" => self.cursor = n - 1,
            _ => return,
        }
        s.dns_menu = Some(self);
    }
    pub(super) fn render(self, cx: &Context<Panel>) -> Div {
        div()
            .flex()
            .flex_wrap()
            .gap_1()
            .rounded_md()
            .p_1()
            .bg(rgb(0xf2f6fd))
            .children(self.labels.iter().enumerate().map(|(i, &v)| {
                let label = match v {
                    "" => "清除",
                    "auto" => "自動",
                    "ipv4" => "僅 IPv4",
                    "ipv6" => "僅 IPv6",
                    _ => v,
                };
                div()
                    .id(("dns-choice", i))
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .cursor_pointer()
                    .bg(rgb(if self.cursor == i { 0x1464ea } else { 0xffffff }))
                    .text_color(rgb(if self.cursor == i { 0xffffff } else { 0x153c72 }))
                    .hover(|v| v.opacity(0.75))
                    .child(label)
                    .on_click(cx.listener(move |p, _, _, cx| {
                        self.apply(&mut p.rules, i);
                        cx.notify();
                    }))
            }))
    }
}

#[test]
fn dns_menu_cancel_and_choose() {
    let mut s = from_policy(&Value::Null, true);
    for id in [
        "dns-presets",
        "direct-presets",
        "bootstrap-presets",
        "custom-direct",
        "custom-dial",
        "strategy",
        "fake-range",
        "fake-range6",
        "expected",
    ] {
        assert!(Menu::toggle(&mut s, id));
        s.dns_menu.unwrap().key(&mut s, "down");
        s.dns_menu.unwrap().key(&mut s, "enter");
        assert!(s.dns_menu.is_none());
    }
    assert_eq!(s.dns, "8.8.8.8");
    assert_eq!(s.range6, "2001:2::/48");
    assert_eq!(s.compat.direct, "ipv4");
    assert_eq!(s.expected, "geoip:cn");
    Menu::toggle(&mut s, "expected");
    s.dns_menu.unwrap().key(&mut s, "escape");
    assert_eq!(s.expected, "geoip:cn");
}
