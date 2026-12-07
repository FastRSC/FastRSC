//! The package a program runs from, and the whole-package update of a macOS app (docs/launcher.md §6.9): the release's app
//! downloaded, checked against the manifest, unpacked beside the app, swapped into its place in one step, and the old one
//! deleted. A package whose files the program cannot replace itself (the Windows installer's install, the Flatpak) is
//! only said.

use crate::release::Artifact;
use crate::site::SiteApi;
use std::path::{Path, PathBuf};

/// The Flatpak's id, as `flatpak update` names it.
pub const FLATPAK_ID: &str = "io.github.fastrsc.Launcher";

/// The folder the Windows installer installs in, under `%LOCALAPPDATA%` (`tools/launcher/windows-installer`).
pub const WINDOWS_INSTALL_DIR: &str = "fastrsc-launcher";

/// The leftovers of an update beside the app: `<prefix><random number>`.
const UPDATE_PREFIX: &str = ".fastrsc-update-";

#[derive(Clone, Debug, PartialEq)]
pub enum Package {
    /// A macOS app: the bundle.
    MacosApp(PathBuf),
    /// The Windows installer's install: its folder.
    WindowsInstaller(PathBuf),
    /// Inside the Flatpak.
    Flatpak,
    /// A folder of the user's own: the Linux tar.gz, the Windows zip, a program alone.
    None,
}

/// The package `program` runs from.
pub fn of(program: &Path) -> Package {
    if cfg!(target_os = "linux") && Path::new("/.flatpak-info").exists() {
        return Package::Flatpak;
    }
    if cfg!(target_os = "macos") {
        if let Some(app) = app_of(program) {
            return Package::MacosApp(app);
        }
    }
    if cfg!(windows) {
        if let (Some(dir), Some(local)) = (program.parent(), std::env::var_os("LOCALAPPDATA")) {
            if same_folder(dir, &PathBuf::from(local).join(WINDOWS_INSTALL_DIR)) {
                return Package::WindowsInstaller(dir.to_path_buf());
            }
        }
    }
    Package::None
}

/// The bundle of a program at `<name>.app/Contents/MacOS/<program>`.
pub fn app_of(program: &Path) -> Option<PathBuf> {
    let macos = program.parent()?;
    let contents = macos.parent()?;
    let app = contents.parent()?;
    let named = |p: &Path, n: &str| p.file_name().is_some_and(|f| f == n);
    let is_app = app.extension().is_some_and(|e| e.eq_ignore_ascii_case("app"));
    (named(macos, "MacOS") && named(contents, "Contents") && is_app).then(|| app.to_path_buf())
}

fn same_folder(a: &Path, b: &Path) -> bool {
    let norm = |p: &Path| {
        let s = crate::files::normalized(&std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf()))
            .to_string_lossy()
            .replace('/', "\\")
            .trim_end_matches('\\')
            .to_lowercase();
        s.strip_prefix("\\\\?\\").map(str::to_string).unwrap_or(s)
    };
    norm(a) == norm(b)
}

/// What a package the program cannot update says of a newer launcher, after `Launcher <new> is out (this is <own>).`;
/// None for one it updates, and for none.
pub fn advice(p: &Package) -> Option<String> {
    match p {
        Package::WindowsInstaller(_) => Some("Start FastRSC to update this install.".into()),
        Package::Flatpak => Some(format!("Update it with: flatpak update {}", FLATPAK_ID)),
        _ => None,
    }
}

/// `a`'s bytes downloaded and checked against the manifest's size and SHA-256.
pub async fn fetch_checked(api: &SiteApi, a: &Artifact) -> Result<Vec<u8>, String> {
    use sha2::{Digest, Sha256};
    let bytes = api.fetch_artifact(&a.tag, &a.asset, a.size as u64).await.map_err(|e| e.to_string())?;
    if bytes.len() as i64 != a.size {
        return Err(format!("{} is {} bytes, not the release's {}", a.asset, bytes.len(), a.size));
    }
    let sha = crate::release::hex(&Sha256::digest(&bytes));
    if sha != a.sha256 {
        return Err(format!("{}'s SHA-256 is {}, not the release's {}", a.asset, sha, a.sha256));
    }
    Ok(bytes)
}

/// The app of `a` (a zip of `fastrsc-launcher/<name>.app`) in place of `app`: downloaded and checked, unpacked by
/// `ditto` into a new folder beside `app`, swapped with it in one step (`renameatx_np`'s `RENAME_SWAP`), and the old
/// one deleted with that folder. The app's name stays the user's.
pub async fn update_app(api: &SiteApi, a: &Artifact, app: &Path) -> Result<(), String> {
    let bytes = fetch_checked(api, a).await?;
    swap_in_app(&bytes, app)
}

/// The app in `zip`, a release's zip already checked, swapped in place of `app` as `update_app` swaps it.
pub fn swap_in_app(zip: &[u8], app: &Path) -> Result<(), String> {
    let bytes = zip;
    let dir = app.parent().ok_or_else(|| "the app has no folder".to_string())?;
    delete_leftovers(dir);
    let work = new_folder(dir).map_err(|e| crate::files::message(&e, dir))?;
    let r = unpack_and_swap(bytes, &work, app);
    let _ = std::fs::remove_dir_all(&work);
    r
}

fn unpack_and_swap(zip: &[u8], work: &Path, app: &Path) -> Result<(), String> {
    let file = work.join("app.zip");
    std::fs::write(&file, zip).map_err(|e| crate::files::message(&e, &file))?;
    let out = work.join("x");
    let s = std::process::Command::new("/usr/bin/ditto")
        .arg("-x")
        .arg("-k")
        .arg(&file)
        .arg(&out)
        .status()
        .map_err(|e| format!("ditto: {}", e))?;
    if !s.success() {
        return Err(format!("ditto could not unpack the app ({})", s));
    }
    let top = out.join("fastrsc-launcher");
    let apps: Vec<PathBuf> = std::fs::read_dir(&top)
        .map_err(|e| crate::files::message(&e, &top))?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "app") && p.is_dir())
        .collect();
    let [new] = apps.as_slice() else {
        return Err(format!("the release's zip holds {} apps in fastrsc-launcher/, not one", apps.len()));
    };
    swap(new, app).map_err(|e| crate::files::message(&e, app))
}

/// `new` and `app` swapped in one step where the file system can (APFS, HFS+), else `app` moved aside and `new` moved
/// into its place, the first move undone if the second fails.
#[cfg(target_os = "macos")]
fn swap(new: &Path, app: &Path) -> std::io::Result<()> {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;
    unsafe extern "C" {
        fn renameatx_np(
            fromfd: libc::c_int,
            from: *const libc::c_char,
            tofd: libc::c_int,
            to: *const libc::c_char,
            flags: libc::c_uint,
        ) -> libc::c_int;
    }
    const RENAME_SWAP: libc::c_uint = 0x2;
    let a = CString::new(new.as_os_str().as_bytes())?;
    let b = CString::new(app.as_os_str().as_bytes())?;
    if unsafe { renameatx_np(libc::AT_FDCWD, a.as_ptr(), libc::AT_FDCWD, b.as_ptr(), RENAME_SWAP) } == 0 {
        return Ok(());
    }
    let e = std::io::Error::last_os_error();
    if !matches!(e.raw_os_error(), Some(libc::ENOTSUP) | Some(libc::EINVAL)) {
        return Err(e);
    }
    two_renames(new, app)
}

#[cfg(not(target_os = "macos"))]
fn swap(new: &Path, app: &Path) -> std::io::Result<()> {
    two_renames(new, app)
}

fn two_renames(new: &Path, app: &Path) -> std::io::Result<()> {
    let aside = new.with_extension("old");
    std::fs::rename(app, &aside)?;
    if let Err(e) = std::fs::rename(new, app) {
        let _ = std::fs::rename(&aside, app);
        return Err(e);
    }
    std::fs::rename(&aside, new)
}

fn new_folder(dir: &Path) -> std::io::Result<PathBuf> {
    for _ in 0..100 {
        let p = dir.join(format!("{}{}", UPDATE_PREFIX, crate::files::random_u64() & 0x7FFF_FFFF_FFFF_FFFF));
        match std::fs::create_dir(&p) {
            Ok(()) => return Ok(p),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(std::io::Error::new(std::io::ErrorKind::AlreadyExists, "no folder name was free"))
}

/// The folders an update that ended part way left beside the app, an hour old or more: one younger may be another
/// update's under way.
fn delete_leftovers(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for e in entries.flatten() {
        let old = e
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok())
            .is_some_and(|age| age.as_secs() >= 3600);
        if e.file_name().to_string_lossy().starts_with(UPDATE_PREFIX) && old {
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_inside_an_app_names_its_bundle() {
        assert_eq!(
            app_of(Path::new("/Applications/FastRSC.app/Contents/MacOS/fastrsc-cli")),
            Some(PathBuf::from("/Applications/FastRSC.app"))
        );
        assert_eq!(
            app_of(Path::new("/Users/a/My FastRSC.app/Contents/MacOS/FastRSC")),
            Some(PathBuf::from("/Users/a/My FastRSC.app"))
        );
        assert_eq!(app_of(Path::new("/usr/local/bin/fastrsc-cli")), None);
        assert_eq!(app_of(Path::new("/x/FastRSC/Contents/MacOS/fastrsc-cli")), None);
        assert_eq!(app_of(Path::new("fastrsc-cli")), None);
    }

    #[test]
    fn two_renames_swap_two_folders() {
        let root = std::env::temp_dir().join(format!("fastrsc-swap-{}", crate::files::random_u64()));
        let (a, b) = (root.join("new.app"), root.join("FastRSC.app"));
        std::fs::create_dir_all(&a).unwrap();
        std::fs::create_dir_all(&b).unwrap();
        std::fs::write(a.join("v"), "new").unwrap();
        std::fs::write(b.join("v"), "old").unwrap();
        swap(&a, &b).unwrap();
        assert_eq!(std::fs::read_to_string(b.join("v")).unwrap(), "new");
        assert_eq!(std::fs::read_to_string(a.join("v")).unwrap(), "old");
        two_renames(&a, &b).unwrap();
        assert_eq!(std::fs::read_to_string(b.join("v")).unwrap(), "old");
        std::fs::remove_dir_all(&root).unwrap();
    }
}
