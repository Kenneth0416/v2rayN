use super::Panel;
use crate::{Engine, Profile};
use gpui::{Context, KeyDownEvent, div, prelude::*, px, rgb, rgba};
use serde_json::{Value, json};

const KINDS: [(i64, &str); 12] = [
    (5, "VLESS"),
    (1, "VMess"),
    (6, "Trojan"),
    (3, "Shadowsocks"),
    (4, "SOCKS5"),
    (10, "HTTP"),
    (7, "Hysteria2"),
    (8, "TUIC"),
    (9, "WireGuard"),
    (11, "AnyTLS"),
    (12, "NaïveProxy"),
    (14, "MASQUE"),
];
pub(super) const ADD: [(&str, i64); 12] = [
    ("VMess", 1),
    ("VLESS", 5),
    ("Shadowsocks", 3),
    ("Trojan", 6),
    ("Hysteria2", 7),
    ("WireGuard", 9),
    ("MASQUE", 14),
    ("SOCKS", 4),
    ("HTTP", 10),
    ("TUIC", 8),
    ("AnyTLS", 11),
    ("NaïveProxy", 12),
];
pub(super) fn direct(id: &str) -> Option<Editor> {
    let (_, kind) = ADD.iter().find(|(key, _)| *key == id)?;
    let mut editor = Editor::new(None);
    editor.kind(*kind);
    Some(editor)
}
#[test]
fn direct_protocols() {
    assert_eq!(ADD.len(), KINDS.len());
    for (key, kind) in ADD {
        assert_eq!(direct(key).unwrap().node.kind, kind);
        assert!(KINDS.iter().any(|(n, _)| *n == kind));
    }
    assert!(direct("edit").is_none());
}
const BLUE: u32 = 0x1464ea;
#[derive(Copy, Clone, PartialEq, Eq)]
enum Field {
    Name,
    Address,
    Port,
    Secret,
    User,
    Sni,
    Fp,
    Alpn,
    Public,
    Short,
    Obfs,
    Congestion,
    GrpcAuthority,
    GrpcService,
    Mode,
    Seed,
    Mtu,
    Header,
    WsHost,
    Path,
    WgPublic,
    Psk,
    Addresses,
    Reserved,
    Dns,
    Ports,
    Hop,
    Up,
    Down,
    GeckoMin,
    GeckoMax,
    Realm,
    Spider,
    Pqv,
    MasquePath,
    MasqueHeaders,
    WarpPrivate,
    WarpPublic,
    WarpAddress,
    Concurrency,
    XhttpExtra,
    DriveService,
    DriveFolder,
    DriveSecrets,
    Endpoint,
    Bucket,
    Region,
    DriveExtra,
    Finalmask,
    Encryption,
    HttpHeaders,
    AlterId,
    Ech,
    Verify,
    Pin,
    Cert,
}
use Field::*;
mod choices;
mod tunnel;
use choices::Choice;

pub struct Editor {
    original: bool,
    node: Profile,
    port: String,
    focus: Field,
    selected: bool,
    cursor: usize,
    warning: Option<&'static str>,
    blocked: bool,
    show_secret: bool,
    fetch: Option<uuid::Uuid>,
    choice: Option<(Choice, usize)>,
}
impl Editor {
    pub(super) fn protocol_id(&self) -> i64 {
        self.node.kind
    }
    pub fn new(p: Option<&Profile>) -> Self {
        let mut node = p.cloned().unwrap_or_else(|| Profile {
            manual: true,
            group: 0,
            group_name: String::new(),
            name: String::new(),
            kind: 5,
            host: String::new(),
            port: 443,
            user: String::new(),
            password: String::new(),
            network: "tcp".into(),
            security: "tls".into(),
            sni: String::new(),
            advanced: false,
            extra: json!({}),
        });
        let blocked = (!node.extra.is_null() && !node.extra.is_object())
            || node.advanced
            || !KINDS.iter().any(|k| k.0 == node.kind)
            || !matches!(
                node.network.as_str(),
                "" | "tcp" | "raw" | "ws" | "httpupgrade" | "grpc" | "xhttp" | "kcp" | "xdrive"
            )
            || !matches!(node.security.as_str(), "" | "none" | "tls" | "reality");
        if node.extra.is_null() {
            node.extra = json!({})
        }
        if matches!(node.network.as_str(), "" | "raw") {
            node.network = "tcp".into()
        }
        if node.security.is_empty() {
            node.security = "none".into()
        }
        let mut editor = Self {
            original: p.is_some(),
            port: node.port.to_string(),
            focus: Name,
            selected: true,
            cursor: node.name.len(),
            node,
            warning: None,
            blocked,
            show_secret: false,
            fetch: None,
            choice: None,
        };
        if !editor.blocked
            && let Some(cert) = editor.node.extra["cert"].as_str()
        {
            editor.node.extra["cert"] = json!(cert.lines().collect::<Vec<_>>().join("\\n"));
        }
        editor.defaults();
        editor
    }
    fn defaults(&mut self) {
        let n = &mut self.node;
        if self.blocked {
            return;
        }
        if n.kind == 9
            && n.extra["mtu"]
                .as_str()
                .is_none_or(|v| matches!(v, "" | "0"))
        {
            n.extra["mtu"] = json!("1280");
        }
        if n.kind == 3 && n.extra["method"].as_str().unwrap_or_default().is_empty() {
            n.extra["method"] = json!("aes-256-gcm")
        }
        if n.kind == 1 && n.extra["method"].as_str().unwrap_or_default().is_empty() {
            n.extra["method"] = json!("auto")
        }
    }
    fn kind(&mut self, k: i64) {
        if self.node.kind == k || self.blocked {
            return;
        }
        self.fetch = None;
        self.node.kind = k;
        self.node.security = if matches!(k, 1 | 5 | 6 | 7 | 8 | 11 | 12 | 14) {
            "tls"
        } else {
            "none"
        }
        .into();
        self.node.network = "tcp".into();
        self.node.sni.clear();
        self.node.user.clear();
        self.node.password.clear();
        self.node.extra = json!({});
        self.defaults();
        self.focus_on(Address)
    }
    fn drive_provider(&self) -> &str {
        let n = &self.node.extra;
        if n["driveService"] == "google-drive" {
            return "Google Drive";
        }
        if n["driveService"] == "local" {
            return "";
        }
        if let Some(label) = n["provider"].as_str().filter(|v| !v.is_empty()) {
            return match label {
                "AWS S3" => "AWS S3 (Global)",
                "Yandex S3" => "Yandex Cloud S3",
                other => other,
            };
        }
        let endpoint = n["endpoint"]
            .as_str()
            .unwrap_or_default()
            .to_ascii_lowercase();
        for (host, label) in [
            ("r2.cloudflarestorage.com", "Cloudflare R2"),
            ("amazonaws.com", "AWS S3 (Global)"),
            ("yandexcloud.net", "Yandex Cloud S3"),
            ("arvanstorage.ir", "ArvanCloud S3"),
        ] {
            if endpoint.contains(host) {
                return label;
            }
        }
        if n["pathStyle"] == "1" && n["region"] == "auto" {
            "Cloudflare R2"
        } else {
            "Custom S3"
        }
    }
    fn drive_preset(&mut self, label: &str) {
        let n = &mut self.node;
        let (service, region, path) = match label {
            "Google Drive" => ("google-drive", "", false),
            "Cloudflare R2" => ("s3", "auto", true),
            "AWS S3 (Global)" => ("s3", "ap-northeast-1", false),
            "Yandex Cloud S3" => ("s3", "ru-central1", true),
            "ArvanCloud S3" => ("s3", "ir-tbz-sh1", true),
            "本機" => ("local", "", false),
            _ => ("s3", "", false),
        };
        n.extra["driveService"] = json!(service);
        n.extra["provider"] = json!(label);
        if n.extra["region"].as_str().is_none_or(str::is_empty) && !region.is_empty() {
            n.extra["region"] = json!(region);
        }
        if service == "s3" && label != "Custom S3" {
            n.extra["pathStyle"] = json!(if path { "1" } else { "0" });
        }
        if service == "google-drive" {
            if self.port.trim().parse::<i32>().unwrap_or(0) <= 0 {
                self.port = "443".into();
            }
            n.security = "tls".into();
            for key in ["pbk", "sid", "pqv", "spx"] {
                n.extra[key] = Value::Null
            }
            if n.sni.is_empty() {
                n.sni = "www.google.com".into()
            }
            if n.host.is_empty() {
                n.host = "www.google.com".into()
            }
            if n.extra["alpn"].as_str().unwrap_or_default().is_empty() {
                n.extra["alpn"] = json!("h2")
            }
        }
        self.focus_on(DriveFolder)
    }
    fn fields(&self) -> Vec<(Field, &'static str, &'static str)> {
        let n = &self.node;
        let mut list = vec![
            (Name, "節點名稱", "留空時使用伺服器名稱"),
            (Address, "伺服器位址", "網域或 IP"),
            (Port, "連接埠", "1 – 65535"),
        ];
        if matches!(n.kind, 4 | 10 | 12 | 14) {
            list.push((User, "帳號", "免驗證可留空"))
        }
        if n.kind == 10 {
            list.push((
                HttpHeaders,
                "HTTP 自訂標頭",
                "JSON 物件，值為字串或字串陣列",
            ))
        }
        if n.kind == 1 {
            list.push((AlterId, "Alter ID", "0 – 65535"))
        }
        if n.kind == 12 {
            list.push((Concurrency, "Naive 並行連線數", "0 表示預設值"));
            if n.extra["quic"] == "1" {
                list.push((Congestion, "QUIC 擁塞控制", "bbr、bbr2、cubic、reno"))
            }
        }
        if n.kind == 8 {
            list.extend([
                (User, "TUIC UUID", "請貼上 UUID"),
                (Congestion, "擁塞控制", "bbr、cubic 或 new_reno"),
            ])
        }
        if n.kind == 7 {
            list.extend([
                (Secret, "密碼", "請輸入密碼"),
                (Obfs, "Salamander / Gecko 混淆密碼", "選填"),
                (GeckoMin, "Gecko 最小封包", "啟用 Gecko 時填寫"),
                (GeckoMax, "Gecko 最大封包", "啟用 Gecko 時填寫"),
                (Realm, "Realm URL", "realm://權杖@主機/名稱?stun=…"),
                (Ports, "跳埠範圍", "例如 2000-2020,3030"),
                (Hop, "跳埠間隔（秒）", "例如 30 或 8-12"),
                (Up, "上行（Mbps）", "預設自動"),
                (Down, "下行（Mbps）", "預設自動"),
            ])
        }
        if n.kind == 14 {
            list.extend([
                (MasquePath, "MASQUE 路徑", "例如 /test"),
                (MasqueHeaders, "MASQUE 標頭", "JSON 或貼上多行 HTTP 標頭"),
                (WarpPrivate, "WARP 私鑰", "PKCS#8 或 SEC1，Base64"),
                (WarpPublic, "WARP 公鑰", "Base64"),
                (WarpAddress, "WARP 位址", "CIDR，以逗號分隔"),
            ])
        }
        if n.kind == 9 {
            list.extend([
                (Secret, "私鑰", "32 位元組 Base64"),
                (WgPublic, "對端公鑰", "32 位元組 Base64"),
                (Psk, "預共享金鑰", "選填"),
                (Reserved, "保留位", "例如 1,2,3"),
                (
                    Addresses,
                    "介面位址",
                    "預設 172.16.0.2/32，多筆 CIDR 以逗號分隔",
                ),
                (Mtu, "WireGuard MTU", "1280"),
                (
                    Dns,
                    "WireGuard DNS · Xray",
                    "IP，以逗號分隔；sing-box 請留空",
                ),
            ])
        }
        if !matches!(n.kind, 7 | 9) {
            list.push(if matches!(n.kind, 1 | 5) {
                (Secret, "UUID", "請貼上 UUID")
            } else {
                (Secret, "密碼", "請輸入密碼")
            });
        }
        if n.security != "none" {
            list.extend([
                (Sni, "SNI", "伺服器名稱"),
                (Alpn, "ALPN", "例如 h2,http/1.1"),
            ]);
            if !matches!(n.kind, 7 | 8 | 12 | 14) {
                list.push((Fp, "指紋", "例如 chrome"))
            }
            if n.security == "tls" && matches!(n.kind, 1 | 5 | 6 | 7) {
                list.extend([
                    (Ech, "ECH 設定 · Xray", "ECHConfigList 或 HTTPS DNS"),
                    (Verify, "驗證憑證名稱", "選填，預設使用 SNI"),
                    (Pin, "SHA-256 指紋", "十六進位，填寫 PEM 時以 PEM 為準"),
                    (Cert, "PEM 憑證或憑證鏈", "貼上 PEM，會取代系統信任根"),
                ])
            }
            if n.security == "reality" {
                list.extend([
                    (Public, "Reality 公鑰", "Base64URL"),
                    (Short, "Short ID", "最多 16 個十六進位字元"),
                    (Spider, "SpiderX", "選填，僅 Xray"),
                    (Pqv, "ML-DSA-65 驗證金鑰", "選填，僅 Xray"),
                ])
            }
        }
        if n.kind == 5 {
            list.push((
                Encryption,
                "VLESS Encryption",
                "none 或伺服器提供的 encryption",
            ))
        }
        if matches!(n.kind, 1 | 5 | 6) {
            list.push((Finalmask, "Finalmask · Xray", "自訂 JSON 會取代預設遮罩"));
            match n.network.as_str() {
                "grpc" => list.extend([
                    (GrpcAuthority, "gRPC Authority", "選填，僅 Xray"),
                    (GrpcService, "gRPC Service Name", "選填"),
                    (Mode, "gRPC 模式", "gun 或 multi"),
                ]),
                "xdrive" => {
                    list.extend([
                        (DriveService, "Xdrive 服務", "s3、google-drive 或 local"),
                        (DriveFolder, "遠端資料夾", "路徑或資料夾 ID"),
                        (DriveSecrets, "Xdrive Secrets", "以逗號分隔"),
                        (DriveExtra, "Xdrive 進階 JSON", "例如 {\"concurrency\":4}"),
                    ]);
                    if n.extra["driveService"] == "s3" {
                        list.extend([
                            (Endpoint, "S3 Endpoint", "https://…"),
                            (Bucket, "S3 Bucket", "儲存桶名稱"),
                            (Region, "S3 Region", "例如 us-east-1"),
                        ])
                    }
                }
                "kcp" => list.extend([
                    (Header, "KCP 標頭", "none、srtp、utp、dtls 等"),
                    (Seed, "KCP Seed", "選填"),
                    (Mtu, "KCP MTU", "576 – 1460"),
                ]),
                "xhttp" => list.extend([
                    (
                        Mode,
                        "XHTTP 模式",
                        "auto、packet-up、stream-up 或 stream-one",
                    ),
                    (WsHost, "XHTTP Host", "選填"),
                    (Path, "XHTTP 路徑", "/"),
                    (
                        XhttpExtra,
                        "XHTTP 進階 JSON",
                        "例如 {\"xPaddingBytes\":\"100-300\"}",
                    ),
                ]),
                "httpupgrade" => list.extend([
                    (WsHost, "HTTPUpgrade Host", "選填"),
                    (Path, "HTTPUpgrade 路徑", "/"),
                ]),
                "tcp" => {
                    list.push((Header, "TCP 標頭", "none 或 http"));
                    if n.extra["headerType"] == "http" {
                        list.extend([
                            (WsHost, "HTTP Host", "以逗號分隔多個 Host"),
                            (Path, "HTTP 路徑", "例如 /a,/b"),
                        ])
                    }
                }
                _ => {}
            }
        }
        if n.network == "ws" {
            list.extend([
                (WsHost, "WebSocket Host", "選填"),
                (Path, "WebSocket 路徑", "/"),
            ])
        }
        list
    }
    fn value(&self, f: Field) -> &str {
        let n = &self.node;
        match f {
            Name => &n.name,
            Address => &n.host,
            Port => &self.port,
            User => &n.user,
            Secret => &n.password,
            Sni => &n.sni,
            _ => n.extra[f.key()].as_str().unwrap_or_default(),
        }
    }
    fn focus_on(&mut self, f: Field) {
        self.choice = None;
        self.focus = f;
        self.cursor = self.value(f).len();
        self.selected = true;
        self.warning = None;
    }
    fn edit(&mut self, k: &str, input: &str) {
        self.fetch = None;
        let mut text = self.value(self.focus).to_owned();
        let mut i = self.cursor;
        let prev = text[..i].char_indices().next_back().map_or(0, |p| p.0);
        let next = text[i..].chars().next().map_or(i, |c| i + c.len_utf8());
        match k {
            "home" => i = 0,
            "end" => i = text.len(),
            "left" => i = if self.selected { 0 } else { prev },
            "right" => i = if self.selected { text.len() } else { next },
            "delete" | "backspace" if self.selected => {
                text.clear();
                i = 0
            }
            "backspace" => {
                text.replace_range(prev..i, "");
                i = prev
            }
            "delete" => text.replace_range(i..next, ""),
            _ => {
                if input.is_empty() {
                    return;
                }
                if input.chars().any(char::is_control)
                    || input.len() + if self.selected { 0 } else { text.len() }
                        > if self.focus == Cert { 131072 } else { 4096 }
                {
                    self.warning = Some("請輸入單行內容，最多 4096 位元組，憑證限 128 KiB");
                    return;
                }
                if self.selected {
                    text.clear();
                    i = 0
                }
                text.insert_str(i, input);
                i += input.len();
            }
        }
        self.warning = None;
        self.cursor = i;
        self.selected = false;
        match self.focus {
            Name => self.node.name = text,
            Address => self.node.host = text,
            Port => self.port = text,
            Secret => self.node.password = text,
            User => self.node.user = text,
            Sni => self.node.sni = text,
            f => self.node.extra[f.key()] = Value::String(text),
        }
    }
    fn profile(&self) -> Result<Profile, &'static str> {
        if self.blocked {
            return Err("此節點含進階設定，暫不支援編輯");
        }
        if self.node.extra["reviewTls"] == true {
            return Err("請先確認 TLS 驗證方式，再儲存節點");
        }
        let mut n = self.node.clone();
        tunnel::normalize(&mut n)?;
        if matches!(n.kind, 1 | 5 | 6) {
            for key in [
                "host",
                "path",
                "mode",
                "headerType",
                "seed",
                "mtu",
                "serviceName",
                "authority",
                "driveService",
                "endpoint",
                "region",
                "bucket",
            ] {
                if let Some(value) = n.extra[key].as_str() {
                    n.extra[key] = json!(value.trim())
                }
            }
            if n.network == "kcp" && n.extra["mtu"] == "0" {
                n.extra["mtu"] = Value::Null;
            }
            if n.network == "tcp" && n.extra["headerType"] == "none" {
                n.extra["host"] = Value::Null;
                n.extra["path"] = Value::Null;
            }
        }
        n.host = n.host.trim().to_owned();
        if n.host.starts_with('[') && n.host.ends_with(']') {
            n.host = n.host[1..n.host.len() - 1].to_owned()
        }
        if n.host.is_empty()
            || n.host.contains(['/', '@', '?', '#'])
            || n.host.chars().any(|c| c.is_whitespace() || c.is_control())
            || (n.host.contains(':') && n.host.parse::<std::net::Ipv6Addr>().is_err())
        {
            return Err("請填入伺服器網域或 IP，連接埠請分開填寫");
        }
        n.port = self
            .port
            .trim()
            .parse::<u16>()
            .ok()
            .filter(|p| *p > 0)
            .ok_or("連接埠範圍為 1 到 65535")?
            .into();
        if n.name.trim().is_empty() {
            n.name.clone_from(&n.host)
        }
        if n.kind == 4
            || (n.kind == 10
                && n.extra["engine"].as_str().is_none_or(str::is_empty)
                && n.extra["httpHeaders"]
                    .as_str()
                    .unwrap_or_default()
                    .is_empty())
        {
            n.extra = Value::Null
        } else {
            if !matches!(n.kind, 10 | 14) && n.password.is_empty() {
                return Err("請填寫 UUID 或密碼");
            }
            let mut extra = json!({});
            for key in [
                "host",
                "path",
                "fp",
                "alpn",
                "pbk",
                "sid",
                "method",
                "flow",
                "obfs-password",
                "realm",
                "congestion_control",
                "authority",
                "serviceName",
                "mode",
                "headerType",
                "seed",
                "mtu",
                "engine",
                "mux",
                "uot",
                "quic",
                "insecure-concurrency",
                "provider",
                "pathStyle",
                "extra",
                "driveService",
                "driveFolder",
                "driveSecrets",
                "endpoint",
                "bucket",
                "region",
                "driveExtra",
                "fm",
                "aid",
                "httpHeaders",
                "ech",
                "verify",
                "pin",
                "cert",
                "encryption",
                "masquePath",
                "masqueHeaders",
                "warpPrivateKey",
                "warpPublicKey",
                "warpAddress",
                "publickey",
                "presharedkey",
                "address",
                "reserved",
                "dns",
                "mport",
                "hop",
                "up",
                "down",
                "minPacketSize",
                "maxPacketSize",
                "spx",
                "pqv",
            ] {
                if let Some(v) = n.extra[key].as_str().filter(|v| !v.is_empty()) {
                    extra[key] = json!(v)
                }
            }
            if n.kind == 7
                && (extra["minPacketSize"].is_string() || extra["maxPacketSize"].is_string())
            {
                extra["obfs"] = json!("gecko");
            } else if n.kind == 7 && extra["obfs-password"].is_string() {
                extra["obfs"] = json!("salamander");
            }
            n.extra = extra;
        }
        if n.extra["engine"] == "sing-box" && crate::protocols::xray_only(&n) {
            return Err("此設定需要 Xray，請調整節點核心");
        }
        for e in [Engine::Sing, Engine::Xray] {
            if (crate::protocols::xray_only(&n) && matches!(e, Engine::Sing))
                || (matches!(n.kind, 8 | 11 | 12) && matches!(e, Engine::Xray))
            {
                continue;
            }
            e.configured(&n, 17808, &Value::Null)?;
        }
        Ok(n)
    }
}
impl Field {
    fn key(self) -> &'static str {
        match self {
            Fp => "fp",
            Alpn => "alpn",
            Public => "pbk",
            Short => "sid",
            Obfs => "obfs-password",
            Congestion => "congestion_control",
            GrpcAuthority => "authority",
            GrpcService => "serviceName",
            Mode => "mode",
            Seed => "seed",
            Mtu => "mtu",
            Header => "headerType",
            WsHost => "host",
            Path => "path",
            WgPublic => "publickey",
            Psk => "presharedkey",
            Addresses => "address",
            Reserved => "reserved",
            Dns => "dns",
            Ports => "mport",
            Hop => "hop",
            Up => "up",
            Down => "down",
            GeckoMin => "minPacketSize",
            GeckoMax => "maxPacketSize",
            Realm => "realm",
            Spider => "spx",
            Pqv => "pqv",
            MasquePath => "masquePath",
            MasqueHeaders => "masqueHeaders",
            WarpPrivate => "warpPrivateKey",
            WarpPublic => "warpPublicKey",
            WarpAddress => "warpAddress",
            Concurrency => "insecure-concurrency",
            XhttpExtra => "extra",
            DriveService => "driveService",
            DriveFolder => "driveFolder",
            DriveSecrets => "driveSecrets",
            Endpoint => "endpoint",
            Bucket => "bucket",
            Region => "region",
            DriveExtra => "driveExtra",
            Finalmask => "fm",
            Encryption => "encryption",
            HttpHeaders => "httpHeaders",
            AlterId => "aid",
            Ech => "ech",
            Verify => "verify",
            Pin => "pin",
            Cert => "cert",
            _ => unreachable!(),
        }
    }
}
fn fetch(panel: &mut Panel, chain: bool, cx: &mut Context<Panel>) {
    let Some(ed) = panel.editor.as_mut() else {
        return;
    };
    if ed.fetch.is_some() {
        return;
    }
    let host = ed.node.host.trim().trim_matches(['[', ']']).to_owned();
    let sni = ed.node.sni.trim().to_owned();
    let Some(port) = ed
        .port
        .trim()
        .parse::<u16>()
        .ok()
        .filter(|p| *p != 0 && !host.is_empty())
    else {
        ed.warning = Some("請先填入伺服器及連接埠");
        cx.notify();
        return;
    };
    let id = uuid::Uuid::new_v4();
    ed.fetch = Some(id);
    ed.warning = Some("正在驗證伺服器憑證…");
    cx.notify();
    cx.spawn(async move |this, cx| {
        let result = cx
            .background_executor()
            .spawn(async move { crate::protocols::certificates::fetch(&host, port, &sni, chain) })
            .await;
        let _ = this.update(cx, move |s, cx| {
            let Some(ed) = s.editor.as_mut().filter(|e| e.fetch == Some(id)) else {
                return;
            };
            ed.fetch = None;
            match result {
                Ok((cert, pin)) => {
                    ed.node.extra["cert"] = json!(cert);
                    ed.node.extra["pin"] = json!(pin);
                    ed.focus_on(Cert);
                    ed.warning = Some("已載入憑證，儲存將以 PEM 取代系統信任根。")
                }
                Err(e) => ed.warning = Some(e),
            }
            cx.notify();
        });
    })
    .detach();
}
fn save(panel: &mut Panel) {
    let Some(ed) = panel.editor.as_mut() else {
        return;
    };
    match ed.profile() {
        Ok(node) => panel.finish_edit(node),
        Err(err) => ed.warning = Some(err),
    }
}
pub fn key(panel: &mut Panel, ev: &KeyDownEvent, cx: &mut Context<Panel>) {
    let Some(ed) = panel.editor.as_mut() else {
        return;
    };
    let key = &ev.keystroke;
    if ed.choice_key(key.key.as_str(), key.modifiers.alt) {
        cx.notify();
        return;
    }
    let ctrl = key.modifiers.control || key.modifiers.platform;
    match key.key.as_str() {
        "escape" => panel.editor = None,
        "enter" => save(panel),
        "tab" => {
            let fs = ed.fields();
            let len = fs.len();
            let i = fs.iter().position(|x| x.0 == ed.focus).unwrap_or_default();
            ed.focus_on(fs[(i + if key.modifiers.shift { len - 1 } else { 1 }) % len].0)
        }
        "a" if ctrl => ed.selected = true,
        "v" if ctrl => {
            if let Some(text) = cx.read_from_clipboard().and_then(|i| i.text()) {
                let text = if matches!(
                    ed.focus,
                    XhttpExtra | DriveExtra | Finalmask | MasqueHeaders | HttpHeaders
                ) && text.trim_start().starts_with('{')
                {
                    serde_json::from_str::<Value>(&text)
                        .map(|v| v.to_string())
                        .unwrap_or(text)
                } else if ed.focus == Cert {
                    text.lines().collect::<Vec<_>>().join("\\n")
                } else if matches!(ed.focus, MasqueHeaders | HttpHeaders)
                    && text.contains(['\n', '\r'])
                {
                    match crate::protocols::header_json(&text) {
                        Ok(value) => value,
                        Err(e) => {
                            ed.warning = Some(e);
                            cx.notify();
                            return;
                        }
                    }
                } else {
                    text
                };
                ed.edit("", text.trim_end_matches(['\n', '\r']))
            }
        }
        _ if ctrl || key.modifiers.alt => return,
        "space" => ed.edit("", " "),
        keyname => ed.edit(
            keyname,
            key.key_char
                .as_deref()
                .unwrap_or(if keyname.chars().count() == 1 {
                    keyname
                } else {
                    ""
                }),
        ),
    }
    cx.notify()
}
fn chip(label: &'static str, active: bool) -> gpui::Stateful<gpui::Div> {
    div()
        .id(label)
        .cursor_pointer()
        .rounded_md()
        .px_3()
        .py_1()
        .text_sm()
        .bg(rgb(if active { BLUE } else { 0xeff3f9 }))
        .text_color(rgb(if active { 0xffffff } else { 0x354760 }))
        .hover(|s| s.opacity(0.8))
        .child(label)
}
fn field(
    ed: &Editor,
    (f, label, hint): (Field, &'static str, &'static str),
    cx: &mut Context<Panel>,
) -> impl IntoElement + 'static {
    let active = ed.focus == f;
    let val = ed.value(f);
    let masked = matches!(
        f,
        Secret
            | Obfs
            | Realm
            | Psk
            | HttpHeaders
            | MasqueHeaders
            | WarpPrivate
            | DriveSecrets
            | XhttpExtra
            | Finalmask
    ) && !ed.show_secret;
    let mut display = if masked {
        "•".repeat(val.chars().count())
    } else {
        val.to_owned()
    };
    if active && !ed.selected {
        let i = if masked {
            val[..ed.cursor].chars().count()
        } else {
            ed.cursor
        };
        display.insert(i, '│');
    }
    if val.is_empty() {
        display = hint.to_owned()
    }
    div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .flex()
                .items_center()
                .gap_1()
                .text_xs()
                .text_color(rgb(0x536580))
                .child(label)
                .when(!Choice::Input(f).values(ed).is_empty(), |v| {
                    v.child(choices::trigger(ed, Choice::Input(f), "", cx))
                }),
        )
        .child(
            div()
                .id(label)
                .cursor_text()
                .rounded_md()
                .px_2()
                .h(px(33.))
                .flex()
                .items_center()
                .border_1()
                .border_color(rgb(if active { BLUE } else { 0xdce3ed }))
                .bg(rgb(if active && ed.selected {
                    0xe4efff
                } else {
                    0xf8fafc
                }))
                .text_color(rgb(if val.is_empty() { 0x8595ae } else { 0x152941 }))
                .child(div().flex_1().truncate().child(display))
                .on_click(cx.listener(move |s, _, _, cx| {
                    if let Some(ed) = s.editor.as_mut() {
                        ed.focus_on(f);
                        cx.notify()
                    }
                })),
        )
}
pub fn render(panel: &Panel, cx: &mut Context<Panel>) -> impl IntoElement + 'static {
    let ed = panel.editor.as_ref().expect("rendered with editor open");
    let n = &ed.node;
    let mut types = div().flex().items_center().gap_2().flex_wrap();
    for (kind, label) in KINDS {
        types = types.child(chip(label, n.kind == kind).on_click(cx.listener(
            move |s, _, _, cx| {
                if let Some(ed) = s.editor.as_mut() {
                    ed.kind(kind);
                    cx.notify()
                }
            },
        )))
    }
    let mut options = div().flex().items_center().gap_2().flex_wrap();
    if !Choice::Core.values(ed).is_empty() {
        options = options.child(choices::trigger(ed, Choice::Core, "核心", cx));
    }
    if matches!(n.kind, 1 | 5 | 6) {
        options = options.child(choices::trigger(ed, Choice::Network, "傳輸", cx));
        if n.network == "xdrive" {
            options = options.child(choices::trigger(ed, Choice::Provider, "供應商", cx));
            if n.extra["driveService"] == "s3" {
                options = options.child(chip("Path Style", n.extra["pathStyle"] == "1").on_click(
                    cx.listener(move |s, _, _, cx| {
                        if let Some(ed) = s.editor.as_mut() {
                            ed.node.extra["pathStyle"] = if ed.node.extra["pathStyle"] == "1" {
                                json!("0")
                            } else {
                                json!("1")
                            };
                            cx.notify()
                        }
                    }),
                ))
            }
        }
        options = options.child(div().w(px(5.)));
        options = options.child(choices::trigger(ed, Choice::Security, "安全", cx));
        if n.security == "tls" {
            for (label, chain) in [("取得憑證", false), ("取得憑證鏈", true)] {
                options = options.child(
                    chip(label, false)
                        .on_click(cx.listener(move |s, _, _, cx| fetch(s, chain, cx))),
                )
            }
        }
        if n.kind == 5 && n.network == "tcp" && n.security != "none" {
            options = options.child(choices::trigger(ed, Choice::Flow, "Flow", cx));
        }
    }
    if matches!(n.kind, 1 | 5) {
        options = options.child(
            chip("產生 UUID", false).on_click(cx.listener(|s, _, _, cx| {
                if let Some(ed) = s.editor.as_mut() {
                    ed.node.password = uuid::Uuid::new_v4().to_string();
                    ed.focus_on(Secret);
                    cx.notify()
                }
            })),
        )
    }
    if n.kind == 12 {
        options = options.child(chip("QUIC", n.extra["quic"] == "1").on_click(cx.listener(
            |s, _, _, cx| {
                if let Some(ed) = s.editor.as_mut() {
                    ed.node.extra["quic"] = if ed.node.extra["quic"] == "1" {
                        Value::Null
                    } else {
                        json!("1")
                    };
                    ed.node.extra["congestion_control"] = Value::Null;
                    ed.focus_on(Address);
                    cx.notify()
                }
            },
        )))
    }
    if matches!(n.kind, 3 | 12) {
        options = options.child(
            chip("UDP over TCP", n.extra["uot"] == "1").on_click(cx.listener(|s, _, _, cx| {
                if let Some(ed) = s.editor.as_mut() {
                    ed.node.extra["uot"] = if ed.node.extra["uot"] == "1" {
                        Value::Null
                    } else {
                        json!("1")
                    };
                    cx.notify()
                }
            })),
        )
    }
    if matches!(n.kind, 1 | 3 | 5 | 6) {
        options = options.child(
            chip("Mux · 多工", n.extra["mux"] == "1").on_click(cx.listener(|s, _, _, cx| {
                if let Some(ed) = s.editor.as_mut() {
                    if ed.node.extra["flow"]
                        .as_str()
                        .is_some_and(|v| !v.is_empty())
                    {
                        ed.warning = Some("Vision 不支援多工，請先清空 Flow");
                        cx.notify();
                        return;
                    }
                    ed.node.extra["mux"] = if ed.node.extra["mux"] == "1" {
                        Value::Null
                    } else {
                        json!("1")
                    };
                    cx.notify()
                }
            })),
        )
    }
    if matches!(n.kind, 1 | 3) {
        options = options.child(choices::trigger(ed, Choice::Cipher, "加密", cx));
    }
    let mut body = div()
        .id("node-form")
        .flex()
        .flex_col()
        .gap_3()
        .min_h_0()
        .overflow_y_scroll()
        .pr_2();
    if ed.blocked {
        body = body.child("此節點含未支援的進階設定，請保留原始資料。")
    } else {
        body = body.child(types);
        if n.extra["reviewTls"] == true {
            body=body.child(div().bg(rgb(0xfff5df)).rounded_md().p_2().text_xs().text_color(rgb(0x835313)).child("原節點開啟 AllowInsecure，現已暫停連線。請確認伺服器名稱並啟用憑證驗證。Xray 可另外貼上由管理員提供的 SHA-256 指紋。"))
           .child(chip("確認啟用 TLS 驗證",false).on_click(cx.listener(|s,_,_,cx|{
             if let Some(ed)=s.editor.as_mut(){
              ed.node.extra["reviewTls"]=Value::Null;
              ed.focus_on(if ed.node.security=="tls"{Sni}else{Address});
              cx.notify()
             }
           })));
        }
        if n.security == "tls" && matches!(n.kind, 1 | 5 | 6 | 7) {
            let mut buttons = div().flex().items_center().gap_2().flex_wrap();
            for (label, mode) in [("系統信任根", 0), ("釘選 SHA-256", 1), ("指定 PEM", 2)]
            {
                let selected = if n.extra["cert"].as_str().is_some_and(|v| !v.is_empty()) {
                    2
                } else if n.extra["pin"].as_str().is_some_and(|v| !v.is_empty()) {
                    1
                } else {
                    0
                };
                buttons = buttons.child(chip(label, selected == mode).on_click(cx.listener(
                    move |s, _, _, cx| {
                        if let Some(ed) = s.editor.as_mut() {
                            ed.fetch = None;
                            if mode != 2 {
                                ed.node.extra["cert"] = Value::Null
                            }
                            if mode == 0 {
                                ed.node.extra["pin"] = Value::Null
                            }
                            ed.focus_on(match mode {
                                0 => Sni,
                                1 => Pin,
                                _ => Cert,
                            });
                            cx.notify()
                        }
                    },
                )))
            }
            if n.kind == 7 {
                buttons = buttons.child(
                    chip("取得憑證", false)
                        .on_click(cx.listener(|s, _, _, cx| fetch(s, false, cx))),
                )
            }
            body = body.child(buttons)
        }
        if crate::protocols::xray_only(n) {
            body = body.child("此設定僅支援 Xray。")
        }
        if matches!(n.kind, 8 | 11 | 12) {
            body = body.child(
                div()
                    .text_xs()
                    .text_color(rgb(BLUE))
                    .child("此協定限定 sing-box，已啟用 TLS。"),
            );
        }
        if matches!(n.kind, 1 | 3 | 5 | 6 | 7 | 9 | 10 | 12) {
            body = body.child(options);
            if matches!(
                ed.choice,
                Some((
                    Choice::Network
                        | Choice::Security
                        | Choice::Cipher
                        | Choice::Flow
                        | Choice::Provider
                        | Choice::Core,
                    _
                ))
            ) {
                body = body.child(choices::menu(ed, cx));
            }
        }
        for pair in ed.fields().chunks(2) {
            let mut row = div().flex().gap_3().flex_shrink_0();
            for &f in pair {
                row = row.child(field(ed, f, cx))
            }
            body = body.child(row);
            if let Some((Choice::Input(f), _)) = ed.choice
                && pair.iter().any(|item| item.0 == f)
            {
                body = body.child(choices::menu(ed, cx));
            }
        }
    }
    div()
        .absolute()
        .inset_0()
        .occlude()
        .bg(rgba(0x0f203a70))
        .flex()
        .items_center()
        .justify_center()
        .p_4()
        .text_sm()
        .text_color(rgb(0x162942))
        .child(
            div()
                .w(px(730.))
                .max_w_full()
                .max_h_full()
                .rounded_xl()
                .bg(rgb(0xffffff))
                .shadow_xl()
                .p_5()
                .flex()
                .flex_col()
                .gap_4()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(div().text_xl().font_weight(gpui::FontWeight::BOLD).child(
                            if ed.original {
                                "編輯節點"
                            } else {
                                "新增節點"
                            },
                        ))
                        .when(!ed.blocked, |bar| {
                            bar.child(
                                chip(
                                    if ed.show_secret {
                                        "隱藏密碼"
                                    } else {
                                        "顯示密碼"
                                    },
                                    false,
                                )
                                .on_click(cx.listener(
                                    |s, _, _, cx| {
                                        if let Some(ed) = s.editor.as_mut() {
                                            ed.show_secret = !ed.show_secret;
                                            cx.notify()
                                        }
                                    },
                                )),
                            )
                        }),
                )
                .child(body)
                .when_some(panel.edit_notice(panel.editing), |v, message| {
                    v.child(div().text_xs().text_color(rgb(0x835313)).child(message))
                })
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .flex_1()
                                .text_xs()
                                .text_color(rgb(if ed.warning.is_some() {
                                    0xb62337
                                } else {
                                    0x657896
                                }))
                                .child(
                                    ed.warning.unwrap_or(
                                        "Tab 切換欄位　Ctrl+V 貼上　Enter 儲存　Esc 取消",
                                    ),
                                ),
                        )
                        .child(chip("取消", false).on_click(cx.listener(|s, _, _, cx| {
                            s.editor = None;
                            cx.notify()
                        })))
                        .when(!ed.blocked, |bar| {
                            bar.child(chip("儲存節點", true).on_click(cx.listener(
                                |s, _, _, cx| {
                                    save(s);
                                    cx.notify()
                                },
                            )))
                        }),
                ),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unicode_and_validation() {
        let mut e = Editor::new(None);
        e.edit("", "香港東");
        e.edit("left", "");
        e.edit("backspace", "");
        assert_eq!(e.node.name, "香東");
        e.focus_on(Address);
        e.edit("", "[2001:db8::1]");
        e.focus_on(Secret);
        e.edit("", "829023ea-7265-4d26-8bcd-4da848ac5b93");
        assert_eq!(e.profile().unwrap().host, "2001:db8::1");
        e.focus_on(Port);
        e.edit("", "65536");
        assert!(e.profile().is_err());
        e.kind(3);
        assert!(e.node.password.is_empty());
        assert_eq!(e.node.extra["method"], "aes-256-gcm");
    }
    #[test]
    fn roundtrip_known_profiles() {
        for p in crate::protocols::samples()
            .into_iter()
            .chain(crate::protocols::sing_samples())
            .chain(
                crate::protocols::advanced_samples()
                    .into_iter()
                    .map(|(p, _)| p),
            )
        {
            let saved = Editor::new(Some(&p)).profile().unwrap();
            for e in [Engine::Sing, Engine::Xray] {
                assert_eq!(
                    e.configured(&p, 17808, &Value::Null),
                    e.configured(&saved, 17808, &Value::Null)
                );
            }
        }
    }
}

#[test]
fn drive_presets() {
    let mut e = Editor::new(None);
    e.node.network = "xdrive".into();
    e.drive_preset("Cloudflare R2");
    assert_eq!(e.node.extra["pathStyle"], "1");
    assert_eq!(e.node.extra["region"], "auto");
    e.drive_preset("Google Drive");
    assert_eq!(e.node.extra["alpn"], "h2");
    assert_eq!(e.node.sni, "www.google.com");
}

#[test]
fn imported_tls_review_then_pin() {
    let mut p = Profile::demo(6);
    p.extra = json!({"reviewTls":true});
    let mut ed = Editor::new(Some(&p));
    assert!(ed.profile().is_err());
    ed.node.extra["reviewTls"] = Value::Null;
    ed.focus_on(Pin);
    ed.edit("", &"ab".repeat(32));
    let saved = ed.profile().unwrap();
    let cfg = Engine::Xray.outbound(&saved).unwrap();
    assert_eq!(
        cfg["streamSettings"]["tlsSettings"]["pinnedPeerCertSha256"],
        "ab".repeat(32)
    );
    assert!(
        cfg["streamSettings"]["tlsSettings"]
            .get("allowInsecure")
            .is_none()
    )
}

#[test]
fn xdrive_provider_preserves_overrides() {
    let mut ed = Editor::new(None);
    ed.node.network = "xdrive".into();
    ed.node.extra =
        json!({"driveService":"s3","endpoint":"https://s3.amazonaws.com","region":"custom"});
    assert_eq!(ed.drive_provider(), "AWS S3 (Global)");
    ed.drive_preset("Yandex Cloud S3");
    assert_eq!(ed.node.extra["region"], "custom");
    assert_eq!(ed.node.extra["pathStyle"], "1");
    ed.port.clear();
    ed.drive_preset("Google Drive");
    assert_eq!(ed.port, "443");
}
