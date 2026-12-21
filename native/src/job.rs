//! The parent owns the only job handle. Windows closes it even on abnormal exit.
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use windows_sys::Win32::System::JobObjects::*;

pub fn attach(child: &std::process::Child) -> std::io::Result<OwnedHandle> {
    // SAFETY: unnamed, non-inheritable handle. All pointers refer to live values
    // for the duration of the call. OwnedHandle closes the job exactly once.
    unsafe {
        let handle = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        if handle.is_null() {
            return Err(std::io::Error::last_os_error());
        }
        let job = OwnedHandle::from_raw_handle(handle);
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        if SetInformationJobObject(
            handle,
            JobObjectExtendedLimitInformation,
            (&limits as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
            std::mem::size_of_val(&limits) as u32,
        ) == 0
            || AssignProcessToJobObject(handle, child.as_raw_handle()) == 0
        {
            return Err(std::io::Error::last_os_error());
        }
        Ok(job)
    }
}
#[test]
fn parent_handle_controls_lifetime() {
    const NAME: &str = "V2RAYN_RS_JOB_TEST_CHILD";
    if std::env::var_os(NAME).is_some() {
        println!("CHILD_READY");
        std::thread::sleep(std::time::Duration::from_secs(12));
        return;
    }
    let mut child = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--nocapture",
            "--exact",
            "job::parent_handle_controls_lifetime",
        ])
        .env(NAME, "1")
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let job = attach(&child).unwrap();
    use std::io::BufRead;
    let mut lines = std::io::BufReader::new(child.stdout.take().unwrap()).lines();
    assert!(lines.any(|line| line.unwrap().contains("CHILD_READY")));
    assert!(child.try_wait().unwrap().is_none());
    drop(job);
    for _ in 0..100 {
        if child.try_wait().unwrap().is_some() {
            // Closing a Windows job may yield exit code zero. The child was sleeping for 12s.
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let _ = child.kill();
    let _ = child.wait();
    panic!("Child outlived job")
}
