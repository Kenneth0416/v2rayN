use super::{Engine, Profile, Result, Value, json};

pub(super) fn source(engine: Engine, p: &Profile) -> Result<Value> {
    if p.advanced || !matches!(p.kind, 2 | 13) || p.extra["trusted"] != true {
        return Err("請在自訂編輯器確認設定來源與風險");
    }
    if p.extra["engine"] != engine.name() {
        return Err("請切換至自訂設定指定的核心");
    }
    let cfg = &p.extra["snapshot"];
    if !cfg.is_object() {
        return Err("自訂設定必須是 JSON 物件");
    }
    Ok(cfg.clone())
}

pub(super) fn outbound(engine: Engine, p: &Profile) -> Result<Value> {
    let out = source(engine, p)?;
    if p.kind != 13 || p.extra["endpoint"] == true {
        return Err("完整設定或 Endpoint 無法嵌套為出站");
    }
    let key = if matches!(engine, Engine::Xray) {
        "protocol"
    } else {
        "type"
    };
    if out[key].as_str().is_none_or(str::is_empty) {
        return Err("自訂出站缺少 protocol 或 type");
    }
    Ok(out)
}

pub(super) fn complete(engine: Engine, p: &Profile, local: u16) -> Result<Value> {
    let mut cfg = source(engine, p)?;
    let inputs = cfg["inbounds"]
        .as_array()
        .ok_or("完整設定需要本機 SOCKS 入站")?;
    let mut found = false;
    for input in inputs {
        if !matches!(input["listen"].as_str(), Some("127.0.0.1" | "::1")) {
            return Err("請將每個自訂入站限制於 127.0.0.1 或 ::1");
        }
        if input["listen"] != "127.0.0.1" {
            continue;
        }
        found |= match engine {
            Engine::Xray => {
                matches!(input["protocol"].as_str(), Some("socks" | "mixed"))
                    && input["port"] == local
                    && matches!(input["settings"]["auth"].as_str(), None | Some("noauth"))
            }
            Engine::Sing => {
                matches!(input["type"].as_str(), Some("socks" | "mixed"))
                    && input["listen_port"] == local
                    && input["users"].as_array().is_none_or(Vec::is_empty)
            }
        }
    }
    if !found {
        return Err("請在 127.0.0.1 設定免驗證 SOCKS 入站，埠須與本機或前置埠一致");
    }
    if let Some(path) = p.extra["logPath"].as_str().filter(|s| !s.is_empty()) {
        cfg["log"] = match engine {
            Engine::Xray => json!({"loglevel":"warning","access":"none","error":path}),
            Engine::Sing => json!({"level":"warn","output":path,"timestamp":true}),
        };
    }
    Ok(cfg)
}

pub(super) fn config(engine: Engine, p: &Profile, local: u16, options: &Value) -> Result<Value> {
    if p.kind == 2 {
        let pre = port(p)?;
        if pre == 0 {
            return complete(engine, p, local);
        }
        if pre == local {
            return Err("前置埠不得與本機代理埠相同");
        }
        complete(engine, p, pre)?;
        let mut socks = Profile::demo(4);
        socks.host = "127.0.0.1".into();
        socks.port = pre.into();
        return engine.configured(&socks, local, options);
    }
    if p.extra["endpoint"] != true {
        let mut config = engine.config(p, local)?;
        crate::network::apply(&mut config, matches!(engine, Engine::Xray), options)?;
        return Ok(config);
    }
    if !matches!(engine, Engine::Sing) {
        return Err("Endpoint 僅適用 sing-box");
    }
    endpoint_config(engine, source(engine, p)?, local, options)
}
pub(super) fn endpoint_config(
    engine: Engine,
    mut endpoint: Value,
    local: u16,
    options: &Value,
) -> Result<Value> {
    if endpoint["type"].as_str().is_none_or(str::is_empty) {
        return Err("Endpoint 缺少 type");
    }
    // Derive the policy's normal proxy tag and rules first, then move it into endpoints.
    let mut cfg = engine.configured(&Profile::demo(4), local, options)?;
    let out = cfg["outbounds"].as_array_mut().ok_or("找不到預設出站")?;
    if out.is_empty() {
        return Err("找不到預設出站");
    }
    let tag = out.remove(0)["tag"].as_str().unwrap_or("proxy").to_owned();
    endpoint["tag"] = json!(tag);
    cfg["endpoints"] = json!([endpoint]);
    if cfg["route"]["final"].is_null() {
        cfg["route"]["final"] = json!(tag);
    }
    Ok(cfg)
}

pub(super) fn port(p: &Profile) -> Result<u16> {
    match &p.extra["prePort"] {
        Value::Null => Ok(0),
        v => v
            .as_u64()
            .and_then(|n| n.try_into().ok())
            .ok_or("前置埠無效"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn profile(kind: i64, cfg: Value) -> Profile {
        let mut p = Profile::demo(kind);
        p.extra = json!({"trusted":true,"snapshot":cfg,"engine":"sing-box"});
        p
    }
    #[test]
    fn restricted_import() {
        let e = Engine::Sing;
        let local = 17808;
        let mut p = profile(2, e.config(&Profile::demo(4), local).unwrap());
        assert!(config(e, &p, local, &Value::Null).is_ok());
        assert!(config(Engine::Xray, &p, local, &Value::Null).is_err());
        p.extra["prePort"] = json!(local);
        assert!(config(e, &p, local, &Value::Null).is_err());
        let cfg = config(e, &p, 17810, &Value::Null).unwrap();
        assert_eq!(cfg["outbounds"][0]["server_port"], local);
        p.extra["snapshot"]["inbounds"][0]["listen"] = json!("0.0.0.0");
        assert!(config(e, &p, 17810, &Value::Null).is_err());
        let mut out = profile(13, json!({"type":"direct"}));
        assert!(config(e, &out, local, &Value::Null).is_ok());
        out.extra["trusted"] = json!(false);
        assert!(config(e, &out, local, &Value::Null).is_err());
    }
}
