//! A saved group embeds immutable member snapshots, never links to mutable row numbers.
use crate::{Engine, Profile};
use serde_json::{Value, json};
type Result<T> = std::result::Result<T, &'static str>;
pub fn create(name: &str, kind: i64, mode: &str, rows: &[Profile]) -> Result<Profile> {
    if name.trim().is_empty()
        || !(2..=128).contains(&rows.len())
        || rows
            .iter()
            .any(|p| matches!(p.kind, 101 | 102) || p.advanced)
    {
        return Err("需要名稱及 2–128 個非群組、可用節點");
    }
    if !matches!((kind, mode), (101, "selector" | "urltest") | (102, "chain")) {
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
pub fn config(e: Engine, p: &Profile, local: u16, options: &Value) -> Result<Value> {
    let rows = members(p)?;
    create(&p.name, p.kind, &p.network, &rows)?;
    let chain = p.kind == 102;
    if !chain && matches!(e, Engine::Xray) {
        return Err("此策略群組需要 sing-box");
    }
    let mut cfg = e.configured(rows.last().unwrap(), local, options)?;
    let mut entries = vec![];
    let mut tags = vec![];
    for (i, node) in rows.iter().enumerate() {
        let mut out = e.outbound(node)?;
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
        entries.push(out)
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
