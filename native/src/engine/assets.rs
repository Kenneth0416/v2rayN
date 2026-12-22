use std::{fs, path::Path, process::Command};

const LOCATION: &str = "XRAY_LOCATION_ASSET";

fn ordinary(path: &Path, directory: bool) -> bool {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return false;
    };
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        // Junctions and other reparse points can redirect outside the workspace.
        if meta.file_attributes() & 0x400 != 0 {
            return false;
        }
    }
    if directory {
        meta.is_dir()
    } else {
        meta.is_file() && meta.len() > 0
    }
}

pub(super) fn configure(cmd: &mut Command, root: Option<&Path>, region: Option<&str>) {
    // Xray also accepts a dotted environment key. Do not inherit a different
    // workspace's override. Non-default regions are set by region_assets::prepare.
    cmd.env_remove("xray.location.asset").env_remove(LOCATION);
    if region.is_some_and(|name| name != "default") {
        return;
    }
    let Some(root) = root.filter(|p| p.is_absolute()) else {
        return;
    };
    let workspace = root.join("v2rayN-rs");
    let assets = workspace.join("xray-assets");
    if ordinary(root, true)
        && ordinary(&workspace, true)
        && ordinary(&assets, true)
        && ["geoip.dat", "geosite.dat"]
            .iter()
            .all(|name| ordinary(&assets.join(name), false))
    {
        cmd.env(LOCATION, assets);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn selected(root: &Path, region: Option<&str>) -> Option<PathBuf> {
        let mut cmd = Command::new("xray");
        cmd.env(LOCATION, "outside")
            .env("xray.location.asset", "outside");
        configure(&mut cmd, Some(root), region);
        assert!(
            cmd.get_envs()
                .all(|(_, value)| value != Some(std::ffi::OsStr::new("outside")))
        );
        cmd.get_envs().find_map(|(key, value)| {
            if key == LOCATION {
                value.map(PathBuf::from)
            } else {
                None
            }
        })
    }

    #[test]
    fn only_complete_workspace_pairs_override_default_assets() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let dir = root.join("v2rayN-rs/xray-assets");
        assert_eq!(selected(root, None), None);
        assert!(!dir.exists());
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("geoip.dat"), b"ip").unwrap();
        assert_eq!(selected(root, None), None);
        fs::write(dir.join("geosite.dat"), []).unwrap();
        assert_eq!(selected(root, None), None);
        fs::write(dir.join("geosite.dat"), b"site").unwrap();
        assert_eq!(selected(root, None).as_deref(), Some(dir.as_path()));
        assert_eq!(selected(root, Some("default")), Some(dir));
        assert_eq!(selected(root, Some("ru")), None);
    }

    #[cfg(unix)]
    #[test]
    fn linked_asset_directory_is_ignored() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        fs::create_dir(root.join("v2rayN-rs")).unwrap();
        fs::write(root.join("geoip.dat"), b"ip").unwrap();
        fs::write(root.join("geosite.dat"), b"site").unwrap();
        std::os::unix::fs::symlink(root, root.join("v2rayN-rs/xray-assets")).unwrap();
        assert_eq!(selected(root, None), None);
    }
}
