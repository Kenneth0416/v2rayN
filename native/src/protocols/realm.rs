//! Hysteria 2 rendezvous endpoints keep their token separate from node authentication.
use super::{Profile, Url, Value, json, unescape};

pub fn parse(input: &str) -> Option<Profile> {
    let mut realm = Url::parse(input.strip_prefix("hysteria2+")?).ok()?;
    let mut auth = None;
    let mut params = vec![];
    let mut stun = vec![];
    for (k, v) in realm.query_pairs() {
        match k.as_ref() {
            "auth" => {
                if auth.replace(v.into_owned()).is_some() {
                    return None;
                }
            }
            "stun" => stun.push(v.into_owned()),
            _ => params.push((k.into_owned(), v.into_owned())),
        }
    }
    let port = realm.port().unwrap_or(if realm.scheme() == "realm+http" {
        80
    } else {
        443
    });
    let mut url = Url::parse(&format!("hy2://{}:{port}", realm.host_str()?)).ok()?;
    url.set_username(&auth?).ok()?;
    url.set_fragment(realm.fragment());
    url.query_pairs_mut().extend_pairs(params);
    realm.set_query(None);
    realm.set_fragment(None);
    for val in stun {
        realm.query_pairs_mut().append_pair("stun", &val);
    }
    let mut p = super::link(url.as_str())?;
    p.extra["realm"] = json!(realm.as_str());
    Some(p)
}

pub fn export(p: &Profile, normal: &Url) -> Result<Url, &'static str> {
    let mut url = Url::parse(&format!(
        "hysteria2+{}",
        p.extra["realm"].as_str().unwrap_or_default()
    ))
    .map_err(|_| "Realm 位址無效")?;
    url.query_pairs_mut()
        .extend_pairs(normal.query_pairs())
        .append_pair("auth", &p.password);
    Ok(url)
}

pub fn apply(p: &Profile, out: &mut Value, masks: &mut Vec<Value>) -> Result<(), &'static str> {
    let mut realm =
        Url::parse(p.extra["realm"].as_str().unwrap_or_default()).map_err(|_| "Realm 位址無效")?;
    let (protocol, default) = match realm.scheme() {
        "realm" => ("https", 443),
        "realm+http" => ("http", 80),
        _ => return Err("請使用 realm:// 或 realm+http://"),
    };
    if realm.password().is_some() || realm.username().is_empty() || realm.fragment().is_some() {
        return Err("Realm 需要權杖，不能含密碼或片段");
    }
    let token = unescape(realm.username()).ok_or("無效 Realm 權杖")?;
    let id = unescape(realm.path().trim_start_matches('/')).ok_or("無效 Realm ID")?;
    if id.is_empty() || id.contains('/') || id.chars().chain(token.chars()).any(char::is_control) {
        return Err("無效 Realm ID 或權杖");
    }
    let host = realm.host_str().ok_or("請填寫 Realm 伺服器")?;
    let port = realm.port().unwrap_or(default);
    if !host.trim_matches(['[', ']']).eq_ignore_ascii_case(&p.host) || i64::from(port) != p.port {
        return Err("節點位址及埠須與 Realm 伺服器相同");
    }
    let mut cfg =
        json!({"server_url":format!("{protocol}://{host}:{port}"),"realm_id":id,"token":token});
    let mut stun = vec![];
    for (k, v) in realm.query_pairs() {
        if k != "stun" || v.is_empty() || v.chars().any(|c| c.is_whitespace() || c.is_control()) {
            return Err("Realm 僅支援 stun 查詢參數");
        }
        stun.push(v.into_owned());
    }
    if !stun.is_empty() {
        cfg["stun_servers"] = json!(stun)
    }
    realm.set_query(None);
    realm
        .set_port(Some(port))
        .map_err(|_| "無效 Realm 連接埠")?;
    masks.push(json!({"type":"realm","settings":{"url":realm.as_str(),"stunServers":stun}}));
    let obj = out.as_object_mut().unwrap();
    obj.remove("server");
    obj.remove("server_port");
    out["realm"] = cfg;
    Ok(())
}

#[test]
fn realm_credentials() {
    let p=super::parse("hysteria2+realm+http://abc%40def@example.invalid/service?auth=test%2Bpass&stun=stun.invalid:3478&stun=stun2.invalid:3478#name").pop().unwrap();
    assert_eq!(p.port, 80);
    assert_eq!(p.password, "test+pass");
    let out = super::outbound(&p, false).unwrap();
    assert_eq!(out["realm"]["token"], "abc@def");
    assert_eq!(out["realm"]["stun_servers"][1], "stun2.invalid:3478");
    assert!(out.get("server").is_none());
    assert_eq!(p.name, "name");
    for invalid in [
        "hysteria2+realm://a@example.invalid/?auth=t",
        "hysteria2+realm://a@example.invalid/id?auth=t&auth=t",
        "hysteria2+realm://a@example.invalid/id?auth=t&mport=3000-3010",
    ] {
        assert!(super::parse(invalid).is_empty())
    }
}
