use super::*;
use std::path::{Path, PathBuf};

#[derive(serde::Serialize, serde::Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub(super) struct Preferences {
    pub sort: usize,
    pub stop_proxy: bool,
    pub paused: bool,
    pub proxy_interval: u64,
    pub connection_interval: u64,
    pub columns: [usize; 7],
    pub widths: [f32; 7],
    pub wide: bool,
    pub order: Option<(usize, bool)>,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            sort: 0,
            stop_proxy: true,
            paused: true,
            proxy_interval: 2,
            connection_interval: 2,
            columns: [0, 1, 2, 3, 4, 5, 6],
            widths: [180., 145., 60., 80., 175., 80., 130.],
            wide: false,
            order: None,
        }
    }
}
impl Preferences {
    fn valid(&self) -> bool {
        let mut cols = self.columns;
        cols.sort_unstable();
        cols == Self::default().columns
            && self.sort < 3
            && self.order.is_none_or(|(i, _)| i < 7)
            && self.widths.iter().all(|w| (60.0..=2280.0).contains(w))
            && [self.proxy_interval, self.connection_interval]
                .iter()
                .all(|s| (1..=3600).contains(s))
    }
    pub fn resize(&mut self, widths: [f32; 7], i: usize, delta: f32) {
        self.wide = false;
        self.widths = widths;
        self.widths[i] = (widths[i] + delta).clamp(60., 2280.);
    }
    pub fn shift(&mut self, col: usize, right: bool) {
        if let Some(i) = self.columns.iter().position(|v| *v == col) {
            let j = if right {
                (i + 1).min(6)
            } else {
                i.saturating_sub(1)
            };
            self.columns.swap(i, j);
        }
    }
    pub fn reset_columns(&mut self) {
        let d = Self::default();
        self.columns = d.columns;
        self.widths = d.widths;
        self.wide = false;
        self.order = None;
    }
}
pub(super) fn cycle(s: u64) -> u64 {
    match s {
        1 => 2,
        2 => 3,
        3 => 5,
        5 => 10,
        10 => 30,
        30 => 60,
        _ => 1,
    }
}
fn path(arg: Option<&str>) -> Option<PathBuf> {
    if matches!(arg, Some("--demo" | "--ui-smoke")) {
        return None;
    }
    options::log_path(Engine::Sing).map(|p| p.with_file_name("clash-ui.json"))
}
fn read(path: &Path) -> Option<Preferences> {
    let input = std::fs::File::open(path).ok()?.take(8193);
    let prefs: Preferences = serde_json::from_reader(input).ok()?;
    prefs.valid().then_some(prefs)
}
fn write(prefs: &Preferences, path: &Path) -> std::io::Result<()> {
    if !prefs.valid() {
        return Err(std::io::Error::other("無效欄位"));
    }
    let dir = path
        .parent()
        .ok_or_else(|| std::io::Error::other("無效路徑"))?;
    std::fs::create_dir_all(dir)?;
    let temp = tempfile::NamedTempFile::new_in(dir)?;
    serde_json::to_writer(temp.as_file(), prefs)?;
    temp.as_file().sync_all()?;
    temp.persist(path)?;
    Ok(())
}
pub(super) fn load() -> Preferences {
    path(std::env::args().nth(1).as_deref())
        .and_then(|p| read(&p))
        .unwrap_or_default()
}
pub(super) fn save(prefs: &Preferences) -> bool {
    path(std::env::args().nth(1).as_deref()).is_none_or(|p| write(prefs, &p).is_ok())
}
pub(in crate::desktop) fn import(config: &serde_json::Value, dir: &Path) -> std::io::Result<()> {
    #[derive(serde::Deserialize, Default)]
    #[serde(default, rename_all = "PascalCase")]
    struct Column {
        #[serde(alias = "name")]
        name: String,
        #[serde(alias = "width")]
        width: i64,
        #[serde(alias = "index")]
        index: i64,
    }
    let Some(obj) = config
        .get("ClashUIItem")
        .or_else(|| config.get("clashUIItem"))
        .filter(|v| v.is_object())
    else {
        return Ok(());
    };
    let field = |a: &str, b: &str| obj.get(a).unwrap_or(&obj[b]);
    let interval = |a: &str, b: &str| {
        field(a, b)
            .as_u64()
            .filter(|n| (1..=3600).contains(n))
            .unwrap_or(2)
    };
    let mut prefs = Preferences {
        sort: field("ProxiesSorting", "proxiesSorting")
            .as_u64()
            .filter(|n| *n < 3)
            .unwrap_or(0) as usize,
        stop_proxy: field("ProxiesAutoRefresh", "proxiesAutoRefresh") != true,
        paused: field("ConnectionsAutoRefresh", "connectionsAutoRefresh") != true,
        proxy_interval: interval("ProxiesRefreshInterval", "proxiesRefreshInterval"),
        connection_interval: interval("ConnectionsRefreshInterval", "connectionsRefreshInterval"),
        ..Default::default()
    };
    let mut order = [i64::MAX; 7];
    let names = ["Host", "Chain", "Network", "Type", "ProcessPath", "Elapsed"];
    if let Some(columns) = field("ConnectionsColumnItem", "connectionsColumnItem").as_array() {
        for value in columns {
            let Ok(c) = <Column as serde::Deserialize>::deserialize(value) else {
                continue;
            };
            let Some(i) = names.iter().position(|name| *name == c.name) else {
                continue;
            };
            if c.index >= 0 {
                order[i] = c.index;
            }
            if c.width > 0 {
                prefs.widths[i] = c.width.clamp(60, 2280) as f32;
            }
        }
        prefs.columns.sort_by_key(|i| order[*i]);
    }
    write(&prefs, &dir.join("clash-ui.json"))
}
#[test]
fn migrate_wpf_ui() {
    let root = tempfile::tempdir().unwrap();
    let cfg = serde_json::json!({"ClashUIItem":{"ProxiesSorting":1,"connectionsAutoRefresh":true,
    "ProxiesRefreshInterval":3,"ConnectionsRefreshInterval":0,"ConnectionsColumnItem":[
      {"Name":"Chain","Width":100,"Index":2},{"name":"Host","width":333,"index":4},
      {"Name":"Elapsed","Width":-1,"Index":1},{"Name":"Invalid","Index":3}
    ]}});
    import(&cfg, root.path()).unwrap();
    let p = read(&root.path().join("clash-ui.json")).unwrap();
    assert_eq!(p.columns, [5, 1, 0, 2, 3, 4, 6]);
    assert_eq!(p.widths[0], 333.);
    assert_eq!((p.sort, p.proxy_interval, p.connection_interval), (1, 3, 2));
    assert!(p.stop_proxy && !p.paused);
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn display_state_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("prefs");
        let mut p = Preferences {
            sort: 2,
            order: Some((6, true)),
            stop_proxy: false,
            ..Default::default()
        };
        p.shift(0, true);
        p.resize(p.widths, 0, 20.);
        p.proxy_interval = cycle(p.proxy_interval);
        assert_eq!(p.columns[1], 0);
        assert_eq!(p.widths[0], 200.);
        write(&p, &file).unwrap();
        assert_eq!(read(&file).unwrap(), p);
        p.reset_columns();
        assert_eq!(p.columns[0], 0);
        assert_eq!(p.sort, 2);
        p.columns[6] = 0;
        assert!(write(&p, &file).is_err());
        assert_eq!(read(&file).unwrap().columns[1], 0);
    }
    #[test]
    fn sandbox_and_invalid_settings() {
        assert!(path(Some("--demo")).is_none());
        assert!(path(Some("--ui-smoke")).is_none());
        for invalid in [
            r#"{"sort":3}"#,
            r#"{"order":[7,false]}"#,
            r#"{"proxy_interval":0}"#,
        ] {
            let prefs: Preferences = serde_json::from_str(invalid).unwrap();
            assert!(!prefs.valid());
        }
    }
}
