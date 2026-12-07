use std::path::Path;
#[cfg(target_os = "windows")]
use std::path::PathBuf;
use std::process::Stdio;

use crate::sys;

/// True when the Cursor IDE main process is running.
///
/// macOS uses `killall -s` (dry run) matching the exact process name `Cursor`;
/// `pgrep` often cannot see the Electron main process on recent macOS versions.
/// Windows uses `tasklist` filtered to `Cursor.exe`. Helper processes are not
/// matched on either platform. Multi Cursor's own binary is `multi-cursor`, so
/// it is safe.
pub fn cursor_running() -> bool {
    #[cfg(target_os = "windows")]
    {
        let output = sys::command("tasklist")
            .args(["/FI", "IMAGENAME eq Cursor.exe", "/NH"])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .output();
        return match output {
            Ok(out) if out.status.success() => {
                let text = String::from_utf8_lossy(&out.stdout);
                text.lines()
                    .any(|l| l.to_ascii_lowercase().contains("cursor.exe"))
            }
            _ => false,
        };
    }

    #[cfg(not(target_os = "windows"))]
    {
        let output = sys::command("killall")
            .args(["-s", "Cursor"])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .output();
        match output {
            Ok(out) if out.status.success() => {
                let text = String::from_utf8_lossy(&out.stdout);
                // Dry-run lines look like: `kill -term 12345`
                text.lines().any(|l| l.contains("kill "))
            }
            _ => false,
        }
    }
}

/// Ask Cursor to quit; returns immediately without waiting for exit.
pub fn request_quit_cursor() -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        // CloseMainWindow sends WM_CLOSE, letting Cursor shut down gracefully.
        let script = "Get-Process -Name Cursor -ErrorAction SilentlyContinue | ForEach-Object { $_.CloseMainWindow() | Out-Null }";
        let _ = sys::command("powershell")
            .args(["-NoProfile", "-Command", script])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        return Ok(());
    }

    #[cfg(not(target_os = "windows"))]
    {
        let _ = sys::command("osascript")
            .args(["-e", "tell application \"Cursor\" to quit"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        Ok(())
    }
}

/// Force-kill Cursor processes (non-blocking spawn).
pub fn force_quit_cursor() -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        let _ = sys::command("taskkill")
            .args(["/F", "/T", "/IM", "Cursor.exe"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        return Ok(());
    }

    #[cfg(not(target_os = "windows"))]
    {
        let _ = sys::command("killall")
            .arg("Cursor")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        Ok(())
    }
}

/// Launch Cursor with its default data paths.
///
/// macOS opens the configured `.app` bundle via Launch Services; Windows starts
/// the configured `Cursor.exe` directly (resolving common install locations if
/// the configured value is just a name or no longer exists).
pub fn launch_cursor(app_path: &str) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        let exe = resolve_cursor_exe(app_path)?;
        sys::command(&exe)
            .spawn()
            .map_err(|e| format!("Failed to launch Cursor: {e}"))?;
        return Ok(());
    }

    #[cfg(not(target_os = "windows"))]
    {
        if !Path::new(app_path).exists() {
            return Err(format!("Cursor app not found at {app_path}"));
        }
        // `open` returns as soon as Launch Services accepts the request.
        let status = sys::command("open")
            .arg(app_path)
            .status()
            .map_err(|e| format!("Failed to launch Cursor: {e}"))?;
        if status.success() {
            Ok(())
        } else {
            Err("open failed to launch Cursor".to_string())
        }
    }
}

/// Resolve the Cursor executable on Windows from config, PATH, or known installs.
#[cfg(target_os = "windows")]
fn resolve_cursor_exe(configured: &str) -> Result<PathBuf, String> {
    let configured = configured.trim().trim_matches('"');

    if !configured.is_empty() {
        let candidate = PathBuf::from(configured);
        if candidate.is_absolute() && candidate.exists() {
            return Ok(candidate);
        }
        // Bare name like `Cursor.exe`: resolve through PATH using `where`.
        if !candidate.is_absolute() && candidate.components().count() == 1 {
            if let Ok(out) = sys::command("where").arg(configured).output() {
                if out.status.success() {
                    if let Some(line) = String::from_utf8_lossy(&out.stdout).lines().next() {
                        let found = line.trim();
                        if !found.is_empty() && Path::new(found).exists() {
                            return Ok(PathBuf::from(found));
                        }
                    }
                }
            }
        }
    }

    let mut candidates: Vec<PathBuf> = Vec::new();
    for var in ["LOCALAPPDATA", "PROGRAMFILES", "PROGRAMFILES(X86)"] {
        if let Some(base) = std::env::var_os(var).filter(|v| !v.is_empty()) {
            let base = PathBuf::from(base);
            candidates.push(base.join("Programs").join("Cursor").join("Cursor.exe"));
            candidates.push(base.join("Cursor").join("Cursor.exe"));
        }
    }
    for found in candidates {
        if found.exists() {
            return Ok(found);
        }
    }

    Err(format!(
        "Cursor executable not found (configured: {configured:?}). Set \"cursorAppPath\" to the full path of Cursor.exe in ~/.multi-cursor/config.json."
    ))
}
