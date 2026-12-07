//! Platform helpers for spawning helper processes.
//!
//! On Windows a GUI app that starts a console program without
//! `CREATE_NO_WINDOW` opens a visible console window for every call. Multi
//! Cursor polls `tasklist` (and occasionally runs `powershell`/`taskkill`), so
//! all helper spawns go through this module to stay invisible.

use std::ffi::OsStr;
use std::process::Command;

/// Build a [`Command`] that never flashes a console window on Windows.
pub fn command<S: AsRef<OsStr>>(program: S) -> Command {
    #[allow(unused_mut)]
    let mut cmd = Command::new(program);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}
