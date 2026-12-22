//! Status-bar route selection. Only the bundle name is saved. Bound outbound
//! profiles, credentials and transient DNS or TUN options stay in memory.
use super::*;
use library::Bundle;
use std::io::{Read, Write};
use std::path::Path;

#[derive(Default)]
pub(super) struct Picker {
    choices: Vec<Bundle>,
    pub(super) current: Option<Bundle>,
}

fn choices(path: &Path) -> Result<Vec<Bundle>> {
    let mut items = if matches!(
        std::env::args().nth(1).as_deref(),
        Some("--ui-smoke" | "--demo")
    ) {
        vec![]
    } else {
        library::load(path)?
    };
    if items.is_empty() {
        for (label, raw) in library::PRESETS {
            let (mut rules, final_tag) = library::preset(raw)?;
            for (i, v) in rules.iter_mut().enumerate() {
                v["id"] = json!(format!("preset-{i}"));
            }
            items.push(Bundle {
                original_active: false,
                remarks: label.into(),
                sort: items.len() as i32,
                rules,
                final_tag,
                srs_dir: String::new(),
                region: "default".into(),
                icon: String::new(),
                icon_path: String::new(),
                domain_strategy: "AsIs".into(),
                resolve_strategy: "auto".into(),
            });
        }
    }
    Ok(items)
}

pub(super) fn merge(mut policy: Value, b: &Bundle, rows: &[crate::Profile]) -> Result<Value> {
    if policy.is_null() {
        policy = json!({})
    }
    if !policy.is_object() {
        return Err("網路設定格式錯誤");
    }
    policy["rules"] = json!(b.rules);
    policy["final"] = json!(b.final_tag);
    policy["region"] = json!(b.region);
    policy["srs_dir"] = json!(b.srs_dir);
    policy["domain_strategy"] = json!(b.domain_strategy);
    policy["resolve_strategy"] = json!(b.resolve_strategy);
    crate::network::bind_profiles(&mut policy, rows)?;
    Ok(policy)
}

fn matches_policy(b: &Bundle, v: &Value) -> bool {
    v["rules"].as_array() == Some(&b.rules)
        && v["final"] == b.final_tag
        && v["region"].as_str().unwrap_or("") == b.region
        && v["srs_dir"].as_str().unwrap_or("") == b.srs_dir
        && v["domain_strategy"].as_str().unwrap_or("AsIs") == b.domain_strategy
        && v["resolve_strategy"].as_str().unwrap_or("auto") == b.resolve_strategy
}

fn selected_name(path: &Path) -> Result<Option<String>> {
    let file = match std::fs::File::open(path) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err("無法讀取預設路由"),
    };
    let name: String = serde_json::from_reader(file.take(2048)).map_err(|_| "預設路由記錄損毀")?;
    Ok(Some(name))
}

fn save_name(path: &Path, name: &str) -> Result<()> {
    let dir = path.parent().ok_or("缺少路由目錄")?;
    std::fs::create_dir_all(dir).map_err(|_| "無法建立路由目錄")?;
    let mut tmp = tempfile::NamedTempFile::new_in(dir).map_err(|_| "無法暫存路由")?;
    serde_json::to_writer(&mut tmp, name).map_err(|_| "無法寫入路由")?;
    tmp.flush()
        .and_then(|_| tmp.as_file().sync_all())
        .map_err(|_| "無法寫入路由")?;
    tmp.persist(path).map_err(|_| "無法儲存路由")?;
    Ok(())
}

fn transient() -> bool {
    matches!(
        std::env::args().nth(1).as_deref(),
        Some("--demo" | "--ui-smoke" | "--network")
    )
}

fn preferred(items: Vec<Bundle>, name: Option<&str>, policy: Option<&Value>) -> Option<Bundle> {
    items.into_iter().find(|b| match name {
        Some(n) => n == b.remarks,
        None => b.original_active && policy.is_some_and(|v| matches_policy(b, v)),
    })
}

pub(in crate::desktop) fn resume_quick(p: &mut Panel) {
    if transient() {
        return;
    }
    let load = || -> Result<Option<(Bundle, Value)>> {
        let path = library::location()?;
        let name = selected_name(&path.with_file_name("active-route.json"))?;
        if name.is_none() && p.tools.policy.is_none() {
            return Ok(None);
        }
        let selected = preferred(choices(&path)?, name.as_deref(), p.tools.policy.as_ref());
        if let Some(b) = selected {
            let policy = merge(p.policy(), &b, &p.rows)?;
            Ok(Some((b, policy)))
        } else if name.is_some() {
            Err("找不到上次選用的路由，請重新選擇")
        } else {
            Ok(None)
        }
    };
    match load() {
        Ok(Some((b, policy))) => {
            p.tools.policy = Some(policy);
            p.rules.quick.current = Some(b);
        }
        Ok(None) => {}
        Err(e) => p.status = e.into(),
    }
}

pub(in crate::desktop) fn quick_label(p: &Panel) -> String {
    if let Some(b) = p.rules.quick.current.as_ref()
        && p.tools
            .policy
            .as_ref()
            .is_some_and(|v| matches_policy(b, v))
    {
        let mut label: String = b.remarks.chars().take(12).collect();
        if label.len() != b.remarks.len() {
            label.push('…')
        }
        format!("{label} ▾")
    } else {
        "路由 ▾".into()
    }
}

pub(in crate::desktop) fn quick_open(p: &mut Panel) {
    match library::location().and_then(|path| choices(&path)) {
        Ok(items) => {
            p.rules.quick.choices = items;
            p.popup = "quick-routes"
        }
        Err(e) => p.status = e.into(),
    }
}

fn validate_route(engine: crate::Engine, cfg: &Value) -> Result<()> {
    engine.validate(cfg).map_err(|e| {
        if matches!(engine, crate::Engine::Xray)
            && e == "核心拒絕此設定"
            && cfg
                .pointer("/routing/rules")
                .and_then(Value::as_array)
                .is_some_and(|rules| {
                    rules.iter().any(|rule| {
                        rule["domain"]
                            .as_array()
                            .is_some_and(|names| names.iter().any(|name| name == "geosite:gfw"))
                    })
                })
        {
            "Xray 拒絕路由，請確認 geosite.dat 含 gfw 規則，原設定已保留"
        } else {
            e
        }
    })
}
fn select(p: &mut Panel, i: usize) -> Result<()> {
    let b = p
        .rules
        .quick
        .choices
        .get(i)
        .ok_or("請重新選擇路由")?
        .clone();
    apply_bundle(p, b)
}

pub(super) fn apply_bundle(p: &mut Panel, b: Bundle) -> Result<()> {
    if p.rules
        .quick
        .current
        .as_ref()
        .is_some_and(|active| active.remarks == b.remarks)
        && p.tools
            .policy
            .as_ref()
            .is_some_and(|v| matches_policy(&b, v))
    {
        remember(p, b, p.session.is_some());
        return Ok(());
    }
    let next = merge(p.policy(), &b, &p.rows)?;
    let running = p.session.is_some();
    let old = p.tools.policy.replace(next);
    let validate = || -> Result<()> {
        let cfg = if running {
            let index = p
                .active
                .filter(|i| *i < p.rows.len())
                .ok_or("目前節點不可用")?;
            if p.rows[index].kind == 2 || (super::super::tun() && p.options.legacy()) {
                return Err("完整自訂設定或相容橋接請先停止核心再切換路由");
            }
            let mut cfg = p.node_config(index)?;
            p.apply_profile_options(index, &mut cfg)?;
            cfg
        } else {
            p.engine
                .configured(&crate::Profile::demo(6), p.options.port(), &p.policy())?
        };
        validate_route(p.engine, &cfg)
    };
    if let Err(e) = validate() {
        p.tools.policy = old;
        return Err(e);
    }
    if let Some(index) = p.active.filter(|_| running) {
        drop(p.session.take());
        match p.start_ready(index) {
            Ok(s) => p.session = Some(s),
            Err(_) => {
                p.tools.policy = old;
                if let Ok(s) = p.start_ready(index) {
                    p.session = Some(s);
                    return Err("切換失敗，已重新啟動原路由");
                }
                p.active = None;
                if !p.restore_proxy() {
                    return Err("核心重啟和代理還原失敗，請檢查系統代理");
                }
                return Err("切換失敗，核心已停止，原路由已保留");
            }
        }
    }
    remember(p, b, running);
    Ok(())
}

fn remember(p: &mut Panel, b: Bundle, running: bool) {
    let saved = !transient()
        && library::location()
            .and_then(|path| save_name(&path.with_file_name("active-route.json"), &b.remarks))
            .is_ok();
    p.status = format!(
        "{} · {} · {}",
        b.remarks,
        if running {
            "核心已使用此路由"
        } else {
            "下次啟動核心生效"
        },
        if saved {
            "已儲存路由選擇"
        } else {
            "僅本次有效，未保存"
        }
    );
    p.rules.quick.current = Some(b);
}

pub(in crate::desktop) fn quick_view(p: &Panel, cx: &Context<Panel>) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child("選擇路由")
        .child(
            div()
                .id("quick-route-list")
                .max_h(px(320.))
                .overflow_y_scroll()
                .children(p.rules.quick.choices.iter().enumerate().map(|(i, b)| {
                    let selected = p
                        .tools
                        .policy
                        .as_ref()
                        .is_some_and(|v| matches_policy(b, v))
                        && p.rules
                            .quick
                            .current
                            .as_ref()
                            .is_none_or(|active| active.remarks == b.remarks);
                    div()
                        .id(("route-item", i))
                        .flex()
                        .gap_2()
                        .p_2()
                        .rounded_md()
                        .cursor_pointer()
                        .bg(rgb(if selected { 0xddecff } else { 0xf6f9fc }))
                        .text_color(rgb(0x24395b))
                        .child(if selected { "✓" } else { "　" })
                        .child(div().flex_1().truncate().child(b.remarks.clone()))
                        .child(format!("{} 條", b.rules.len()))
                        .on_click(cx.listener(move |p, _, _, cx| {
                            p.popup = "";
                            if let Err(e) = select(p, i) {
                                p.status = e.into()
                            }
                            cx.notify();
                        }))
                })),
        )
        .child(super::super::view::btn("rules", "路由設定", false, cx))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preserve_network_and_replace_route() {
        let dir = tempfile::tempdir().unwrap();
        let items = choices(&dir.path().join("routes.json")).unwrap();
        assert_eq!(items.len(), 3);
        let previous =
            json!({"tun":true,"dns":"127.0.0.1","http_port":19091,"session_nodes":{"secret":"x"}});
        let next = merge(previous, &items[0], &[]).unwrap();
        assert_eq!(next["tun"], true);
        assert_eq!(next["dns"], "127.0.0.1");
        assert_eq!(next["http_port"], 19091);
        assert!(next.get("session_nodes").is_none());
        assert!(matches_policy(&items[0], &next));
        assert!(!matches_policy(&items[1], &next));
        assert!(merge(json!([]), &items[0], &[]).is_err());
    }
    #[test]
    #[ignore = "requires bundled Xray core and rule data"]
    fn verify_builtin_routes() {
        let dir = tempfile::tempdir().unwrap();
        for b in choices(&dir.path().join("routes.json")).unwrap() {
            let policy = merge(Value::Null, &b, &[]).unwrap();
            let e = crate::Engine::Xray;
            let cfg = e
                .configured(&crate::Profile::demo(6), 19090, &policy)
                .unwrap();
            if b.remarks.contains("Blacklist") {
                // Pinned Xray omits geosite:gfw. Do not discard that rule
                // to force validation. Unavailable data must reject the change.
                assert!(cfg.to_string().contains("geosite:gfw"));
                if let Err(msg) = validate_route(e, &cfg) {
                    assert!(msg.contains("geosite.dat"), "{msg}");
                }
            } else {
                validate_route(e, &cfg).unwrap();
            }
        }
    }
    #[test]
    fn saved_route_supersedes_original_selection_without_silent_fallback() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("active-route.json");
        let mut items = choices(&dir.path().join("routes.json")).unwrap();
        items[0].original_active = true;
        let policy = merge(Value::Null, &items[0], &[]).unwrap();
        assert_eq!(
            preferred(items.clone(), None, Some(&policy))
                .unwrap()
                .remarks,
            items[0].remarks
        );
        save_name(&path, &items[1].remarks).unwrap();
        let name = selected_name(&path).unwrap();
        assert_eq!(
            preferred(items.clone(), name.as_deref(), Some(&policy))
                .unwrap()
                .remarks,
            items[1].remarks
        );
        items.remove(1);
        assert!(preferred(items, name.as_deref(), Some(&policy)).is_none());
    }
    #[test]
    fn roundtrip_selection() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("active-route.json");
        assert!(selected_name(&path).unwrap().is_none());
        save_name(&path, "第一組").unwrap();
        save_name(&path, "第二組").unwrap();
        assert_eq!(selected_name(&path).unwrap().as_deref(), Some("第二組"));
        std::fs::write(&path, "invalid").unwrap();
        assert!(selected_name(&path).is_err());
    }
}
