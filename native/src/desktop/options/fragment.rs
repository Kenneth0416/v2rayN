use super::*;
use serde_json::{Value, json};

pub(super) const PACKETS: [&str; 6] = ["tlshello", "1-1", "1-2", "1-3", "1-4", "1-5"];
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub(super) struct Fragment {
    pub enabled: bool,
    pub final_enabled: bool,
    pub packets: usize,
    pub lengths: String,
    pub delays: String,
    pub max_split: String,
}
impl Default for Fragment {
    fn default() -> Self {
        Self {
            enabled: false,
            final_enabled: false,
            packets: 0,
            lengths: "50-100".into(),
            delays: "10-20".into(),
            max_split: "0".into(),
        }
    }
}
fn ranges(raw: &str, min: u16, max: u16) -> bool {
    raw.len() <= 128
        && raw.split(',').all(|token| {
            let (start, end) = token.split_once('-').unwrap_or((token, token));
            match (start.parse::<u16>(), end.parse::<u16>()) {
                (Ok(a), Ok(b)) => a >= min && a <= b && b <= max,
                _ => false,
            }
        })
}
impl Fragment {
    pub fn valid(&self) -> bool {
        self.packets < PACKETS.len()
            && ranges(&self.lengths, 1, 65535)
            && ranges(&self.delays, 0, 10000)
            && self.max_split.parse::<u16>().is_ok()
    }
    fn mask(&self, reality: bool) -> Value {
        let packets = if reality && self.packets == 0 {
            "1-3"
        } else {
            PACKETS[self.packets]
        };
        let lengths = self.lengths.split(',').collect::<Vec<_>>();
        let delays = self.delays.split(',').collect::<Vec<_>>();
        json!({"type":"fragment","settings":{"packets":packets,"lengths":lengths,"delays":delays,"maxSplit":self.max_split.parse::<u16>().unwrap_or_default(),"length":lengths[0],"delay":delays[0]}})
    }
    pub fn apply(&self, cfg: &mut Value, engine: Engine) -> Result<(), &'static str> {
        if !self.enabled && !self.final_enabled {
            return Ok(());
        }
        if !self.valid() {
            return Err("無效的分片參數");
        }
        let outputs = cfg["outbounds"].as_array_mut().ok_or("缺少出站設定")?;
        match engine {
            Engine::Xray => {
                if self.enabled {
                    for output in outputs.iter_mut() {
                        let stream = &output["streamSettings"];
                        if !matches!(stream["security"].as_str(), Some("tls" | "reality"))
                            || !stream["sockopt"]["dialerProxy"].is_null()
                            || matches!(
                                stream["network"].as_str(),
                                Some("kcp" | "hysteria" | "quic")
                            )
                            || !matches!(&stream["finalmask"]["tcp"], Value::Null | Value::Array(_))
                            || stream["finalmask"]["tcp"]
                                .as_array()
                                .is_some_and(|arr| !arr.is_empty())
                        {
                            continue;
                        }
                        let mask = self.mask(stream["security"] == "reality");
                        output["streamSettings"]["finalmask"]["tcp"] = json!([mask]);
                    }
                }
                if self.final_enabled {
                    for i in (0..outputs.len()).rev() {
                        let tag = outputs[i]["tag"]
                            .as_str()
                            .unwrap_or(if i == 0 { "proxy" } else { "" })
                            .to_owned();
                        if !tag.starts_with("proxy") {
                            continue;
                        }
                        let inner = format!("fragment-{tag}");
                        if outputs.iter().any(|out| out["tag"] == inner) {
                            return Err("分片標記與既有出站衝突");
                        }
                        outputs[i]["tag"] = json!(inner);
                        outputs.insert(i,json!({"tag":tag,"protocol":"freedom","streamSettings":{"finalmask":{"tcp":[self.mask(false)]},"sockopt":{"dialerProxy":inner}}}));
                    }
                }
            }
            Engine::Sing => {
                if self.enabled {
                    for output in outputs.iter_mut() {
                        if output["tls"]["enabled"] == true
                            && !matches!(
                                output["type"].as_str(),
                                Some("hysteria2" | "tuic" | "hysteria")
                            )
                        {
                            output["tls"]["fragment"] = json!(true);
                            output["tls"]["record_fragment"] = json!(true);
                        }
                    }
                }
                if self.final_enabled {
                    if cfg["route"]["rules"].is_null() {
                        cfg["route"]["rules"] = json!([])
                    }
                    let rules = cfg["route"]["rules"]
                        .as_array_mut()
                        .ok_or("路由規則格式錯誤")?;
                    let start = rules
                        .iter()
                        .take_while(|r| {
                            matches!(r["action"].as_str(), Some("sniff" | "hijack-dns"))
                                || r["network"][0] == "icmp"
                        })
                        .count();
                    rules.insert(
                        start,
                        json!({"action":"route-options","tls_record_fragment":true}),
                    );
                }
            }
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn check_ranges() {
        for invalid in ["", "0", "100-1", "50,", "a", "-1", "1-2-3", "65536"] {
            assert!(!ranges(invalid, 1, 65535))
        }
        assert!(ranges("1,50-100,200", 1, 65535));
    }
    #[test]
    fn preserves_proxy_and_existing_masks() {
        let f = Fragment {
            enabled: true,
            final_enabled: true,
            ..Default::default()
        };
        let mut x = json!({"outbounds":[{"tag":"proxy","streamSettings":{"security":"reality"}},{"tag":"other","streamSettings":{"security":"tls","finalmask":{"tcp":[{"type":"custom"}]}}}]});
        f.apply(&mut x, Engine::Xray).unwrap();
        assert_eq!(x["outbounds"][0]["tag"], "proxy");
        assert_eq!(
            x["outbounds"][0]["streamSettings"]["sockopt"]["dialerProxy"],
            "fragment-proxy"
        );
        assert_eq!(
            x["outbounds"][1]["streamSettings"]["finalmask"]["tcp"][0]["settings"]["packets"],
            "1-3"
        );
        assert_eq!(
            x["outbounds"][2]["streamSettings"]["finalmask"]["tcp"][0]["type"],
            "custom"
        );
        let mut s = json!({"outbounds":[{"type":"trojan","tls":{"enabled":true}}],"route":{"rules":[{"action":"sniff"},{"action":"reject"}]}});
        f.apply(&mut s, Engine::Sing).unwrap();
        assert_eq!(s["outbounds"][0]["tls"]["record_fragment"], true);
        assert_eq!(s["route"]["rules"][1]["tls_record_fragment"], true);
        assert_eq!(s["route"]["rules"][2]["action"], "reject");
    }
}
