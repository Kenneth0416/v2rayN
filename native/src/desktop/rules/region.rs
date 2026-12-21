use super::*;
use crate::network::region_assets;
#[derive(Default)]
pub(super) struct Region {
    pub(super) visible: bool,
    pub(super) code: String,
    candidate: &'static str,
    pending: Option<uuid::Uuid>,
}
fn choice(id: &str) -> Result<(&'static str, usize)> {
    match id {
        "area-default" => Ok(("default", 0)),
        "area-ru" => Ok(("ru", 0)),
        "area-ru-except" => Ok(("ru", 1)),
        "area-ru-only" => Ok(("ru", 2)),
        "area-ir" => Ok(("ir", 0)),
        "area-ir-all" => Ok(("ir", 1)),
        _ => Err("未知區域範本"),
    }
}
fn draft(id: &str, x: bool) -> Result<Rules> {
    let (region, index) = choice(id)?;
    let data = &region_assets::manifest()[region];
    let entry = &data["routes"][index];
    let (rows, tag) = if region == "default" {
        library::preset(library::PRESETS[0].1)?
    } else {
        library::preset(&entry["rules"].to_string())?
    };
    let mut opts = match region {
        "ru" => {
            json!({"dns":data["simple"]["RemoteDNS"].as_str().and_then(|s|s.split(',').next()),"direct_dns":data["simple"]["DirectDNS"],"bootstrap":data["simple"]["BootstrapDNS"],"common_hosts":true,"block_binding":!x})
        }
        "ir" => {
            json!({"x_dns":data["v2ray"],"x_system_hosts":true,"sb_dns":data["sing_box"],"sb_tun_dns":data["sing_box"],"bootstrap":"8.8.8.8"})
        }
        _ => {
            json!({"dns":"1.1.1.1","direct_dns":"119.29.29.29","bootstrap":"119.29.29.29","common_hosts":true,"block_binding":!x})
        }
    };
    opts["rules"] = json!(rows);
    opts["final"] = json!(tag);
    opts["domain_strategy"] = json!(entry["domainStrategy"].as_str().unwrap_or("AsIs"));
    opts["region"] = json!(region);
    Ok(from_policy(&opts, x))
}
pub(super) fn action(p: &mut Panel, id: &'static str, cx: &Context<Panel>) -> Result<()> {
    let r = &mut p.rules.region;
    p.rules.field = "";
    match id {
        "area-open" => r.visible = true,
        "area-close" => {
            r.visible = false;
            r.pending = None;
            r.candidate = ""
        }
        "area-load" => {
            if r.pending.is_some() {
                return Err("區域資源下載中");
            }
            let candidate = r.candidate;
            let (region, _) = choice(candidate)?;
            let x = matches!(p.engine, crate::Engine::Xray);
            let token = uuid::Uuid::new_v4();
            r.pending = Some(token);
            let task = cx.background_executor().spawn(async move {
                let draft = draft(candidate, x)?;
                region_assets::fetch(region, x)?;
                Ok::<_, &'static str>(draft)
            });
            cx.spawn(async move |this, cx| {
                let result = task.await;
                let _ = this.update(cx, |p, cx| {
                    if p.rules.region.pending != Some(token) {
                        return;
                    }
                    p.rules.region.pending = None;
                    if p.page != "rules" {
                        return;
                    }
                    match result {
                        Ok(s) => {
                            p.rules = s;
                            p.status = "已載入區域路由與 DNS 草稿，請檢查後套用".into()
                        }
                        Err(e) => p.status = e.into(),
                    }
                    cx.notify()
                });
            })
            .detach();
        }
        _ => {
            choice(id)?;
            r.candidate = id;
        }
    }
    Ok(())
}
pub(super) fn render(view: Div, p: &Panel, cx: &Context<Panel>) -> Div {
    let r = &p.rules.region;
    let row = || div().flex().items_center().gap_2();
    let b = |k: &'static str, text: &'static str| button(cx, k, text, r.candidate == k);
    if r.pending.is_some() {
        return view
            .child("正在下載與核驗區域資源，離開會捨棄草稿。")
            .child(b("area-close", "返回路由"));
    }
    let mut page = view
        .child("區域預置設定")
        .child(
            row()
                .child("預設區域")
                .child(b("area-default", "V4 · 繞過大陸")),
        )
        .child(
            row()
                .child("俄羅斯")
                .child(b("area-ru", "全部代理"))
                .child(b("area-ru-except", "俄羅斯直連"))
                .child(b("area-ru-only", "僅代理封鎖清單")),
        )
        .child(
            row()
                .child("伊朗")
                .child(b("area-ir", "伊朗直連"))
                .child(b("area-ir-all", "全部代理")),
        )
        .child("下載後取代路由及 DNS 草稿。透過 HTTPS 直連 GitHub，檔案會留在本機供後續驗證。");
    if let Ok((region, _)) = choice(r.candidate) {
        let x = matches!(p.engine, crate::Engine::Xray);
        let size = region_assets::manifest()[region]["assets"]
            .as_object()
            .unwrap()
            .iter()
            .filter(|(name, _)| name.ends_with(".dat") == x)
            .filter_map(|(_, info)| info["size"].as_u64())
            .sum::<u64>();
        page = page
            .child(format!(
                "{}  ·  {}  ·  最多 {:.1} MiB，使用 SHA-256 核驗",
                p.engine.name(),
                region,
                size as f64 / 1048576.
            ))
            .child(match region {
                "ir" => "使用上游相容 DNS。Xray 讀取系統 Hosts。啟始 DNS 為 8.8.8.8。",
                "ru" => "預設 DNS 8.8.8.8，直連及啟始 DNS 77.88.8.8。僅採用上游第一個遠端解析器。",
                _ => "預設 DNS 1.1.1.1，直連及啟始 DNS 119.29.29.29。",
            })
            .child("基本 DNS 使用明文 UDP。確認後仍須在路由頁套用。")
            .child(button(cx, "area-load", "取得資源並載入草稿", true));
    }
    page.child(b("area-close", "返回路由"))
}
#[test]
fn regional_catalog() {
    for id in [
        "area-default",
        "area-ru",
        "area-ru-except",
        "area-ru-only",
        "area-ir",
        "area-ir-all",
    ] {
        for x in [false, true] {
            let s = draft(id, x).unwrap();
            assert!(!s.rows.is_empty());
            let mut v = json!({"region":s.region.code,"rules":s.rows,"final":s.final_tag,"domain_strategy":s.domain_strategy});
            if !s.dns.is_empty() {
                v["dns"] = json!(s.dns);
                v["direct_dns"] = json!(s.direct_dns)
            }
            s.compat.write(&mut v).unwrap();
            let engine = if x {
                crate::Engine::Xray
            } else {
                crate::Engine::Sing
            };
            let cfg = engine
                .configured(&crate::Profile::demo(6), 17808, &v)
                .unwrap();
            assert_eq!(cfg["__region_assets"], s.region.code);
            if let Some(files) = cfg["route"]["rule_set"].as_array() {
                for file in files {
                    let name = file["path"].as_str().unwrap();
                    assert!(
                        region_assets::manifest()[&s.region.code]["assets"][name]["sha256"]
                            .is_string()
                    );
                }
            }
            if std::env::var_os("V2RN_CHECK_REGION_CACHE").is_some() {
                engine.validate(&cfg).unwrap()
            }
        }
    }
}
