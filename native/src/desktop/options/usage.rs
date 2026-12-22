use super::*;
use rusqlite::{Connection, params};
use sha2::{Digest, Sha256};

type Counters = [u64; 4];
static CACHE: OnceLock<RwLock<HashMap<String, Counters>>> = OnceLock::new();
fn cache() -> &'static RwLock<HashMap<String, Counters>> {
    CACHE.get_or_init(|| RwLock::new(HashMap::new()))
}
pub(super) fn key(p: &Profile) -> String {
    // Names and endpoint distinguish rows without persisting credentials or raw addresses.
    let value =
        serde_json::to_vec(&(p.kind, &p.host, p.port, &p.name, &p.group_name)).unwrap_or_default();
    format!("{:x}", Sha256::digest(value))
}
pub(super) fn open() -> Option<Connection> {
    let db = Connection::open(path()?.with_file_name("usage.db")).ok()?;
    db.busy_timeout(Duration::from_millis(200)).ok()?;
    create(&db).ok()?;
    Some(db)
}
fn create(db: &Connection) -> rusqlite::Result<()> {
    db.execute_batch("CREATE TABLE IF NOT EXISTS usage (node TEXT PRIMARY KEY, day TEXT NOT NULL, upload INTEGER NOT NULL, download INTEGER NOT NULL, up_total INTEGER NOT NULL, down_total INTEGER NOT NULL)")?;
    Ok(())
}
fn read(db: &Connection) -> rusqlite::Result<HashMap<String, Counters>> {
    let mut stmt=db.prepare("SELECT node,CASE WHEN day=date('now','localtime') THEN upload ELSE 0 END,CASE WHEN day=date('now','localtime') THEN download ELSE 0 END,up_total,down_total FROM usage")?;
    stmt.query_map([], |r| {
        Ok((r.get(0)?, [r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?]))
    })?
    .collect()
}
pub(super) fn load() {
    if let Some(data) = open().and_then(|db| read(&db).ok()) {
        *cache().write().unwrap() = data
    }
}
pub(in crate::desktop) fn clear() -> Result<(), &'static str> {
    let db = open().ok_or("找不到用量資料庫")?;
    db.execute("DELETE FROM usage", [])
        .map_err(|_| "清除統計失敗")?;
    cache().write().unwrap().clear();
    Ok(())
}
fn record(db: &Connection, key: &str, up: u64, down: u64) -> rusqlite::Result<Counters> {
    db.query_row(
        "INSERT INTO usage VALUES(?1,date('now','localtime'),?2,?3,?2,?3)
    ON CONFLICT(node) DO UPDATE SET
    upload=CASE WHEN day=excluded.day THEN upload ELSE 0 END+excluded.upload,
    download=CASE WHEN day=excluded.day THEN download ELSE 0 END+excluded.download,
    day=excluded.day,up_total=up_total+excluded.upload,down_total=down_total+excluded.download
    RETURNING upload,download,up_total,down_total",
        params![key, up, down],
        |r| Ok([r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?]),
    )
}
pub(super) fn update(db: &Connection, key: &str, before: Option<Totals>, now: Totals) -> bool {
    let up = now
        .upload_total
        .saturating_sub(before.map_or(0, |v| v.upload_total));
    let down = now
        .download_total
        .saturating_sub(before.map_or(0, |v| v.download_total));
    if up == 0 && down == 0 {
        return true;
    }
    if let Ok(data) = record(db, key, up, down) {
        cache().write().unwrap().insert(key.to_owned(), data);
        true
    } else {
        false
    }
}
fn size(n: u64) -> String {
    let mut v = n as f64;
    for unit in ["B", "KiB", "MiB", "GiB"] {
        if v < 1024. {
            return format!("{v:.1} {unit}");
        }
        v /= 1024.;
    }
    format!("{v:.1} TiB")
}
pub(in crate::desktop) fn row(profile: Option<&Profile>) -> gpui::Div {
    let fields = if let Some(p) = profile {
        cache()
            .read()
            .unwrap()
            .get(&key(p))
            .copied()
            .unwrap_or_default()
            .map(size)
    } else {
        ["今日上傳", "今日下載", "累計上傳", "累計下載"].map(String::from)
    };
    div().flex().gap_2().text_xs().children(
        fields
            .into_iter()
            .map(|value| div().w(px(80.)).truncate().child(value)),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn accumulation_and_midnight() {
        let db = Connection::open_in_memory().unwrap();
        create(&db).unwrap();
        assert_eq!(record(&db, "a", 40, 10).unwrap(), [40, 10, 40, 10]);
        assert_eq!(record(&db, "a", 2, 5).unwrap(), [42, 15, 42, 15]);
        db.execute("UPDATE usage SET day='1999-01-01'", []).unwrap();
        assert_eq!(read(&db).unwrap()["a"], [0, 0, 42, 15]);
        assert_eq!(record(&db, "a", 1, 3).unwrap(), [1, 3, 43, 18]);
        assert_eq!(record(&db, "b", 3, 2).unwrap(), [3, 2, 3, 2]);
    }
    #[test]
    fn key_excludes_credentials() {
        let mut p = Profile::demo(6);
        let id = key(&p);
        p.password = "different".into();
        assert_eq!(id, key(&p));
        p.port += 1;
        assert_ne!(id, key(&p));
    }
}
