//! What differs by system: the home directory, the local time's zone, owner-only files, the host name.

use std::path::{Path, PathBuf};

/// The system's name as the manifest gives it: `windows`, `macos` or `linux`.
pub fn os() -> &'static str {
    if cfg!(windows) {
        "windows"
    } else if cfg!(target_os = "macos") {
        "macos"
    } else {
        "linux"
    }
}

/// The processor's name as the manifest gives it: `arm64` or `x64`.
pub fn arch() -> &'static str {
    if cfg!(target_arch = "aarch64") { "arm64" } else { "x64" }
}

/// Java's `os.name` as far as the label reads it.
pub fn os_name() -> String {
    if cfg!(windows) {
        "Windows".into()
    } else if cfg!(target_os = "macos") {
        "Mac OS X".into()
    } else if cfg!(target_os = "linux") {
        "Linux".into()
    } else {
        uname_sysname().unwrap_or_default()
    }
}

#[cfg(unix)]
fn uname_sysname() -> Option<String> {
    let mut u: libc::utsname = unsafe { std::mem::zeroed() };
    if unsafe { libc::uname(&mut u) } != 0 {
        return None;
    }
    let s = unsafe { std::ffi::CStr::from_ptr(u.sysname.as_ptr()) };
    Some(s.to_string_lossy().into_owned())
}

#[cfg(not(unix))]
fn uname_sysname() -> Option<String> {
    None
}

/// Java's `user.home`: the account's home directory from the user database, not `$HOME`.
#[cfg(unix)]
pub fn home_dir() -> PathBuf {
    unsafe {
        let mut buf = vec![0u8; 16384];
        let mut pwd: libc::passwd = std::mem::zeroed();
        let mut result: *mut libc::passwd = std::ptr::null_mut();
        if libc::getpwuid_r(libc::getuid(), &mut pwd, buf.as_mut_ptr() as *mut libc::c_char, buf.len(), &mut result)
            == 0
            && !result.is_null()
            && !pwd.pw_dir.is_null()
        {
            let dir = std::ffi::CStr::from_ptr(pwd.pw_dir);
            use std::os::unix::ffi::OsStrExt;
            return PathBuf::from(std::ffi::OsStr::from_bytes(dir.to_bytes()));
        }
    }
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("?"))
}

#[cfg(windows)]
pub fn home_dir() -> PathBuf {
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::System::Com::CoTaskMemFree;
    use windows_sys::Win32::UI::Shell::{FOLDERID_Profile, SHGetKnownFolderPath};
    unsafe {
        let mut p: *mut u16 = std::ptr::null_mut();
        if SHGetKnownFolderPath(&FOLDERID_Profile, 0, std::ptr::null_mut(), &mut p) == 0 && !p.is_null() {
            let mut n = 0;
            while *p.add(n) != 0 {
                n += 1;
            }
            let s = std::ffi::OsString::from_wide(std::slice::from_raw_parts(p, n));
            CoTaskMemFree(p as *const _);
            return PathBuf::from(s);
        }
    }
    std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("?"))
}

/// `secs` since the epoch as local seconds since the epoch, and the zone's short name.
#[cfg(unix)]
#[allow(deprecated)]
pub fn local_time(secs: i64) -> (i64, String) {
    unsafe {
        let t: libc::time_t = secs as libc::time_t;
        let mut tm: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&t, &mut tm).is_null() {
            return (secs, "UTC".into());
        }
        let zone = if tm.tm_zone.is_null() {
            gmt(tm.tm_gmtoff as i64)
        } else {
            let z = std::ffi::CStr::from_ptr(tm.tm_zone).to_string_lossy().into_owned();
            if z.chars().all(|c| c.is_ascii_alphabetic()) { z } else { gmt(tm.tm_gmtoff as i64) }
        };
        (secs + tm.tm_gmtoff as i64, zone)
    }
}

#[cfg(windows)]
#[allow(deprecated)]
pub fn local_time(secs: i64) -> (i64, String) {
    use windows_sys::Win32::System::Time::{GetTimeZoneInformation, TIME_ZONE_INFORMATION};
    unsafe {
        let mut tz: TIME_ZONE_INFORMATION = std::mem::zeroed();
        let r = GetTimeZoneInformation(&mut tz);
        let bias = tz.Bias + if r == 2 { tz.DaylightBias } else { tz.StandardBias };
        let offset = -(bias as i64) * 60;
        (secs + offset, gmt(offset))
    }
}

fn gmt(offset: i64) -> String {
    if offset == 0 {
        return "GMT".into();
    }
    let sign = if offset < 0 { '-' } else { '+' };
    let o = offset.abs();
    format!("GMT{}{:02}:{:02}", sign, o / 3600, o % 3600 / 60)
}

/// `path` readable and writable by its owner alone (and enterable, for a directory): modes 0700 or 0600, or on Windows an
/// ACL of the owner alone, inheritance off.
#[cfg(unix)]
pub fn owner_only(path: &Path, directory: bool) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(if directory { 0o700 } else { 0o600 }))
}

#[cfg(windows)]
pub fn owner_only(path: &Path, _directory: bool) -> std::io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::{ERROR_SUCCESS, LocalFree};
    use windows_sys::Win32::Security::Authorization::{GetNamedSecurityInfoW, SE_FILE_OBJECT, SetNamedSecurityInfoW};
    use windows_sys::Win32::Security::{
        ACL, ACL_REVISION, AddAccessAllowedAceEx, DACL_SECURITY_INFORMATION, GetLengthSid, InitializeAcl,
        OWNER_SECURITY_INFORMATION, PROTECTED_DACL_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID,
    };
    use windows_sys::Win32::Storage::FileSystem::FILE_ALL_ACCESS;
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    unsafe {
        let mut owner: PSID = std::ptr::null_mut();
        let mut sd: PSECURITY_DESCRIPTOR = std::ptr::null_mut();
        let r = GetNamedSecurityInfoW(
            wide.as_ptr(),
            SE_FILE_OBJECT,
            OWNER_SECURITY_INFORMATION,
            &mut owner,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &mut sd,
        );
        if r != ERROR_SUCCESS {
            return Err(std::io::Error::from_raw_os_error(r as i32));
        }
        let size = std::mem::size_of::<ACL>() + 16 + GetLengthSid(owner) as usize;
        let mut buf = vec![0u64; size.div_ceil(8)];
        let acl = buf.as_mut_ptr() as *mut ACL;
        let ok = InitializeAcl(acl, (buf.len() * 8) as u32, ACL_REVISION) != 0
            && AddAccessAllowedAceEx(acl, ACL_REVISION, 0, FILE_ALL_ACCESS, owner) != 0;
        let r = if ok {
            SetNamedSecurityInfoW(
                wide.as_ptr(),
                SE_FILE_OBJECT,
                DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                acl,
                std::ptr::null(),
            )
        } else {
            std::io::Error::last_os_error().raw_os_error().unwrap_or(1) as u32
        };
        LocalFree(sd as _);
        if r != ERROR_SUCCESS {
            return Err(std::io::Error::from_raw_os_error(r as i32));
        }
    }
    Ok(())
}

/// The host name the system gives, unclean, or None (`MachineLabel.hostName`).
pub fn host_name() -> Option<String> {
    if cfg!(windows) {
        return std::env::var("COMPUTERNAME").ok();
    }
    if cfg!(target_os = "macos") {
        return scutil("ComputerName").or_else(|| std::env::var("HOST").ok());
    }
    for f in ["/proc/sys/kernel/hostname", "/etc/hostname"] {
        let p = Path::new(f);
        if p.is_file() {
            if let Ok(b) = std::fs::read(p) {
                let s = String::from_utf8_lossy(&b).into_owned();
                if !crate::jstr::is_blank(&s) {
                    return Some(s);
                }
            }
        }
    }
    std::env::var("HOSTNAME").ok()
}

fn scutil(key: &str) -> Option<String> {
    let mut child = std::process::Command::new("scutil")
        .args(["--get", key])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .ok()?;
    let start = std::time::Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                use std::io::Read;
                let mut out = Vec::new();
                child.stdout.take()?.take(1024).read_to_end(&mut out).ok()?;
                return if status.success() { Some(String::from_utf8_lossy(&out).into_owned()) } else { None };
            }
            Ok(None) if start.elapsed() < std::time::Duration::from_secs(1) => {
                std::thread::sleep(std::time::Duration::from_millis(10))
            }
            _ => {
                let _ = child.kill();
                return None;
            }
        }
    }
}
