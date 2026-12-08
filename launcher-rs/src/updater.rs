//! A native `fastrsc-cli` updating itself (docs/launcher.md §6.8): the release read and recorded as the Java launcher
//! reads it, a newer version's file for this system downloaded beside the running program, checked, swapped in place,
//! and run in this one's place as a child this one waits for. Inside a macOS app the whole app is swapped instead
//! (§6.9, `package`).

use crate::places::Places;
use crate::release::{self, Artifact, Release, Seen};
use crate::site::SiteApi;
use std::path::{Path, PathBuf};

/// Set in the environment of a program handed over to: the version that started it.
pub const HANDED_OVER: &str = "FASTRSC_LAUNCHER_HANDED_OVER";

/// Whether this build is a source build, which never updates itself.
pub fn source_build(version: &str) -> bool {
    !release::is_release(version)
}

/// What a source build says of `latest` in place of updating to it.
pub fn source_build_line(latest: &Release) -> String {
    format!(
        "Source build; the latest release is {}.",
        latest.launcher.as_ref().map(|l| l.version.clone()).unwrap_or_else(|| latest.tag.clone())
    )
}

/// The latest release fetched, checked against `trusted` and the newest taken before, recorded and saved.
pub async fn take(api: &SiteApi, trusted: &[Vec<u8>], places: &Places) -> Result<Release, String> {
    let seen = Seen::read(&places.seen_file())?;
    let manifest = api.download(release::FILE, release::MAX_BYTES).await.map_err(|e| e.to_string())?;
    let sig_bytes = api.download(release::SIGNATURE, 4096).await.map_err(|e| e.to_string())?;
    let sig: String = sig_bytes.iter().map(|b| if b.is_ascii() { *b as char } else { '\u{FFFD}' }).collect();
    let r = release::verify(&manifest, &sig, trusted, &seen)?;
    Seen::of(&r, &manifest).write(&places.seen_file()).map_err(|e| {
        format!(
            "The release {} is not taken: its record could not be written ({}): {}",
            r.serial,
            places.seen_file().display(),
            e
        )
    })?;
    std::fs::create_dir_all(&places.data).map_err(|e| crate::files::message(&e, &places.data))?;
    std::fs::write(places.release_file(), &manifest).map_err(|e| crate::files::message(&e, &places.release_file()))?;
    let sig_file = places.data.join(release::SIGNATURE);
    std::fs::write(&sig_file, sig.as_bytes()).map_err(|e| crate::files::message(&e, &sig_file))?;
    Ok(r)
}

/// The release taken last, verified again; None for none.
pub fn cached(places: &Places, trusted: &[Vec<u8>]) -> Option<Release> {
    let manifest = std::fs::read(places.release_file()).ok()?;
    let sig = std::fs::read(places.data.join(release::SIGNATURE)).ok()?;
    if !sig.is_ascii() {
        return None;
    }
    let seen = Seen::read(&places.seen_file()).ok()?;
    release::verify(&manifest, &String::from_utf8_lossy(&sig), trusted, &seen).ok()
}

/// The version of `r`'s launcher newer than `own`; None for none, and for a source build.
pub fn newer(r: &Release, own: &str) -> Option<String> {
    if source_build(own) {
        return None;
    }
    let l = r.launcher.as_ref()?;
    if release::newer(Some(&l.version), Some(own)) { Some(l.version.clone()) } else { None }
}

/// The native file of `r`'s launcher for this program's own system.
pub fn native(r: &Release) -> Option<Artifact> {
    let l = r.launcher.as_ref()?;
    l.natives.iter().find(|a| a.os == crate::platform::os() && a.arch == crate::platform::arch()).cloned()
}

/// The running program, links followed.
pub fn own_program() -> Result<PathBuf, String> {
    let p = std::env::current_exe().map_err(|e| e.to_string())?;
    Ok(plain(std::fs::canonicalize(&p).unwrap_or(p)))
}

/// A path on a drive as Windows writes it: `canonicalize`'s `\\?\C:\…` without its prefix, so a program started by it
/// is named as any other; the rest as it is.
fn plain(p: PathBuf) -> PathBuf {
    let s = p.to_string_lossy();
    match s.strip_prefix(r"\\?\") {
        Some(rest) if rest.as_bytes().get(1) == Some(&b':') && rest.as_bytes()[0].is_ascii_alphabetic() => {
            PathBuf::from(rest)
        }
        _ => p,
    }
}

/// The archive `a` downloaded and checked, written beside `program`, made the one program it holds
/// (`package::program_in_place`), made executable, and swapped in place of it.
pub async fn install(api: &SiteApi, a: &Artifact, program: &Path, own: &str) -> Result<(), String> {
    let bytes = crate::package::fetch_checked(api, a).await?;
    let dir = program.parent().ok_or_else(|| "the program has no folder".to_string())?;
    let name = program.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let (tmp, mut f) =
        crate::files::temp_file(dir, &format!(".{}", name), ".new").map_err(|e| crate::files::message(&e, dir))?;
    let r = (|| -> Result<(), String> {
        use std::io::Write;
        f.write_all(&bytes).map_err(|e| crate::files::message(&e, &tmp))?;
        drop(f);
        crate::package::program_in_place(&a.asset, &tmp)?;
        place(&tmp, program, own).map_err(|e| crate::files::message(&e, program))
    })();
    if r.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    r
}

/// `new`, a checked file beside `program`, made executable and renamed over it: on Windows, which cannot replace a
/// running program but can rename it, `program` renamed aside to `<name>.<own>.old` first (`delete_old`), the rename
/// undone if the new file's fails.
pub fn place(new: &Path, program: &Path, own: &str) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(new, std::fs::Permissions::from_mode(0o755))?;
    }
    swap(new, program, own)
}

#[cfg(not(windows))]
fn swap(new: &Path, program: &Path, _own: &str) -> std::io::Result<()> {
    std::fs::rename(new, program)
}

#[cfg(windows)]
fn swap(new: &Path, program: &Path, own: &str) -> std::io::Result<()> {
    let name = program.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let old = program.with_file_name(format!("{}.{}.old", name, own));
    let _ = std::fs::remove_file(&old);
    std::fs::rename(program, &old)?;
    if let Err(e) = std::fs::rename(new, program) {
        let _ = std::fs::rename(&old, program);
        return Err(e);
    }
    Ok(())
}

/// Every `<name>.*.old` beside the program that is not running deleted: a Windows update's leftovers.
pub fn delete_old(program: &Path) {
    let (Some(dir), Some(name)) = (program.parent(), program.file_name()) else { return };
    let prefix = format!("{}.", name.to_string_lossy());
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for e in entries.flatten() {
        let n = e.file_name().to_string_lossy().into_owned();
        if n.starts_with(&prefix) && n.ends_with(".old") {
            // A program still running is locked on Windows: its removal fails, and the next start tries again.
            let _ = std::fs::remove_file(e.path());
        }
    }
}

/// The new program started with this one's arguments, the old version in its environment; its exit status once it ends.
/// Stopped, this one stops it and ends with its status.
pub async fn run_successor(program: &Path, args: &[String], own: &str) -> Option<i32> {
    let mut cmd = tokio::process::Command::new(program);
    cmd.args(args).env(HANDED_OVER, own).kill_on_drop(false);
    // Its own process group, so a Ctrl-Break this one sends reaches it alone.
    #[cfg(windows)]
    cmd.creation_flags(0x0000_0200);
    let mut child = cmd.spawn().ok()?;
    let pid = child.id();
    crate::signals::hook();
    tokio::select! {
        s = child.wait() => Some(status(s.ok())),
        _ = crate::signals::stopped() => {
            stop(pid);
            Some(status(child.wait().await.ok()))
        }
    }
}

/// The exit status a shell gives a program: its code, 128 and the signal's number for one a signal ended, else 1.
fn status(s: Option<std::process::ExitStatus>) -> i32 {
    let Some(s) = s else { return 1 };
    if let Some(c) = s.code() {
        return c;
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        if let Some(n) = s.signal() {
            return 128 + n;
        }
    }
    1
}

#[cfg(unix)]
fn stop(pid: Option<u32>) {
    if let Some(p) = pid {
        unsafe {
            libc::kill(p as i32, libc::SIGTERM);
        }
    }
}

#[cfg(windows)]
fn stop(pid: Option<u32>) {
    use windows_sys::Win32::System::Console::{CTRL_BREAK_EVENT, GenerateConsoleCtrlEvent};
    if let Some(p) = pid {
        unsafe {
            GenerateConsoleCtrlEvent(CTRL_BREAK_EVENT, p);
        }
    }
}

/// A program handed over to ends when the one that started it does, however that one ended.
pub fn end_with_parent() {
    if std::env::var_os(HANDED_OVER).is_some() {
        watch_parent();
    }
}

/// This program stopped, as a stop signal stops it, once its parent has ended.
pub fn watch_parent() {
    #[cfg(windows)]
    std::thread::spawn(|| {
        if let Some(parent) = windows_parent() {
            use windows_sys::Win32::Foundation::CloseHandle;
            use windows_sys::Win32::System::Threading::{
                INFINITE, OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject,
            };
            unsafe {
                let h = OpenProcess(PROCESS_SYNCHRONIZE, 0, parent);
                if h.is_null() {
                    crate::signals::stop_now(1);
                    return;
                }
                WaitForSingleObject(h, INFINITE);
                CloseHandle(h);
            }
        }
        crate::signals::stop_now(1);
    });
    #[cfg(unix)]
    {
        let parent = unsafe { libc::getppid() };
        std::thread::spawn(move || {
            loop {
                std::thread::sleep(std::time::Duration::from_millis(250));
                if unsafe { libc::getppid() } != parent {
                    crate::signals::stop_now(1);
                    return;
                }
            }
        });
    }
}

/// This process's parent's id, from the system's process list.
#[cfg(windows)]
fn windows_parent() -> Option<u32> {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
    };
    let me = std::process::id();
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            return None;
        }
        let mut e: PROCESSENTRY32W = std::mem::zeroed();
        e.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut found = None;
        if Process32FirstW(snap, &mut e) != 0 {
            loop {
                if e.th32ProcessID == me {
                    found = Some(e.th32ParentProcessID);
                    break;
                }
                if Process32NextW(snap, &mut e) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snap);
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drive_path_loses_canonicalize_s_prefix_and_others_keep_theirs() {
        assert_eq!(plain(PathBuf::from(r"\\?\D:\a\FastRSC.exe")), PathBuf::from(r"D:\a\FastRSC.exe"));
        assert_eq!(plain(PathBuf::from(r"\\?\UNC\host\share\x.exe")), PathBuf::from(r"\\?\UNC\host\share\x.exe"));
        assert_eq!(plain(PathBuf::from("/opt/fastrsc/FastRSC")), PathBuf::from("/opt/fastrsc/FastRSC"));
    }
}
