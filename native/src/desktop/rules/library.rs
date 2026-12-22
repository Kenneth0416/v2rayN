use super::*;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use std::{
    io::{Read, Write},
    path::{Path, PathBuf},
};

#[derive(Clone, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Bundle {
    #[serde(default)]
    pub(super) original_active: bool,
    pub(super) remarks: String,
    pub(super) sort: i32,
    pub(super) rules: Vec<Value>,
    pub(super) final_tag: String,
    #[serde(default)]
    pub(super) srs_dir: String,
    #[serde(default)]
    pub(super) region: String,
    #[serde(default)]
    pub(super) icon: String,
    #[serde(default)]
    pub(super) icon_path: String,
    #[serde(default = "as_is")]
    pub(super) domain_strategy: String,
    #[serde(default = "automatic")]
    pub(super) resolve_strategy: String,
}
fn as_is() -> String {
    "AsIs".into()
}
fn automatic() -> String {
    "auto".into()
}
#[derive(Default)]
pub(super) struct Library {
    items: Vec<Bundle>,
    selected: BTreeSet<usize>,
    pub(super) visible: bool,
    pub(super) name: String,
    pub(super) sort: String,
    pub(super) icon: String,
    pub(super) icon_path: String,
}
const MAX: u64 = 8 * 1024 * 1024;
pub(super) fn location() -> Result<PathBuf> {
    let dir = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .ok_or("無法定位設定目錄")?;
    Ok(dir.join("v2rayN-rs/routes.json"))
}
fn check(items: &[Bundle]) -> Result<()> {
    if items.len() > 256 {
        return Err("規則集最多 256 組");
    }
    let mut names = BTreeSet::new();
    for item in items {
        if item.remarks.trim().is_empty()
            || item.remarks.len() > 256
            || item.remarks.chars().any(char::is_control)
            || !names.insert(&item.remarks)
        {
            return Err("規則集名稱不可重複、空白或過長");
        }
        if item.rules.len() > 4096
            || !matches!(item.final_tag.as_str(), "direct" | "proxy" | "block")
        {
            return Err("規則集無效");
        }
        for v in &item.rules {
            validate(v)?;
        }
    }
    Ok(())
}
pub(super) fn load(path: &Path) -> Result<Vec<Bundle>> {
    let file = match std::fs::File::open(path) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
        _ => return Err("無法讀取規則集"),
    };
    let mut bytes = vec![];
    file.take(MAX + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "讀取失敗")?;
    if bytes.len() as u64 > MAX {
        return Err("規則集檔案超過 8 MiB");
    }
    let mut items: Vec<Bundle> = serde_json::from_slice(&bytes).map_err(|_| "規則集檔案損毀")?;
    check(&items)?;
    items.sort_by_key(|v| v.sort);
    if let Some(dir) = path
        .parent()
        .map(|dir| dir.join("srss"))
        .filter(|p| p.is_dir())
    {
        for item in &mut items {
            if item.srs_dir.is_empty() && item.region.is_empty() {
                item.srs_dir = dir.display().to_string();
            }
        }
    }
    Ok(items)
}
fn persist(path: &Path, items: &[Bundle]) -> Result<()> {
    check(items)?;
    let bytes = serde_json::to_vec(items).map_err(|_| "規則集編碼失敗")?;
    if bytes.len() as u64 > MAX {
        return Err("規則集總計超過 8 MiB");
    }
    let dir = path.parent().ok_or("找不到設定目錄")?;
    std::fs::create_dir_all(dir).map_err(|_| "無法建立資料夾")?;
    let mut tmp = tempfile::NamedTempFile::new_in(dir).map_err(|_| "無法建立規則集檔案")?;
    tmp.write_all(&bytes)
        .and_then(|_| tmp.as_file().sync_all())
        .map_err(|_| "儲存失敗")?;
    tmp.persist(path).map_err(|_| "無法更新規則集")?;
    Ok(())
}
/// Import complete, representable bundles only. Original URLs, local paths and
/// activation flags never trigger downloads, file access or policy changes.
pub(super) fn import_original(db: &rusqlite::Connection, dir: &Path) -> Result<usize> {
    let path = dir.join("routes.json");
    if path.try_exists().map_err(|_| "無法檢查路由資料")? {
        return Err("目的地已有規則集");
    }
    if !db
        .table_exists(None, "RoutingItem")
        .map_err(|_| "無法查詢路由表")?
    {
        return Ok(0);
    }
    let mut query = db
        .prepare("SELECT * FROM RoutingItem LIMIT 257")
        .map_err(|_| "無法讀取路由表")?;
    let mut rows = query.query([]).map_err(|_| "無法查詢路由")?;
    let mut items: Vec<Bundle> = vec![];
    let mut count = 0;
    let mut bytes = 0u64;
    while let Some(row) = rows.next().map_err(|_| "無法讀取路由")? {
        count += 1;
        if count > 256 {
            return Err("規則集最多 256 組");
        }
        let field = |key: &str| -> rusqlite::Result<String> {
            match row.get::<_, Option<String>>(key) {
                Ok(value) => Ok(value.unwrap_or_default()),
                Err(rusqlite::Error::InvalidColumnName(_)) => Ok(String::new()),
                Err(e) => Err(e),
            }
        };
        let read = || -> rusqlite::Result<Bundle> {
            let raw = field("RuleSet")?;
            let mut rules = if raw
                .trim()
                .strip_prefix('[')
                .is_some_and(|s| s.trim() == "]")
            {
                vec![]
            } else {
                import(&raw).map_err(|_| rusqlite::Error::InvalidQuery)?
            };
            let mut final_tag = field("FinalOutboundTag")?;
            if final_tag.is_empty() {
                final_tag = "proxy".into();
            }
            migrate_fallback(&mut rules, &mut final_tag);
            let mut domain_strategy = field("DomainStrategy")?;
            if domain_strategy.is_empty() {
                domain_strategy = as_is();
            }
            let mut resolve_strategy = field("DomainStrategy4Singbox")?;
            if resolve_strategy.is_empty() {
                resolve_strategy = automatic();
            }
            Ok(Bundle {
                original_active: row.get("IsActive").unwrap_or(false),
                remarks: field("Remarks")?,
                sort: row.get("Sort").unwrap_or(count),
                rules,
                final_tag,
                domain_strategy,
                resolve_strategy,
                srs_dir: String::new(),
                icon: String::new(),
                icon_path: String::new(),
                region: String::new(),
            })
        };
        let Ok(item) = read() else {
            continue;
        };
        if !matches!(
            item.domain_strategy.as_str(),
            "AsIs" | "IPIfNonMatch" | "IPOnDemand"
        ) || !matches!(
            item.resolve_strategy.as_str(),
            "auto" | "ipv4_only" | "ipv6_only" | "prefer_ipv4" | "prefer_ipv6"
        ) || items.iter().any(|i| i.remarks == item.remarks)
            || check(std::slice::from_ref(&item)).is_err()
        {
            continue;
        }
        bytes += serde_json::to_vec(&item)
            .map_err(|_| "規則集編碼失敗")?
            .len() as u64;
        if bytes > MAX {
            return Err("規則集總計超過 8 MiB");
        }
        items.push(item);
    }
    if !items.is_empty() {
        items.sort_by_key(|i| i.sort);
        persist(&path, &items)?;
    }
    Ok(items.len())
}
#[cfg(windows)]
pub(super) fn original_policy(dir: &Path) -> Result<Option<Value>> {
    Ok(load(&dir.join("routes.json"))?.into_iter().find(|item|item.original_active).map(|item|
        json!({"rules":item.rules,"srs_dir":item.srs_dir,"final":item.final_tag,"domain_strategy":item.domain_strategy,"resolve_strategy":item.resolve_strategy})))
}
#[test]
fn mixed_active_route_keeps_strategy_order_and_fallback() {
    let db = rusqlite::Connection::open_in_memory().unwrap();
    let dir = tempfile::tempdir().unwrap();
    db.execute_batch("CREATE TABLE RoutingItem(Remarks,RuleSet,FinalOutboundTag,Sort,DomainStrategy,DomainStrategy4Singbox,IsActive);").unwrap();
    let rules = json!([
        {"Process":["example.exe"],"OutboundTag":"direct"},
        {"Domain":["full:example.invalid","geosite:category-!cn","domain:example.org","regexp:^test[0-9]+$","geosite:example@cn"],"OutboundTag":"proxy","Remarks":"mixed"},
        {"Ip":["geoip:cn"],"OutboundTag":"direct"},
        {"Port":"0-65535","OutboundTag":"block"}
    ]);
    db.execute(
        "INSERT INTO RoutingItem VALUES ('A',?1,'proxy',1,'IPIfNonMatch','prefer_ipv4',1)",
        [rules.to_string()],
    )
    .unwrap();
    assert_eq!(import_original(&db, dir.path()), Ok(1));
    let items = load(&dir.path().join("routes.json")).unwrap();
    let item = &items[0];
    assert!(item.original_active);
    assert_eq!(item.final_tag, "block");
    assert_eq!(item.domain_strategy, "IPIfNonMatch");
    assert_eq!(item.resolve_strategy, "prefer_ipv4");
    assert_eq!(item.rules.len(), 4);
    assert_eq!(item.rules[0]["process"], rules[0]["Process"]);
    assert_eq!(
        item.rules[1]["domain"],
        json!([
            "full:example.invalid",
            "domain:example.org",
            "regexp:^test[0-9]+$"
        ])
    );
    assert_eq!(
        item.rules[2]["domain"],
        json!(["geosite:category-!cn", "geosite:example@cn"])
    );
    assert_eq!(item.rules[3]["ip"], rules[2]["Ip"]);
    #[cfg(windows)]
    {
        let policy = original_policy(dir.path()).unwrap().unwrap();
        assert_eq!(policy["rules"], json!(item.rules));
        assert_eq!(policy["final"], "block");
    }
}
#[test]
fn original_routes_are_complete_and_inactive() {
    let db = rusqlite::Connection::open_in_memory().unwrap();
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(import_original(&db, dir.path()), Ok(0));
    db.execute_batch(r#"CREATE TABLE RoutingItem(Remarks,RuleSet,FinalOutboundTag,Sort,DomainStrategy,IsActive);
    INSERT INTO RoutingItem VALUES
    ('A','[{"domain":["domain:example.invalid"],"outboundTag":"direct"}]','block',2,'IPOnDemand',1),
    ('B','[ ]','',1,'',0),
    ('C','[{"network":"tcp","outboundTag":"proxy"},{"port":"443","outboundTag":"local-node"}]','',3,'',0),
    ('D','[]','local-node',4,'',0);"#).unwrap();
    assert_eq!(import_original(&db, dir.path()), Ok(2));
    let items = load(&dir.path().join("routes.json")).unwrap();
    assert_eq!(items[0].final_tag, "proxy");
    assert!(items[1].original_active);
    assert_eq!(items[1].final_tag, "block");
    assert_eq!(items[1].domain_strategy, "IPOnDemand");
    assert_eq!(items[1].rules[0]["outboundTag"], "direct");
    assert!(import_original(&db, dir.path()).is_err());
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
}
impl Library {
    fn one(&self) -> Result<usize> {
        if self.selected.len() != 1 {
            return Err("請選取單一規則集");
        }
        self.selected
            .first()
            .copied()
            .filter(|&i| i < self.items.len())
            .ok_or("請重新選取")
    }
    fn select(&mut self, i: usize, ctrl: bool) {
        let Some(item) = self.items.get(i) else {
            return;
        };
        if !ctrl {
            self.selected.clear()
        }
        if !self.selected.insert(i) {
            self.selected.remove(&i);
        }
        self.name = item.remarks.clone();
        self.icon = item.icon.clone();
        self.icon_path = item.icon_path.clone();
        self.sort = item.sort.to_string();
    }
}
fn approved(label: &str) -> bool {
    rfd::MessageDialog::new()
        .set_title("路由規則集")
        .set_description(label)
        .set_buttons(rfd::MessageButtons::YesNo)
        .show()
        == rfd::MessageDialogResult::Yes
}
pub(super) fn action(p: &mut Panel, k: &str) -> Result<()> {
    let s = &mut p.rules;
    let l = &mut s.library;
    s.field = "";
    match k {
        "sets" => {
            let previous = l
                .one()
                .ok()
                .map(|i| l.items[i].remarks.clone())
                .or_else(|| s.quick.current.as_ref().map(|v| v.remarks.clone()));
            l.items = load(&location()?)?;
            l.visible = true;
            l.selected.clear();
            l.name.clear();
            l.icon.clear();
            l.icon_path.clear();
            l.sort = ((l.items.len() + 1) * 10).to_string();
            if let Some(i) = l.items.iter().position(|v| {
                previous
                    .as_ref()
                    .map_or(v.original_active, |name| name == &v.remarks)
            }) {
                l.select(i, false)
            }
        }
        "sets-icon" => {
            let Some(path) = rfd::FileDialog::new()
                .add_filter("PNG / ICO", &["png", "ico"])
                .pick_file()
            else {
                return Ok(());
            };
            let icon = read_icon(&path)?;
            l.icon_path = path.to_str().ok_or("圖示路徑無效")?.into();
            l.icon = icon;
        }
        "sets-clear-icon" => {
            l.icon.clear();
            l.icon_path.clear();
        }
        "sets-back" => l.visible = false,
        "sets-all" => l.selected = (0..l.items.len()).collect(),
        "sets-load" | "sets-use" => {
            let item = &l.items[l.one()?];
            if k == "sets-use" {
                let item = item.clone();
                quick::apply_bundle(p, item)?;
                open(p);
            } else {
                s.rows = item.rules.clone();
                s.final_tag = item.final_tag.clone();
                s.srs_dir = item.srs_dir.clone();
                s.region.code = item.region.clone();
                s.domain_strategy = item.domain_strategy.clone();
                s.resolve_strategy = item.resolve_strategy.clone();
                s.selected.clear();
                l.visible = false;
                p.status = "已載入草稿，編輯後可回到規則集更新所選項目".into();
            }
        }
        "sets-delete" | "sets-new" | "sets-update" | "sets-import" => {
            let mut items = l.items.clone();
            let mut selected = None;
            match k {
                "sets-delete" => {
                    if l.selected.is_empty() {
                        return Err("未選取規則集");
                    }
                    if !approved("從本機刪除所選規則集？已套用的本次設定將保留。")
                    {
                        return Ok(());
                    }
                    for &i in l.selected.iter().rev() {
                        items.remove(i);
                    }
                }
                "sets-import" => {
                    for (label, raw) in PRESETS {
                        if items.iter().any(|v| v.remarks == label) {
                            continue;
                        }
                        let (rules, tag) = preset(raw)?;
                        items.push(Bundle {
                            original_active: false,
                            remarks: label.into(),
                            sort: (items.len() as i32 + 1) * 10,
                            rules,
                            final_tag: tag,
                            domain_strategy: as_is(),
                            resolve_strategy: automatic(),
                            srs_dir: s.srs_dir.clone(),
                            region: s.region.code.clone(),
                            icon: String::new(),
                            icon_path: String::new(),
                        })
                    }
                    for (label, tag) in [
                        ("全域代理", "proxy"),
                        ("全域直連", "direct"),
                        ("封鎖未匹配流量", "block"),
                    ] {
                        if !items.iter().any(|v| v.remarks == label) {
                            items.push(Bundle {
                                original_active: false,
                                remarks: label.into(),
                                sort: (items.len() as i32 + 1) * 10,
                                rules: vec![],
                                final_tag: tag.into(),
                                srs_dir: String::new(),
                                region: String::new(),
                                icon: String::new(),
                                icon_path: String::new(),
                                domain_strategy: as_is(),
                                resolve_strategy: automatic(),
                            });
                        }
                    }
                }
                _ => {
                    let item = Bundle {
                        original_active: false,
                        remarks: l.name.trim().into(),
                        sort: l.sort.trim().parse().map_err(|_| "排序須為整數")?,
                        rules: s.rows.clone(),
                        final_tag: s.final_tag.clone(),
                        icon: if l.icon_path.is_empty() || !l.icon.is_empty() {
                            l.icon.clone()
                        } else {
                            read_icon(Path::new(&l.icon_path))?
                        },
                        icon_path: l.icon_path.clone(),
                        srs_dir: s.srs_dir.clone(),
                        region: s.region.code.clone(),
                        domain_strategy: s.domain_strategy.clone(),
                        resolve_strategy: s.resolve_strategy.clone(),
                    };
                    selected = Some(item.remarks.clone());
                    if k == "sets-update" {
                        let i = l.one()?;
                        if !approved(&format!("用目前草稿覆寫「{}」？", items[i].remarks))
                        {
                            return Ok(());
                        }
                        items[i] = item;
                    } else {
                        items.push(item)
                    }
                }
            }
            items.sort_by_key(|v| v.sort);
            persist(&location()?, &items)?;
            l.items = items;
            l.selected.clear();
            if let Some(i) = l
                .items
                .iter()
                .position(|v| Some(&v.remarks) == selected.as_ref())
            {
                l.select(i, false)
            }
            p.status = "已儲存路由規則集至本機，不含 DNS 與簡易規則".into();
        }
        _ => return Err("未知規則集動作"),
    }
    Ok(())
}
pub(super) fn list(s: &Rules, cx: &Context<Panel>) -> impl IntoElement + 'static {
    let l = &s.library;
    div()
        .id("sets-list")
        .overflow_y_scroll()
        .flex_1()
        .children(l.items.iter().enumerate().map(|(i, item)| {
            div()
                .id(i)
                .flex()
                .p_2()
                .gap_3()
                .rounded_md()
                .cursor_pointer()
                .bg(rgb(if l.selected.contains(&i) {
                    0xddecff
                } else {
                    0xf6f9fc
                }))
                .child(format!(
                    "{:03} {}",
                    item.sort,
                    if s.quick
                        .current
                        .as_ref()
                        .is_some_and(|v| v.remarks == item.remarks)
                    {
                        "使用中"
                    } else if item.original_active {
                        "原使用中"
                    } else {
                        ""
                    }
                ))
                .child(icon(&item.icon))
                .child(div().flex_1().truncate().child(item.remarks.clone()))
                .child(format!(
                    "{} 條   ·   預設 {}",
                    item.rules.len(),
                    item.final_tag
                ))
                .on_click(cx.listener(move |p, e: &gpui::ClickEvent, _, cx| {
                    p.rules.field = "";
                    p.rules.library.select(i, e.modifiers().control);
                    if e.click_count() == 2 {
                        dispatch(p, "sets-load", cx)
                    }
                    cx.notify();
                }))
        }))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn store_atomic_and_sort() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sets.json");
        assert!(load(&path).unwrap().is_empty());
        let a = Bundle {
            original_active: false,
            remarks: "測試".into(),
            sort: 20,
            rules: vec![json!({"network":"udp","outboundTag":"proxy"})],
            final_tag: "direct".into(),
            srs_dir: String::new(),
            region: String::new(),
            icon: String::new(),
            icon_path: String::new(),
            domain_strategy: as_is(),
            resolve_strategy: automatic(),
        };
        let b = Bundle {
            remarks: "B".into(),
            icon_path: "example.ico".into(),
            sort: 10,
            ..a.clone()
        };
        persist(&path, &[a.clone(), b]).unwrap();
        assert!(persist(&path, &[a.clone(), a]).is_err());
        let items = load(&path).unwrap();
        assert_eq!(items[0].remarks, "B");
        assert_eq!(items[0].icon_path, "example.ico");
        assert_eq!(items[1].rules[0]["network"], "udp");
        persist(&path, &[]).unwrap();
        assert!(load(&path).unwrap().is_empty());
    }
}

pub(super) const PRESETS: [(&str, &str); 3] = [
    (
        "V4-繞過大陸 (Whitelist)",
        include_str!("../../../../v2rayN/ServiceLib/Sample/custom_routing_white"),
    ),
    (
        "V4-黑名單 (Blacklist)",
        include_str!("../../../../v2rayN/ServiceLib/Sample/custom_routing_black"),
    ),
    (
        "V4-全域 (Global)",
        include_str!("../../../../v2rayN/ServiceLib/Sample/custom_routing_global"),
    ),
];
pub(super) fn preset(raw: &str) -> Result<(Vec<Value>, String)> {
    let mut rows: Vec<Value> = serde_json::from_str(raw).map_err(|_| "上游規則格式不支援")?;
    let mut tag = String::from("proxy");
    if let Some(last) = rows.pop_if(|row| {
        row["port"] == "0-65535"
            && row.as_object().is_some_and(|o| {
                o.keys()
                    .all(|key| matches!(key.as_str(), "port" | "remarks" | "outboundTag"))
            })
    }) {
        tag = last["outboundTag"]
            .as_str()
            .ok_or("上游最終出口無效")?
            .to_owned();
    }
    for row in &mut rows {
        validate(row)?;
        row["id"] = json!(uuid::Uuid::new_v4().simple().to_string());
    }
    Ok((rows, tag))
}
#[test]
fn upstream_templates() {
    for (name, raw) in PRESETS {
        let (rows, tag) = preset(raw).unwrap();
        assert!(has_regions(&rows));
        assert_eq!(
            tag,
            if name.contains("Blacklist") {
                "direct"
            } else {
                "proxy"
            }
        );
        assert!(rows.iter().all(|row| row["port"] != "0-65535"))
    }
}

fn png_reader(data: &[u8]) -> image::ImageReader<std::io::Cursor<&[u8]>> {
    image::ImageReader::with_format(std::io::Cursor::new(data), image::ImageFormat::Png)
}
fn read_icon(path: &Path) -> Result<String> {
    let mut data = vec![];
    std::fs::File::open(path)
        .and_then(|f| f.take(1048577).read_to_end(&mut data))
        .map_err(|_| "無法讀取圖示")?;
    thumbnail(&data)
}
fn thumbnail(data: &[u8]) -> Result<String> {
    if data.len() > 1_048_576 {
        return Err("圖示超過 1 MiB");
    }
    let format = match image::guess_format(data) {
        Ok(f @ (image::ImageFormat::Png | image::ImageFormat::Ico)) => f,
        _ => return Err("圖示必須為 PNG 或 ICO"),
    };
    let reader = || image::ImageReader::with_format(std::io::Cursor::new(data), format);
    let (w, h) = reader().into_dimensions().map_err(|_| "圖示格式錯誤")?;
    if !(1..=1024).contains(&w) || !(1..=1024).contains(&h) {
        return Err("圖示不可超過 1024 × 1024");
    }
    let source = reader().decode().map_err(|_| "無法解析圖示")?;
    let mut out = std::io::Cursor::new(vec![]);
    source
        .thumbnail(32, 32)
        .write_to(&mut out, image::ImageFormat::Png)
        .map_err(|_| "圖示轉換失敗")?;
    Ok(STANDARD.encode(out.into_inner()))
}
pub(super) fn icon(encoded: &str) -> Div {
    let frame = div().size(px(24.)).rounded_md().bg(rgb(0xdee7f6));
    if encoded.len() > 16384 {
        return frame;
    }
    let Ok(data) = STANDARD.decode(encoded) else {
        return frame;
    };
    if !matches!(png_reader(&data).into_dimensions(), Ok((1..=32, 1..=32))) {
        return frame;
    }
    let image = std::sync::Arc::new(gpui::Image::from_bytes(gpui::ImageFormat::Png, data));
    frame.child(
        gpui::img(image)
            .size_full()
            .object_fit(gpui::ObjectFit::Contain),
    )
}
#[test]
fn png_and_ico_thumbnail() {
    let mut out = std::io::Cursor::new(vec![]);
    image::DynamicImage::new_rgba8(192, 96)
        .write_to(&mut out, image::ImageFormat::Png)
        .unwrap();
    let data = STANDARD.decode(thumbnail(out.get_ref()).unwrap()).unwrap();
    assert_eq!(png_reader(&data).into_dimensions().unwrap(), (32, 16));
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("route.ico");
    image::DynamicImage::new_rgba8(64, 64).save(&path).unwrap();
    let icon = STANDARD.decode(read_icon(&path).unwrap()).unwrap();
    assert_eq!(png_reader(&icon).into_dimensions().unwrap(), (32, 32));
    assert!(thumbnail(b"not png").is_err());
    assert!(thumbnail(&vec![0; 1048577]).is_err());
}
