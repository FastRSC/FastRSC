//! The package a program runs from (docs/launcher.md §6.9); the one program a release's archive holds; and the
//! whole-package update of a macOS app: the release's app, checked against the manifest, unpacked beside the app,
//! swapped into its place in one step, and the old one deleted.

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
    /// A program of the user's own, alone: the window of the Linux tar.gz or the Windows zip, fastrsc-cli.
    Program,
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
    Package::Program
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

/// The file `file`, a release's `asset` already checked, made the one program it holds: a `.tar.gz` (Linux, macOS) or a
/// `.zip` (Windows) of one file at its top.
pub fn program_in_place(asset: &str, file: &Path) -> Result<(), String> {
    let program = if asset.ends_with(".tar.gz") {
        let bytes = std::fs::read(file).map_err(|e| crate::files::message(&e, file))?;
        program_of_tar_gz(&bytes)
    } else if asset.ends_with(".zip") {
        std::fs::File::open(file).and_then(program_of_zip)
    } else {
        return Err(format!("the release's {} is not an archive of one program", asset));
    };
    match program.map_err(|e| format!("{}: {}", asset, e))? {
        Some(p) => std::fs::File::create(file)
            .and_then(|mut f| {
                use std::io::Write;
                f.write_all(&p)?;
                f.sync_all()
            })
            .map_err(|e| crate::files::message(&e, file)),
        None => Err(format!("the release's {} holds no one program at its top", asset)),
    }
}

/// The one file at the top of a tar.gz, and nothing else in it; None for another archive.
fn program_of_tar_gz(bytes: &[u8]) -> std::io::Result<Option<Vec<u8>>> {
    use std::io::Read;
    use std::path::Component;
    let mut t = tar::Archive::new(flate2::read::GzDecoder::new(bytes));
    let mut program = None;
    for e in t.entries()? {
        let mut e = e?;
        let path = e.path()?.into_owned();
        let parts: Vec<_> = path.components().filter(|c| *c != Component::CurDir).collect();
        let top = matches!(parts.as_slice(), [Component::Normal(_)]);
        if !e.header().entry_type().is_file() || !top || program.is_some() {
            return Ok(None);
        }
        let mut v = Vec::new();
        e.read_to_end(&mut v)?;
        program = Some(v);
    }
    Ok(program)
}

/// The one file at the top of a zip, and nothing else in it; None for another archive.
fn program_of_zip(file: std::fs::File) -> std::io::Result<Option<Vec<u8>>> {
    let mut z = crate::zip::Zip::open(file)?;
    let [e] = z.entries.as_slice() else { return Ok(None) };
    let name = e.name.strip_prefix("./").unwrap_or(&e.name);
    if e.is_dir() || name.is_empty() || name.contains(['/', '\\']) || name == ".." {
        return Ok(None);
    }
    let mut v = Vec::new();
    z.extract(0, &mut v, &mut |_| {})?;
    Ok(Some(v))
}

/// The app in `zip`, a release's zip of `<name>.app` already checked, unpacked by `ditto` into a new folder beside
/// `app`, swapped with it in one step (`renameatx_np`'s `RENAME_SWAP`), and the old one deleted with that folder. The
/// app's name stays the user's.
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
    let apps: Vec<PathBuf> = std::fs::read_dir(&out)
        .map_err(|e| crate::files::message(&e, &out))?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "app") && p.is_dir())
        .collect();
    let [new] = apps.as_slice() else {
        return Err(format!("the release's zip holds {} apps at its top, not one", apps.len()));
    };
    swap(new, app).map_err(|e| crate::files::message(&e, app))
}

/// `new` and `app` swapped in one step where the file system can (APFS, HFS+), else `app` moved aside and `new` moved
/// into its place, the first move undone if the second fails.
#[cfg(target_os = "macos")]
pub(crate) fn swap(new: &Path, app: &Path) -> std::io::Result<()> {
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
pub(crate) fn swap(new: &Path, app: &Path) -> std::io::Result<()> {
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
            app_of(Path::new("/Applications/FastRSC.app/Contents/MacOS/FastRSC")),
            Some(PathBuf::from("/Applications/FastRSC.app"))
        );
        assert_eq!(
            app_of(Path::new("/Users/a/My FastRSC.app/Contents/MacOS/FastRSC")),
            Some(PathBuf::from("/Users/a/My FastRSC.app"))
        );
        assert_eq!(app_of(Path::new("/usr/local/bin/fastrsc-cli")), None);
        assert_eq!(app_of(Path::new("/x/FastRSC/Contents/MacOS/FastRSC")), None);
        assert_eq!(app_of(Path::new("fastrsc-cli")), None);
    }

    fn tar_gz(files: &[(&str, &[u8], tar::EntryType)]) -> Vec<u8> {
        let mut t = tar::Builder::new(flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast()));
        for (name, body, kind) in files {
            let mut h = tar::Header::new_gnu();
            h.set_entry_type(*kind);
            h.set_size(body.len() as u64);
            h.set_mode(0o755);
            h.set_cksum();
            t.append_data(&mut h, name, *body).unwrap();
        }
        t.into_inner().unwrap().finish().unwrap()
    }

    /// A zip of `files`, stored.
    fn zip(files: &[(&str, &[u8])]) -> Vec<u8> {
        let (mut out, mut dir) = (Vec::new(), Vec::new());
        for (name, body) in files {
            let crc = crc32fast::hash(body).to_le_bytes();
            let (n, len) = ((name.len() as u16).to_le_bytes(), (body.len() as u32).to_le_bytes());
            let at = (out.len() as u32).to_le_bytes();
            out.extend([&0x0403_4b50u32.to_le_bytes()[..], &[20, 0, 0, 0, 0, 0, 0, 0, 0, 0], &crc, &len, &len, &n, &[0, 0]]
                .concat());
            out.extend(name.as_bytes());
            out.extend(*body);
            dir.extend([&0x0201_4b50u32.to_le_bytes()[..], &[20, 0, 20, 0, 0, 0, 0, 0, 0, 0, 0, 0], &crc, &len, &len, &n]
                .concat());
            dir.extend([0u8; 12]);
            dir.extend(at);
            dir.extend(name.as_bytes());
        }
        let (count, size, at) = ((files.len() as u16).to_le_bytes(), (dir.len() as u32).to_le_bytes(), out.len() as u32);
        out.extend(dir);
        out.extend([&0x0605_4b50u32.to_le_bytes()[..], &[0, 0, 0, 0], &count, &count, &size, &at.to_le_bytes(), &[0, 0]].concat());
        out
    }

    /// `bytes` as the file of `asset`, made its program: the program, or the error.
    fn program(asset: &str, bytes: &[u8]) -> Result<Vec<u8>, String> {
        let f = std::env::temp_dir().join(format!("fastrsc-program-{}", crate::files::random_u64()));
        std::fs::write(&f, bytes).unwrap();
        let r = program_in_place(asset, &f).map(|_| std::fs::read(&f).unwrap());
        std::fs::remove_file(&f).unwrap();
        r
    }

    #[test]
    fn a_release_s_archive_holds_one_program_at_its_top() {
        use tar::EntryType::{Directory, Regular};
        let linux = tar_gz(&[("FastRSC", b"window", Regular)]);
        assert_eq!(program("fastrsc-launcher-linux-x64.tar.gz", &linux).unwrap(), b"window");
        assert_eq!(program("a.tar.gz", &tar_gz(&[("./fastrsc-cli", b"cli", Regular)])).unwrap(), b"cli");
        assert_eq!(program("fastrsc-launcher-windows-x64.zip", &zip(&[("FastRSC.exe", b"exe")])).unwrap(), b"exe");
        let none = |asset: &str| format!("the release's {} holds no one program at its top", asset);
        let two = tar_gz(&[("FastRSC", b"a", Regular), ("fastrsc-cli", b"b", Regular)]);
        assert_eq!(program("a.tar.gz", &two).unwrap_err(), none("a.tar.gz"));
        assert_eq!(program("a.tar.gz", &tar_gz(&[("top/FastRSC", b"a", Regular)])).unwrap_err(), none("a.tar.gz"));
        assert_eq!(program("a.tar.gz", &tar_gz(&[("d", b"", Directory)])).unwrap_err(), none("a.tar.gz"));
        assert_eq!(program("a.tar.gz", &tar_gz(&[])).unwrap_err(), none("a.tar.gz"));
        assert_eq!(program("a.zip", &zip(&[("a.exe", b"a"), ("b.exe", b"b")])).unwrap_err(), none("a.zip"));
        assert_eq!(program("a.zip", &zip(&[("top/FastRSC.exe", b"a")])).unwrap_err(), none("a.zip"));
        assert!(program("a.tar.gz", b"not gzip").unwrap_err().starts_with("a.tar.gz: "));
        assert!(program("a.zip", b"not a zip").unwrap_err().starts_with("a.zip: "));
        assert_eq!(program("fastrsc-cli-linux-x64", b"x").unwrap_err(), "the release's fastrsc-cli-linux-x64 is not an archive of one program");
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
