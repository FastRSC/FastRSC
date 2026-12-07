//! A page in the browser or a folder in the file manager: on Linux `xdg-open`, which inside the Flatpak is
//! flatpak-xdg-utils' portal helper, then `gio open`; on Windows the shell's own opener, then `rundll32`; on macOS
//! `open`. Never on the window's thread: an opener may take seconds.

use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// How long `xdg-open` is waited for; one still running then is an opener in the foreground, taken as opened.
pub const WAIT: Duration = Duration::from_secs(5);

fn quiet(program: &str, args: &[&str]) -> Command {
    let mut c = Command::new(program);
    c.args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    c
}

/// A command run: whether it exited 0, or is still running after `WAIT`.
fn opened(mut c: Command) -> bool {
    let Ok(mut p) = c.spawn() else { return false };
    let end = Instant::now() + WAIT;
    while Instant::now() < end {
        match p.try_wait() {
            Ok(Some(s)) => return s.success(),
            Ok(None) => std::thread::sleep(Duration::from_millis(25)),
            Err(_) => return false,
        }
    }
    std::thread::spawn(move || p.wait());
    true
}

/// `target`, a URL or a folder, opened: whether something took it.
pub fn open(target: &str) -> bool {
    if cfg!(target_os = "macos") {
        opened(quiet("open", &[target]))
    } else if cfg!(windows) {
        shell(target) || quiet("rundll32", &["url.dll,FileProtocolHandler", target]).spawn().is_ok()
    } else {
        opened(quiet("xdg-open", &[target])) || opened(quiet("gio", &["open", target]))
    }
}

/// `target` opened on a thread of its own; `unopened` called there if nothing took it.
pub fn open_later(target: String, unopened: impl FnOnce() + Send + 'static) {
    std::thread::Builder::new()
        .name("open".into())
        .spawn(move || {
            if !open(&target) {
                unopened();
            }
        })
        .expect("a thread");
}

#[cfg(windows)]
fn shell(target: &str) -> bool {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let wide = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let (verb, file) = (wide("open"), wide(target));
    let r = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    r as usize > 32
}

#[cfg(not(windows))]
fn shell(_target: &str) -> bool {
    false
}
