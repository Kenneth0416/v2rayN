//! Explicit, offline staging of a trusted running Xray configuration.
//! Keep the native profiles intact. The snapshot is stored in the DPAPI vault.
use super::{Engine, Profile, options, rules, workspace};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

type Result<T> = std::result::Result<T, &'static str>;

fn prepare(mut cfg: Value, node: &Profile, port: u16) -> Result<Value> {
    let invalid = "僅支援與選取節點相符的 VLESS、雙本機 mixed 入站及標準出站";
    let fields = cfg.as_object().ok_or(invalid)?;
    if fields.keys().any(|k| {
        !matches!(
            k.as_str(),
            "log" | "inbounds" | "outbounds" | "dns" | "routing"
        )
    }) || !cfg["dns"].is_object()
        || cfg["routing"]["rules"].as_array().is_none_or(Vec::is_empty)
        || node.kind != 5
        || node.advanced
        || node.extra["reviewTls"] == true
        || node.password.is_empty()
    {
        return Err(invalid);
    }
    let outs = cfg["outbounds"].as_array().ok_or(invalid)?;
    if outs.len() != 3
        || outs[0]["protocol"] != "vless"
        || outs[1]["protocol"] != "freedom"
        || outs[2]["protocol"] != "blackhole"
    {
        return Err(invalid);
    }
    let servers = outs[0]["settings"]["vnext"].as_array().ok_or(invalid)?;
    if servers.len() != 1
        || servers[0]["address"] != node.host
        || servers[0]["port"] != node.port
        || servers[0]["users"]
            .as_array()
            .is_none_or(|u| u.len() != 1 || u[0]["id"] != node.password)
    {
        return Err(invalid);
    }
    let inputs = cfg["inbounds"].as_array_mut().ok_or(invalid)?;
    if inputs.len() != 2
        || port == 0
        || port == u16::MAX
        || inputs.iter().any(|i| {
            i["listen"] != "127.0.0.1"
                || i["protocol"] != "mixed"
                || i["settings"]["auth"] != "noauth"
                || !i["allocate"].is_null()
                || !i["streamSettings"].is_null()
        })
    {
        return Err(invalid);
    }
    for (offset, input) in inputs.iter_mut().enumerate() {
        input["port"] = json!(port + offset as u16);
    }
    cfg["log"] = json!({"loglevel":"warning","access":"none"});
    Ok(cfg)
}

pub(crate) fn stage(path: &Path) -> Result<()> {
    let root = PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("無工作區")?).join("v2rayN-rs");
    if !root.join("original.dpapi").is_file() || rules::original_policy(&root)?.is_none() {
        return Err("請先匯入含活動路由的原版工作區");
    }
    let file = root.join("workspace.v2vault");
    let (mut rows, layout, _, selected) = workspace::read(&file)?;
    let node = selected.and_then(|i| rows.get(i)).ok_or("未選取原版節點")?;
    if rows.iter().any(|r| r.extra["handoff"] == true) {
        return Err("已存在接管快照");
    }
    let port = options::Options::default().port();
    let input = std::fs::File::open(path).map_err(|_| "無法讀取核心設定")?;
    use std::io::Read;
    let mut bytes = Vec::new();
    input
        .take(2 * 1024 * 1024 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "讀取失敗")?;
    if bytes.len() > 2 * 1024 * 1024 {
        return Err("核心設定過大");
    }
    let cfg = prepare(
        serde_json::from_slice(bytes.strip_prefix(&[239, 187, 191]).unwrap_or(&bytes))
            .map_err(|_| "核心 JSON 格式無效")?,
        node,
        port,
    )?;
    let mut p = Profile::demo(2);
    p.name = "原版 Xray · 分流與 DNS 快照".into();
    p.manual = true;
    p.host.clear();
    p.port = 0;
    p.extra = json!({"engine":"Xray","trusted":true,"handoff":true,"prePort":0,"snapshot":cfg});
    let validated = Engine::Xray.configured(&p, port, &Value::Null)?;
    Engine::Xray.validate(&validated)?;
    rows.push(p);
    workspace::write(&file, &rows, layout, Engine::Xray, Some(rows.len() - 1))?;
    println!("Xray snapshot validated and staged. System proxy unchanged.");
    Ok(())
}

#[test]
fn handoff_preserves_policy_and_rejects_wrong_nodes_or_lan() {
    let mut p = Profile::demo(5);
    p.password = "test".into();
    let input =
        json!({"listen":"127.0.0.1","protocol":"mixed","settings":{"auth":"noauth"},"port":10808});
    let mut cfg = json!({"inbounds":[input,input],"routing":{"rules":[{"outboundTag":"direct","port":"443"}]},"dns":{"servers":["localhost"]},
        "outbounds":[{"protocol":"vless","settings":{"vnext":[{"address":p.host,"port":p.port,"users":[{"id":p.password}]}]}},{"protocol":"freedom"},{"protocol":"blackhole"}]});
    let next = prepare(cfg.clone(), &p, 17808).unwrap();
    for key in ["routing", "dns", "outbounds"] {
        assert_eq!(next[key], cfg[key]);
    }
    assert_eq!(next["inbounds"][1]["port"], 17809);
    assert!(prepare(cfg.clone(), &p, u16::MAX).is_err());
    cfg["inbounds"][0]["listen"] = json!("0.0.0.0");
    assert!(prepare(cfg.clone(), &p, 17808).is_err());
    cfg["inbounds"][0]["listen"] = json!("127.0.0.1");
    p.password = "different".into();
    assert!(prepare(cfg, &p, 17808).is_err());
}
