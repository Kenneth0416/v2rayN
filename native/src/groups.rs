//! A saved group embeds immutable member snapshots, never links to mutable row numbers.
use crate::{Engine, Profile};
use serde_json::{Value, json};
type Result<T> = std::result::Result<T, &'static str>;
pub fn create(name: &str, kind: i64, mode: &str, rows: &[Profile]) -> Result<Profile> {
    if name.trim().is_empty()
        || !(2..=128).contains(&rows.len())
        || rows
            .iter()
            .any(|p| matches!(p.kind, 2 | 101 | 102) || p.advanced || p.extra["endpoint"] == true)
    {
        return Err("需要名稱及 2–128 個非群組、可用節點");
    }
    if !matches!(
        (kind, mode),
        (
            101,
            "selector"
                | "urltest"
                | "leastPing"
                | "leastLoad"
                | "roundRobin"
                | "random"
                | "fallback"
        ) | (102, "chain")
    ) {
        return Err("群組模式無效");
    }
    let mut p = Profile::demo(kind);
    p.name = name.trim().into();
    p.host.clear();
    p.port = 0;
    p.network = mode.into();
    p.extra = json!({"members":rows});
    Ok(p)
}
pub fn members(p: &Profile) -> Result<Vec<Profile>> {
    serde_json::from_value(p.extra["members"].clone()).map_err(|_| "無可用的群組成員")
}
// Global.PolicyGroupDefaultFilterList uses a negative lookahead. Split that
// fixed prefix into a separate exclusion check for Rust's regex engine.
const EXCLUDE: &str = "剩余|过期|到期|重置|[Rr]emaining|[Ee]xpir|[Rr]eset";
#[cfg(any(feature = "desktop", test))]
pub fn filter_presets() -> [String; 4] {
    let prefix = format!("^(?!.*(?:{EXCLUDE})).*");
    [
        format!("{prefix}$"),
        r"^.*(?:[×xX✕*]\s*0\.[0-9]+|0\.[0-9]+\s*[×xX✕*倍]).*$".into(),
        format!("{prefix}(?:专线|IPLC|IEPL|中转).*$"),
        format!(r"{prefix}(?:日本|\b[Jj][Pp]\b|🇯🇵|[Jj]apan).*$"),
    ]
}
pub fn source_filter(pattern: &str) -> Result<impl Fn(&str) -> bool> {
    if pattern.len() > 4096 {
        return Err("訂閱篩選條件超過 4096 位元組");
    }
    let prefix = format!("^(?!.*(?:{EXCLUDE}))");
    let suffix = pattern.strip_prefix(&prefix);
    let exclude = suffix.map(|_| regex::Regex::new(EXCLUDE).expect("fixed exclusion pattern"));
    let expression = suffix.map_or_else(|| pattern.to_owned(), |rest| format!("^{rest}"));
    let include = regex::RegexBuilder::new(&expression)
        .size_limit(256 * 1024)
        .build()
        .map_err(|_| "訂閱篩選正規表示式無效、過於複雜或不支援")?;
    let empty = pattern.is_empty();
    Ok(move |name: &str| {
        empty
            || (!name.is_empty()
                && exclude.as_ref().is_none_or(|re| !re.is_match(name))
                && include.is_match(name))
    })
}
/// A live source is re-resolved at startup. It never follows mutable row indices.
pub fn resolve(p: &Profile, all: &[Profile]) -> Result<Profile> {
    if !matches!(p.kind, 101 | 102) {
        return Ok(p.clone());
    }
    let Some(id) = p.extra["source"].as_u64().filter(|id| *id != 0) else {
        return Ok(p.clone());
    };
    let mut rows: Vec<Profile> =
        serde_json::from_value(p.extra["manual"].clone()).map_err(|_| "群組手動成員遺失")?;
    let pattern = match &p.extra["filter"] {
        Value::Null => "",
        Value::String(s) => s.as_str(),
        _ => return Err("訂閱篩選條件格式錯誤"),
    };
    let matches_name = source_filter(pattern)?;
    let mut has_usable_source = false;
    let mut matched = false;
    for row in all.iter().filter(|r| {
        r.group as u64 == id
            && !r.advanced
            && !matches!(r.kind, 2 | 101 | 102)
            && r.extra["endpoint"] != true
    }) {
        has_usable_source = true;
        if !matches_name(&row.name) {
            continue;
        }
        matched = true;
        if !rows.iter().any(|r| {
            r.kind == row.kind
                && r.host == row.host
                && r.port == row.port
                && r.name == row.name
                && r.user == row.user
                && r.password == row.password
        }) {
            rows.push(row.clone())
        }
    }
    if !has_usable_source {
        return Err("訂閱已不存在或沒有可用節點");
    }
    if !matched {
        return Err("訂閱中沒有符合篩選條件的可用節點");
    }
    create(&p.name, p.kind, &p.network, &rows)?;
    let mut group = p.clone();
    group.extra["members"] = json!(rows);
    Ok(group)
}
fn balance(cfg: &mut Value, mode: &str, entries: Vec<Value>, options: &Value) -> Result<()> {
    let probe = "https://www.gstatic.com/generate_204";
    let mut strategy = json!({"type":mode});
    match mode {
        "leastPing" => {
            cfg["observatory"] = json!({"subjectSelector":["member-"],"probeUrl":probe,"probeInterval":"3m","enableConcurrency":true})
        }
        "leastLoad" | "fallback" => {
            cfg["burstObservatory"] = json!({"subjectSelector":["member-"],"pingConfig":{"destination":probe,"interval":"5m","timeout":"30s","sampling":2}});
            strategy = json!({"type":"leastLoad","settings":{"expected":1}});
            if mode == "fallback" {
                strategy["settings"]["tolerance"] = json!(0.2);
                strategy["settings"]["maxRTT"] = json!("5000ms")
            }
        }
        "roundRobin" | "random" => {}
        _ => return Err("請選擇 Xray 均衡策略"),
    }
    let out = cfg["outbounds"].as_array_mut().ok_or("缺少出站")?;
    out.splice(0..1, entries);
    cfg["routing"]["balancers"] =
        json!([{"tag":"proxy-balancer","selector":["member-"],"strategy":strategy}]);
    let mut rules = cfg["routing"]["rules"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    for r in &mut rules {
        if r["outboundTag"] == "proxy" {
            r.as_object_mut().unwrap().remove("outboundTag");
            r["balancerTag"] = json!("proxy-balancer");
        }
    }
    if options["final"].as_str().unwrap_or("proxy") == "proxy" {
        rules.push(json!({"type":"field","network":"tcp,udp","balancerTag":"proxy-balancer"}));
    }
    cfg["routing"]["rules"] = json!(rules);
    Ok(())
}
pub fn config(e: Engine, p: &Profile, local: u16, options: &Value) -> Result<Value> {
    let rows = members(p)?;
    create(&p.name, p.kind, &p.network, &rows)?;
    let chain = p.kind == 102;
    if p.extra["engine"]
        .as_str()
        .is_some_and(|name| name != e.name())
    {
        return Err("此群組已指定其他核心");
    }
    if !chain && matches!(e, Engine::Sing) && !matches!(p.network.as_str(), "selector" | "urltest")
    {
        return Err("此策略群組需要 Xray");
    }
    let mut cfg = e.configured(&Profile::demo(4), local, options)?;
    let mut endpoints = vec![];
    let mut entries = vec![];
    let mut tags = vec![];
    for (i, node) in rows.iter().enumerate() {
        let endpoint = matches!(e, Engine::Sing) && node.kind == 9;
        let mut out = if endpoint {
            crate::protocols::outbound(node, false)?
        } else {
            e.outbound(node)?
        };
        let tag = format!("member-{i}");
        if chain && i > 0 {
            match e {
                Engine::Sing => out["detour"] = json!(format!("member-{}", i - 1)),
                Engine::Xray => {
                    out["streamSettings"]["sockopt"]["dialerProxy"] =
                        json!(format!("member-{}", i - 1))
                }
            }
        }
        out["tag"] = json!(tag);
        tags.push(tag);
        if endpoint {
            endpoints.push(out)
        } else {
            entries.push(out)
        }
    }
    if !endpoints.is_empty() {
        let exit = chain && rows.last().unwrap().kind == 9;
        if exit {
            endpoints.last_mut().unwrap()["tag"] = json!("proxy")
        }
        cfg["endpoints"] = json!(endpoints);
        if exit {
            let out = cfg["outbounds"].as_array_mut().unwrap();
            out.remove(0);
            out.extend(entries);
            if cfg["route"]["final"].is_null() {
                cfg["route"]["final"] = json!("proxy")
            }
            return Ok(cfg);
        }
    }
    if !chain && matches!(e, Engine::Xray) {
        balance(&mut cfg, &p.network, entries, options)?;
        return Ok(cfg);
    }
    let mut group = if chain {
        entries.pop().unwrap()
    } else if p.network == "urltest" {
        json!({"type":"urltest","outbounds":tags,"url":"https://www.gstatic.com/generate_204","interval":"5m"})
    } else {
        json!({"type":"selector","outbounds":tags,"default":tags[0]})
    };
    group["tag"] = json!("proxy");
    cfg["outbounds"][0] = group;
    cfg["outbounds"].as_array_mut().unwrap().extend(entries);
    Ok(cfg)
}
#[test]
fn chain_direction_and_rejection() {
    let rows = [Profile::demo(4), Profile::demo(6)];
    let p = create("連鎖", 102, "chain", &rows).unwrap();
    for e in [Engine::Xray, Engine::Sing] {
        let v = config(e, &p, 17808, &crate::network::sample()).unwrap();
        assert_eq!(v["outbounds"][0]["tag"], "proxy");
        assert_eq!(
            v["outbounds"].as_array().unwrap().last().unwrap()["tag"],
            "member-0"
        );
    }
    assert!(create("recursive", 102, "chain", &[p, Profile::demo(4)]).is_err());
    assert!(create("", 101, "selector", &rows).is_err())
}

#[test]
fn subscription_group_refresh() {
    let mut rows = [Profile::demo(4), Profile::demo(6)];
    for r in &mut rows {
        r.group = 2
    }
    let mut p = create("group", 101, "leastPing", &rows).unwrap();
    p.extra["source"] = json!(2);
    p.extra["manual"] = json!([]);
    assert!(resolve(&p, &[]).is_err());
    rows[1].name = "updated".into();
    let refreshed = resolve(&p, &rows).unwrap();
    assert_eq!(members(&refreshed).unwrap()[1].name, "updated")
}
#[test]
fn group_filter_presets_match_original_names() {
    let [all, low, dedicated, japan] = filter_presets();
    for pattern in [&all, &dedicated, &japan] {
        let test = source_filter(pattern).unwrap();
        assert!(!test("日本 IPLC Remaining"));
        assert!(!test("日本 IEPL 到期"));
        assert!(test("日本 IPLC"));
    }
    let test = source_filter(&low).unwrap();
    assert!(test("×0.1") && test("0.2倍") && test("0.5x"));
    assert!(!test("1.5x"));
    let test = source_filter(&japan).unwrap();
    assert!(test("JP 01") && test("🇯🇵") && !test("JPN"));
    assert!(source_filter("").unwrap()(""));
    assert!(source_filter("[").is_err());
}
#[test]
fn manual_members_cannot_hide_an_unusable_subscription() {
    let rows = [Profile::demo(4), Profile::demo(6)];
    let mut p = create("group", 101, "leastPing", &rows).unwrap();
    p.extra["source"] = json!(2);
    p.extra["manual"] = json!(rows);
    let mut source = rows[0].clone();
    source.group = 2;
    // A usable duplicate still counts as a live source.
    assert_eq!(
        members(&resolve(&p, &[source.clone()]).unwrap())
            .unwrap()
            .len(),
        2
    );
    source.extra = json!({"endpoint":true});
    assert!(resolve(&p, &[source.clone()]).is_err());
    source.extra = json!({});
    source.kind = 2;
    assert!(resolve(&p, &[source]).is_err());
}
#[test]
fn preserve_route_exceptions() {
    let p = create(
        "group",
        101,
        "roundRobin",
        &[Profile::demo(4), Profile::demo(6)],
    )
    .unwrap();
    let c = config(Engine::Xray, &p, 17808, &crate::network::sample()).unwrap();
    let rules = c["routing"]["rules"].as_array().unwrap();
    assert!(rules.iter().any(|v| v["balancerTag"] == "proxy-balancer"));
    assert!(rules.iter().all(|v| v["outboundTag"] != "proxy"));
    assert_eq!(rules.last().unwrap()["outboundTag"], "block");
}
#[test]
#[ignore = "requires V2RAYN_TEST_CORES"]
fn live_xray_balancers() {
    for mode in ["leastPing", "leastLoad", "fallback", "random", "roundRobin"] {
        let p = create("group", 101, mode, &[Profile::demo(4), Profile::demo(6)]).unwrap();
        for options in [Value::Null, crate::network::sample()] {
            let cfg = config(Engine::Xray, &p, 17808, &options).unwrap();
            assert!(Engine::Xray.validate(&cfg).is_ok(), "{mode}");
        }
    }
}

#[test]
#[ignore = "requires V2RAYN_TEST_CORES"]
fn live_sing_wireguard() {
    let e = Engine::Sing;
    let wg = crate::protocols::advanced_samples()
        .into_iter()
        .find(|(p, x)| p.kind == 9 && !x)
        .unwrap()
        .0;
    for (kind, mode) in [(102, "chain"), (101, "selector"), (101, "urltest")] {
        for rows in [
            [Profile::demo(4), wg.clone()],
            [wg.clone(), Profile::demo(4)],
        ] {
            let p = create("test", kind, mode, &rows).unwrap();
            let cfg = e.configured(&p, 17808, &Value::Null).unwrap();
            assert_eq!(cfg["endpoints"][0]["type"], "wireguard");
            assert!(e.validate(&cfg).is_ok(), "{mode}");
        }
    }
    let cfg = e.configured(&wg, 17808, &crate::network::sample()).unwrap();
    e.validate(&cfg).unwrap()
}
