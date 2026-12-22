use super::*;
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Choice {
    Network,
    Security,
    Cipher,
    Input(Field),
}
impl Choice {
    pub(super) fn values(self, ed: &Editor) -> &'static [&'static str] {
        let n = &ed.node;
        match self {
            Self::Cipher if n.kind == 1 => {
                &["aes-128-gcm", "chacha20-poly1305", "auto", "none", "zero"]
            }
            Self::Cipher if n.kind == 3 => {
                &["aes-256-gcm", "aes-128-gcm", "chacha20-ietf-poly1305"]
            }
            Self::Network if n.kind == 5 => {
                &["tcp", "xhttp", "kcp", "grpc", "ws", "httpupgrade", "xdrive"]
            }
            Self::Network if matches!(n.kind, 1 | 6) => {
                &["tcp", "xhttp", "kcp", "grpc", "ws", "httpupgrade"]
            }
            Self::Security if n.kind == 1 => &["none", "tls"],
            Self::Security if n.kind == 5 => &["none", "tls", "reality"],
            Self::Security if n.kind == 6 => &["tls"],
            Self::Input(Header) if n.network == "kcp" => &[
                "none",
                "srtp",
                "utp",
                "wechat-video",
                "dtls",
                "wireguard",
                "dns",
            ],
            Self::Input(Header) => &["none", "http"],
            Self::Input(Mode) if n.network == "grpc" => &["gun", "multi"],
            Self::Input(Mode) => &["auto", "packet-up", "stream-up", "stream-one"],
            Self::Input(DriveService) => &["google-drive", "s3", "local"],
            Self::Input(Congestion) if n.kind == 8 => &["cubic", "new_reno", "bbr"],
            Self::Input(Congestion) if n.kind == 12 => &["bbr", "bbr2", "cubic", "reno"],
            Self::Input(Fp) => &[
                "chrome",
                "firefox",
                "safari",
                "ios",
                "android",
                "edge",
                "360",
                "qq",
                "random",
                "randomized",
                "",
            ],
            Self::Input(Alpn) => &[
                "h3",
                "h2",
                "http/1.1",
                "h3,h2",
                "h2,http/1.1",
                "h3,h2,http/1.1",
                "",
            ],
            _ => &[],
        }
    }
    fn current(self, ed: &Editor) -> &str {
        match self {
            Self::Network => &ed.node.network,
            Self::Cipher => ed.node.extra["method"].as_str().unwrap_or_default(),
            Self::Security => &ed.node.security,
            Self::Input(f) => ed.value(f),
        }
    }
    fn choose(self, ed: &mut Editor, index: usize) {
        ed.choice = None;
        let Some(&name) = self.values(ed).get(index) else {
            return;
        };
        ed.fetch = None;
        match self {
            Self::Cipher => ed.node.extra["method"] = json!(name),
            Self::Network => {
                if ed.node.network == name {
                    return;
                }
                ed.node.network = name.into();
                for k in [
                    "host",
                    "path",
                    "mode",
                    "authority",
                    "serviceName",
                    "seed",
                    "mtu",
                    "headerType",
                    "flow",
                    "driveService",
                    "driveFolder",
                    "driveSecrets",
                    "endpoint",
                    "bucket",
                    "region",
                    "pathStyle",
                    "provider",
                    "driveExtra",
                    "extra",
                ] {
                    ed.node.extra[k] = Value::Null;
                }
                if name == "xdrive" {
                    ed.node.extra["mux"] = json!("1");
                    ed.drive_preset("Cloudflare R2")
                } else {
                    ed.focus_on(Address);
                }
            }
            Self::Security => {
                ed.fetch = None;
                if name != "tls" {
                    for k in ["verify", "pin", "cert", "ech"] {
                        ed.node.extra[k] = Value::Null
                    }
                }
                ed.node.security = name.into();
                if name != "reality" {
                    ed.node.extra["pbk"] = Value::Null;
                    ed.node.extra["sid"] = Value::Null;
                    ed.node.extra["spx"] = Value::Null;
                    ed.node.extra["pqv"] = Value::Null;
                }
                if name == "none" {
                    ed.node.sni.clear();
                    for k in ["flow", "alpn", "fp"] {
                        ed.node.extra[k] = Value::Null
                    }
                }
                ed.focus_on(Address);
            }
            Self::Input(f) => {
                ed.node.extra[f.key()] = json!(name);
                ed.focus_on(f);
            }
        }
    }
}
impl Editor {
    fn toggle_choice(&mut self, c: Choice) {
        if self.choice.is_some_and(|(v, _)| v == c) {
            self.choice = None;
            return;
        }
        let values = c.values(self);
        if values.is_empty() || self.blocked {
            return;
        }
        if let Choice::Input(f) = c {
            self.focus_on(f)
        }
        let index = values
            .iter()
            .position(|v| *v == c.current(self))
            .unwrap_or(0);
        self.choice = Some((c, index));
    }
    pub(super) fn choice_key(&mut self, key: &str, alt: bool) -> bool {
        if let Some((choice, i)) = self.choice {
            let len = choice.values(self).len();
            if len == 0 {
                self.choice = None;
                return true;
            }
            let next = match key {
                "down" | "right" => (i + 1) % len,
                "up" | "left" => (i + len - 1) % len,
                "home" => 0,
                "end" => len - 1,
                "enter" | "space" => {
                    choice.choose(self, i);
                    return true;
                }
                "tab" => {
                    self.choice = None;
                    return false;
                }
                "escape" | "f4" => {
                    self.choice = None;
                    return true;
                }
                _ => return true,
            };
            self.choice = Some((choice, next));
            return true;
        }
        let choice = match key {
            "n" if alt => Choice::Network,
            "m" if alt => Choice::Cipher,
            "s" if alt => Choice::Security,
            "f4" => Choice::Input(self.focus),
            "down" if alt => Choice::Input(self.focus),
            _ => return false,
        };
        self.toggle_choice(choice);
        true
    }
}
fn display(value: &str) -> &str {
    match value {
        "tcp" => "raw (TCP)",
        "none" => "none",
        "" => "留空",
        _ => value,
    }
}
pub(super) fn trigger(
    ed: &Editor,
    c: Choice,
    label: &'static str,
    cx: &Context<Panel>,
) -> gpui::Stateful<gpui::Div> {
    let active = ed.choice.is_some_and(|(open, _)| open == c);
    let text = if label.is_empty() {
        "選項 ▾".into()
    } else {
        format!("{label} · {} ▾", display(c.current(ed)))
    };
    let id = match c {
        Choice::Network => "node-network",
        Choice::Cipher => "node-cipher",
        Choice::Security => "node-security",
        Choice::Input(f) => f.key(),
    };
    div()
        .id(id)
        .rounded_md()
        .px_2()
        .py_1()
        .cursor_pointer()
        .bg(rgb(if active { BLUE } else { 0xeaf1fb }))
        .text_color(rgb(if active { 0xffffff } else { 0x153c72 }))
        .child(text)
        .on_click(cx.listener(move |p, _, _, cx| {
            if let Some(ed) = p.editor.as_mut() {
                ed.toggle_choice(c);
                cx.notify()
            }
        }))
}
pub(super) fn menu(ed: &Editor, cx: &Context<Panel>) -> gpui::Div {
    let Some((c, index)) = ed.choice else {
        return div();
    };
    div()
        .flex()
        .flex_wrap()
        .gap_1()
        .p_2()
        .rounded_md()
        .bg(rgb(0xf1f5fb))
        .flex_shrink_0()
        .children(c.values(ed).iter().enumerate().map(|(i, v)| {
            div()
                .id(("node-choice", i))
                .cursor_pointer()
                .px_2()
                .py_1()
                .rounded_md()
                .text_sm()
                .bg(rgb(if i == index { BLUE } else { 0xffffff }))
                .text_color(rgb(if i == index { 0xffffff } else { 0x153c72 }))
                .child(display(v))
                .on_click(cx.listener(move |p, _, _, cx| {
                    if let Some(ed) = p.editor.as_mut() {
                        c.choose(ed, i);
                        cx.notify()
                    }
                }))
        }))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn transport_and_tls_keyboard() {
        let mut ed = Editor::new(None);
        ed.kind(5);
        ed.node.extra["path"] = json!("/old");
        assert!(ed.choice_key("n", true));
        ed.choice_key("down", false);
        ed.choice_key("escape", false);
        assert_eq!(ed.node.network, "tcp");
        assert_eq!(ed.node.extra["path"], "/old");
        for k in ["n", "down", "enter"] {
            ed.choice_key(k, k == "n");
        }
        assert_eq!(ed.node.network, "xhttp");
        assert!(ed.node.extra["path"].is_null());
        for k in ["s", "end", "enter"] {
            ed.choice_key(k, k == "s");
        }
        assert_eq!(ed.node.security, "reality");
        ed.node.extra["pbk"] = json!("example");
        for k in ["s", "home", "enter"] {
            ed.choice_key(k, k == "s");
        }
        assert!(ed.node.extra["pbk"].is_null());
    }
    #[test]
    fn editable_presets_and_empty_value() {
        let mut ed = Editor::new(None);
        ed.kind(5);
        ed.focus_on(Fp);
        for k in ["f4", "home", "enter"] {
            assert!(ed.choice_key(k, false));
        }
        assert_eq!(ed.value(Fp), "chrome");
        for k in ["f4", "end", "enter"] {
            assert!(ed.choice_key(k, false));
        }
        assert_eq!(ed.value(Fp), "");
        ed.edit("", "custom");
        assert_eq!(ed.value(Fp), "custom");
        ed.kind(1);
        assert!(!Choice::Security.values(&ed).contains(&"reality"));
        for k in ["m", "home", "enter"] {
            ed.choice_key(k, k == "m");
        }
        assert_eq!(ed.node.extra["method"], "aes-128-gcm");
    }
}
