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
pub(super) fn read(path: &Path) -> Result<(Vec<Profile>, u8, Engine, Option<usize>), &'static str> {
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
impl Panel {
    pub(super) fn remember(&mut self) {
        self.status = match path().ok_or("需要 Windows").and_then(|p| {
            write(
                &p,
                &self.rows,
                self.layout,
                self.engine,
                self.active.or(self.selected),
            )
        }) {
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
                        self.selected = selected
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
