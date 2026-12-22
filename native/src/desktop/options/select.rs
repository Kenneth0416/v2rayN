use super::*;
const FONT_PAGE: usize = 12;

pub(super) struct Menu {
    pub(super) id: &'static str,
    labels: Vec<String>,
    cursor: usize,
}

// Keep persisted indices stable while presenting the WPF order.
const DOWNLOAD_ORDER: [usize; 7] = [4, 5, 1, 2, 0, 3, 6];
const PING_ORDER: [usize; 6] = [1, 2, 4, 0, 3, 5];
const CORE_ORDER: [usize; 3] = [1, 2, 0];
const TIMEOUTS: [u64; 9] = [10, 15, 20, 25, 30, 3, 5, 60, 120];

fn strings<const N: usize>(items: [&str; N]) -> Vec<String> {
    items.into_iter().map(str::to_owned).collect()
}
fn number_list<T: ToString>(values: &[T], zero: &str) -> Vec<String> {
    let mut v: Vec<_> = values.iter().map(ToString::to_string).collect();
    v[0] = zero.into();
    v
}

impl Menu {
    pub(super) fn new(d: &Settings, id: &'static str) -> Option<Self> {
        let (mut cursor, mut labels) = match id {
            "workers" => (d.workers - 1, (1..=29).map(|i| i.to_string()).collect()),
            "timeout" => (
                TIMEOUTS.iter().position(|&n| n == d.timeout).unwrap_or(0),
                TIMEOUTS.iter().map(|v| format!("{v} 秒")).collect(),
            ),
            "up" => (d.up, (0..RATES.len()).map(rate).collect()),
            "down" => (d.down, (0..RATES.len()).map(rate).collect()),
            "icmp" => (d.icmp, strings(ICMP)),
            "level" => (d.level, strings(LOG_LEVEL)),
            "cert" => (d.cert, strings(CERT)),
            "dns_mode" => (d.dns_mode, strings(TUN_DNS)),
            "packets" => (d.fragment.packets, strings(fragment::PACKETS)),
            "protocol" => (d.protocol, strings(PROTOCOLS.map(|v| v.1))),
            "ua" => (d.ua, strings(AGENTS)),
            "mux" => (
                d.mux,
                number_list(&MUX, if id == "mux" { "停用" } else { "預設" }),
            ),
            "xudp" => (
                d.xudp,
                number_list(&MUX, if id == "mux" { "停用" } else { "預設" }),
            ),
            "udp443" => (d.udp443, strings(XUDP)),
            "sbmux" => (d.sbmux, strings(SBMUX)),
            "stack" => (d.stack, strings(STACKS)),
            "mtu" => (d.mtu, number_list(&MTUS, "預設")),
            "ipv4-address" => (d.v4, strings(V4)),
            "ipv6-address" => (d.v6, strings(V6)),
            "fp" => (d.fp, strings(FP)),
            "layout" => (d.layout as usize, strings(LAYOUTS)),
            "font" => {
                let names = fonts::families();
                let selected = fonts::resolved(d, names);
                (
                    names.iter().position(|name| name == selected)?,
                    names.to_vec(),
                )
            }
            "geo-source" => (d.sources.geo, strings(sources::GEO)),
            "srs-source" => (d.sources.srs, strings(sources::SRS)),
            "rules-source" => (d.sources.rules, strings(sources::TEMPLATE)),
            "rules-interval" => (d.sources.interval, number_list(&sources::HOURS, "停用")),
            "download" => (
                DOWNLOAD_ORDER.iter().position(|&n| n == d.download)?,
                strings(DOWNLOAD_ORDER.map(|n| DOWNLOAD[n])),
            ),
            "udp-target" => (d.udp_target, strings(diagnostic::UDP_TARGETS)),
            "ip-api" => (d.ip_api, strings(diagnostic::IP_APIS)),
            "ping" => (
                PING_ORDER.iter().position(|&n| n == d.ping)?,
                strings(PING_ORDER.map(|n| PING[n])),
            ),
            _ => {
                let (i, _, _) = KINDS.iter().find(|(_, k, _)| *k == id)?;
                (
                    CORE_ORDER.iter().position(|n| *n == d.core_index(*i))?,
                    strings(CORE_ORDER.map(|n| CORES[n])),
                )
            }
        };
        if id == "timeout" && !TIMEOUTS.contains(&d.timeout) {
            cursor = labels.len();
            labels.push(format!("{} 秒", d.timeout));
        }
        if matches!(id, "download" | "ping") {
            if !(if id == "ping" {
                &d.custom_ping
            } else {
                &d.custom_download
            })
            .is_empty()
            {
                cursor = labels.len();
            }
            labels.push("自訂網址…".into());
        }
        Some(Self { id, labels, cursor })
    }
    fn apply(&self, o: &mut Options, i: usize) {
        if i >= self.labels.len() {
            return;
        }
        let d = &mut o.draft;
        if matches!(self.id, "ping" | "download") && i + 1 == self.labels.len() {
            o.editing = self.id;
            o.replace = true;
            return;
        }
        match self.id {
            "workers" => d.workers = i + 1,
            "timeout" => d.timeout = TIMEOUTS.get(i).copied().unwrap_or(d.timeout),
            "up" => d.up = i,
            "down" => d.down = i,
            "icmp" => d.icmp = i,
            "level" => d.level = i,
            "cert" => d.cert = i,
            "dns_mode" => d.dns_mode = i,
            "packets" => d.fragment.packets = i,
            "protocol" => d.protocol = i,
            "ua" => d.ua = i,
            "mux" => d.mux = i,
            "xudp" => d.xudp = i,
            "udp443" => d.udp443 = i,
            "sbmux" => d.sbmux = i,
            "stack" => d.stack = i,
            "mtu" => d.mtu = i,
            "ipv4-address" => d.v4 = i,
            "ipv6-address" => d.v6 = i,
            "fp" => d.fp = i,
            "layout" => d.layout = i as u8,
            "font" => fonts::choose(d, &self.labels[i]),
            "geo-source" => d.sources.geo = i,
            "srs-source" => d.sources.srs = i,
            "rules-source" => d.sources.rules = i,
            "rules-interval" => d.sources.interval = i,
            "download" => {
                d.download = DOWNLOAD_ORDER[i];
                d.custom_download.clear();
            }
            "udp-target" => d.udp_target = i,
            "ip-api" => d.ip_api = i,
            "ping" => {
                d.ping = PING_ORDER[i];
                d.custom_ping.clear();
            }
            _ => {
                if let Some((kind, _, _)) = KINDS.iter().find(|(_, k, _)| *k == self.id) {
                    d.set_core_index(*kind, CORE_ORDER[i]);
                }
            }
        }
    }
    pub(super) fn render(&self, cx: &Context<Panel>) -> impl IntoElement + 'static {
        let paged = self.id == "font" && self.labels.len() > FONT_PAGE;
        let size = if paged { FONT_PAGE } else { self.labels.len() };
        let page = self.cursor / size;
        div()
            .flex()
            .flex_wrap()
            .gap_1()
            .p_2()
            .rounded_md()
            .bg(rgb(0xf3f7fd))
            .when(paged, |v| {
                v.child(
                    div()
                        .w_full()
                        .flex()
                        .gap_2()
                        .child(format!(
                            "{} / {}",
                            page + 1,
                            self.labels.len().div_ceil(size)
                        ))
                        .children([("pageup", "上一頁"), ("pagedown", "下一頁")].map(
                            |(key_name, label)| {
                                div()
                                    .id(key_name)
                                    .cursor_pointer()
                                    .text_sm()
                                    .child(label)
                                    .on_click(cx.listener(move |p, _, _, cx| {
                                        key(&mut p.options, key_name);
                                        cx.notify()
                                    }))
                            },
                        )),
                )
            })
            .children(
                self.labels
                    .iter()
                    .enumerate()
                    .skip(page * size)
                    .take(size)
                    .map(|(i, label)| {
                        let active = i == self.cursor;
                        div()
                            .id(("choice", i))
                            .min_w(px(40.))
                            .rounded_md()
                            .cursor_pointer()
                            .p_2()
                            .text_sm()
                            .text_color(rgb(if active { 0xffffff } else { 0x153c72 }))
                            .bg(rgb(if active { 0x1464ea } else { 0xffffff }))
                            .hover(|v| v.bg(rgb(0xb0d2ff)).text_color(rgb(0x153c72)))
                            .child(label.clone())
                            .on_click(cx.listener(move |p, _, _, cx| {
                                if let Some(menu) = p.options.dropdown.take() {
                                    menu.apply(&mut p.options, i);
                                }
                                cx.notify();
                            }))
                    }),
            )
    }
}

pub(super) fn key(o: &mut Options, k: &str) {
    let Some(mut menu) = o.dropdown.take() else {
        return;
    };
    let n = menu.labels.len();
    match k {
        "up" | "left" => menu.cursor = (menu.cursor + n - 1) % n,
        "down" | "right" => menu.cursor = (menu.cursor + 1) % n,
        "home" => menu.cursor = 0,
        "end" => menu.cursor = n - 1,
        "pageup" if menu.id == "font" => menu.cursor = menu.cursor.saturating_sub(FONT_PAGE),
        "pagedown" if menu.id == "font" => menu.cursor = (menu.cursor + FONT_PAGE).min(n - 1),
        "escape" => return,
        "enter" => {
            menu.apply(o, menu.cursor);
            return;
        }
        _ => {}
    }
    o.dropdown = Some(menu);
}
