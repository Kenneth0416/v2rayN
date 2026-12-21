use std::{
    os::windows::ffi::OsStrExt,
    path::Path,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS},
    System::Registry::{
        HKEY_CURRENT_USER, KEY_SET_VALUE, REG_SZ, RRF_RT_REG_SZ, RegCloseKey, RegCreateKeyExW,
        RegDeleteValueW, RegGetValueW, RegSetValueExW,
    },
};
type Result<T> = std::result::Result<T, &'static str>;
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const NAME: &str = "v2rayN-rs";
fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain([0]).collect()
}
fn command(path: &Path) -> Result<Vec<u16>> {
    if !path.is_absolute() {
        return Err("找不到程式絕對路徑");
    }
    let mut result = vec![34];
    result.extend(path.as_os_str().encode_wide());
    result.extend([34, 0]);
    if result.len() > 260 {
        return Err("程式路徑過長，無法設定 Windows 自啟動");
    }
    Ok(result)
}
fn executable() -> Result<Vec<u16>> {
    command(&std::env::current_exe().map_err(|_| "找不到程式路徑")?)
}
fn classify(value: Option<&[u16]>, expected: &[u16]) -> Result<bool> {
    match value {
        None => Ok(false),
        Some(v) if v == expected => Ok(true),
        _ => Err("已有其他版本的開機啟動項目，未覆寫"),
    }
}
pub(super) fn state() -> Result<bool> {
    let mut data = [0u16; 261];
    let mut bytes = std::mem::size_of_val(&data) as u32;
    // The fixed buffers include a trailing NUL. RegGetValueW returns byte counts.
    let rc = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            wide(RUN).as_ptr(),
            wide(NAME).as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            data.as_mut_ptr().cast(),
            &mut bytes,
        )
    };
    match rc {
        ERROR_FILE_NOT_FOUND => Ok(false),
        ERROR_SUCCESS => classify(Some(&data[..bytes as usize / 2]), &executable()?),
        _ => Err("無法讀取 Windows 自啟動項目"),
    }
}
fn set(expected: bool, next: bool) -> Result<()> {
    if state()? != expected {
        return Err("自啟動狀態已變更，請重新啟動程式");
    }
    let value = executable()?;
    let name = wide(NAME);
    let mut key = null_mut();
    // Only the dedicated current-user value is changed, never another installation's command.
    unsafe {
        if RegCreateKeyExW(
            HKEY_CURRENT_USER,
            wide(RUN).as_ptr(),
            0,
            null(),
            0,
            KEY_SET_VALUE,
            null(),
            &mut key,
            null_mut(),
        ) != ERROR_SUCCESS
        {
            return Err("無法開啟使用者自啟動設定");
        }
        let rc = if next {
            RegSetValueExW(
                key,
                name.as_ptr(),
                0,
                REG_SZ,
                value.as_ptr().cast(),
                (value.len() * 2) as u32,
            )
        } else {
            RegDeleteValueW(key, name.as_ptr())
        };
        RegCloseKey(key);
        if rc != ERROR_SUCCESS {
            return Err("修改 Windows 自啟動失敗");
        }
    }
    Ok(())
}
fn transaction(
    before: bool,
    after: bool,
    update: impl Fn(bool, bool) -> Result<()>,
    save: impl FnOnce() -> Result<()>,
) -> Result<()> {
    if before == after {
        return save();
    }
    update(before, after)?;
    if let Err(err) = save() {
        update(after, before).map_err(|_| "設定儲存失敗，請檢查 Windows 自啟動狀態")?;
        return Err(err);
    }
    Ok(())
}
pub(super) fn save(before: bool, after: bool, commit: impl FnOnce() -> Result<()>) -> Result<()> {
    if before != after
        && matches!(
            std::env::args().nth(1).as_deref(),
            Some("--demo" | "--ui-smoke")
        )
    {
        return Err("示範模式無法設定 Windows 自啟動");
    }
    transaction(before, after, set, commit)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn own_command_only() {
        let cmd = command(Path::new(r"C:\path with spaces\中文\v2rayn-rs.exe")).unwrap();
        assert_eq!(cmd, wide(r#""C:\path with spaces\中文\v2rayn-rs.exe""#));
        assert_eq!(classify(None, &cmd), Ok(false));
        assert_eq!(classify(Some(&cmd), &cmd), Ok(true));
        assert!(classify(Some(&wide("other.exe")), &cmd).is_err());
    }
    #[test]
    fn mock_save_rolls_back() {
        let calls = std::cell::RefCell::new(Vec::new());
        let apply = |old, new| {
            calls.borrow_mut().push((old, new));
            Ok(())
        };
        assert!(transaction(false, true, apply, || Err("failed")).is_err());
        assert_eq!(*calls.borrow(), [(false, true), (true, false)]);
        calls.borrow_mut().clear();
        assert!(transaction(true, true, apply, || Ok(())).is_ok());
        assert!(calls.borrow().is_empty())
    }
}
