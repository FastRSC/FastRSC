//! The macOS app moved into Applications (docs/launcher.md §6.9), LetsMove's way: an app opened anywhere else (from
//! Downloads, from its disk image, or run by App Translocation from a read-only copy of either) is copied to
//! `/Applications`, or `~/Applications` where that cannot be written, its quarantine mark taken off so that macOS runs it
//! where it is and its updates can swap it; then the original is put in the Trash, or its disk image detached.

use std::path::{Path, PathBuf};

/// The app's name in Applications.
pub const APP_NAME: &str = "FastRSC.app";

/// Where an app runs from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Place {
    /// In `/Applications` or `~/Applications`, at any depth.
    Applications,
    /// From App Translocation's read-only mount of the original (`…/AppTranslocation/<id>/d/<name>.app`).
    Translocated,
    /// On a mounted volume, `/Volumes/<name>`: a disk image's or a drive's.
    Volume,
    /// Anywhere else: Downloads, the desktop.
    Elsewhere,
}

/// Where the app `app` is, for a user whose home is `home`.
pub fn place(app: &Path, home: &Path) -> Place {
    if app.components().any(|c| c.as_os_str() == "AppTranslocation") {
        Place::Translocated
    } else if app.starts_with("/Applications") || app.starts_with(home.join("Applications")) {
        Place::Applications
    } else if app.starts_with("/Volumes") {
        Place::Volume
    } else {
        Place::Elsewhere
    }
}

/// Where the app goes: `/Applications` when the user can write it, else `~/Applications`.
pub fn destination(applications_writable: bool, home: &Path) -> PathBuf {
    if applications_writable {
        Path::new("/Applications").join(APP_NAME)
    } else {
        home.join("Applications").join(APP_NAME)
    }
}

/// Whether `hdiutil info` says a disk image is mounted at `mount`: a line of its device, its partition type and its
/// mount point, tab-separated.
pub fn image_at(info: &str, mount: &Path) -> bool {
    info.lines()
        .filter(|l| l.starts_with("/dev/"))
        .any(|l| l.rsplit('\t').next().is_some_and(|m| Path::new(m.trim_end()) == mount))
}

/// What becomes of the original once the copy runs.
#[derive(Clone, Debug, PartialEq)]
pub enum Leftover {
    /// The disk image mounted there detached.
    Detach(PathBuf),
    /// The app put in the Trash.
    Trash(PathBuf),
    /// Left as it is: a translocated app whose original was not found.
    Keep,
}

/// What becomes of `original`, on the volume mounted at `mount`, given `hdiutil info`'s `images`.
pub fn leftover(original: &Path, mount: Option<&Path>, images: &str, home: &Path) -> Leftover {
    if matches!(place(original, home), Place::Translocated | Place::Applications) {
        return Leftover::Keep;
    }
    match mount {
        Some(m) if image_at(images, m) => Leftover::Detach(m.to_path_buf()),
        _ => Leftover::Trash(original.to_path_buf()),
    }
}

/// What the move did.
#[derive(Clone, Debug, PartialEq)]
pub enum Moved {
    /// A FastRSC runs from the app in Applications already: it was brought forward.
    Forward,
    /// The app copied to `app`, and what becomes of the original once the copy runs.
    Copied { app: PathBuf, leftover: Leftover },
}

/// The app `running`, which this program runs from, moved into Applications: copied there, over an app of that name
/// that nothing runs from, unless one runs from it, which is brought forward instead.
#[cfg(target_os = "macos")]
pub fn move_into_applications(running: &Path) -> Result<Moved, String> {
    let home = crate::platform::home_dir();
    let original = match place(running, &home) {
        Place::Translocated => mac::original(running).unwrap_or_else(|| running.to_path_buf()),
        _ => running.to_path_buf(),
    };
    let to = destination(mac::applications_writable(), &home);
    if mac::runs_from(&to) {
        mac::bring_forward(&to);
        return Ok(Moved::Forward);
    }
    install(running, &to)?;
    let mount = mac::mount_of(&original);
    Ok(Moved::Copied { app: to, leftover: leftover(&original, mount.as_deref(), &mac::images(), &home) })
}

#[cfg(not(target_os = "macos"))]
pub fn move_into_applications(_running: &Path) -> Result<Moved, String> {
    Err("only a macOS app is moved".into())
}

/// The original let go once this program, `pid`, has handed over to the copy: put in the Trash now, or its disk image
/// detached once `pid` has ended (the image is busy while this program runs from it).
#[cfg(target_os = "macos")]
pub fn let_go(l: &Leftover, pid: u32) {
    match l {
        Leftover::Trash(p) => {
            if !mac::trash(p) {
                crate::warn(&format!("{} could not be put in the Trash.", p.display()));
            }
        }
        Leftover::Detach(m) => mac::detach_after(pid, m),
        Leftover::Keep => {}
    }
}

#[cfg(not(target_os = "macos"))]
pub fn let_go(_l: &Leftover, _pid: u32) {}

/// The bundle `from` copied by `ditto` to a new name beside `to`, its quarantine mark taken off every file, and renamed
/// to `to`: swapped with an app already there in one step (`package::swap`), which is then deleted.
#[cfg(target_os = "macos")]
pub fn install(from: &Path, to: &Path) -> Result<(), String> {
    let dir = to.parent().ok_or_else(|| "the destination has no folder".to_string())?;
    std::fs::create_dir_all(dir).map_err(|e| crate::files::message(&e, dir))?;
    let tmp = dir.join(format!(".{}.{}", APP_NAME, crate::files::random_u64() & 0x7FFF_FFFF_FFFF_FFFF));
    let r = (|| {
        let s = std::process::Command::new("/usr/bin/ditto")
            .arg(from)
            .arg(&tmp)
            .status()
            .map_err(|e| format!("ditto: {}", e))?;
        if !s.success() {
            return Err(format!("ditto could not copy the app ({})", s));
        }
        mac::unquarantine(&tmp).map_err(|e| crate::files::message(&e, &tmp))?;
        if std::fs::symlink_metadata(to).is_ok() {
            crate::package::swap(&tmp, to).map_err(|e| crate::files::message(&e, to))?;
        } else {
            std::fs::rename(&tmp, to).map_err(|e| crate::files::message(&e, to))?;
        }
        Ok(())
    })();
    let _ = std::fs::remove_dir_all(&tmp);
    r
}

#[cfg(target_os = "macos")]
mod mac {
    use std::ffi::{CString, OsStr, c_char, c_void};
    use std::os::unix::ffi::OsStrExt;
    use std::path::{Path, PathBuf};

    const QUARANTINE: &std::ffi::CStr = c"com.apple.quarantine";

    fn c_path(p: &Path) -> std::io::Result<CString> {
        Ok(CString::new(p.as_os_str().as_bytes())?)
    }

    /// The framework at `path` loaded (it stays), and its symbol `name`; None where either is missing.
    fn symbol(path: &std::ffi::CStr, name: &std::ffi::CStr) -> Option<*mut c_void> {
        let lib = unsafe { libc::dlopen(path.as_ptr(), libc::RTLD_LAZY) };
        if lib.is_null() {
            return None;
        }
        let s = unsafe { libc::dlsym(lib, name.as_ptr()) };
        (!s.is_null()).then_some(s)
    }

    const CORE_FOUNDATION: &std::ffi::CStr = c"/System/Library/Frameworks/CoreFoundation.framework/CoreFoundation";
    const FOUNDATION: &std::ffi::CStr = c"/System/Library/Frameworks/Foundation.framework/Foundation";
    const SECURITY: &std::ffi::CStr = c"/System/Library/Frameworks/Security.framework/Security";

    type CfUrl = *const c_void;

    /// A file URL of `p`, released by `release`.
    struct Url {
        url: CfUrl,
        release: unsafe extern "C" fn(*const c_void),
    }

    impl Url {
        fn of(p: &Path) -> Option<Url> {
            let create: unsafe extern "C" fn(*const c_void, *const u8, isize, u8) -> CfUrl =
                unsafe { std::mem::transmute(symbol(CORE_FOUNDATION, c"CFURLCreateFromFileSystemRepresentation")?) };
            let release: unsafe extern "C" fn(*const c_void) =
                unsafe { std::mem::transmute(symbol(CORE_FOUNDATION, c"CFRelease")?) };
            let b = p.as_os_str().as_bytes();
            let url = unsafe { create(std::ptr::null(), b.as_ptr(), b.len() as isize, 1) };
            (!url.is_null()).then_some(Url { url, release })
        }

        fn path(url: CfUrl) -> Option<PathBuf> {
            let get: unsafe extern "C" fn(CfUrl, u8, *mut u8, isize) -> u8 =
                unsafe { std::mem::transmute(symbol(CORE_FOUNDATION, c"CFURLGetFileSystemRepresentation")?) };
            let mut buf = vec![0u8; 4096];
            if unsafe { get(url, 1, buf.as_mut_ptr(), buf.len() as isize) } == 0 {
                return None;
            }
            let n = buf.iter().position(|&b| b == 0)?;
            Some(PathBuf::from(OsStr::from_bytes(&buf[..n])))
        }
    }

    impl Drop for Url {
        fn drop(&mut self) {
            unsafe { (self.release)(self.url) }
        }
    }

    /// The original of a translocated app: `SecTranslocateCreateOriginalPathForURL`, looked up at run time as LetsMove
    /// does; None where the system has none or it fails.
    pub fn original(app: &Path) -> Option<PathBuf> {
        let f: unsafe extern "C" fn(CfUrl, *mut *const c_void) -> CfUrl =
            unsafe { std::mem::transmute(symbol(SECURITY, c"SecTranslocateCreateOriginalPathForURL")?) };
        let url = Url::of(app)?;
        let o = unsafe { f(url.url, std::ptr::null_mut()) };
        if o.is_null() {
            return None;
        }
        let o = Url { url: o, release: url.release };
        Url::path(o.url)
    }

    pub fn applications_writable() -> bool {
        unsafe { libc::access(c"/Applications".as_ptr(), libc::W_OK) == 0 }
    }

    /// Whether a process other than this one runs a program inside the bundle `app`.
    pub fn runs_from(app: &Path) -> bool {
        let n = unsafe { libc::proc_listallpids(std::ptr::null_mut(), 0) };
        if n <= 0 {
            return false;
        }
        let mut pids = vec![0 as libc::c_int; n as usize + 64];
        let size = (pids.len() * std::mem::size_of::<libc::c_int>()) as libc::c_int;
        let n = unsafe { libc::proc_listallpids(pids.as_mut_ptr() as *mut c_void, size) };
        let own = std::process::id() as libc::c_int;
        let mut buf = vec![0u8; 4096];
        pids.iter().take(n.max(0) as usize).filter(|&&p| p > 0 && p != own).any(|&p| {
            let len = unsafe { libc::proc_pidpath(p, buf.as_mut_ptr() as *mut c_void, buf.len() as u32) };
            len > 0 && Path::new(OsStr::from_bytes(&buf[..len as usize])).starts_with(app)
        })
    }

    /// The app running from `app` brought forward by Launch Services.
    pub fn bring_forward(app: &Path) {
        let _ = std::process::Command::new("/usr/bin/open").arg(app).status();
    }

    /// The mount point of the volume `p` is on.
    pub fn mount_of(p: &Path) -> Option<PathBuf> {
        let c = c_path(p).ok()?;
        let mut s: libc::statfs = unsafe { std::mem::zeroed() };
        if unsafe { libc::statfs(c.as_ptr(), &mut s) } != 0 {
            return None;
        }
        let name = unsafe { std::ffi::CStr::from_ptr(s.f_mntonname.as_ptr()) };
        Some(PathBuf::from(OsStr::from_bytes(name.to_bytes())))
    }

    /// `hdiutil info`: the disk images mounted; empty where it fails.
    pub fn images() -> String {
        std::process::Command::new("/usr/bin/hdiutil")
            .arg("info")
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
            .unwrap_or_default()
    }

    /// `com.apple.quarantine` taken off `p` and everything under it, links themselves rather than what they name.
    pub fn unquarantine(p: &Path) -> std::io::Result<()> {
        let c = c_path(p)?;
        if unsafe { libc::removexattr(c.as_ptr(), QUARANTINE.as_ptr(), libc::XATTR_NOFOLLOW) } != 0 {
            let e = std::io::Error::last_os_error();
            if e.raw_os_error() != Some(libc::ENOATTR) {
                return Err(e);
            }
        }
        if std::fs::symlink_metadata(p)?.is_dir() {
            for e in std::fs::read_dir(p)? {
                unquarantine(&e?.path())?;
            }
        }
        Ok(())
    }

    /// Whether `p` has the quarantine mark.
    #[cfg(test)]
    pub fn quarantined(p: &Path) -> bool {
        let Ok(c) = c_path(p) else { return false };
        unsafe {
            libc::getxattr(c.as_ptr(), QUARANTINE.as_ptr(), std::ptr::null_mut(), 0, 0, libc::XATTR_NOFOLLOW) >= 0
        }
    }

    /// `p` put in the Trash by `NSFileManager`'s `trashItemAtURL:resultingItemURL:error:`, as Finder puts it there.
    pub fn trash(p: &Path) -> bool {
        (|| -> Option<bool> {
            type Id = *mut c_void;
            let class: unsafe extern "C" fn(*const c_char) -> Id =
                unsafe { std::mem::transmute(symbol(FOUNDATION, c"objc_getClass")?) };
            let sel: unsafe extern "C" fn(*const c_char) -> Id =
                unsafe { std::mem::transmute(symbol(FOUNDATION, c"sel_registerName")?) };
            let send = symbol(FOUNDATION, c"objc_msgSend")?;
            let push: unsafe extern "C" fn() -> Id =
                unsafe { std::mem::transmute(symbol(FOUNDATION, c"objc_autoreleasePoolPush")?) };
            let pop: unsafe extern "C" fn(Id) =
                unsafe { std::mem::transmute(symbol(FOUNDATION, c"objc_autoreleasePoolPop")?) };
            let get: unsafe extern "C" fn(Id, Id) -> Id = unsafe { std::mem::transmute(send) };
            let trash: unsafe extern "C" fn(Id, Id, *const c_void, *mut Id, *mut Id) -> i8 =
                unsafe { std::mem::transmute(send) };
            let url = Url::of(p)?;
            unsafe {
                let manager_class = class(c"NSFileManager".as_ptr());
                if manager_class.is_null() {
                    return None;
                }
                let pool = push();
                let manager = get(manager_class, sel(c"defaultManager".as_ptr()));
                let ok = !manager.is_null()
                    && trash(
                        manager,
                        sel(c"trashItemAtURL:resultingItemURL:error:".as_ptr()),
                        url.url,
                        std::ptr::null_mut(),
                        std::ptr::null_mut(),
                    ) != 0;
                pop(pool);
                Some(ok)
            }
        })()
        .unwrap_or(false)
    }

    /// The disk image mounted at `mount` detached once the process `pid` has ended: by a shell left running, forced
    /// when a plain detach finds it still busy.
    pub fn detach_after(pid: u32, mount: &Path) {
        const SCRIPT: &str = "while /bin/kill -0 \"$1\" 2>/dev/null; do /bin/sleep 0.2; done; \
            /usr/bin/hdiutil detach -quiet \"$2\" || { /bin/sleep 2; /usr/bin/hdiutil detach -quiet -force \"$2\"; }";
        let _ = std::process::Command::new("/bin/sh")
            .args(["-c", SCRIPT, "fastrsc-detach", &pid.to_string()])
            .arg(mount)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOME: &str = "/Users/ann";

    #[test]
    fn an_app_is_offered_the_move_unless_it_is_in_an_applications_folder() {
        let at = |p: &str| place(Path::new(p), Path::new(HOME));
        assert_eq!(at("/Applications/FastRSC.app"), Place::Applications);
        assert_eq!(at("/Applications/Games/FastRSC.app"), Place::Applications);
        assert_eq!(at("/Users/ann/Applications/FastRSC.app"), Place::Applications);
        assert_eq!(
            at("/private/var/folders/x1/abc/T/AppTranslocation/0A1B2C3D-0000-4E5F-8A9B-112233445566/d/FastRSC.app"),
            Place::Translocated
        );
        assert_eq!(at("/Volumes/FastRSC/FastRSC.app"), Place::Volume);
        assert_eq!(at("/Users/ann/Downloads/FastRSC.app"), Place::Elsewhere);
        assert_eq!(at("/Users/ann/Desktop/FastRSC.app"), Place::Elsewhere);
        assert_eq!(at("/ApplicationsOld/FastRSC.app"), Place::Elsewhere);
        assert_eq!(at("/Users/bob/Applications/FastRSC.app"), Place::Elsewhere, "another user's");
    }

    #[test]
    fn the_app_goes_to_applications_or_the_user_s_own() {
        assert_eq!(destination(true, Path::new(HOME)), PathBuf::from("/Applications/FastRSC.app"));
        assert_eq!(destination(false, Path::new(HOME)), PathBuf::from("/Users/ann/Applications/FastRSC.app"));
    }

    const INFO: &str = "framework       : 671.100.2\n\
        driver          : 10.0\n\
        ================================================\n\
        image-path      : /Users/ann/Downloads/fastrsc-launcher-macos-arm64.dmg\n\
        image-type      : read-only disk image  (UDZO)\n\
        writeable       : FALSE\n\
        /dev/disk4\tGUID_partition_scheme\t\n\
        /dev/disk4s1\tApple_HFS\t/Volumes/FastRSC 1\n";

    #[test]
    fn a_disk_image_is_known_by_its_mount_point() {
        assert!(image_at(INFO, Path::new("/Volumes/FastRSC 1")));
        assert!(!image_at(INFO, Path::new("/Volumes/FastRSC")));
        assert!(!image_at(INFO, Path::new("/")));
        assert!(!image_at("", Path::new("/Volumes/FastRSC 1")));
    }

    #[test]
    fn the_original_is_trashed_or_its_disk_image_detached() {
        let home = Path::new(HOME);
        let dl = Path::new("/Users/ann/Downloads/FastRSC.app");
        assert_eq!(leftover(dl, Some(Path::new("/")), INFO, home), Leftover::Trash(dl.to_path_buf()));
        assert_eq!(leftover(dl, None, INFO, home), Leftover::Trash(dl.to_path_buf()));
        let dmg = Path::new("/Volumes/FastRSC 1/FastRSC.app");
        assert_eq!(
            leftover(dmg, Some(Path::new("/Volumes/FastRSC 1")), INFO, home),
            Leftover::Detach(PathBuf::from("/Volumes/FastRSC 1"))
        );
        let drive = Path::new("/Volumes/Stick/FastRSC.app");
        assert_eq!(
            leftover(drive, Some(Path::new("/Volumes/Stick")), INFO, home),
            Leftover::Trash(drive.to_path_buf())
        );
        let t = Path::new("/private/var/folders/x1/abc/T/AppTranslocation/0A1B/d/FastRSC.app");
        assert_eq!(
            leftover(t, Some(Path::new("/private/var/folders/x1/abc/T/AppTranslocation/0A1B")), INFO, home),
            Leftover::Keep
        );
    }

    /// The copy on macOS: a bundle marked as downloaded copied over an app already there, unmarked, nothing left beside.
    #[cfg(target_os = "macos")]
    #[test]
    fn the_copy_replaces_an_app_there_and_carries_no_quarantine_mark() {
        let root = std::env::temp_dir().join(format!("fastrsc-app-move-{}", crate::files::random_u64()));
        let from = root.join("Downloads").join(APP_NAME);
        std::fs::create_dir_all(from.join("Contents/MacOS")).unwrap();
        std::fs::write(from.join("Contents/MacOS/FastRSC"), "new").unwrap();
        std::os::unix::fs::symlink("MacOS/FastRSC", from.join("Contents/link")).unwrap();
        let mark = std::process::Command::new("/usr/bin/xattr")
            .args(["-w", "-r", "com.apple.quarantine", "0081;00000000;Safari;"])
            .arg(&from)
            .status()
            .unwrap();
        assert!(mark.success());
        assert!(mac::quarantined(&from.join("Contents/MacOS/FastRSC")));
        let to = root.join("Applications").join(APP_NAME);
        std::fs::create_dir_all(to.join("Contents/MacOS")).unwrap();
        std::fs::write(to.join("Contents/MacOS/FastRSC"), "old").unwrap();
        install(&from, &to).unwrap();
        assert_eq!(std::fs::read_to_string(to.join("Contents/MacOS/FastRSC")).unwrap(), "new");
        assert!(std::fs::symlink_metadata(to.join("Contents/link")).unwrap().file_type().is_symlink());
        for p in [to.clone(), to.join("Contents"), to.join("Contents/MacOS/FastRSC"), to.join("Contents/link")] {
            assert!(!mac::quarantined(&p), "{} keeps its quarantine mark", p.display());
        }
        let beside: Vec<_> =
            std::fs::read_dir(root.join("Applications")).unwrap().flatten().map(|e| e.file_name()).collect();
        assert_eq!(beside, vec![std::ffi::OsString::from(APP_NAME)]);
        assert!(!mac::runs_from(&to));
        assert!(mac::mount_of(&to).is_some());
        assert_eq!(mac::mount_of(&to), mac::mount_of(&root), "the copy is on the folder's own volume");
        assert!(mac::trash(&from), "the original put in the Trash");
        assert!(!from.exists());
        std::fs::remove_dir_all(&root).unwrap();
    }
}
