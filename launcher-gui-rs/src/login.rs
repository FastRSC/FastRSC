//! Start at login on this system (docs/launcher.md §6.10), the entries launcher-rs's `login_item`: the XDG autostart
//! entry (the Linux tar.gz), the `Run` key's value (Windows), the app as a login item by `SMAppService` (macOS 13 and
//! later; a LaunchAgent before), and inside the Flatpak the Background portal, which writes the entry on the host. Each
//! starts the window in the tray: with `--hidden`, or, as macOS's login item, launched as one (`mac`).

use fastrsc_cli::login_item::{self, FileEntry, Fix};
use std::path::{Path, PathBuf};

/// What the settings say of a request.
pub const TURNED_ON: &str = "Turned on.";
pub const TURNED_OFF: &str = "Turned off.";
pub const NOT_ALLOWED: &str = "Not allowed.";
pub const STILL_ON: &str = "Not turned off.";
pub const MOVE_FIRST: &str = "Move FastRSC to Applications first.";
pub const APPROVE: &str = "Allow FastRSC in System Settings > Login Items.";

/// Set for the app moved into Applications by one that started at login: the copy turns it on for itself.
pub const MOVED: &str = "FASTRSC_LAUNCHER_START_AT_LOGIN";

/// Start at login as the system has it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    On,
    Off,
    /// Registered, waiting for the user to allow it in System Settings (macOS): off until then.
    Approval,
    /// The system cannot be asked: the settings offer Turn on and Turn off instead.
    Unknown,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Item {
    File(FileEntry),
    Registry,
    /// The Background portal.
    Portal,
    /// macOS's `SMAppService.mainApp`.
    MainApp,
}

impl Item {
    /// This system's, for the package the window runs from.
    pub fn current() -> Item {
        let home = fastrsc_cli::platform::home_dir();
        if fastrsc_cli::package::of(&own()) == fastrsc_cli::package::Package::Flatpak {
            Item::Portal
        } else if cfg!(windows) {
            Item::Registry
        } else if cfg!(target_os = "macos") {
            if mac::available() {
                Item::MainApp
            } else {
                Item::File(FileEntry::LaunchAgent(login_item::launch_agent_file(&home)))
            }
        } else {
            let config = login_item::config_home(&|k| std::env::var(k).ok(), &home);
            Item::File(FileEntry::Autostart(login_item::autostart_file(&config)))
        }
    }

    /// Whether `own` starts at login, as the system has it. A LaunchAgent the user turned off in System Settings looks
    /// as one turned on, and the portal cannot be asked: neither is read.
    pub fn state(&self, own: &Path) -> State {
        let on = |b: bool| if b { State::On } else { State::Off };
        match self {
            Item::File(FileEntry::Autostart(f)) => on(FileEntry::Autostart(f.clone()).starts(own)),
            Item::File(FileEntry::LaunchAgent(_)) | Item::Portal => State::Unknown,
            Item::Registry => on(registry::starts(own)),
            Item::MainApp => match mac::status() {
                Some(mac::ENABLED) => State::On,
                Some(mac::REQUIRES_APPROVAL) => State::Approval,
                _ => State::Off,
            },
        }
    }

    /// Whether the request waits for an answer (the portal's question), so is made off the window's thread.
    pub fn asks(&self) -> bool {
        matches!(self, Item::Portal | Item::MainApp)
    }

    /// `own` started at login, or not: whether it does now, as far as the request says, or what failed.
    pub fn set(&self, own: &Path, on: bool) -> Result<bool, String> {
        if on && login_item::translocated(own) && matches!(self, Item::File(_) | Item::MainApp) {
            return Err(MOVE_FIRST.into());
        }
        match self {
            Item::File(e) => {
                if on {
                    e.write(own)?;
                } else {
                    e.remove()?;
                }
                Ok(e.starts(own))
            }
            Item::Registry => registry::set(own, on).map(|_| registry::starts(own)),
            Item::Portal => request_background(on),
            Item::MainApp => mac::set(on).map(|_| mac::status() == Some(mac::ENABLED)),
        }
    }

    /// Before the app of `program` moves into Applications (`move_offer`): whether it starts at login, for the copy to
    /// turn it on for itself (`MOVED`). macOS's login item names the app where it is, so it is let go here.
    pub fn leaving(&self, program: &Path) -> bool {
        match self {
            Item::File(e) => e.starts(program),
            Item::MainApp => {
                let on = matches!(mac::status(), Some(mac::ENABLED | mac::REQUIRES_APPROVAL));
                if on && let Err(m) = mac::set(false) {
                    fastrsc_cli::warn(&format!("Start at login could not be let go before the move: {}", m));
                }
                on
            }
            Item::Registry | Item::Portal => false,
        }
    }

    /// The start's check: an entry naming a program that is gone pointed at `own`, or removed; or, in the app moved
    /// into Applications from one that started at login (`moved`), turned on for `own`. macOS's login item follows
    /// updates itself.
    pub fn check(&self, own: &Path, moved: bool) {
        if moved {
            match self.set(own, true) {
                Ok(_) => fastrsc_cli::warn(&format!("Start at login now starts {}", own.display())),
                Err(m) => fastrsc_cli::warn(&format!("Start at login could not be moved: {}", m)),
            }
            return;
        }
        let r = match self {
            Item::File(e) => e.check(own),
            Item::Registry => registry::check(own),
            Item::Portal | Item::MainApp => Ok(Fix::Keep),
        };
        match r {
            Ok(Fix::Keep) => {}
            Ok(Fix::Point) => fastrsc_cli::warn(&format!("Start at login now starts {}", own.display())),
            Ok(Fix::Remove) => fastrsc_cli::warn("Start at login removed: the program it started is gone"),
            Err(m) => fastrsc_cli::warn(&format!("Start at login could not be checked: {}", m)),
        }
    }
}

/// What the settings show after a request for `wanted` came to `r`, the system then having `now`: the line, and whether
/// it is a failure.
pub fn outcome(wanted: bool, r: &Result<bool, String>, now: State) -> (String, bool) {
    match (r, now) {
        (Err(m), _) => (m.clone(), true),
        (Ok(_), State::Approval) => (APPROVE.into(), false),
        (Ok(on), State::Unknown) => match (wanted, *on) {
            (true, true) => (TURNED_ON.into(), false),
            (false, false) => (TURNED_OFF.into(), false),
            (true, false) => (NOT_ALLOWED.into(), true),
            (false, true) => (STILL_ON.into(), true),
        },
        (Ok(_), State::Off) if wanted => (NOT_ALLOWED.into(), true),
        _ => (String::new(), false),
    }
}

/// The window's own program.
pub fn own() -> PathBuf {
    fastrsc_cli::updater::own_program().unwrap_or_default()
}

/// The Background portal asked to start the Flatpak at login with `--hidden`, or not: whether it does now. A refusal
/// is false.
#[cfg(target_os = "linux")]
pub fn request_background(autostart: bool) -> Result<bool, String> {
    portal(autostart).map_err(|e| format!("The system could not be asked: {}", e))
}

#[cfg(not(target_os = "linux"))]
pub fn request_background(_autostart: bool) -> Result<bool, String> {
    Err("no Background portal here".into())
}

#[cfg(target_os = "linux")]
fn portal(autostart: bool) -> zbus::Result<bool> {
    use std::collections::HashMap;
    use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};
    const DESKTOP: &str = "org.freedesktop.portal.Desktop";
    let c = zbus::blocking::Connection::session()?;
    let token = format!("fastrsc{}", fastrsc_cli::files::random_u64() & 0xFFFF_FFFF);
    let sender = c.unique_name().map(|n| n.trim_start_matches(':').replace('.', "_")).unwrap_or_default();
    let path = format!("/org/freedesktop/portal/desktop/request/{}/{}", sender, token);
    // Listened for before the call, which may answer at once.
    let request = zbus::blocking::Proxy::new(&c, DESKTOP, path.as_str(), "org.freedesktop.portal.Request")?;
    let mut responses = request.receive_signal("Response")?;
    let background = zbus::blocking::Proxy::new(
        &c,
        DESKTOP,
        "/org/freedesktop/portal/desktop",
        "org.freedesktop.portal.Background",
    )?;
    let mut options: HashMap<&str, Value> = HashMap::new();
    options.insert("handle_token", Value::from(token.as_str()));
    options.insert("reason", Value::from("Start FastRSC at login"));
    options.insert("autostart", Value::from(autostart));
    options.insert("commandline", Value::from(vec![login_item::FLATPAK_COMMAND, login_item::HIDDEN]));
    let _: OwnedObjectPath = background.call("RequestBackground", &("", options))?;
    let m = responses.next().ok_or_else(|| zbus::Error::Failure("the portal did not answer".into()))?;
    let (response, results): (u32, HashMap<String, OwnedValue>) = m.body().deserialize()?;
    if response != 0 {
        return Ok(false);
    }
    Ok(results.get("autostart").and_then(|v| bool::try_from(v).ok()).unwrap_or(autostart))
}

/// macOS: the app as a login item (`SMAppService.mainApp`, macOS 13 and later), which System Settings' Login Items
/// lists and the user may switch off there; and whether this start is a login item's.
#[cfg(target_os = "macos")]
pub mod mac {
    use objc2::msg_send;
    use objc2::rc::Retained;
    use objc2::runtime::{AnyClass, AnyObject, NSObject};

    #[link(name = "ServiceManagement", kind = "framework")]
    unsafe extern "C" {}

    /// `SMAppServiceStatus`.
    pub const NOT_REGISTERED: isize = 0;
    pub const ENABLED: isize = 1;
    pub const REQUIRES_APPROVAL: isize = 2;
    pub const NOT_FOUND: isize = 3;

    fn class() -> Option<&'static AnyClass> {
        AnyClass::get(c"SMAppService")
    }

    fn service() -> Option<Retained<AnyObject>> {
        let c = class()?;
        unsafe { msg_send![c, mainAppService] }
    }

    pub fn available() -> bool {
        service().is_some()
    }

    pub fn status() -> Option<isize> {
        let s = service()?;
        Some(unsafe { msg_send![&*s, status] })
    }

    fn text(o: &AnyObject) -> String {
        unsafe {
            let d: Option<Retained<AnyObject>> = msg_send![o, localizedDescription];
            let Some(d) = d else { return "no reason given".into() };
            let c: *const std::ffi::c_char = msg_send![&*d, UTF8String];
            if c.is_null() { String::new() } else { std::ffi::CStr::from_ptr(c).to_string_lossy().into_owned() }
        }
    }

    /// Registered as a login item, or not. Unregistering one that is not is no failure.
    pub fn set(on: bool) -> Result<(), String> {
        let s = service().ok_or("no SMAppService")?;
        let r: Result<(), Retained<NSObject>> = unsafe {
            if on { msg_send![&*s, registerAndReturnError: _] } else { msg_send![&*s, unregisterAndReturnError: _] }
        };
        match r {
            Ok(()) => Ok(()),
            Err(_) if !on && !matches!(status(), Some(ENABLED | REQUIRES_APPROVAL)) => Ok(()),
            Err(e) => Err(text(&e)),
        }
    }

    /// System Settings opened at Login Items.
    pub fn open_login_items() {
        if let Some(c) = class() {
            let _: () = unsafe { msg_send![c, openSystemSettingsLoginItems] };
        }
    }

    fn code(c: &[u8; 4]) -> u32 {
        u32::from_be_bytes(*c)
    }

    /// Whether the app was launched as a login item: the Apple event that opened it (`oapp`) says so
    /// (`keyAEPropData` = `keyAELaunchedAsLogInItem`). Read while that event is handled, which `applicationDidFinishLaunching`
    /// and winit's `resumed` are.
    pub fn launched_as_login_item() -> bool {
        let Some(m) = AnyClass::get(c"NSAppleEventManager") else { return false };
        unsafe {
            let m: Option<Retained<AnyObject>> = msg_send![m, sharedAppleEventManager];
            let Some(m) = m else { return false };
            let e: Option<Retained<AnyObject>> = msg_send![&*m, currentAppleEvent];
            let Some(e) = e else { return false };
            let id: u32 = msg_send![&*e, eventID];
            if id != code(b"oapp") {
                return false;
            }
            let p: Option<Retained<AnyObject>> = msg_send![&*e, paramDescriptorForKeyword: code(b"prdt")];
            let Some(p) = p else { return false };
            let v: u32 = msg_send![&*p, enumCodeValue];
            v == code(b"lgit")
        }
    }

    /// `--login-item-check`: the login item registered and unregistered, each step's outcome printed.
    pub fn check_registration() {
        let name = |s: Option<isize>| match s {
            Some(NOT_REGISTERED) => "notRegistered".to_string(),
            Some(ENABLED) => "enabled".into(),
            Some(REQUIRES_APPROVAL) => "requiresApproval".into(),
            Some(NOT_FOUND) => "notFound".into(),
            Some(n) => n.to_string(),
            None => "no SMAppService".into(),
        };
        let done = |r: Result<(), String>| r.map(|_| "ok".to_string()).unwrap_or_else(|e| format!("failed: {}", e));
        fastrsc_cli::say(&format!("login item: {}", name(status())));
        fastrsc_cli::say(&format!("register: {}", done(set(true))));
        fastrsc_cli::say(&format!("login item: {}", name(status())));
        fastrsc_cli::say(&format!("unregister: {}", done(set(false))));
        fastrsc_cli::say(&format!("login item: {}", name(status())));
    }
}

#[cfg(not(target_os = "macos"))]
pub mod mac {
    pub const ENABLED: isize = 1;
    pub const REQUIRES_APPROVAL: isize = 2;

    pub fn available() -> bool {
        false
    }

    pub fn status() -> Option<isize> {
        None
    }

    pub fn set(_on: bool) -> Result<(), String> {
        Err("no SMAppService here".into())
    }

    pub fn open_login_items() {}

    pub fn launched_as_login_item() -> bool {
        false
    }

    pub fn check_registration() {
        fastrsc_cli::say("login item: no SMAppService here");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_says_what_came_of_it() {
        let ok = |b: bool| -> Result<bool, String> { Ok(b) };
        assert_eq!(outcome(true, &ok(true), State::Unknown), (TURNED_ON.into(), false));
        assert_eq!(outcome(false, &ok(false), State::Unknown), (TURNED_OFF.into(), false));
        assert_eq!(outcome(true, &ok(false), State::Unknown), (NOT_ALLOWED.into(), true));
        assert_eq!(outcome(false, &ok(true), State::Unknown), (STILL_ON.into(), true));
        assert_eq!(outcome(true, &Err("x: denied".into()), State::Off), ("x: denied".into(), true));
        assert_eq!(outcome(true, &ok(false), State::Approval), (APPROVE.into(), false));
        assert_eq!(outcome(true, &ok(true), State::On), (String::new(), false));
        assert_eq!(outcome(false, &ok(false), State::Off), (String::new(), false));
        assert_eq!(outcome(true, &ok(false), State::Off), (NOT_ALLOWED.into(), true));
    }
}

#[cfg(windows)]
mod registry {
    use fastrsc_cli::login_item::{self, APPROVED_KEY, Fix, RUN_KEY, RUN_NAME};
    use std::path::{Path, PathBuf};
    use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
    use windows_sys::Win32::System::Registry::{
        HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_BINARY, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW,
    };

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn get(key: &str, name: &str, flags: u32) -> Option<Vec<u8>> {
        let (k, n) = (wide(key), wide(name));
        let mut size = 0u32;
        let read = |data: *mut core::ffi::c_void, size: &mut u32| unsafe {
            RegGetValueW(HKEY_CURRENT_USER, k.as_ptr(), n.as_ptr(), flags, std::ptr::null_mut(), data, size)
        };
        if read(std::ptr::null_mut(), &mut size) != ERROR_SUCCESS {
            return None;
        }
        let mut buf = vec![0u8; size as usize];
        if read(buf.as_mut_ptr().cast(), &mut size) != ERROR_SUCCESS {
            return None;
        }
        buf.truncate(size as usize);
        Some(buf)
    }

    fn delete(key: &str, name: &str) -> Result<(), String> {
        let (k, n) = (wide(key), wide(name));
        match unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, k.as_ptr(), n.as_ptr()) } {
            ERROR_SUCCESS | ERROR_FILE_NOT_FOUND => Ok(()),
            e => Err(format!("HKCU\\{}\\{}: error {}", key, name, e)),
        }
    }

    /// The program the `Run` value names, whether Task Manager has it on or off.
    fn named() -> Option<PathBuf> {
        let b = get(RUN_KEY, RUN_NAME, RRF_RT_REG_SZ)?;
        let units: Vec<u16> =
            b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&u| u != 0).collect();
        login_item::run_value_program(&String::from_utf16_lossy(&units))
    }

    fn point(own: &Path) -> Result<(), String> {
        let (k, n) = (wide(RUN_KEY), wide(RUN_NAME));
        let v = wide(&login_item::run_value(own));
        let r = unsafe {
            RegSetKeyValueW(HKEY_CURRENT_USER, k.as_ptr(), n.as_ptr(), REG_SZ, v.as_ptr().cast(), (v.len() * 2) as u32)
        };
        if r == ERROR_SUCCESS { Ok(()) } else { Err(format!("HKCU\\{}\\{}: error {}", RUN_KEY, RUN_NAME, r)) }
    }

    pub fn starts(own: &Path) -> bool {
        login_item::approved(get(APPROVED_KEY, RUN_NAME, RRF_RT_REG_BINARY).as_deref())
            && named().is_some_and(|p| login_item::same_program(&p, own))
    }

    /// The value written or deleted, and Task Manager's turning it off with it.
    pub fn set(own: &Path, on: bool) -> Result<(), String> {
        if on { point(own) } else { delete(RUN_KEY, RUN_NAME) }?;
        delete(APPROVED_KEY, RUN_NAME)
    }

    pub fn check(own: &Path) -> Result<Fix, String> {
        let Some(p) = named() else { return Ok(Fix::Keep) };
        let f = login_item::fix(&p, own, &|p| p.exists());
        match f {
            Fix::Keep => {}
            Fix::Point => point(own)?,
            Fix::Remove => delete(RUN_KEY, RUN_NAME)?,
        }
        Ok(f)
    }
}

#[cfg(not(windows))]
mod registry {
    use fastrsc_cli::login_item::Fix;
    use std::path::Path;

    pub fn starts(_own: &Path) -> bool {
        false
    }

    pub fn set(_own: &Path, _on: bool) -> Result<(), String> {
        Err("no registry here".into())
    }

    pub fn check(_own: &Path) -> Result<Fix, String> {
        Ok(Fix::Keep)
    }
}
