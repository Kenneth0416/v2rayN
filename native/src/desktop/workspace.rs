use super::*;
use std::path::{Path, PathBuf};
fn path() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("v2rayN-rs/workspace.v2vault"))
}
pub(super) fn write(
    path: &Path,
    rows: &[Profile],
    layout: u8,
    engine: Engine,
    selected: Option<usize>,
) -> Result<(), &'static str> {
    let dir = path.parent().ok_or("無法定位工作區")?;
    std::fs::create_dir_all(dir).map_err(|_| "工作區無法建立")?;
    let temp = tempfile::tempdir_in(dir).map_err(|_| "工作區無法寫入")?;
    let mut info = Profile::demo(-1);
    info.name = "workspace-1".into();
    info.port = layout.into();
    info.group = selected.filter(|i| *i < rows.len()).map_or(0, |i| i + 1);
    info.host = engine.name().into();
    let mut data = vec![info];
    data.extend_from_slice(rows);
    let stage = temp.path().join("new");
    crate::vault::save(&stage, &data)?;
    if path.exists() {
        let previous = temp.path().join("previous");
        std::fs::copy(path, &previous)
            .and_then(|_| std::fs::rename(previous, path.with_extension("previous.v2vault")))
            .map_err(|_| "備份工作區失敗")?;
    }
    std::fs::rename(stage, path).map_err(|_| "無法保存工作區")
}
type Snapshot = (Vec<Profile>, u8, Engine, Option<usize>);
pub(super) fn read(path: &Path) -> Result<Snapshot, &'static str> {
    let mut data = crate::vault::load(path)?;
    if data
        .first()
        .is_none_or(|p| p.kind != -1 || p.name != "workspace-1" || !(0..=2).contains(&p.port))
    {
        return Err("工作區版本不符");
    }
    let info = data.remove(0);
    let selected = info.group.checked_sub(1).filter(|i| *i < data.len());
    Ok((
        data,
        info.port as u8,
        if info.host == "sing-box" {
            Engine::Sing
        } else {
            Engine::Xray
        },
        selected,
    ))
}
type Fingerprint = [u8; 32];

fn fingerprint(row: &Profile) -> Fingerprint {
    use sha2::{Digest, Sha256};
    let mut hash = Sha256::new();
    // Hash directly to avoid keeping an additional plaintext copy of the vault.
    serde_json::to_writer(&mut hash, row).expect("Profile fields are JSON values");
    hash.finalize().into()
}

#[derive(PartialEq, Eq)]
struct Revision {
    rows: Vec<Fingerprint>,
    layout: u8,
    engine: &'static str,
    selected: Option<usize>,
}

impl Revision {
    fn new(rows: &[Profile], layout: u8, engine: Engine, selected: Option<usize>) -> Self {
        Self {
            rows: rows.iter().map(fingerprint).collect(),
            layout,
            engine: engine.name(),
            selected: selected.filter(|i| *i < rows.len()),
        }
    }

    // A filter can hide the selected row and sorting can move it. Neither
    // operation should change the default server when the core is stopped.
    fn remap(&self, next: &Revision) -> Option<usize> {
        let i = self.selected?;
        let key = self.rows.get(i)?;
        if next.rows.get(i) == Some(key) {
            return Some(i);
        }
        next.rows.iter().position(|r| r == key).or_else(|| {
            (self.rows.len() == next.rows.len()
                && self
                    .rows
                    .iter()
                    .zip(&next.rows)
                    .filter(|(a, b)| a != b)
                    .count()
                    == 1)
                .then_some(i)
        })
    }
}

#[derive(Default)]
pub(super) struct Autosave {
    pending: bool,
    saved: Option<Revision>,
}

impl Autosave {
    fn commit(
        &mut self,
        path: &Path,
        rows: &[Profile],
        layout: u8,
        engine: Engine,
        (active, selected): (Option<usize>, Option<usize>),
        explicit: bool,
    ) -> Result<(), &'static str> {
        if !explicit && self.saved.is_none() && rows.is_empty() {
            return Ok(());
        }
        let mut next = Revision::new(rows, layout, engine, active);
        next.selected = next
            .selected
            .or_else(|| {
                if explicit {
                    None
                } else {
                    self.saved.as_ref()?.remap(&next)
                }
            })
            .or(selected.filter(|i| *i < rows.len()));
        if !explicit && self.saved.as_ref() == Some(&next) {
            return Ok(());
        }
        let dir = path.parent().ok_or("無法定位工作區")?;
        std::fs::create_dir_all(dir).map_err(|_| "工作區無法建立")?;
        // Serialize the compare-and-replace operation across running clients.
        let lock = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(path.with_extension("lock"))
            .map_err(|_| "工作區鎖定檔無法開啟")?;
        lock.try_lock().map_err(|_| "另一個視窗正在儲存，請重試")?;
        let disk = if path.try_exists().map_err(|_| "無法檢查工作區")? {
            let (data, layout, engine, selected) = read(path)?;
            Some(Revision::new(&data, layout, engine, selected))
        } else {
            None
        };
        if self.saved != disk {
            return Err("工作區已在其他視窗變更，請先另存加密清單再重新開啟");
        }
        if disk.as_ref() != Some(&next) {
            write(path, rows, layout, engine, next.selected)?;
        }
        self.saved = Some(next);
        Ok(())
    }
}

impl Panel {
    pub(super) fn autosave(&mut self) {
        self.autosave.pending = true;
    }

    fn save_pending(&mut self, explicit: bool) -> Result<(), &'static str> {
        self.autosave.pending = false;
        if matches!(
            std::env::args().nth(1).as_deref(),
            Some("--ui-smoke" | "--demo")
        ) {
            return Err("示範模式不會寫入工作區");
        }
        self.autosave.commit(
            &path().ok_or("需要 Windows")?,
            &self.rows,
            self.layout,
            self.engine,
            (self.active, self.selected),
            explicit,
        )
    }

    pub(super) fn flush_autosave(&mut self) {
        if self.autosave.pending
            && cfg!(windows)
            && !matches!(
                std::env::args().nth(1).as_deref(),
                Some("--ui-smoke" | "--demo")
            )
            && let Err(e) = self.save_pending(false)
        {
            self.status = format!("自動儲存失敗 · {e}。請按「記住工作區」重試");
        }
    }

    pub(super) fn remember(&mut self) {
        self.status = match self.save_pending(true) {
            Ok(()) => "已加密保存清單、核心及佈局，下次啟動會開啟此快照".into(),
            Err(e) => e.into(),
        }
    }
    pub(super) fn resume(&mut self, previous: bool) {
        if matches!(
            std::env::args().nth(1).as_deref(),
            Some("--ui-smoke" | "--demo")
        ) {
            return;
        }
        if let Some(mut p) = path() {
            if previous {
                p = p.with_extension("previous.v2vault")
            }
            if !p.exists() {
                if previous {
                    self.status = "尚無上一份快照".into()
                }
                return;
            }
            match read(&p) {
                Ok((rows, layout, engine, selected)) => {
                    if !previous {
                        self.autosave.saved = Some(Revision::new(&rows, layout, engine, selected));
                        self.layout = layout;
                        if layout == 2 {
                            self.tab = 3
                        }
                        if !tun() {
                            self.engine = engine
                        }
                    }
                    if previous {
                        self.append_import(rows)
                    } else {
                        self.append(rows);
                        self.selected = selected;
                        self.autosave.pending = false;
                    }
                    self.status = "已開啟工作區快照，尚未啟動核心".into();
                    #[cfg(windows)]
                    if !previous
                        && crate::OPTIONS.get().is_none()
                        && let Some(dir) = p.parent()
                        && dir.join("original.dpapi").is_file()
                    {
                        match rules::original_policy(dir) {
                            Ok(Some(policy)) => {
                                self.tools.policy = Some(policy);
                                self.status =
                                    "已載入原版工作區與活動路由，尚未啟動核心或系統代理".into();
                            }
                            Ok(None) => self.status = "已載入工作區，未套用原版活動路由".into(),
                            Err(e) => self.status = e.into(),
                        }
                    }
                }
                Err(e) => self.status = e.into(),
            }
        }
    }
}
#[cfg(windows)]
#[test]
fn snapshot_versions() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("x.v2vault");
    write(&path, &[Profile::demo(5)], 1, Engine::Sing, Some(0)).unwrap();
    write(&path, &[Profile::demo(6)], 2, Engine::Xray, None).unwrap();
    let (a, b, _, _) = read(&path).unwrap();
    assert_eq!((a[0].kind, b), (6, 2));
    assert_eq!(
        read(&path.with_extension("previous.v2vault")).unwrap().0[0].kind,
        5
    );
}

#[cfg(windows)]
#[test]
fn autosave_edits_order_activation_deletion_and_noop() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("workspace.v2vault");
    let mut state = Autosave::default();
    let mut rows = vec![Profile::demo(1), Profile::demo(5), Profile::demo(6)];
    let mut save = |rows: &[Profile], active| {
        state
            .commit(&path, rows, 1, Engine::Xray, (active, None), false)
            .unwrap()
    };
    save(&[], None);
    assert!(!path.exists());
    save(&rows, Some(1));
    assert_eq!(read(&path).unwrap().3, Some(1));
    let first = std::fs::read(&path).unwrap();
    save(&rows, None);
    assert!(std::fs::read(&path).unwrap() == first);
    rows[1].name = "renamed".into();
    save(&rows, None);
    let (restored, _, _, selected) = read(&path).unwrap();
    assert_eq!(restored[1].name, "renamed");
    assert_eq!(selected, Some(1));
    rows.swap(0, 1);
    save(&rows, None);
    assert_eq!(read(&path).unwrap().3, Some(0));
    rows.push(Profile::demo(8));
    save(&rows, Some(3));
    rows.remove(0);
    save(&rows, None);
    assert_eq!(read(&path).unwrap().3, Some(2));
    rows.clear();
    save(&rows, None);
    let (data, _, _, selected) = read(&path).unwrap();
    assert!(data.is_empty() && selected.is_none());
    assert_eq!(
        read(&path.with_extension("previous.v2vault"))
            .unwrap()
            .0
            .len(),
        3
    );
}

#[cfg(windows)]
#[test]
fn autosave_preserves_foreign_or_damaged_workspace() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("workspace.v2vault");
    let mut state = Autosave::default();
    let mut save = |kind| {
        state.commit(
            &path,
            &[Profile::demo(kind)],
            0,
            Engine::Sing,
            (None, None),
            false,
        )
    };
    save(1).unwrap();
    write(&path, &[Profile::demo(6)], 1, Engine::Xray, Some(0)).unwrap();
    assert!(save(5).is_err());
    assert_eq!(read(&path).unwrap().0[0].kind, 6);
    std::fs::write(&path, b"invalid").unwrap();
    assert!(save(4).is_err());
    assert!(std::fs::read(path).unwrap() == b"invalid");
}
