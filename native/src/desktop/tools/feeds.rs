use super::*;
#[derive(Default, Clone, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub(crate) struct Prefs {
    pub disabled: bool,
    pub title: String,
    pub memo: String,
    pub ua: String,
    pub headers: String,
    pub filter: String,
    pub more: String,
    pub minutes: u32,
    pub order: i32,
    pub prev: String,
    pub next: String,
    pub core: String,
    pub pre_port: u16,
    pub resolve: bool,
    pub target: String,
    pub converter: String,
    pub local: bool,
    pub resolver: String,
    pub original_core: Option<i64>,
    pub original_enabled: Option<bool>,
    pub updated_at: i64,
}
fn local_key(slot: usize) -> String {
    format!("local-group:{slot}")
}
pub(super) fn is_local_key(s: &str) -> bool {
    s.strip_prefix("local-group:")
        .is_some_and(|n| n.parse::<usize>().is_ok_and(|id| id > 0))
}

pub(in crate::desktop) fn original_source(
    r: &rusqlite::Row<'_>,
    slot: usize,
) -> Option<(String, Prefs)> {
    let field = |k: &str| r.get::<_, String>(k).unwrap_or_default();
    let local = r.get::<_, i64>("SubItemType").ok() == Some(1);
    let mut url = field("Url").trim().to_owned();
    if local && !valid(&url) {
        url = local_key(slot);
    }
    if !local && !valid(&url) {
        return None;
    }
    let original_core = r.get::<_, i64>("CustomCoreType").ok();
    let resolver = field("PreResolver");
    let pref = Prefs {
        disabled: true,
        local,
        resolver,
        original_core,
        original_enabled: r.get::<_, bool>("Enabled").ok(),
        updated_at: r.get("UpdateTime").unwrap_or_default(),
        core: match original_core {
            Some(2) => "Xray",
            Some(24) => "sing-box",
            _ => "",
        }
        .into(),
        title: field("Remarks"),
        memo: field("Memo"),
        ua: field("UserAgent"),
        headers: field("RequestHeaders"),
        filter: field("Filter"),
        more: field("MoreUrl"),
        minutes: r.get("AutoUpdateInterval").unwrap_or_default(),
        order: r.get("Sort").unwrap_or_default(),
        prev: field("PrevProfile"),
        next: field("NextProfile"),
        pre_port: r.get("PreSocksPort").unwrap_or_default(),
        target: field("ConvertTarget"),
        ..Default::default()
    };
    pref.check().ok()?;
    Some((url, pref))
}

impl Prefs {
    pub fn interval(&self) -> Duration {
        Duration::from_secs(u64::from(self.minutes) * 60)
    }
    fn pattern(&self) -> Result<regex::Regex, &'static str> {
        regex::RegexBuilder::new(&self.filter)
            .size_limit(1024 * 1024)
            .build()
            .map_err(|_| "無效的過濾正則式")
    }
    fn urls(&self) -> impl Iterator<Item = &str> {
        self.more
            .split(|c: char| c.is_whitespace() || c == ',')
            .filter(|s| !s.is_empty())
    }
    pub fn check(&self) -> Result<(), &'static str> {
        if self.urls().count() > 8 || !self.urls().all(valid) {
            return Err("最多 8 個附加 HTTPS 來源");
        }
        if self.headers.len() > 8192
            || self.ua.len() > 512
            || self.filter.len() > 1024
            || self.more.len() > 16384
        {
            return Err("訂閱設定過長");
        }
        self.request_headers()?;
        self.pattern()?;
        Ok(())
    }
    fn request_headers(&self) -> Result<Vec<(String, String)>, &'static str> {
        const INVALID: &str = "請輸入安全的 JSON 字串物件或每行一個 HTTP 標頭";
        let safe = |s: &str| !s.chars().any(|c| c.is_control() || matches!(c, '"' | '\\'));
        if !safe(&self.ua) {
            return Err(INVALID);
        }
        let raw = self.headers.trim_start();
        let headers = if raw.is_empty() {
            vec![]
        } else if raw.starts_with('{') {
            use serde::Deserializer;
            let mut de = serde_json::Deserializer::from_str(raw);
            let pairs = de.deserialize_map(HeaderPairs).map_err(|_| INVALID)?;
            de.end().map_err(|_| INVALID)?;
            pairs
        } else {
            self.headers
                .lines()
                .map(|line| {
                    let (name, value) = line.split_once(':').ok_or(INVALID)?;
                    Ok((name.to_owned(), value.trim_start_matches(' ').to_owned()))
                })
                .collect::<Result<Vec<_>, &'static str>>()?
        };
        let mut seen = std::collections::HashSet::new();
        for (name, value) in &headers {
            let key = name.to_ascii_lowercase();
            if key.is_empty()
                || !key.bytes().all(|v| v.is_ascii_alphanumeric() || v == b'-')
                || matches!(
                    key.as_str(),
                    "host"
                        | "content-length"
                        | "transfer-encoding"
                        | "connection"
                        | "proxy-authorization"
                )
                || !safe(value)
                || !seen.insert(key)
            {
                return Err(INVALID);
            }
        }
        Ok(headers)
    }
    pub fn input(&self, url: &str) -> Result<String, &'static str> {
        let headers = self.request_headers()?;
        let mut s = format!("url = \"{url}\"\n");
        if !self.ua.is_empty()
            && !headers
                .iter()
                .any(|(name, _)| name.eq_ignore_ascii_case("user-agent"))
        {
            s += &format!("user-agent = \"{}\"\n", self.ua)
        }
        for (name, value) in headers {
            s += &format!("header = \"{name}: {value}\"\n")
        }
        Ok(s)
    }
}
// A JSON map would discard duplicate keys before validation.
struct HeaderPairs;
impl<'de> serde::de::Visitor<'de> for HeaderPairs {
    type Value = Vec<(String, String)>;
    fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("an object of string headers")
    }
    fn visit_map<M: serde::de::MapAccess<'de>>(self, mut map: M) -> Result<Self::Value, M::Error> {
        let mut entries = vec![];
        while let Some(pair) = map.next_entry::<String, String>()? {
            entries.push(pair);
        }
        Ok(entries)
    }
}
#[derive(Default, Clone, Copy, serde::Serialize, serde::Deserialize)]
pub(super) struct Flow {
    pub test: bool,
    pub remove: bool,
    pub sort: bool,
    pub via: bool,
}
impl Flow {
    fn finish(self, mut items: Vec<(Profile, Option<u64>)>) -> Result<Vec<Profile>, &'static str> {
        if self.remove {
            items.retain(|v| v.1.is_some())
        }
        if items.is_empty() {
            return Err("無可用結果，已保留原節點");
        }
        if self.sort {
            items.sort_by_key(|i| i.1.unwrap_or(u64::MAX))
        }
        Ok(items.into_iter().map(|v| v.0).collect())
    }
}
pub(super) fn run(
    url: String,
    via: bool,
    port: u16,
    p: Prefs,
    flow: Flow,
    engine: Engine,
    cancel: &std::sync::atomic::AtomicBool,
) -> FeedResult {
    let check = || {
        if cancel.load(std::sync::atomic::Ordering::Relaxed) {
            Err("更新已取消")
        } else {
            Ok(())
        }
    };
    check()?;
    p.check()?;
    if p.disabled || p.local {
        return Err("此來源已停用");
    }
    let filter = p.pattern()?;
    let mut list = if p.target.is_empty() {
        fetch(url.clone(), via, port, &p)?.1
    } else {
        fetch(p.convert(&url)?, via, port, &Prefs::default())?.1
    };
    // Never forward a source's authentication headers to additional URLs.
    for extra in p.urls().filter(|_| p.target.is_empty()) {
        check()?;
        list.extend(fetch(extra.to_owned(), via, port, &Prefs::default())?.1);
        if list.len() > crate::protocols::MAX_PROFILES {
            return Err(crate::protocols::TOO_MANY);
        }
    }
    list.retain(|v| filter.is_match(&v.name));
    if list.is_empty() {
        return Err("沒有符合的節點，保留原清單");
    }
    check()?;
    p.resolve(&mut list)?;
    check()?;
    if flow.test {
        let test =
            diagnostic::background(list.iter().cloned().enumerate().collect(), engine, "real");
        let mut times = vec![None; list.len()];
        let mut count = 0;
        for (i, v) in &test.rx {
            check()?;
            times[i] = v.strip_suffix(" ms").and_then(|s| s.parse().ok());
            count += 1
        }
        if count != list.len() {
            return Err("測試中斷，保留原節點");
        }
        list = flow.finish(list.into_iter().zip(times).collect())?;
    }
    Ok((url, list))
}
fn stage_source(
    t: &mut Tools,
    pref: Prefs,
    save: impl FnOnce(&[String], &HashMap<String, Prefs>) -> Result<(), &'static str>,
) -> Result<(), &'static str> {
    if pref.title.trim().is_empty() {
        return Err("請填寫訂閱或群組名稱");
    }
    let local = local_key(
        t.draft_origin
            .as_ref()
            .map_or(t.sources.len() + 1, |(i, _)| i + 1),
    );
    let url = if pref.local && t.draft_url.is_empty() {
        &local
    } else {
        &t.draft_url
    };
    if !valid(url) && !pref.local {
        return Err("請貼上有效的 HTTPS 訂閱網址");
    }
    pref.check()?;
    if !pref.local && !pref.disabled {
        pref.convert(url)?;
    }
    let mut sources = t.sources.clone();
    let mut prefs = t.prefs.clone();
    let index = if let Some((i, old)) = &t.draft_origin {
        if sources.get(*i) != Some(old) {
            return Err("訂閱已變更，請重新編輯");
        }
        prefs.remove(old);
        *i
    } else {
        sources.len()
    };
    if sources
        .iter()
        .enumerate()
        .any(|(i, s)| i != index && s == url)
    {
        return Err("訂閱網址重複");
    }
    if index == sources.len() {
        sources.push(url.clone())
    } else {
        sources[index] = url.clone()
    }
    prefs.insert(url.clone(), pref);
    save(&sources, &prefs)?;
    t.sources = sources;
    t.prefs = prefs;
    t.index = index;
    t.feed_selection.clear();
    t.feed_anchor = None;
    t.draft = None;
    t.draft_origin = None;
    t.draft_url.clear();
    t.next = None;
    Ok(())
}

pub(super) fn action(s: &mut Panel, act: &str, cx: &mut Context<Panel>) {
    let t = &mut s.tools;
    let act = act.strip_suffix("-menu").unwrap_or(act);
    if t.feed.is_some() {
        s.status = "請等候更新完成".into();
        return;
    }
    if matches!(act, "subcancel" | "subadd" | "subedit") {
        t.feed_input = None;
        t.pick_previous = None;
    } else if let Err(e) = feed_input::commit(t) {
        s.status = e.into();
        return;
    }
    if feed_input::begin(t, act) {
        return;
    }
    t.feed_menu = false;
    let confirmed = take_share(t);
    if act != "subconfirm" {
        t.pending_delete.clear();
    }
    match act {
        "subdismiss" => return,
        "subcancel" => {
            if std::mem::take(&mut t.editing_from_group) {
                s.page = "nodes";
            }
            t.draft = None;
            t.draft_origin = None;
            t.draft_url.clear();
            return;
        }
        "subadd" => {
            t.editing_from_group = false;
            t.draft = Some(Prefs::default());
            t.draft_origin = None;
            t.draft_url.clear();
            return;
        }
        "subsave" => {
            if let Some(pref) = t.draft.clone() {
                let name = pref.title.trim().to_string();
                if let Err(e) = stage_source(t, pref, save_sources) {
                    s.status = e.into();
                    return;
                }
                for p in s.rows.iter_mut().filter(|p| p.group == t.index + 1) {
                    p.group_name.clone_from(&name);
                }
                if std::mem::take(&mut t.editing_from_group) {
                    s.page = "nodes";
                }
                s.refresh();
                s.status = "已儲存訂閱，請手動更新".into();
            }
            return;
        }
        _ => {}
    }
    let url = t.sources.get(t.index).cloned().unwrap_or_default();
    if url.is_empty() && t.draft.is_none() {
        s.status = "請先加入來源".into();
        return;
    }
    match act {
        "subedit" => {
            t.draft = Some(t.prefs.get(&url).cloned().unwrap_or_default());
            t.draft_url = if is_local_key(&url) {
                String::new()
            } else {
                url.clone()
            };
            t.draft_origin = Some((t.index, url));
        }
        "subdelete" => {
            let ids = if t.feed_selection.contains(&t.index) {
                t.feed_selection.clone()
            } else {
                vec![t.index]
            };
            t.pending_delete = ids
                .into_iter()
                .filter_map(|i| {
                    t.sources
                        .get(i)
                        .filter(|s| !s.is_empty())
                        .map(|s| (i, s.clone()))
                })
                .collect();
        }
        "subconfirm" if !t.pending_delete.is_empty() => s.service_action("forget", cx),
        "subshare" => {
            if !valid(&url) || t.prefs.get(&url).is_some_and(|p| p.local) {
                s.status = "本機分組沒有可分享的訂閱網址".into();
                return;
            }
            t.share_request = Some((t.index, url));
        }
        "subreveal" | "subcopyurl" => {
            let Some(url) = confirmed else {
                s.status = "來源已變更，請重新選擇分享".into();
                return;
            };
            if act == "subcopyurl" {
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(url));
                s.status = "已複製含憑證的訂閱網址".into();
            } else if qrcode::QrCode::new(&url).is_ok() {
                s.qr = url;
                s.popup = "qr";
            } else {
                s.status = "網址過長，請改用複製私密網址".into();
            }
        }
        "subflow" => workflow::toggle(s),
        "suball" => workflow::select_all(t, true),
        "subnone" => workflow::select_all(t, false),
        "subtest" => {
            t.flow.test = !t.flow.test;
            if !t.flow.test {
                t.flow.remove = false;
                t.flow.sort = false
            }
        }
        "subremove" => {
            t.flow.remove = !t.flow.remove;
            t.flow.test = true
        }
        "subsort" => {
            t.flow.sort = !t.flow.sort;
            t.flow.test = true
        }
        "subvia" => t.flow.via = !t.flow.via,
        "subrun" => s.start_workflow(),
        _ => {
            if let Some(p) = &mut t.draft {
                match act {
                    "subtype" => p.local = !p.local,
                    "subresolve" => p.resolve = !p.resolve,
                    "subcore" => {
                        p.core = match p.core.as_str() {
                            "" => "Xray",
                            "Xray" => "sing-box",
                            _ => "",
                        }
                        .into()
                    }

                    "subtarget" => {
                        p.target = match p.target.as_str() {
                            "" => "mixed",
                            "mixed" => "v2ray",
                            "v2ray" => "ss",
                            _ => "",
                        }
                        .into()
                    }
                    "subpickprev" | "subpicknext" => t.pick_previous = Some(act == "subpickprev"),
                    "subpickcancel" => t.pick_previous = None,
                    "subpickclear" => {
                        if let Some(prev) = t.pick_previous.take() {
                            if prev { p.prev.clear() } else { p.next.clear() }
                        }
                    }
                    "subenable" => p.disabled = !p.disabled,
                    _ => {}
                }
            }
        }
    }
}
fn candidates(rows: &[Profile]) -> Vec<String> {
    let mut names = std::collections::BTreeMap::new();
    for p in rows {
        let eligible = !p.advanced && p.kind < 100 && p.kind != 2 && !p.name.trim().is_empty();
        names
            .entry(&p.name)
            .and_modify(|ok| *ok = false)
            .or_insert(eligible);
    }
    names
        .into_iter()
        .filter(|(_, ok)| *ok)
        .map(|(name, _)| name.clone())
        .collect()
}
pub(super) fn render(s: &Panel, cx: &Context<Panel>) -> gpui::Div {
    let t = &s.tools;
    let row = || div().flex().gap_2().items_center();
    let body = div()
        .id("feed-controls")
        .overflow_y_scroll()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .gap_2();
    if let Some(prev) = t.pick_previous {
        let names = candidates(&s.rows);
        return div()
            .flex()
            .flex_col()
            .gap_2()
            .min_h_0()
            .flex_1()
            .child(if prev {
                "選擇前置節點"
            } else {
                "選擇後置節點"
            })
            .child("僅列出名稱唯一且可加入代理鏈的節點。")
            .child(
                body.children(names.into_iter().enumerate().map(|(i, name)| {
                    row()
                        .id(("subscription-link", i))
                        .flex_none()
                        .rounded_md()
                        .cursor_pointer()
                        .bg(rgb(0xe9eff9))
                        .text_color(rgb(0x213956))
                        .p_2()
                        .child(name.clone())
                        .on_click(cx.listener(move |s, _, _, cx| {
                            if let Some(p) = &mut s.tools.draft {
                                if prev {
                                    p.prev.clone_from(&name)
                                } else {
                                    p.next.clone_from(&name)
                                }
                            }
                            s.tools.pick_previous = None;
                            cx.notify();
                        }))
                })),
            )
            .child(
                row()
                    .child(btn("subpickclear", "清除", false, cx))
                    .child(btn("subpickcancel", "取消", false, cx)),
            );
    }
    if let Some(p) = &t.draft {
        return div().flex().flex_col().min_h_0().flex_1().child(div().id("feed-edit").overflow_y_scroll().flex_1().min_h_0().child(div().flex().flex_col().gap_2()
.child(row().child(btn("suburl","訂閱網址",true,cx)).child(url::Url::parse(&t.draft_url).ok().and_then(|u|u.host_str().map(String::from)).unwrap_or_else(||"尚未設定".into())))
.child(row().child(btn("subtype",if p.local{"本地組 · 停止同步"}else{"訂閱組"},p.local,cx)).child(btn("subcore",format!("核心 · {}",if p.core.is_empty(){"自動"}else{&p.core}),false,cx)).child(btn("subresolve","用系統 DNS 預解析主機",p.resolve,cx)))
.child("啟用轉換會把私密訂閱網址交給指定服務。請只填入自己信任的服務。")
.child(row().child(btn("subconvert",if p.converter.is_empty(){"HTTPS 轉換服務"}else{"已設定服務 · 點擊更換"},false,cx)).child(btn("subtarget",format!("轉換 · {}",if p.target.is_empty(){"關閉"}else{&p.target}),!p.target.is_empty(),cx)))
.child(row().child(btn("subpickprev","選擇前置節點",false,cx)).child(btn("subpicknext","選擇後置節點",false,cx)))
            .child("點選欄位後可輸入，Ctrl+V 貼上。附加網址以逗號或空白分隔，僅主網址使用自訂標頭。")
            .children(
                [
                    ("subprev","前置名稱",p.prev.clone()),("subnext","後置名稱",p.next.clone()),("subport","自訂前置 SOCKS 埠",p.pre_port.to_string()),("subtitle", "名稱", p.title.clone()),
                    ("submemo", "備註", p.memo.clone()),
                    ("subfilter", "節點名稱正則", p.filter.clone()),
                    ("submore", "附加網址", format!("{} 項", p.urls().count())),
                    ("subua", "User-Agent", p.ua.clone()),
                    (
                        "subheaders",
                        "請求標頭",
                        format!("{} 行", p.headers.lines().count()),
                    ),
                    (
                        "subminutes",
                        "更新間隔（0 停用）",
                        format!("{} 分鐘", p.interval().as_secs() / 60),
                    ),
                    ("suborder", "列表順序", p.order.to_string()),
                ]
                .into_iter()
                .map(|(k, l, v)| {
                    row()
                        .child(btn(k, l, false, cx))
                        .child(v.chars().take(70).collect::<String>())
                }),
            )))
            .when_some(t.feed_input.as_ref(), |v,input|v.child(input.render()))
            .child(
                row().flex_none().pt_2()
                    .child(btn(
                        "subenable",
                        if p.disabled||p.local { "已停用" } else { "已啟用" },
                        !p.disabled,
                        cx,
                    ))
                    .child(btn("subsave", "儲存", true, cx))
                    .child(btn("subcancel", "取消", false, cx)),
            );
    }
    let ids = source_order(t);
    if t.flow_open {
        return workflow::render(s, cx);
    }
    div()
        .flex()
        .flex_col()
        .gap_2()
        .flex_1()
        .min_h_0()
        .child(
            row()
                .child(btn("subedit", "編輯來源", false, cx))
                .child(btn("subshare", "分享", false, cx))
                .child(btn(
                    "subflow",
                    if t.flow_open {
                        "關閉流程"
                    } else {
                        "訂閱工作流程"
                    },
                    t.flow_open,
                    cx,
                ))
                .child(btn("feeds-back", "返回", false, cx)),
        )
        .when(t.feed_menu, |v| {
            v.child(
                row()
                    .child(btn("subadd-menu", "新增", false, cx))
                    .child(btn("subdelete-menu", "刪除", false, cx))
                    .child(btn("subedit-menu", "編輯", false, cx))
                    .child(btn("subshare-menu", "分享", false, cx))
                    .child(btn("subdismiss", "關閉", false, cx)),
            )
        })
        .child(
            row()
                .px_3()
                .text_xs()
                .child(div().flex_1().child("備註"))
                .child(div().flex_1().child("網址主機"))
                .child(div().w(px(56.)).child("啟用"))
                .child(div().w(px(96.)).child("更新間隔"))
                .child(div().flex_1().child("User-Agent"))
                .child(div().w(px(56.)).child("排序")),
        )
        .child(body.children(ids.into_iter().map(|i| {
            let url = &t.sources[i];
            let p = t.prefs.get(url).cloned().unwrap_or_default();
            let host = url::Url::parse(url)
                .ok()
                .and_then(|u| u.host_str().map(String::from))
                .unwrap_or_default();
            let interval = if p.minutes == 0 || p.local {
                "停用".into()
            } else {
                format!("{} 分鐘", p.minutes)
            };
            row()
                .id(("source", i))
                .px_3()
                .py_2()
                .rounded_md()
                .text_sm()
                .flex_none()
                .cursor_pointer()
                .bg(rgb(if i == t.index || t.feed_selection.contains(&i) {
                    0xdceaff
                } else {
                    0xf6f9fe
                }))
                .child(div().flex_1().truncate().child(if p.title.is_empty() {
                    format!("訂閱 {}", i + 1)
                } else {
                    p.title
                }))
                .child(div().flex_1().truncate().child(host))
                .child(div().w(px(56.)).child(if p.disabled || p.local {
                    "停用"
                } else {
                    "啟用"
                }))
                .child(div().w(px(96.)).truncate().child(interval))
                .child(div().flex_1().truncate().child(p.ua))
                .child(div().w(px(56.)).child(p.order.to_string()))
                .on_mouse_down(
                    gpui::MouseButton::Right,
                    cx.listener(move |s, _, _, cx| {
                        select_source(&mut s.tools, i, false, false, true);
                        cx.notify();
                    }),
                )
                .on_click(cx.listener(move |s, ev: &gpui::ClickEvent, _, cx| {
                    let single = ev.click_count() == 1;
                    select_source(
                        &mut s.tools,
                        i,
                        single && ev.modifiers().control,
                        single && ev.modifiers().shift,
                        false,
                    );
                    if ev.click_count() == 2 {
                        action(s, "subedit", cx);
                    }
                    cx.notify()
                }))
        })))
}
#[test]
fn original_json_headers_override_defaults_and_stay_on_main_feed() {
    let db = rusqlite::Connection::open_in_memory().unwrap();
    let (_, pref) = db
        .query_row(
            r#"SELECT 'https://feed.invalid' Url, 'default-agent' UserAgent,
        '{"user-agent":"custom-agent","Authorization":"Bearer a:b"}' RequestHeaders"#,
            [],
            |r| Ok(original_source(r, 1).unwrap()),
        )
        .unwrap();
    assert!(pref.disabled);
    let input = pref.input("https://feed.invalid").unwrap();
    assert!(input.contains("header = \"user-agent: custom-agent\""));
    assert!(input.contains("header = \"Authorization: Bearer a:b\""));
    assert!(!input.contains("default-agent"));
    assert!(
        !Prefs::default()
            .input("https://other.invalid")
            .unwrap()
            .contains("Bearer")
    );
}

#[test]
fn reject_unsafe_or_duplicate_request_headers() {
    for headers in [
        r#"{"X":"a","X":"b"}"#,
        r#"{"X":"a","x":"b"}"#,
        r#"{"Authorization":1}"#,
        r#"{"Host":"other"}"#,
        r#"{"x":"a\nurl = x"}"#,
        r#"{"X":"\u0022"}"#,
        r#"{"X":"ok"} trailing"#,
        "X: one\nx: two",
    ] {
        let p = Prefs {
            headers: headers.into(),
            ..Default::default()
        };
        assert!(p.check().is_err(), "{headers}");
        assert!(p.input("https://feed.invalid").is_err());
    }
}

#[test]
fn validate_headers_and_results() {
    let mut p = Prefs {
        headers: "Authorization: Bearer token".into(),
        ..Default::default()
    };
    assert!(p.check().is_ok());
    for h in ["Host: other", "A: bad\"\nurl = x", "X: a\rb"] {
        p.headers = h.into();
        assert!(p.check().is_err())
    }
    let f = Flow {
        test: true,
        remove: true,
        sort: true,
        via: false,
    };
    assert!(f.finish(vec![(Profile::demo(4), None)]).is_err());
    assert_eq!(
        f.finish(vec![
            (Profile::demo(4), Some(50)),
            (Profile::demo(5), Some(2)),
            (Profile::demo(6), None)
        ])
        .unwrap()
        .iter()
        .map(|p| p.kind)
        .collect::<Vec<_>>(),
        [5, 4]
    );
}
impl Prefs {
    pub(crate) fn core(&self, default: Engine) -> Engine {
        match self.core.as_str() {
            "Xray" => Engine::Xray,
            "sing-box" => Engine::Sing,
            _ => default,
        }
    }
    pub(super) fn chain(&self, p: Profile, rows: &[Profile]) -> Result<Profile, &'static str> {
        if p.kind == 2 && self.pre_port > 0 {
            let mut custom = p;
            custom.extra["prePort"] = serde_json::json!(self.pre_port);
            return Ok(custom);
        }
        if self.prev.is_empty() && self.next.is_empty() {
            return Ok(p);
        }
        let lookup = |name: &str| {
            let mut matches = rows.iter().filter(|v| v.name == name);
            match (matches.next(), matches.next()) {
                (Some(v), None) if name != p.name => Ok(v.clone()),
                _ => Err("前後置節點名稱不存在、重複或引用自己"),
            }
        };
        let mut members = vec![];
        if !self.prev.is_empty() {
            members.push(lookup(&self.prev)?)
        }
        members.push(p.clone());
        if !self.next.is_empty() {
            members.push(lookup(&self.next)?)
        }
        crate::groups::create(&p.name, 102, "chain", &members)
    }
    fn convert(&self, source: &str) -> Result<String, &'static str> {
        if self.target.is_empty() {
            return Ok(source.to_owned());
        }
        if !valid(&self.converter) || !matches!(self.target.as_str(), "mixed" | "v2ray" | "ss") {
            return Err("請指定可信的 HTTPS 訂閱轉換服務");
        }
        let mut u = url::Url::parse(&self.converter).map_err(|_| "無效的轉換服務")?;
        // SubscriptionHandler converts only the main URL. Additional feeds may
        // carry independent credentials and must stay out of this request.
        let mut has_target = false;
        let mut has_url = false;
        for (key, value) in u.query_pairs() {
            match key.as_ref() {
                "url" if !has_url && value == "{0}" => has_url = true,
                "target" if !has_target && matches!(value.as_ref(), "mixed" | "v2ray" | "ss") => {
                    has_target = true;
                }
                "url" | "target" => return Err("轉換服務的 url 或 target 參數無效或重複"),
                _ => {}
            }
        }
        if has_url {
            // Only replace a query value, never interpolate into the host or path.
            let query = u.query_pairs().into_owned().collect::<Vec<_>>();
            u.set_query(None);
            for (key, value) in query {
                u.query_pairs_mut()
                    .append_pair(&key, if key == "url" { source } else { &value });
            }
        } else {
            u.query_pairs_mut().append_pair("url", source);
        }
        if !has_target {
            u.query_pairs_mut().append_pair("target", &self.target);
        }
        Ok(u.to_string())
    }
    fn resolve(&self, list: &mut [Profile]) -> Result<(), &'static str> {
        use std::net::ToSocketAddrs;
        if !self.resolve {
            return Ok(());
        }
        let mut cache = HashMap::new();
        for p in list
            .iter_mut()
            .filter(|v| !v.advanced && v.kind < 100 && v.host.parse::<std::net::IpAddr>().is_err())
        {
            if p.host.is_empty() || p.host.contains(':') {
                return Err("無效的節點名稱");
            }
            let ip = cache.entry(p.host.clone()).or_insert_with(|| {
                (p.host.as_str(), 0)
                    .to_socket_addrs()
                    .ok()?
                    .next()
                    .map(|addr| addr.ip().to_string())
            });
            if let Some(ip) = ip {
                if p.sni.is_empty() && matches!(p.security.as_str(), "tls" | "reality") {
                    p.sni = p.host.clone()
                }
                p.host = ip.clone()
            }
        }
        Ok(())
    }
}
#[test]
fn converter_template_preserves_options_and_only_sends_main_feed() {
    let mut p = Prefs {
        target: "mixed".into(),
        converter: "https://example.invalid/sub?url={0}&target=ss&config=a%26b".into(),
        more: "https://private.invalid/?secret=other".into(),
        ..Default::default()
    };
    let source = "https://feed.invalid/?token=x%2By&mode=1";
    let converted = url::Url::parse(&p.convert(source).unwrap()).unwrap();
    assert_eq!(
        converted.query_pairs().into_owned().collect::<Vec<_>>(),
        [
            ("url".into(), source.into()),
            ("target".into(), "ss".into()),
            ("config".into(), "a&b".into())
        ]
    );
    p.converter = "https://example.invalid/sub".into();
    let plain = p.convert(source).unwrap();
    assert!(!plain.contains("private.invalid"));
    assert!(plain.contains("target=mixed"));
    for query in ["url={0}&url={0}", "url=fixed", "target=ss&target=v2ray"] {
        p.converter = format!("https://example.invalid/sub?{query}");
        assert!(p.convert(source).is_err());
    }
}

#[test]
fn chain_and_converter() {
    let mut p = Prefs {
        prev: "entrance".into(),
        target: "mixed".into(),
        converter: "https://example.invalid/sub".into(),
        ..Default::default()
    };
    let mut a = Profile::demo(4);
    a.name = p.prev.clone();
    let b = Profile::demo(6);
    let url = p.convert("https://test.invalid/?key=a&path=b").unwrap();
    assert!(!url.contains("&path="));
    assert!(url.contains("target=mixed"));
    assert_eq!(
        p.chain(b.clone(), std::slice::from_ref(&a)).unwrap().kind,
        102
    );
    assert!(p.chain(b, &[a.clone(), a]).is_err());
    p.converter = "http://example.invalid".into();
    assert!(p.convert("https://test.invalid").is_err())
}

#[test]
fn subscription_draft_atomic_update() {
    let mut t = Tools {
        draft_url: "https://one.invalid".into(),
        ..Default::default()
    };
    let pref = Prefs {
        title: "demo".into(),
        ..Default::default()
    };
    stage_source(&mut t, pref.clone(), |_, _| Ok(())).unwrap();
    assert_eq!(t.sources.len(), 1);
    t.draft_url = t.sources[0].clone();
    assert!(stage_source(&mut t, pref.clone(), |_, _| panic!()).is_err());
    t.draft_origin = Some((0, t.sources[0].clone()));
    t.draft_url = "https://two.invalid".into();
    assert!(stage_source(&mut t, pref.clone(), |_, _| Err("failure")).is_err());
    assert_eq!(t.sources[0], "https://one.invalid");
    stage_source(&mut t, pref, |_, _| Ok(())).unwrap();
    assert_eq!(t.sources, ["https://two.invalid"]);
    assert_eq!(t.prefs.len(), 1);
    assert_eq!(t.prefs[&t.sources[0]].title, "demo");
}

pub(super) fn remove_selected(
    t: &mut Tools,
    save: impl FnOnce(&[String], &HashMap<String, Prefs>) -> Result<(), &'static str>,
) -> Result<(), &'static str> {
    let pending = std::mem::take(&mut t.pending_delete);
    if pending.is_empty()
        || pending
            .iter()
            .any(|(i, url)| url.is_empty() || t.sources.get(*i) != Some(url))
    {
        return Err("來源已變更，未刪除");
    }
    let mut sources = t.sources.clone();
    let mut prefs = t.prefs.clone();
    for (i, url) in pending {
        sources[i].clear();
        prefs.remove(&url);
    }
    save(&sources, &prefs)?;
    t.sources = sources;
    t.prefs = prefs;
    t.feed_selection.clear();
    t.feed_anchor = None;
    t.index = t
        .sources
        .iter()
        .position(|s| !s.is_empty())
        .unwrap_or_default();
    t.next = None;
    Ok(())
}

#[test]
fn multi_delete_preserves_slots() {
    let mut t = Tools {
        sources: vec!["a".into(), "b".into(), "c".into()],
        ..Default::default()
    };
    let pending = vec![(0, "a".to_owned()), (2, "c".to_owned())];
    t.pending_delete = pending.clone();
    assert!(remove_selected(&mut t, |_, _| Err("failure")).is_err());
    assert_eq!(t.sources, ["a", "b", "c"]);
    t.pending_delete = pending;
    remove_selected(&mut t, |_, _| Ok(())).unwrap();
    assert_eq!(t.sources, ["", "b", ""]);
    assert_eq!(t.index, 1);
}

pub(super) fn source_order(t: &Tools) -> Vec<usize> {
    let mut ids = (0..t.sources.len())
        .filter(|i| !t.sources[*i].is_empty())
        .collect::<Vec<_>>();
    ids.sort_by_key(|i| t.prefs.get(&t.sources[*i]).map_or(0, |p| p.order));

    ids
}
fn take_share(t: &mut Tools) -> Option<String> {
    let (i, url) = t.share_request.take()?;
    (i == t.index && t.sources.get(i) == Some(&url) && valid(&url)).then_some(url)
}
fn select_source(t: &mut Tools, i: usize, ctrl: bool, shift: bool, right: bool) {
    let mut active = i;
    t.feed_menu = right;
    if right {
        if !t.feed_selection.contains(&i) {
            t.feed_selection.clear();
            t.feed_anchor = Some(i);
        }
    } else if shift {
        let ids = source_order(t);
        let anchor = *t.feed_anchor.get_or_insert(t.index);
        let a = ids.iter().position(|v| *v == anchor);
        let b = ids.iter().position(|v| *v == i);
        if !ctrl {
            t.feed_selection.clear();
        }
        if let (Some(a), Some(b)) = (a, b) {
            t.feed_selection
                .extend_from_slice(&ids[a.min(b)..=a.max(b)]);
            t.feed_selection.sort_unstable();
            t.feed_selection.dedup();
        }
    } else {
        t.feed_anchor = Some(i);
        if ctrl {
            if t.feed_selection.is_empty() {
                t.feed_selection.push(t.index);
            }
            if !t.feed_selection.contains(&i) {
                t.feed_selection.push(i);
            } else if t.feed_selection.len() > 1 {
                t.feed_selection.retain(|v| *v != i);
                active = t.feed_selection[0];
            }
        } else {
            t.feed_selection.clear();
        }
    }
    if t.index != active {
        t.index = active;
        t.next = None;
    }
}

#[test]
fn subscription_range_uses_display_order() {
    let mut t = Tools {
        sources: vec![
            "a".into(),
            String::new(),
            "b".into(),
            "c".into(),
            "d".into(),
        ],
        ..Default::default()
    };
    t.prefs.insert(
        "c".into(),
        Prefs {
            order: -1,
            ..Default::default()
        },
    );
    select_source(&mut t, 3, false, false, false);
    select_source(&mut t, 2, false, true, false);
    assert_eq!(t.feed_selection, [0, 2, 3]);
    select_source(&mut t, 0, false, true, false);
    assert_eq!(t.feed_selection, [0, 3]);
    select_source(&mut t, 4, true, false, false);
    select_source(&mut t, 3, false, false, true);
    assert_eq!(t.feed_selection, [0, 3, 4]);
    assert_eq!(t.index, 3);
    assert!(t.feed_menu);
    select_source(&mut t, 2, false, false, true);
    assert!(t.feed_selection.is_empty());
    assert_eq!(t.index, 2);
}
#[test]
fn subscription_share_must_match_once() {
    let url = "https://example.invalid/secret".to_string();
    let mut t = Tools {
        sources: vec![url.clone()],
        ..Default::default()
    };
    assert!(take_share(&mut t).is_none());
    t.share_request = Some((0, url.clone()));
    assert_eq!(take_share(&mut t), Some(url.clone()));
    assert!(take_share(&mut t).is_none());
    t.share_request = Some((0, url));
    t.sources[0] = "https://other.invalid".into();
    assert!(take_share(&mut t).is_none());
}

#[test]
fn original_subscription_and_blank_local_group() {
    let db = rusqlite::Connection::open_in_memory().unwrap();
    let (u,p)=db.query_row("SELECT 2 SubItemType,'https://a.invalid' Url, 'https://b.invalid, https://c.invalid' MoreUrl, 'Test' Remarks, 'User-Agent: Test' RequestHeaders, 24 CustomCoreType, 120 AutoUpdateInterval, 9 UpdateTime, 1111 PreSocksPort, 'Before' PrevProfile, 'After' NextProfile, 1 Enabled",[],|r|Ok(original_source(r,1).unwrap())).unwrap();
    assert!(valid(&u) && p.disabled);
    assert_eq!(p.interval().as_secs(), 7200);
    assert_eq!(p.urls().count(), 2);
    assert_eq!(p.original_enabled, Some(true));
    assert_eq!(p.core, "sing-box");
    assert_eq!(
        (p.prev.as_str(), p.next.as_str(), p.pre_port),
        ("Before", "After", 1111)
    );
    let (key, local) = db
        .query_row("SELECT 1 SubItemType,'Local' Remarks", [], |r| {
            Ok(original_source(r, 2).unwrap())
        })
        .unwrap();
    assert!(local.local && is_local_key(&key) && !valid(&key));
    assert!(local.interval().is_zero());
    let mut t = Tools::default();
    stage_source(&mut t, local, |_, _| Ok(())).unwrap();
    assert!(is_local_key(&t.sources[0]));
}

#[test]
fn unique_chain_candidates() {
    let mut p = Profile::demo(1);
    p.name = "duplicate".into();
    let mut q = p.clone();
    q.name = "unique".into();
    assert_eq!(candidates(&[p.clone(), p, q]), ["unique"]);
}
