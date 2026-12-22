mod compat;
mod dns_edit;
mod dns_menu;
mod dns_source;
mod library;
mod quick;
pub(super) use quick::{quick_label, quick_open, quick_view, resume_quick};
mod region;
mod remote;
use super::Panel;
use gpui::{ClipboardItem, Context, Div, KeyDownEvent, div, prelude::*, px, rgb};
use serde_json::{Value, json};
use std::collections::BTreeSet;
type Result<T> = std::result::Result<T, &'static str>;
#[cfg(windows)]
pub(super) fn original_policy(dir: &std::path::Path) -> Result<Option<Value>> {
    library::original_policy(dir)
}
pub(super) fn import_original(db: &rusqlite::Connection, dir: &std::path::Path) -> Result<usize> {
    dns_source::import(db, dir)?;
    library::import_original(db, dir)
}
#[derive(Default)]
pub struct Rules {
    compat: compat::Compat,
    dns_edit: Option<dns_edit::Draft>,
    dns_menu: Option<dns_menu::Menu>,
    library: library::Library,
    quick: quick::Picker,
    region: region::Region,
    remote: remote::Remote,
    incoming: Vec<Value>,
    rows: Vec<Value>,
    selected: BTreeSet<usize>,
    editing: Option<Value>,
    pick: bool,
    pick_page: usize,
    search: String,
    field: &'static str,
    final_tag: String,
    srs_dir: String,
    domain_strategy: String,
    resolve_strategy: String,
    autosort: bool,
    dns: String,
    direct_dns: String,
    stale: bool,
    parallel: bool,
    happy: bool,
    expected: String,
    tcp: bool,
    strategy: String,
    hosts: String,
    fake: bool,
    fake6: bool,
    range4: String,
    range6: String,
    system_hosts: bool,
    common_hosts: bool,
    aaaa: bool,
    binding: bool,
    advanced: bool,
}
pub(super) fn open_section(p: &mut Panel, id: &str, cx: &mut Context<Panel>) {
    if id == "dns-page" {
        p.rules.advanced = true;
        p.rules.region.visible = false;
    } else {
        dispatch(p, "area-open", cx);
    }
}
pub fn open(p: &mut Panel) {
    let o = p.policy();
    let picker = std::mem::take(&mut p.rules.quick);
    p.rules = from_policy(&o, matches!(p.engine, crate::Engine::Xray));
    p.rules.quick = picker;
}
fn from_policy(o: &Value, x: bool) -> Rules {
    let mut s = Rules {
        compat: compat::Compat::load(o, x),
        domain_strategy: o["domain_strategy"].as_str().unwrap_or("AsIs").into(),
        resolve_strategy: o["resolve_strategy"].as_str().unwrap_or("auto").into(),
        strategy: o["dns_strategy"].as_str().unwrap_or("auto").into(),
        tcp: o["dns_tcp"] == true,
        fake: o["fake_ip"] == true,
        fake6: o["fake_ipv6"] == true,
        range4: o["fake_range"].as_str().unwrap_or("198.18.0.0/15").into(),
        range6: o["fake_range6"].as_str().unwrap_or("fc00::/18").into(),
        system_hosts: o["system_hosts"] == true,
        common_hosts: o["common_hosts"] == true,
        hosts: o["hosts"].as_str().unwrap_or_default().to_owned(),
        aaaa: o["block_aaaa"] == true,
        binding: o["block_binding"] == true,
        rows: o["rules"].as_array().cloned().unwrap_or_default(),
        srs_dir: o["srs_dir"].as_str().unwrap_or_default().to_owned(),
        final_tag: o["final"].as_str().unwrap_or("proxy").into(),
        direct_dns: o["direct_dns"].as_str().unwrap_or_default().to_owned(),
        stale: o["serve_stale"] == true,
        parallel: o["parallel_query"] == true,
        happy: o["happy_eyeballs"] == true,
        expected: o["expected_ips"].as_str().unwrap_or_default().to_owned(),
        dns: o["dns"].as_str().unwrap_or("").into(),
        ..Default::default()
    };
    s.region.code = o["region"].as_str().unwrap_or_default().to_owned();
    s
}
fn next(s: &str) -> &'static str {
    match s {
        "proxy" => "direct",
        "direct" => "block",
        _ => "proxy",
    }
}
fn split(s: &str) -> Vec<&str> {
    s.split(|c: char| c.is_whitespace() || matches!(c, ',' | '，'))
        .filter(|t| !t.is_empty())
        .collect()
}
fn validate(v: &Value) -> Result<()> {
    let mut active = v.clone();
    if !active.is_object() {
        return Err("需要 JSON 規則物件");
    }
    if !v["enabled"].is_null() && !v["enabled"].is_boolean() {
        return Err("enabled 必須為布林值");
    }
    active["enabled"] = json!(true);
    crate::network::convert(&active, false)?;
    crate::network::convert(&active, true)?;
    Ok(())
}
// Mirrors RoutingRuleUtils.Normalize. A disabled rule cannot shadow any later rules.
fn catch_all(v: &Value) -> bool {
    v["enabled"] != false && unconstrained(v)
}
fn unconstrained(v: &Value) -> bool {
    v["ruleType"] != 2
        && ["domain", "inboundTag", "process", "protocol"]
            .iter()
            .all(|k| v[*k].is_null() || v[*k].as_array().is_some_and(Vec::is_empty))
        && (v["ip"].is_null()
            || v["ip"].as_array().is_some_and(|a| {
                a.iter()
                    .all(|ip| matches!(ip.as_str(), Some("0.0.0.0/0" | "::/0")))
            }))
        && (v["port"].is_null() || matches!(v["port"].as_str(), Some("" | "0-65535" | "1-65535")))
        && (v["network"].is_null()
            || matches!(v["network"].as_str(), Some("" | "tcp,udp" | "udp,tcp")))
}

fn migrate_fallback(rows: &mut Vec<Value>, final_tag: &mut String) {
    if let Some(i) = rows.iter().position(catch_all) {
        if let Some(tag) = rows[i]["outboundTag"].as_str() {
            *final_tag = tag.into();
        }
        let mut tail = rows.split_off(i);
        tail.retain(|v| v["ruleType"] == 2);
        rows.append(&mut tail);
    }
}

// A domain array is an OR. Keep both halves at the same priority and
// duplicate the other conditions, which must still hold for either match.
fn split_geosite(v: &mut Value) -> Result<Option<Value>> {
    let Some(domains) = v.get_mut("domain").and_then(Value::as_array_mut) else {
        return Ok(None);
    };
    if domains.len() > 4096 {
        return Err("規則過長");
    }
    let is_site = |d: &Value| d.as_str().is_some_and(|s| s.starts_with("geosite:"));
    let Some(first) = domains.first().map(is_site) else {
        return Ok(None);
    };
    if domains.iter().all(|d| is_site(d) == first) {
        return Ok(None);
    }
    let (head, tail): (Vec<_>, Vec<_>) = domains.drain(..).partition(|d| is_site(d) == first);
    let mut other = v.clone();
    v["domain"] = Value::Array(head);
    other["domain"] = Value::Array(tail);
    if !other["id"].is_null() {
        other["id"] = json!(uuid::Uuid::new_v4().simple().to_string());
    }
    Ok(Some(other))
}

fn import(raw: &str) -> Result<Vec<Value>> {
    if raw.len() > 4 * 1024 * 1024 {
        return Err("檔案超過 4 MiB");
    }
    let data: Vec<Value> = serde_json::from_str(raw.trim_start_matches('\u{feff}'))
        .map_err(|_| "需要 v2rayN JSON 規則陣列")?;
    if data.is_empty() || data.len() > 4096 {
        return Err("規則筆數須為 1 到 4096");
    }
    let mut result = Vec::with_capacity(data.len());
    for mut rule in data {
        let v = &mut rule;
        // SQLite stores the .NET property names, while exported rules use camelCase.
        let fields = v.as_object_mut().ok_or("需要 JSON 規則物件")?;
        for key in [
            "id",
            "port",
            "network",
            "inboundTag",
            "outboundTag",
            "ip",
            "domain",
            "protocol",
            "process",
            "enabled",
            "remarks",
            "ruleType",
        ] {
            let mut original = key.to_owned();
            original[..1].make_ascii_uppercase();
            if let Some(value) = fields.remove(&original)
                && fields.insert(key.to_owned(), value).is_some()
            {
                return Err("規則欄位大小寫重複");
            }
        }
        if crate::network::profile_name(v).is_some() {
            return Err("匯入規則不可自動指定本機節點，請改用 proxy 後手動選擇");
        }
        for key in ["port", "network"] {
            if let Some(text) = v[key].as_str() {
                v[key] = json!(text.trim());
            }
        }
        if let Some(ips) = v["ip"].as_array_mut() {
            for ip in ips {
                if let Some(text) = ip.as_str() {
                    *ip = json!(text.trim());
                }
            }
        }
        // Upstream presets use this sentinel for every destination port.
        if v["port"] == "0-65535" || catch_all(v) {
            v["port"] = json!("1-65535");
        }
        if v["network"] == "udp,tcp" {
            v["network"] = json!("tcp,udp");
        }
        let other = split_geosite(v)?;
        validate(v)?;
        result.push(rule);
        if let Some(other) = other {
            validate(&other)?;
            result.push(other);
        }
        if result.len() > 4096 {
            return Err("拆分區域條件後規則超過 4096 筆");
        }
    }
    Ok(result)
}
#[test]
fn mixed_domain_import_is_atomic_and_bounded() {
    let rule = json!({"domain":["geosite:cn","full:example.invalid"],"outboundTag":"direct","enabled":false,"id":"first","network":"udp","port":"443"});
    let rows = import(&json!([rule]).to_string()).unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["domain"], json!(["geosite:cn"]));
    assert_eq!(rows[1]["domain"], json!(["full:example.invalid"]));
    assert_ne!(rows[0]["id"], rows[1]["id"]);
    for row in &rows {
        assert_eq!(row["enabled"], false);
        assert_eq!(row["network"], "udp");
        assert_eq!(row["port"], "443");
        assert_eq!(row["outboundTag"], "direct");
    }
    assert!(import(r#"[{"domain":["geosite:cn","full:"],"outboundTag":"proxy"}]"#).is_err());
    assert!(import(&Value::Array(vec![rule; 2049]).to_string()).is_err());
}
#[test]
fn original_rule_property_names() {
    let padded = import(
        r#"[{"Ip":[" ::/0 "],"Network":" udp,tcp ","Port":" 0-65535 ","OutboundTag":"direct"}]"#,
    )
    .unwrap();
    assert!(catch_all(&padded[0]));
    let rows=import(r#"[{"Domain":["domain:example.invalid"],"Enabled":false,"Id":"a","Ip":null,"InboundTag":null,"Network":"tcp","OutboundTag":"direct","Port":"443","Protocol":null,"Process":null,"Remarks":"test","RuleType":1}]"#).unwrap();
    assert_eq!(
        import(r#"[{"Port":"0-65535","OutboundTag":"proxy"}]"#).unwrap()[0]["port"],
        "1-65535"
    );
    assert_eq!(rows[0]["enabled"], false);
    assert_eq!(rows[0]["outboundTag"], "direct");
    assert_eq!(rows[0]["ruleType"], 1);
    assert!(rows[0].get("Domain").is_none());
    assert!(import(r#"[{"network":"tcp","OutboundTag":"block","outboundTag":"proxy"}]"#).is_err());
}
impl Rules {
    fn text(&self, k: &str) -> String {
        if k == "node-search" {
            return self.search.clone();
        }
        if k == "bootstrap" {
            return self.compat.bootstrap.clone();
        }
        if k == "source-url" {
            return self.remote.url.clone();
        }
        if k == "bundle-icon" {
            return self.library.icon_path.clone();
        }
        if k == "bundle-name" {
            return self.library.name.clone();
        }
        if k == "bundle-sort" {
            return self.library.sort.clone();
        }
        if k == "direct-dns" {
            return self.direct_dns.clone();
        }
        if k == "dns" {
            return self.dns.clone();
        }
        let Some(v) = &self.editing else {
            return String::new();
        };
        v[k].as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|t| t.as_str())
                    .collect::<Vec<_>>()
                    .join(",")
            })
            .unwrap_or_else(|| v[k].as_str().unwrap_or("").into())
    }
    fn set(&mut self, s: String) {
        if self.field == "node-search" {
            self.search = s;
            self.pick_page = 0;
            return;
        }
        if self.field == "bootstrap" {
            self.compat.bootstrap = s;
            return;
        }
        if self.field == "source-url" {
            self.remote.url = s;
            return;
        }
        if self.field == "bundle-icon" {
            self.library.icon_path = s;
            self.library.icon.clear();
            return;
        }
        if self.field == "bundle-name" {
            self.library.name = s;
            return;
        }
        if self.field == "bundle-sort" {
            self.library.sort = s;
            return;
        }
        if self.field == "direct-dns" {
            self.direct_dns = s;
            return;
        }
        if self.field == "dns" {
            self.dns = s;
            return;
        }
        if let Some(v) = &mut self.editing {
            v[self.field] = json!(s)
        }
    }
    fn commit(&mut self) -> Result<()> {
        let mut v = self.editing.clone().ok_or("請先編輯")?;
        for k in ["domain", "ip", "process"] {
            let value = self.text(k);
            let mut items = if k == "process" {
                value
                    .split([',', '，', '\n', '\r'])
                    .map(|s| s.trim().trim_matches('"').trim())
                    .filter(|s| !s.is_empty())
                    .collect()
            } else {
                split(&value)
            };
            if self.autosort {
                items.sort_unstable();
                items.dedup();
            }
            v[k] = json!(items)
        }
        if unconstrained(&v) {
            return Err("請加入有效的匹配條件。全部流量請改用預設出口。");
        }
        validate(&v)?;
        if let Some(&i) = self.selected.first() {
            self.rows[i] = v
        } else {
            if self.rows.len() >= 4096 {
                return Err("最多 4096 筆規則");
            }
            self.rows.push(v);
            self.selected.insert(self.rows.len() - 1);
        }
        self.editing = None;
        self.field = "";
        Ok(())
    }
    fn export_selected(&self) -> Result<String> {
        if self.selected.is_empty() {
            return Err("未選取規則");
        }
        let mut data = Vec::new();
        for &i in &self.selected {
            let mut item = self.rows.get(i).ok_or("請重新選取規則")?.clone();
            item.as_object_mut().ok_or("規則格式錯誤")?.remove("id");
            data.push(item);
        }
        serde_json::to_string_pretty(&data).map_err(|_| "無法編碼選取的規則")
    }
    fn merge(&mut self, replace: bool) -> Result<()> {
        if self.incoming.is_empty() {
            return Err("尚無規則");
        }
        let first = if replace { 0 } else { self.rows.len() };
        if first + self.incoming.len() > 4096 {
            return Err("規則筆數超限");
        }
        if replace {
            self.rows.clear()
        }
        migrate_fallback(&mut self.incoming, &mut self.final_tag);
        for mut v in self.incoming.drain(..) {
            v["id"] = json!(uuid::Uuid::new_v4().simple().to_string());
            self.rows.push(v)
        }
        self.selected = (first..self.rows.len()).collect();
        Ok(())
    }
    fn shift(&mut self, k: &str) {
        if self.rows.is_empty() || self.selected.is_empty() {
            return;
        }
        let n = self.rows.len();
        let mut order: Vec<_> = (0..n).collect();
        match k {
            "t" => order.sort_by_key(|i| !self.selected.contains(i)),
            "b" => order.sort_by_key(|i| self.selected.contains(i)),
            "u" => {
                for i in 1..n {
                    if self.selected.contains(&order[i]) && !self.selected.contains(&order[i - 1]) {
                        order.swap(i, i - 1)
                    }
                }
            }
            "d" => {
                for i in (0..n - 1).rev() {
                    if self.selected.contains(&order[i]) && !self.selected.contains(&order[i + 1]) {
                        order.swap(i, i + 1)
                    }
                }
            }
            _ => return,
        }
        let mut selected = BTreeSet::new();
        self.rows = order
            .into_iter()
            .enumerate()
            .map(|(target, i)| {
                if self.selected.contains(&i) {
                    selected.insert(target);
                }
                self.rows[i].take()
            })
            .collect();
        self.selected = selected
    }
}
fn run(p: &mut Panel, k: &'static str, cx: &mut Context<Panel>) -> Result<()> {
    let s = &mut p.rules;
    if dns_menu::Menu::toggle(s, k) {
        return Ok(());
    }
    match k {
        "load-dns-item" => {
            s.field = "";
            let skipped = s.compat.load_draft()?;
            p.status = format!(
                "已載入所選核心的原版 DNS 草稿，跳過 {skipped} 個不支援欄位。請確認並手動啟用。"
            );
        }
        k if k.starts_with("custom-") => {
            s.field = "";
            s.compat.action(k, cx)?
        }
        k if k.starts_with("sets") => library::action(p, k)?,
        "http" | "tls" | "quic" | "bittorrent" | "in-socks" | "in-http" | "in-tun" => {
            let (key, val) = if let Some(tag) = k.strip_prefix("in-") {
                ("inboundTag", tag)
            } else {
                ("protocol", k)
            };
            let rule = s.editing.as_mut().ok_or("請先新增規則")?;
            if rule[key].is_null() {
                rule[key] = json!([])
            }
            let arr = rule[key].as_array_mut().ok_or("無效的規則欄位")?;
            if let Some(i) = arr.iter().position(|v| v == val) {
                arr.remove(i);
            } else {
                arr.push(json!(val))
            }
        }
        k if k.starts_with("area-") => region::action(p, k, cx)?,
        "srs-folder" => {
            if let Some(dir) = rfd::FileDialog::new()
                .set_title("選擇含 geoip-*.srs 與 geosite-*.srs 的目錄")
                .pick_folder()
            {
                s.region.code.clear();
                s.srs_dir = dir.to_str().ok_or("目錄路徑無效")?.to_string()
            }
        }
        "srs-clear" => {
            s.region.code.clear();
            s.srs_dir.clear()
        }
        "autosort" => s.autosort = !s.autosort,
        "domain-mode" => {
            s.domain_strategy = match s.domain_strategy.as_str() {
                "AsIs" => "IPIfNonMatch",
                "IPIfNonMatch" => "IPOnDemand",
                _ => "AsIs",
            }
            .into()
        }
        "resolve-mode" => {
            s.resolve_strategy = match s.resolve_strategy.as_str() {
                "auto" => "prefer_ipv4",
                "prefer_ipv4" => "prefer_ipv6",
                "prefer_ipv6" => "ipv4_only",
                "ipv4_only" => "ipv6_only",
                _ => "auto",
            }
            .into()
        }
        "dns-options" => {
            s.advanced = !s.advanced;
            s.field = ""
        }
        "stale" => s.stale = !s.stale,
        "parallel" => s.parallel = !s.parallel,
        "happy" => s.happy = !s.happy,
        "rule-kind" => {
            if let Some(v) = s.editing.as_mut() {
                v["ruleType"] = match v["ruleType"].as_u64() {
                    Some(0) => json!(1),
                    Some(1) => json!(2),
                    Some(2) => Value::Null,
                    _ => json!(0),
                }
            }
        }
        "tcp" => s.tcp = !s.tcp,
        "aaaa" => {
            s.aaaa = !s.aaaa;
            if s.aaaa {
                s.fake6 = false;
            }
        }
        "domain" | "ip" | "process" => {
            s.field = "";
            let v = s.editing.as_ref().ok_or("請先編輯規則")?;
            let text = if let Some(arr) = v[k].as_array() {
                arr.iter()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join("\n")
            } else {
                s.text(k)
            };
            s.dns_edit = Some(dns_edit::Draft::start(text, k));
        }
        "edit-json" | "edit-hosts" => {
            s.field = "";
            let json = k == "edit-json";
            s.dns_edit = Some(dns_edit::Draft::start(
                if json {
                    s.compat.text()
                } else {
                    s.hosts.replace("\r\n", "\n")
                },
                k,
            ));
        }
        "cancel-dns" => s.dns_edit = None,
        "accept-dns" => dns_edit::accept(s)?,

        "binding" => s.binding = !s.binding,
        "hosts" => {
            s.hosts = cx
                .read_from_clipboard()
                .and_then(|c| c.text())
                .filter(|c| !c.is_empty() && c.len() <= 65536)
                .ok_or("請複製 IP 與對應網域，每行一筆，最多 64 KiB")?
        }
        "fake-ip" => {
            s.fake = !s.fake;
            if !s.fake {
                s.fake6 = false
            }
        }
        "fake-ipv6" => {
            if !s.fake || s.aaaa {
                return Err("請啟用 FakeIP 並允許 AAAA 查詢");
            }
            s.fake6 = !s.fake6
        }
        "system-hosts" => s.system_hosts = !s.system_hosts,
        "common-hosts" => s.common_hosts = !s.common_hosts,
        "clearhosts" => s.hosts.clear(),
        "add" => {
            s.selected.clear();
            s.editing = Some(json!({"enabled":true,"outboundTag":"proxy","ruleType":null}));
            s.field = "remarks"
        }
        "edit" => {
            if s.selected.len() != 1 {
                return Err("請選取一條規則");
            }
            s.editing = Some(s.rows[*s.selected.first().unwrap()].clone());
            s.field = "remarks"
        }
        "enabled" => {
            if let Some(ref mut v) = s.editing {
                v["enabled"] = json!(v["enabled"] == false)
            }
        }
        "choose-node" => {
            s.pick = true;
            s.field = "node-search";
            s.pick_page = 0;
            s.search.clear()
        }
        "pick-prev" => s.pick_page = s.pick_page.saturating_sub(1),
        "pick-next" => s.pick_page += 1,
        "exit-pick" => {
            s.pick = false;
            s.field = ""
        }
        "target" => {
            if let Some(ref mut v) = s.editing {
                v["outboundTag"] = json!(next(v["outboundTag"].as_str().unwrap_or("")))
            }
        }
        "net" => {
            if let Some(ref mut v) = s.editing {
                v["network"] = json!(match v["network"].as_str() {
                    Some("tcp") => "udp",
                    Some("udp") => "tcp,udp",
                    Some("tcp,udp" | "udp,tcp") => "",
                    _ => "tcp",
                })
            }
        }
        "final" => s.final_tag = next(&s.final_tag).into(),
        "t" | "u" | "d" | "b" => {
            s.shift(k);
            s.field = ""
        }
        "all" => {
            s.selected = (0..s.rows.len()).collect();
            s.field = ""
        }
        "delete" => {
            for i in std::mem::take(&mut s.selected).into_iter().rev() {
                s.rows.remove(i);
            }
            s.field = ""
        }
        "copy" => {
            cx.write_to_clipboard(ClipboardItem::new_string(s.export_selected()?));
            p.status = "已複製選取的規則".into()
        }
        "from-url" => {
            s.remote.visible = true;
            s.field = "source-url"
        }
        "fetch-rules" => remote::start(s, cx)?,
        "import-cancel" => {
            s.remote = remote::Remote::default();
            s.incoming.clear();
            s.field = ""
        }
        "append-import" | "replace-import" => {
            s.merge(k == "replace-import")?;
            p.status = "已更新路由草稿，請確認後套用".into()
        }
        "paste" | "file" => {
            let raw = if k == "file" {
                let Some(path) = rfd::FileDialog::new()
                    .add_filter("JSON", &["json"])
                    .pick_file()
                else {
                    return Ok(());
                };
                use std::io::Read;
                let mut raw = String::new();
                std::fs::File::open(path)
                    .and_then(|f| f.take(4194305).read_to_string(&mut raw))
                    .map_err(|_| "無法讀取 JSON 檔案")?;
                raw
            } else {
                cx.read_from_clipboard()
                    .and_then(|v| v.text())
                    .ok_or("剪貼簿沒有文字")?
            };
            s.incoming = import(&raw)?;
            s.field = "";
        }
        "commit" => s.commit()?,
        "close" => {
            s.editing = None;
            s.field = ""
        }
        "cancel" => {
            open(p);
            p.status = "已重設草稿".into()
        }
        "save" => {
            if p.session.is_some() {
                return Err("請先停止核心");
            }
            let mut v = p.policy();
            p.rules.compat.write(&mut v)?;
            v["rules"] = json!(p.rules.rows);
            v["domain_strategy"] = json!(p.rules.domain_strategy);
            v["resolve_strategy"] = json!(p.rules.resolve_strategy);
            v["dns_tcp"] = json!(p.rules.tcp);
            if p.rules.direct_dns.trim().is_empty() {
                v.as_object_mut().unwrap().remove("direct_dns");
            } else {
                v["direct_dns"] = json!(p.rules.direct_dns.trim())
            }
            v["serve_stale"] = json!(p.rules.stale);
            v["parallel_query"] = json!(p.rules.parallel);
            v["happy_eyeballs"] = json!(p.rules.happy);
            v["expected_ips"] = json!(p.rules.expected);
            v["dns_strategy"] = json!(p.rules.strategy);
            v["hosts"] = json!(p.rules.hosts);
            v["fake_ip"] = json!(p.rules.fake);
            v["fake_ipv6"] = json!(p.rules.fake6);
            v["fake_range"] = json!(p.rules.range4);
            v["fake_range6"] = json!(p.rules.range6);
            v["system_hosts"] = json!(p.rules.system_hosts);
            v["common_hosts"] = json!(p.rules.common_hosts);
            v["block_aaaa"] = json!(p.rules.aaaa);
            v["block_binding"] = json!(p.rules.binding);
            v["final"] = json!(p.rules.final_tag);
            v["srs_dir"] = json!(p.rules.srs_dir);
            v["region"] = json!(p.rules.region.code);
            if p.rules.dns.trim().is_empty() {
                v.as_object_mut().unwrap().remove("dns");
            } else {
                v["dns"] = json!(p.rules.dns.trim())
            }
            crate::network::bind_profiles(&mut v, &p.rows)?;
            let config = p
                .engine
                .configured(&crate::Profile::demo(6), p.options.port(), &v)?;
            if has_regions(&p.rules.rows) {
                p.engine.validate(&config).map_err(
                    |_| "請確認核心支援所選地區資料，並更新 geoip.dat、geosite.dat 或 .srs",
                )?
            } else if p.rules.compat.enabled[usize::from(matches!(p.engine, crate::Engine::Sing))] {
                p.engine.validate(&config)?;
            }
            p.tools.policy = Some(v);
            p.rules.field = "";
            p.status = "已套用本次設定，下次啟動核心生效".into();
        }
        _ => s.field = k,
    }
    Ok(())
}
fn dispatch(p: &mut Panel, k: &'static str, cx: &mut Context<Panel>) {
    if let Err(e) = run(p, k, cx) {
        p.status = e.into()
    }
    cx.notify()
}
pub fn key(p: &mut Panel, ev: &KeyDownEvent, cx: &mut Context<Panel>) {
    let k = &ev.keystroke;
    let name = k.key.as_str();
    if let Some(m) = p.rules.dns_menu {
        m.key(&mut p.rules, name);
        cx.notify();
        return;
    }
    if p.rules.dns_edit.is_some() {
        dns_edit::key(p, ev, cx);
        return;
    }
    if p.rules.region.visible {
        if name == "escape" {
            dispatch(p, "area-close", cx)
        }
        return;
    }
    if name == "escape" {
        dispatch(
            p,
            if p.rules.pick {
                "exit-pick"
            } else if p.rules.remote.visible || !p.rules.incoming.is_empty() {
                "import-cancel"
            } else {
                "close"
            },
            cx,
        );
        return;
    }
    if !p.rules.field.is_empty() {
        let mut val = p.rules.text(p.rules.field);
        match name {
            "enter" => {
                if p.rules.pick {
                    return;
                }
                if p.rules.editing.is_some() {
                    dispatch(p, "commit", cx);
                    return;
                }
                p.rules.field = "";
                cx.notify();
                return;
            }
            "backspace" => {
                val.pop();
            }
            "delete" => val.clear(),
            "v" if k.modifiers.control => val.push_str(
                &cx.read_from_clipboard()
                    .and_then(|v| v.text())
                    .unwrap_or_default(),
            ),
            _ if !k.modifiers.control && !k.modifiers.alt => {
                if let Some(text) = &k.key_char {
                    val.push_str(text)
                }
            }
            _ => return,
        }
        if val.len() < 65536 {
            p.rules.set(val)
        }
        cx.notify();
        return;
    }
    if p.rules.remote.visible || !p.rules.incoming.is_empty() {
        return;
    }
    if p.rules.editing.is_some() {
        return;
    }
    if p.rules.library.visible {
        let action = match (k.modifiers.control, name) {
            (true, "a") => "sets-all",
            (false, "delete" | "backspace") => "sets-delete",
            (false, "enter") => "sets-use",
            _ => return,
        };
        dispatch(p, action, cx);
        return;
    }
    if p.rules.advanced {
        return;
    }
    let action = match (k.modifiers.control, name) {
        (true, "a") => "all",
        (true, "c") => "copy",
        (false, "t") => "t",
        (false, "u") => "u",
        (false, "d") => "d",
        (false, "b") => "b",
        (false, "delete" | "backspace") => "delete",
        (false, "enter") => "edit",
        _ => return,
    };
    dispatch(p, action, cx);
}
pub(super) fn dns_views(p: &Panel) -> (bool, bool) {
    (p.rules.advanced, p.rules.compat.visible)
}
fn button(
    cx: &Context<Panel>,
    k: &'static str,
    l: impl Into<gpui::SharedString>,
    on: bool,
) -> gpui::Stateful<Div> {
    super::click_smoke::target(div(), k)
        .id(k)
        .rounded_md()
        .cursor_pointer()
        .px_3()
        .py_2()
        .bg(rgb(if on { 0x1464ea } else { 0xedf3fc }))
        .text_color(rgb(if on { 0xffffff } else { 0x24395b }))
        .child(l.into())
        .hover(|s| s.opacity(0.8))
        .on_click(cx.listener(move |p, _, _, cx| dispatch(p, k, cx)))
}
pub fn render(p: &Panel, cx: &mut Context<Panel>) -> impl IntoElement + 'static {
    let s = &p.rules;
    let row = || div().flex().gap_2().items_center();
    let b = |k, l: &'static str| button(cx, k, l, false);
    let field = |k, l: &str| {
        button(
            cx,
            k,
            format!(
                "{l}    {}{}",
                s.text(k).replace(['\n', '\r'], " "),
                if k == s.field { "│" } else { "" }
            ),
            k == s.field,
        )
        .truncate()
    };
    let view = div()
        .size_full()
        .p_4()
        .bg(rgb(0xffffff))
        .rounded_lg()
        .flex()
        .flex_col()
        .gap_3();
    if let Some(d) = &s.dns_edit {
        return d.render(view, cx);
    }
    if s.region.visible {
        return region::render(view, p, cx);
    }
    if !s.incoming.is_empty() {
        return view
            .child(format!(
                "匯入 {} 條規則   ·   目前草稿有 {} 條",
                s.incoming.len(),
                s.rows.len()
            ))
            .when_some(s.incoming.iter().find(|v| catch_all(v)), |d, v| {
                d.child(format!(
                    "將預設出口設為 {}，略過其後的路由規則並保留 DNS 規則",
                    v["outboundTag"]
                ))
            })
            .child(
                div()
                    .id("rule-preview")
                    .flex_1()
                    .overflow_y_scroll()
                    .children(
                        s.incoming
                            .iter()
                            .map(|v| div().py_1().truncate().child(v.to_string())),
                    ),
            )
            .child(
                row()
                    .child(button(cx, "append-import", "附加到草稿", true))
                    .child(b("replace-import", "取代草稿"))
                    .child(b("import-cancel", "取消")),
            );
    }
    if s.remote.visible {
        if s.remote.pending.is_some() {
            return view
                .child("下載中，最多等候 20 秒。離開後會捨棄下載結果。")
                .child(b("import-cancel", "捨棄結果並返回"));
        }
        return view
            .child("由 HTTPS 匯入規則")
            .child(field("source-url", "來源網址"))
            .child("Ctrl+V 貼上。直接連線，不跟隨重新導向，不儲存網址。")
            .child("僅接受 4 MiB 以內的 v2rayN JSON 規則陣列。")
            .child(
                row()
                    .child(button(cx, "fetch-rules", "下載並預覽", true))
                    .child(b("import-cancel", "返回")),
            );
    }
    if s.pick {
        let query = s.search.to_lowercase();
        let rows = p
            .rows
            .iter()
            .enumerate()
            .filter(|(_, node)| {
                matches!(node.kind, 1 | 3..=12 | 14)
                    && !node.advanced
                    && !matches!(node.name.as_str(), "" | "direct" | "block" | "proxy")
                    && (node.name.to_lowercase().contains(&query)
                        || node.group_name.to_lowercase().contains(&query)
                        || node.protocol().to_lowercase().contains(&query))
            })
            .collect::<Vec<_>>();
        let pages = rows.len().div_ceil(200).max(1);
        let page = s.pick_page.min(pages - 1);
        let rows = rows
            .into_iter()
            .skip(page * 200)
            .take(200)
            .map(|(i, node)| {
                let name = node.name.clone();
                row()
                    .id(i)
                    .rounded_md()
                    .cursor_pointer()
                    .p_2()
                    .hover(|r| r.bg(rgb(0xe5f0ff)))
                    .child(node.protocol())
                    .child(div().flex_1().truncate().child(name.clone()))
                    .child(node.group_name.clone())
                    .on_click(cx.listener(move |p, _, _, cx| {
                        if let Some(v) = p.rules.editing.as_mut() {
                            v["outboundTag"] = json!(name)
                        }
                        dispatch(p, "exit-pick", cx)
                    }))
            });
        return view
            .child("選擇出口節點")
            .child(
                row()
                    .child(field("node-search", "名稱、訂閱群組或協定").flex_1())
                    .when(page > 0, |r| r.child(b("pick-prev", "上一頁")))
                    .child(format!("{} / {pages}", page + 1))
                    .when(page + 1 < pages, |r| r.child(b("pick-next", "下一頁"))),
            )
            .child(
                div()
                    .id("rule-nodes")
                    .flex_1()
                    .overflow_y_scroll()
                    .children(rows),
            )
            .child("節點名稱必須唯一。套用時使用當前節點快照，節點變更後請重新套用。")
            .child(b("exit-pick", "返回條件"));
    }
    if let Some(v) = &s.editing {
        let chosen = |key: &str, name: &str| {
            v[key]
                .as_array()
                .is_some_and(|arr| arr.iter().any(|v| v == name))
        };
        let controls = row()
            .child(button(
                cx,
                "rule-kind",
                match v["ruleType"].as_u64() {
                    Some(1) => "僅路由",
                    Some(2) => "僅 DNS",
                    Some(0) => "路由及 DNS",
                    _ => "規則類型 · 預設",
                },
                v["ruleType"] == 2,
            ))
            .child(button(
                cx,
                "enabled",
                if v["enabled"] == false {
                    "已停用"
                } else {
                    "已啟用"
                },
                v["enabled"] != false,
            ))
            .child(field("outboundTag", "出口").flex_1())
            .child(b("target", "切換出口"))
            .child(button(
                cx,
                "net",
                format!(
                    "網路  {}",
                    v["network"]
                        .as_str()
                        .filter(|n| !n.is_empty())
                        .unwrap_or("全部")
                ),
                false,
            ))
            .child(field("port", "連接埠").flex_1());
        let proto = row().child("協定 · 啟用嗅探").children(
            ["http", "tls", "quic", "bittorrent"]
                .into_iter()
                .map(|name| button(cx, name, name, chosen("protocol", name))),
        );
        let inbound = row().child("入站").children(
            [
                ("in-http", "http"),
                ("in-socks", "socks"),
                ("in-tun", "tun"),
            ]
            .into_iter()
            .map(|(key, name)| button(cx, key, name, chosen("inboundTag", name))),
        );
        let form = div()
            .id("rule-edit-fields")
            .flex_1()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                row()
                    .child(field("remarks", "備註").flex_1())
                    .child(b("choose-node", "選擇節點")),
            )
            .child(controls)
            .when(v["ruleType"] == 2, |d| {
                d.child("僅 DNS 模式只接受網域，請在進階 DNS 設定直連與預設解析器。")
            })
            .child(proto)
            .child(inbound)
            .child(field("domain", "網域"))
            .child(field("ip", "IP / CIDR"))
            .child(field("process", "程序名稱"))
            .child("網域支援 domain:、full:、keyword:。連接埠範例 80,443,8000-8010。")
            .child("點擊條件可輸入多行。出口可填 proxy、direct、block 或唯一節點名稱。");
        let footer = row()
            .child(button(cx, "autosort", "條件排序去重", s.autosort))
            .child(button(cx, "commit", "儲存至草稿", true))
            .child(b("close", "取消"));
        return view.child("編輯路由條件").child(form).child(footer);
    }
    let strategy_row = || {
        row()
            .child(button(
                cx,
                "domain-mode",
                format!("路由解析  {}", s.domain_strategy),
                s.domain_strategy != "AsIs",
            ))
            .child(button(
                cx,
                "resolve-mode",
                format!("sing-box  {}", s.resolve_strategy),
                s.resolve_strategy != "auto",
            ))
    };
    if s.library.visible {
        return view
            .child("路由規則集   ·   以目前草稿新增或更新，儲存在本機")
            .child(
                row()
                    .child(field("bundle-name", "名稱").flex_1())
                    .child(field("bundle-sort", "排序"))
                    .child(button(cx, "sets-new", "另存新規則集", true))
                    .child(b("sets-update", "更新所選")),
            )
            .child(
                row()
                    .child(b("sets-import", "匯入上游與基本範本"))
                    .child(b("sets-all", "全選"))
                    .child(b("sets-delete", "移除"))
                    .child(b("sets-load", "載入草稿")),
            )
            .child("Ctrl 多選，雙擊載入。套用會取代本次路由草稿，保留已套用的 DNS 和簡易規則。")
            .child(
                strategy_row()
                    .child(library::icon(&s.library.icon))
                    .child(field("bundle-icon", "圖示路徑").flex_1())
                    .child(b("sets-icon", "瀏覽 PNG / ICO"))
                    .child(b("sets-clear-icon", "清除圖示")),
            )
            .child(library::list(s, cx))
            .child(
                row()
                    .child(button(cx, "sets-use", "設為活動規則 Enter", true))
                    .child(b("sets-back", "返回草稿")),
            );
    }
    if s.compat.visible {
        return s
            .compat
            .render(view, cx, s.field == "bootstrap", s.dns_menu);
    }
    if s.advanced {
        let custom = s.compat.enabled[usize::from(matches!(p.engine, crate::Engine::Sing))];
        return view
            .child(
                row()
                    .child(if custom {
                        "已啟用自訂 DNS，以下基本與進階設定不生效"
                    } else {
                        "核心 DNS 設定 · 不變更系統 DNS"
                    })
                    .child(button(cx, "custom-view", "相容 DNS 與解析策略", custom))
                    .child(button(cx, "happy", "Happy Eyeballs · Xray", s.happy)),
            )
            .child(
                row()
                    .child(button(cx, "fake-ip", "FakeIP · sing-box TUN", s.fake))
                    .child(button(cx, "fake-range", s.range4.clone(), false))
                    .child(button(cx, "fake-ipv6", "FakeIPv6", s.fake6))
                    .child(button(cx, "fake-range6", s.range6.clone(), false)),
            )
            .child(
                row()
                    .child(field("dns", "預設 DNS IP").flex_1())
                    .child(b("dns-presets", "預設 ▾"))
                    .child(field("direct-dns", "直連 DNS IP · UDP").flex_1())
                    .child(b("direct-presets", "直連 ▾"))
                    .child(button(
                        cx,
                        "tcp",
                        if s.tcp { "TCP 53" } else { "UDP 53" },
                        s.tcp,
                    ))
                    .child(button(
                        cx,
                        "strategy",
                        match s.strategy.as_str() {
                            "ipv4" => "僅 IPv4",
                            "ipv6" => "僅 IPv6",
                            _ => "自動",
                        },
                        false,
                    )),
            )
            .child(
                row()
                    .child(button(cx, "stale", "過期快取", s.stale))
                    .child(button(cx, "parallel", "平行查詢 · Xray", s.parallel))
                    .child(button(
                        cx,
                        "expected",
                        if s.expected.is_empty() {
                            "直連預期區域 · Xray".to_owned()
                        } else {
                            s.expected.clone()
                        },
                        !s.expected.is_empty(),
                    ))
                    .child(button(cx, "aaaa", "封鎖 AAAA", s.aaaa))
                    .child(button(cx, "binding", "封鎖 HTTPS / SVCB 記錄", s.binding)),
            )
            .when_some(s.dns_menu, |v, m| v.child(m.render(cx)))
            .child(
                "查詢類型封鎖僅支援 sing-box，僅作用於由核心處理的 DNS 查詢。TCP 和 UDP 都是明文。",
            )
            .child(
                row()
                    .child(button(cx, "system-hosts", "讀取系統 Hosts", s.system_hosts))
                    .child(button(cx, "common-hosts", "常用 DNS 主機", s.common_hosts))
                    .child(b("edit-hosts", "編輯 Hosts"))
                    .child(b("hosts", "貼上 Hosts"))
                    .child(b("clearhosts", "清除 Hosts")),
            )
            .child("自訂優先於常用及系統 Hosts。支援「網域 IP1 IP2」或「IP 網域1 網域2」。")
            .child(
                div()
                    .id("host-preview")
                    .flex_1()
                    .overflow_y_scroll()
                    .child(s.hosts.clone()),
            )
            .child(
                row()
                    .child(b("dns-options", "返回路由"))
                    .child(button(cx, "save", "套用本次設定", true))
                    .child(b("cancel", "重設草稿")),
            );
    }
    view.child(
        row()
            .child(b("sets", "規則集"))
            .child(button(cx, "add", "新增", true))
            .child(b("edit", "編輯"))
            .child(b("delete", "移除"))
            .child(b("all", "全選"))
            .child(b("file", "匯入 JSON"))
            .child(b("paste", "貼上規則"))
            .child(b("copy", "複製所選")),
    )
    .child(
        row()
            .child(b("t", "置頂 T"))
            .child(b("u", "上移 U"))
            .child(b("d", "下移 D"))
            .child(b("b", "置底 B"))
            .child(button(
                cx,
                "final",
                format!("預設出口  {}", s.final_tag),
                false,
            ))
            .child(field("dns", "DNS IP").flex_1())
            .child(b("dns-options", "進階 DNS")),
    )
    .child(
        strategy_row()
            .child(b("from-url", "從網址匯入"))
            .child(b("area-open", "區域預置")),
    )
    .child(
        row()
            .child(b("srs-folder", "sing-box 規則目錄"))
            .child(
                div()
                    .flex_1()
                    .truncate()
                    .child(if !s.region.code.is_empty() {
                        format!("區域資料 · {}", s.region.code)
                    } else if s.srs_dir.is_empty() {
                        "例：geosite-cn.srs、geoip-cn.srs".into()
                    } else {
                        s.srs_dir.clone()
                    }),
            )
            .child(b("srs-clear", "清除")),
    )
    .child("優先順序由上至下，先於簡易網域規則。Ctrl 點選多筆，雙擊編輯。")
    .child(
        div()
            .id("routes-list")
            .overflow_y_scroll()
            .flex_1()
            .children(s.rows.iter().enumerate().map(|(i, v)| {
                let info = [
                    "domain",
                    "ip",
                    "network",
                    "port",
                    "protocol",
                    "inboundTag",
                    "process",
                ]
                .iter()
                .filter(|&&k| !v[k].is_null() && v[k] != "" && v[k] != json!([]))
                .map(|&k| v[k].to_string())
                .collect::<Vec<_>>()
                .join("   ");
                row()
                    .id(i)
                    .cursor_pointer()
                    .p_2()
                    .rounded_md()
                    .bg(rgb(if s.selected.contains(&i) {
                        0xddecff
                    } else {
                        0xf6f9fc
                    }))
                    .child(format!(
                        "{:03}     {}     {}    {}",
                        i + 1,
                        match v["ruleType"].as_u64() {
                            Some(1) => "路由",
                            Some(2) => "DNS",
                            _ => "全部",
                        },
                        if v["enabled"] == false {
                            "停用"
                        } else {
                            "啟用"
                        },
                        v["outboundTag"].as_str().unwrap_or("")
                    ))
                    .child(
                        div()
                            .w(px(160.))
                            .truncate()
                            .child(v["remarks"].as_str().unwrap_or("").to_owned()),
                    )
                    .child(div().flex_1().truncate().child(info))
                    .on_click(cx.listener(move |p, e: &gpui::ClickEvent, _, cx| {
                        p.rules.field = "";
                        if !e.modifiers().control {
                            p.rules.selected.clear()
                        }
                        if !p.rules.selected.insert(i) {
                            p.rules.selected.remove(&i);
                        }
                        if e.click_count() == 2 {
                            dispatch(p, "edit", cx)
                        }
                        cx.notify()
                    }))
            })),
    )
    .child(
        row()
            .child(button(cx, "save", "套用本次設定", true))
            .child(b("cancel", "重設草稿")),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn import_and_reorder() {
        let mut r=Rules{rows:import(r#"[{"domain":["domain:one.test"],"outboundTag":"direct"},{"network":"tcp","outboundTag":"proxy"},{"port":"443","outboundTag":"block"}]"#).unwrap(),selected:[1,2].into(),..Default::default()};
        r.shift("u");
        assert_eq!(r.selected, [0, 1].into());
        assert_eq!(r.rows[0]["network"], "tcp");
        r.shift("b");
        assert_eq!(r.rows[2]["port"], "443");
        assert!(import(r#"[{"outboundTag":"direct","enabled":"false","network":"tcp"}]"#).is_err());
        assert!(import(r#"[{"outboundTag":"direct","process":["*.exe"]}]"#).is_err())
    }
}

#[test]
fn preview_append_replace() {
    let row = json!({"network":"tcp","outboundTag":"proxy"});
    let mut s = Rules {
        rows: vec![row.clone()],
        incoming: vec![row.clone()],
        ..Default::default()
    };
    s.merge(false).unwrap();
    assert_eq!(s.selected, [1].into());
    assert!(s.rows[1]["id"].is_string());
    s.incoming = vec![row; 4096];
    assert!(s.merge(false).is_err());
    assert_eq!(s.rows.len(), 2);
    s.merge(true).unwrap();
    assert_eq!(s.rows.len(), 4096);
    assert_ne!(s.rows[0]["id"], s.rows[1]["id"]);
}

fn has_regions(rows: &[Value]) -> bool {
    rows.iter().any(|row| {
        row["enabled"] != false
            && ["domain", "ip"].iter().any(|key| {
                row[*key].as_array().is_some_and(|a| {
                    a.iter().any(|v| {
                        v.as_str().is_some_and(|name| {
                            name.starts_with("geosite:") || name.starts_with("geoip:")
                        })
                    })
                })
            })
    })
}

#[test]
fn legacy_fallback_keeps_dns_and_export_omits_local_ids() {
    let mut r=Rules{incoming:import(r#"[{"port":"443","outboundTag":"proxy"},{"network":"udp,tcp","outboundTag":"block","enabled":false},{"outboundTag":"direct"},{"port":"22","outboundTag":"block"},{"domain":["domain:example.invalid"],"outboundTag":"proxy","ruleType":2}]"#).unwrap(),..Default::default()};
    r.merge(true).unwrap();
    assert_eq!(r.final_tag, "direct");
    assert_eq!(r.rows.len(), 3);
    assert_eq!(r.rows[2]["ruleType"], 2);
    let exported = import(&r.export_selected().unwrap()).unwrap();
    assert!(exported.iter().all(|v| v.get("id").is_none()));
    assert!(r.rows[0]["id"].is_string());
    assert_eq!(exported[0]["port"], "443");
}

#[test]
fn original_editor_handles_cjk_commas_and_quoted_processes() {
    let mut r = Rules {
        editing: Some(
            json!({"domain":"a.invalid，b.invalid","process":"\"Browser App.exe\"，test.exe","outboundTag":"proxy"}),
        ),
        ..Default::default()
    };
    r.commit().unwrap();
    assert_eq!(r.rows[0]["process"], json!(["Browser App.exe", "test.exe"]));
    assert_eq!(r.rows[0]["domain"], json!(["a.invalid", "b.invalid"]));
}

#[test]
fn reject_new_catch_all_even_when_disabled() {
    for condition in [
        json!({"network":"tcp,udp"}),
        json!({"ip":"0.0.0.0/0"}),
        json!({"port":"1-65535"}),
        json!({}),
    ] {
        let mut v = condition;
        v["outboundTag"] = json!("direct");
        v["enabled"] = json!(false);
        let mut r = Rules {
            editing: Some(v),
            ..Default::default()
        };
        assert!(r.commit().is_err());
        assert!(r.rows.is_empty());
        assert!(r.editing.is_some());
    }
}
#[test]
fn multiline_conditions_commit_to_named_outbound() {
    let mut r = Rules {
        editing: Some(json!({"outboundTag":"Example","ruleType":null,"network":"tcp,udp"})),
        ..Default::default()
    };
    for (field, value) in [
        ("domain", "a.invalid\nfull:b.invalid"),
        ("ip", "192.0.2.10\n2001:db8::/32"),
        ("process", "Example App.exe\nTest.exe"),
    ] {
        r.dns_edit = Some(dns_edit::Draft::start(value.into(), field));
        dns_edit::accept(&mut r).unwrap();
    }
    r.commit().unwrap();
    assert_eq!(r.rows[0]["process"][0], "Example App.exe");
    assert_eq!(r.rows[0]["domain"][1], "full:b.invalid");
    assert_eq!(r.rows[0]["ip"][1], "2001:db8::/32");
    assert_eq!(crate::network::profile_name(&r.rows[0]), Some("Example"));
}
