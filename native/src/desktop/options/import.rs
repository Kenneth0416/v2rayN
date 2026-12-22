//! Convert the original guiNConfig.json without running startup or network hooks.
use super::*;
use serde_json::Value;

fn field<'a>(obj: &'a Value, key: &str) -> &'a Value {
    obj.as_object()
        .and_then(|m| m.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)))
        .map_or(&Value::Null, |(_, v)| v)
}
fn choice(v: &Value, choices: &[&str]) -> usize {
    v.as_str()
        .and_then(|s| choices.iter().position(|x| x.eq_ignore_ascii_case(s)))
        .unwrap_or(0)
}
fn number(v: &Value, choices: &[u32]) -> usize {
    v.as_u64()
        .and_then(|n| choices.iter().position(|&x| u64::from(x) == n))
        .unwrap_or(0)
}
// Match only the presets offered by ServiceLib.Global. Do not persist arbitrary
// URLs (which can contain credentials) or activate a background update timer.
fn routing_sources(config: &Value) -> sources::Sources {
    let current = field(config, "RoutingBasicItem");
    let old = field(config, "ConstItem");
    let source = |key: &str| {
        field(current, key)
            .as_str()
            .or_else(|| field(old, key).as_str())
            .unwrap_or("")
    };
    let geo = match source("GeoSourceUrl") {
        "https://github.com/runetfreedom/russia-v2ray-rules-dat/releases/latest/download/{0}.dat" => {
            1
        }
        "https://github.com/FDeghy/Iran-v2ray-rules/releases/latest/download/{0}.dat" => 2,
        _ => 0,
    };
    let srs = match source("SrsSourceUrl") {
        "https://raw.githubusercontent.com/runetfreedom/russia-v2ray-rules-dat/release/sing-box/rule-set-{0}/{1}.srs" => {
            1
        }
        "https://raw.githubusercontent.com/chocolate4u/Iran-sing-box-rules/rule-set/{1}.srs" => 2,
        _ => 0,
    };
    let rules = match source("RouteRulesTemplateSourceUrl") {
        "https://raw.githubusercontent.com/runetfreedom/russia-v2ray-custom-routing-list/main/v2rayN/template.json" => {
            1
        }
        "https://raw.githubusercontent.com/FDeghy/Iran-v2ray-rules/main/v2rayN/template.json" => 2,
        _ => 0,
    };
    sources::Sources {
        geo,
        srs,
        rules,
        via: field(field(config, "CheckUpdateItem"), "UpdateViaProxy") == true,
        interval: 0,
    }
}
fn intervals(obj: &Value, key: &str, legacy: &str, fallback: &str) -> String {
    if let Some(items) = field(obj, key).as_array().filter(|a| !a.is_empty()) {
        return items
            .iter()
            .map(|v| v.as_str().unwrap_or(""))
            .collect::<Vec<_>>()
            .join(",");
    }
    field(obj, legacy).as_str().unwrap_or(fallback).to_owned()
}

impl Settings {
    pub fn import_layout(&self) -> u8 {
        self.layout
    }

    pub fn save_import(&self, path: &Path) -> Result<(), String> {
        persist(path, self).map_err(String::from)
    }

    pub fn from_v2rayn(bytes: &[u8]) -> Result<Self, String> {
        let v: Value = serde_json::from_slice(bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes))
            .map_err(|_| "guiNConfig.json 格式錯誤")?;
        let section = |name: &str| field(&v, name);
        let inbound = &section("Inbound")[0];
        if !inbound.is_object()
            && ![
                "CoreBasicItem",
                "UiItem",
                "GuiItem",
                "TunModeItem",
                "SpeedTestItem",
                "SystemProxyItem",
                "RoutingBasicItem",
                "ConstItem",
                "HysteriaItem",
                "CheckUpdateItem",
                "Mux4RayItem",
                "Fragment4RayItem",
            ]
            .iter()
            .any(|k| section(k).is_object())
            && !section("CoreTypeItem").is_array()
        {
            return Err("無法辨識 v2rayN 設定".into());
        }
        let mut s = Self::default();
        macro_rules! flags {
            ($obj:expr, $($name:literal => $dest:ident),+ $(,)?) => {
                $(if let Some(b)=field($obj,$name).as_bool(){ s.$dest=b; })+
            }
        }
        if let Some(port) = field(inbound, "LocalPort")
            .as_u64()
            .and_then(|n| u16::try_from(n).ok())
            .filter(|&p| p > 0)
        {
            s.port = port;
        }
        flags!(inbound,"UdpEnabled"=>udp,"SniffingEnabled"=>sniff,"RouteOnly"=>route_only);
        if let Some(dest) = field(inbound, "DestOverride").as_array() {
            let mask = SNIFFERS.iter().enumerate().fold(0, |bits, (index, name)| {
                if dest
                    .iter()
                    .any(|v| v.as_str().is_some_and(|s| s.eq_ignore_ascii_case(name)))
                {
                    bits | (1 << index)
                } else {
                    bits
                }
            });
            s.dest = dest_index(mask);
        }
        s.second_local = field(inbound, "SecondLocalPortEnabled") == true && s.port < u16::MAX;
        let core = section("CoreBasicItem");
        flags!(core,"EnableCacheFile4Sbox"=>cache);
        s.level = choice(field(core, "Loglevel"), &LOG_LEVEL);
        s.ua = choice(field(core, "DefUserAgent"), &AGENTS);
        s.fp = choice(field(core, "DefFingerprint"), &FP);
        s.interface = field(core, "BindInterface")
            .as_str()
            .unwrap_or_default()
            .to_owned();
        if !s.valid() {
            s.interface.clear()
        }
        s.send = field(core, "SendThrough")
            .as_str()
            .unwrap_or_default()
            .to_owned();
        if !s.valid() {
            s.send.clear()
        }
        let frag = section("Fragment4RayItem");
        let f = fragment::Fragment {
            packets: choice(field(frag, "Packets"), &fragment::PACKETS),
            lengths: intervals(frag, "Lengths", "Length", "50-100"),
            delays: intervals(frag, "Delays", "Interval", "10-20"),
            max_split: field(frag, "MaxSplit").as_str().unwrap_or("0").to_owned(),
            enabled: field(core, "EnableFragment") == true,
            final_enabled: field(core, "EnableFinalFragment") == true,
        };
        if f.valid() {
            s.fragment = f
        }
        let gui = section("GuiItem");
        flags!(gui,"DisplayRealTimeSpeed"=>speed,"KeepOlderDedupl"=>keep_older);
        s.software_rendering = field(gui, "EnableHWA") == false;
        s.cert = choice(field(gui, "RootCertProvider"), &CERT);
        let ui = section("UiItem");
        flags!(ui,"EnableAutoAdjustMainLvColWidth"=>autofit,"EnableDragDropSort"=>drag,"DoubleClick2Activate"=>activate);
        if let Some(name) = field(ui, "CurrentFontFamily").as_str() {
            fonts::choose(&mut s, name.trim());
        }
        let layout = field(ui, "MainGirdOrientation");
        s.layout = if layout == 0 || layout == "Horizontal" {
            1
        } else if layout == 2 || layout == "Tab" {
            2
        } else {
            0
        };
        let tun = section("TunModeItem");
        flags!(tun,"XrayRouteOnly"=>tun_route_only,"AutoRoute"=>auto_route,"StrictRoute"=>strict,"EnableIPv6Address"=>ipv6,"EnableLegacyProtect"=>legacy);
        // A single Rust toggle represents exactly the three RFC 1918 ranges.
        // Do not broaden a partial exclusion to include the other networks.
        if let Some(ranges) = field(tun, "RouteExcludeAddress").as_array() {
            let private = ["10.0.0.0/8", "172.16.0.0/12", "192.168.0.0/16"];
            s.exclude_private = private.iter().all(|cidr| {
                ranges
                    .iter()
                    .any(|v| v.as_str().map(str::trim) == Some(*cidr))
            }) && ranges.iter().all(|v| {
                v.as_str()
                    .is_some_and(|cidr| private.contains(&cidr.trim()))
            });
        }
        s.stack = choice(field(tun, "Stack"), &STACKS);
        s.icmp = choice(field(tun, "IcmpRouting"), &ICMP);
        s.dns_mode = choice(field(tun, "DnsMode"), &TUN_DNS);
        s.v4 = choice(field(tun, "IPv4Address"), &V4);
        s.v6 = choice(field(tun, "IPv6Address"), &V6);
        s.mtu = number(field(tun, "Mtu"), &MTUS.map(u32::from));
        let proxy = section("SystemProxyItem");
        s.imported_proxy = match field(proxy, "SysProxyType") {
            v if v == 0 || v == "ForcedClear" => Some(0),
            v if v == 1 || v == "ForcedChange" => Some(1),
            v if v == 2 || v == "Unchanged" => Some(2),
            v if v == 3 || v == "Pac" => Some(3),
            _ => None,
        };
        flags!(proxy,"NotProxyLocalAddress"=>bypass);
        s.protocol = choice(
            field(proxy, "SystemProxyAdvancedProtocol"),
            &[
                "",
                "socks={ip}:{socks_port}",
                "http={ip}:{http_port};https={ip}:{http_port};ftp={ip}:{http_port};socks={ip}:{socks_port}",
                "http=http://{ip}:{http_port};https=http://{ip}:{http_port}",
            ],
        );
        if let Some(raw) = field(proxy, "SystemProxyExceptions").as_str() {
            let mut list = Vec::new();
            for part in raw.split(';').map(str::trim).filter(|s| !s.is_empty()) {
                if part.eq_ignore_ascii_case("<local>") {
                    s.bypass = true
                } else if part.bytes().all(exception_char) {
                    list.push(part)
                }
            }
            let exceptions = list.join(";");
            if exceptions.len() <= 2048 {
                s.exceptions = exceptions
            }
        }
        let test = section("SpeedTestItem");
        if let Some(n) = field(test, "MixedConcurrencyCount")
            .as_u64()
            .filter(|n| (1..=29).contains(n))
        {
            s.workers = n as usize;
        }
        if let Some(n) = field(test, "SpeedTestTimeout")
            .as_u64()
            .filter(|n| (3..=120).contains(n))
        {
            s.timeout = n;
        }
        s.ping = choice(field(test, "SpeedPingTestUrl"), &PING);
        s.download = choice(field(test, "SpeedTestUrl"), &DOWNLOAD);
        for (key, choices, custom) in [
            ("SpeedPingTestUrl", PING.as_slice(), &mut s.custom_ping),
            ("SpeedTestUrl", DOWNLOAD.as_slice(), &mut s.custom_download),
        ] {
            if let Some(raw) = field(test, key).as_str()
                && !choices.iter().any(|v| v.eq_ignore_ascii_case(raw))
                && valid_test_url(raw)
                && !raw.contains('?')
            {
                *custom = raw.into();
            }
        }
        s.udp_target = choice(field(test, "UdpTestTarget"), &diagnostic::UDP_TARGETS);
        s.ip_api = choice(field(test, "IPAPIUrl"), &diagnostic::IP_APIS);
        s.sources = routing_sources(&v);
        let hy = section("HysteriaItem");
        s.up = number(field(hy, "UpMbps"), &RATES);
        s.down = number(field(hy, "DownMbps"), &RATES);
        // Concurrency in v2rayN only applies to nodes with MuxEnabled.
        // Do not turn on multiplexing globally from these defaults.
        s.udp443 = choice(field(section("Mux4RayItem"), "XudpProxyUDP443"), &XUDP);
        // AppManager.GetCoreType uses the first entry per protocol and Xray
        // when no explicit preference exists in guiNConfig.json.
        for (kind, _, _) in KINDS {
            s.set_core_index(kind, 1);
        }
        let mut seen = std::collections::HashSet::new();
        for row in section("CoreTypeItem").as_array().into_iter().flatten() {
            let label = |name: &str| {
                field(row, name)
                    .as_str()
                    .unwrap_or("")
                    .trim()
                    .to_ascii_lowercase()
            };
            let kind = field(row, "ConfigType")
                .as_u64()
                .and_then(|n| usize::try_from(n).ok())
                .or_else(|| {
                    let name = label("ConfigType");
                    name.parse().ok().or_else(|| match name.as_str() {
                        "custom" => Some(2),
                        "wireguard" => Some(9),
                        "masque" => Some(14),
                        _ => KINDS
                            .iter()
                            .find(|(_, _, v)| v.eq_ignore_ascii_case(&name))
                            .map(|v| v.0),
                    })
                });
            let Some(kind) = kind.filter(|n| KINDS.iter().any(|(i, _, _)| n == i)) else {
                continue;
            };
            let core = field(row, "CoreType");
            let index = match label("CoreType").as_str() {
                "2" | "xray" => 1,
                "24" | "sing_box" | "sing-box" | "singbox" => 2,
                _ if core == 2 => 1,
                _ if core == 24 => 2,
                _ => continue,
            };
            if seen.insert(kind) {
                s.set_core_index(kind, index);
            }
        }
        if !s.valid() {
            return Err("匯入的設定超出範圍".into());
        }
        Ok(s)
    }
}

impl Settings {
    pub fn check_import(&self, row: &Profile, engine: Engine) -> Result<(), &'static str> {
        self.check_policy(row, engine, &Value::Null)
    }
    pub fn check_policy(
        &self,
        row: &Profile,
        engine: Engine,
        policy: &Value,
    ) -> Result<(), &'static str> {
        let mut cfg = engine.configured(row, self.port, policy)?;
        apply_saved(self, &mut cfg, engine)?;
        engine.validate(&cfg)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn core_type_variants_and_first_match() {
        let items = json!({"CoreTypeItem":[
            {"ConfigType":"VMess","CoreType":"24"},
            {"configtype":"CUSTOM","coretype":"sing-box"},
            {"ConfigType":3,"CoreType":24},{"ConfigType":"4","CoreType":"sing_box"},
            {"ConfigType":"VLESS","CoreType":"SINGBOX"},{"ConfigType":"trojan","CoreType":24},
            {"ConfigType":"Hysteria2","CoreType":"sing_box"},
            {"ConfigType":"Wireguard","CoreType":24},
            {"ConfigType":"MASQUE","CoreType":24},{"ConfigType":14,"CoreType":2}
        ]});
        let s = Settings::from_v2rayn(items.to_string().as_bytes()).unwrap();
        for kind in [1, 2, 3, 4, 5, 6, 7, 9, 14] {
            assert!(matches!(s.preferred(kind, Engine::Xray), Engine::Sing));
        }
        assert!(matches!(s.preferred(10, Engine::Sing), Engine::Xray));
    }
    #[test]
    fn imports_speed_targets_and_excludes_private_query() {
        let s=Settings::from_v2rayn(br#"{"SpeedTestItem":{"MixedConcurrencyCount":28,"SpeedPingTestUrl":"https://example.invalid/ok","SpeedTestUrl":"https://example.invalid/file?token=test"}}"#).unwrap();
        assert_eq!(s.workers, 28);
        assert_eq!(s.target(false), "https://example.invalid/ok");
        assert_eq!(s.target(true), DOWNLOAD[0]);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("options.json");
        s.save_import(&path).unwrap();
        assert_eq!(load(&path).unwrap(), s);
    }
    #[test]
    fn converts_wpf_layout_inbound_and_core_types() {
        let mut bytes = b"\xef\xbb\xbf".to_vec();
        bytes.extend(serde_json::to_vec(&json!({
            "SystemProxyItem":{"SysProxyType":1},
            "inbound":[{"LocalPort":10808,"udpEnabled":true,"sniffingEnabled":true,"DestOverride":["tls","http"],"RouteOnly":false}],
            "UiItem":{"MainGirdOrientation":0,"EnableDragDropSort":true},
            "CoreBasicItem":{"defFingerprint":"Firefox","EnableFragment":true},
            "Fragment4RayItem":{"Lengths":["10-30","50"],"Delays":["1-2"]},
            "CoreTypeItem":[{"ConfigType":5,"CoreType":24},{"ConfigType":"Trojan","CoreType":"Xray"}],
            "TunModeItem":{"Stack":"mixed","Mtu":1500,"StrictRoute":false},
            "SpeedTestItem":{"SpeedTestTimeout":40,"MixedConcurrencyCount":7}
        })).unwrap());
        let s = Settings::from_v2rayn(&bytes).unwrap();
        assert_eq!(s.imported_proxy, Some(1));
        assert_eq!(s.import_layout(), 1);
        assert_eq!(s.port, 10808);
        assert!(s.drag && !s.strict && s.fragment.enabled);
        assert_eq!(s.fragment.lengths, "10-30,50");
        assert_eq!(FP[s.fp], "firefox");
        assert_eq!(MTUS[s.mtu], 1500);
        assert_eq!(STACKS[s.stack], "mixed");
        assert_eq!((s.timeout, s.workers), (40, 7));
        assert!(matches!(s.preferred(5, Engine::Xray), Engine::Sing));
        assert!(matches!(s.preferred(6, Engine::Sing), Engine::Xray));
        let mut cfg = json!({"inbounds":[{"protocol":"mixed","settings":{}}],"outbounds":[]});
        apply_saved(&s, &mut cfg, Engine::Xray).unwrap();
        let mixed = &cfg["inbounds"][0];
        assert_eq!(mixed["settings"]["udp"], true);
        assert_eq!(mixed["sniffing"]["destOverride"], json!(["http", "tls"]));
        assert_eq!(mixed["sniffing"]["routeOnly"], false);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("options.json");
        s.save_import(&path).unwrap();
        assert_eq!(load(&path).unwrap(), s);
    }

    #[test]
    fn imports_only_known_sources_with_per_key_legacy_fallback() {
        let s=Settings::from_v2rayn(br#"{
          "ConstItem":{
            "GeoSourceUrl":"https://github.com/FDeghy/Iran-v2ray-rules/releases/latest/download/{0}.dat",
            "SrsSourceUrl":"https://raw.githubusercontent.com/chocolate4u/Iran-sing-box-rules/rule-set/{1}.srs"
          },
          "RoutingBasicItem":{
            "GeoSourceUrl":"https://github.com/runetfreedom/russia-v2ray-rules-dat/releases/latest/download/{0}.dat",
            "RouteRulesTemplateSourceUrl":"https://raw.githubusercontent.com/FDeghy/Iran-v2ray-rules/main/v2rayN/template.json",
            "AutoUpdateInterval":1
          },
          "CheckUpdateItem":{"UpdateViaProxy":true}
        }"#).unwrap();
        assert_eq!((s.sources.geo, s.sources.srs, s.sources.rules), (1, 2, 2));
        assert!(s.sources.via);
        assert_eq!(s.sources.interval, 0);
        let s=Settings::from_v2rayn(br#"{"RoutingBasicItem":{"GeoSourceUrl":"https://github.com/FDeghy/Iran-v2ray-rules/releases/latest/download/{0}.dat?token=secret"}}"#).unwrap();
        assert_eq!(s.sources.geo, 0);
        assert!(!serde_json::to_string(&s).unwrap().contains("secret"));
    }

    #[test]
    fn imports_legacy_bridge_and_exact_private_exclusions() {
        let mut input = json!({"TunModeItem":{"EnableLegacyProtect":true,"RouteExcludeAddress":["192.168.0.0/16","10.0.0.0/8","172.16.0.0/12"]}});
        let convert = |v: &Value| Settings::from_v2rayn(&serde_json::to_vec(v).unwrap()).unwrap();
        let s = convert(&input);
        assert!(s.legacy && s.exclude_private);
        input["TunModeItem"]["RouteExcludeAddress"] = json!(["10.0.0.0/8"]);
        assert!(!convert(&input).exclude_private);
    }

    #[test]
    fn ignores_credentials_unsafe_values_and_activation() {
        for raw in ["{}", "null", "[]", "invalid"] {
            assert!(Settings::from_v2rayn(raw.as_bytes()).is_err());
        }
        let s=Settings::from_v2rayn(br#"{
            "Inbound":[{"LocalPort":65536,"AllowLANConn":true,"Pass":"private"}],
            "CoreBasicItem":{"BindInterface":"bad\nname","SendThrough":"0.0.0.0","LogEnabled":true},
            "WebDavItem":{"Password":"private"},
            "GuiItem":{"AutoRun":true,"EnableStatistics":true},
            "Mux4RayItem":{"Concurrency":8},
            "SystemProxyItem":{"SystemProxyExceptions":"localhost; <local>;bad\ntoken;*.example.org"}
        }"#).unwrap();
        assert_eq!(s.port, Settings::default().port);
        assert!(!s.stats && !s.logs && s.bypass);
        assert_eq!(s.mux, 0);
        assert!(s.interface.is_empty() && s.send.is_empty());
        assert_eq!(s.exceptions, "localhost;*.example.org");
        assert!(!serde_json::to_string(&s).unwrap().contains("\"private\""));
    }
}
