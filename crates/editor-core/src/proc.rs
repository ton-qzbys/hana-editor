//! Every child process the core starts goes through [`quiet`] (or [`quiet_std`]): on Windows it sets `CREATE_NO_WINDOW`, so no
//! console window flashes on the user's screen. `tests/no_bare_command.rs` fails on a bare `Command::new` outside this file.
use std::ffi::OsStr;
use std::process::Command;

/// A [`Command`] that never opens a console window (Windows); a plain command elsewhere.
pub fn quiet(program: impl AsRef<OsStr>) -> Command {
    let mut cmd = Command::new(program);
    no_window(&mut cmd);
    cmd
}

/// Applies the same flag to a command built elsewhere.
pub fn no_window(cmd: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    #[cfg(not(windows))]
    let _ = cmd;
}

/// Memory of a process in MB (Linux `/proc`, Windows `GetProcessMemoryInfo` with no child process, Mac `ps`); `None` when unknown.
pub fn process_ram_mb(pid: u32) -> Option<f64> {
    #[cfg(target_os = "linux")]
    {
        let s = std::fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
        let kb: f64 = s.lines().find(|l| l.starts_with("VmRSS:"))?.split_whitespace().nth(1)?.parse().ok()?;
        Some(kb / 1024.0)
    }
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
        use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
        // SAFETY: plain Win32 calls; the handle is closed before returning and the struct is fully sized.
        unsafe {
            let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if h.is_null() {
                return None;
            }
            let mut c: PROCESS_MEMORY_COUNTERS = std::mem::zeroed();
            c.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
            let ok = GetProcessMemoryInfo(h, &mut c, c.cb);
            CloseHandle(h);
            (ok != 0).then_some(c.WorkingSetSize as f64 / (1024.0 * 1024.0))
        }
    }
    #[cfg(not(any(target_os = "linux", windows)))]
    {
        let out = quiet("ps").args(["-o", "rss=", "-p", &pid.to_string()]).output().ok()?;
        String::from_utf8_lossy(&out.stdout).trim().parse::<f64>().ok().map(|k| k / 1024.0)
    }
}
