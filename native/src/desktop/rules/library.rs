use super::*;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use std::{
    io::{Read, Write},
    path::{Path, PathBuf},
};

#[derive(Clone, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Bundle {
    remarks: String,
    sort: i32,
    rules: Vec<Value>,
    final_tag: String,
    #[serde(default)]
    srs_dir: String,
    #[serde(default)]
    region: String,
    #[serde(default)]
    icon: String,
    #[serde(default = "as_is")]
    domain_strategy: String,
    #[serde(default = "automatic")]
    resolve_strategy: String,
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
}
const MAX: u64 = 8 * 1024 * 1024;
fn location() -> Result<PathBuf> {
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
fn load(path: &Path) -> Result<Vec<Bundle>> {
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
            let previous = l.one().ok().map(|i| l.items[i].remarks.clone());
            l.items = load(&location()?)?;
            l.visible = true;
            l.selected.clear();
            l.name.clear();
            l.icon.clear();
            l.sort = ((l.items.len() + 1) * 10).to_string();
            if let Some(i) = l
                .items
                .iter()
                .position(|v| Some(&v.remarks) == previous.as_ref())
            {
                l.select(i, false)
            }
        }
        "sets-icon" => {
            let Some(path) = rfd::FileDialog::new()
                .add_filter("PNG", &["png"])
                .pick_file()
            else {
                return Ok(());
            };
            let mut data = vec![];
            std::fs::File::open(path)
                .and_then(|f| f.take(1048577).read_to_end(&mut data))
                .map_err(|_| "無法讀取此 PNG 檔案")?;
            l.icon = thumbnail(&data)?;
        }
        "sets-clear-icon" => l.icon.clear(),
        "sets-back" => l.visible = false,
        "sets-all" => l.selected = (0..l.items.len()).collect(),
        "sets-load" | "sets-use" => {
            let item = &l.items[l.one()?];
            if k == "sets-use" {
                if p.session.is_some() {
                    return Err("請先停止核心");
                }
                let mut policy = p.policy();
                let item = &p.rules.library.items[p.rules.library.one()?];
                policy["rules"] = json!(item.rules);
                policy["final"] = json!(item.final_tag);
                policy["srs_dir"] = json!(item.srs_dir);
                policy["region"] = json!(item.region);
                policy["domain_strategy"] = json!(item.domain_strategy);
                policy["resolve_strategy"] = json!(item.resolve_strategy);
                crate::network::bind_profiles(&mut policy, &p.rows)?;
                let cfg =
                    p.engine
                        .configured(&crate::Profile::demo(6), p.options.port(), &policy)?;
                if has_regions(&item.rules) {
                    p.engine
                        .validate(&cfg)
                        .map_err(|_| "地區規則驗證失敗，請更新 geoip.dat、geosite.dat 或 .srs")?
                }
                p.tools.policy = Some(policy);
                open(p);
                p.status = "已設為本次活動規則，下次啟動核心生效".into();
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
                            remarks: label.into(),
                            sort: (items.len() as i32 + 1) * 10,
                            rules,
                            final_tag: tag,
                            domain_strategy: as_is(),
                            resolve_strategy: automatic(),
                            srs_dir: s.srs_dir.clone(),
                            region: s.region.code.clone(),
                            icon: String::new(),
                        })
                    }
                    for (label, tag) in [
                        ("全域代理", "proxy"),
                        ("全域直連", "direct"),
                        ("封鎖未匹配流量", "block"),
                    ] {
                        if !items.iter().any(|v| v.remarks == label) {
                            items.push(Bundle {
                                remarks: label.into(),
                                sort: (items.len() as i32 + 1) * 10,
                                rules: vec![],
                                final_tag: tag.into(),
                                srs_dir: String::new(),
                                region: String::new(),
                                icon: String::new(),
                                domain_strategy: as_is(),
                                resolve_strategy: automatic(),
                            });
                        }
                    }
                }
                _ => {
                    let item = Bundle {
                        remarks: l.name.trim().into(),
                        sort: l.sort.trim().parse().map_err(|_| "排序須為整數")?,
                        rules: s.rows.clone(),
                        final_tag: s.final_tag.clone(),
                        icon: l.icon.clone(),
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
                .child(format!("{:03}", item.sort))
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
            remarks: "測試".into(),
            sort: 20,
            rules: vec![json!({"network":"udp","outboundTag":"proxy"})],
            final_tag: "direct".into(),
            srs_dir: String::new(),
            region: String::new(),
            icon: String::new(),
            domain_strategy: as_is(),
            resolve_strategy: automatic(),
        };
        let b = Bundle {
            remarks: "B".into(),
            sort: 10,
            ..a.clone()
        };
        persist(&path, &[a.clone(), b]).unwrap();
        assert!(persist(&path, &[a.clone(), a]).is_err());
        let items = load(&path).unwrap();
        assert_eq!(items[0].remarks, "B");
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
fn thumbnail(data: &[u8]) -> Result<String> {
    if data.len() > 1_048_576 {
        return Err("圖示 PNG 超過 1 MiB");
    }
    let (w, h) = png_reader(data)
        .into_dimensions()
        .map_err(|_| "圖示必須為 PNG")?;
    if !(1..=1024).contains(&w) || !(1..=1024).contains(&h) {
        return Err("圖示不可超過 1024 × 1024");
    }
    let source = png_reader(data).decode().map_err(|_| "無法解析 PNG")?;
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
fn png_only_thumbnail() {
    let mut out = std::io::Cursor::new(vec![]);
    image::DynamicImage::new_rgba8(192, 96)
        .write_to(&mut out, image::ImageFormat::Png)
        .unwrap();
    let data = STANDARD.decode(thumbnail(out.get_ref()).unwrap()).unwrap();
    assert_eq!(png_reader(&data).into_dimensions().unwrap(), (32, 16));
    assert!(thumbnail(b"not png").is_err());
    assert!(thumbnail(&vec![0; 1048577]).is_err());
}
