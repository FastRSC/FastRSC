//! The window updating itself at its start (docs/launcher.md §6.5, §6.9): a newer launcher in the release is taken as
//! the whole package the window runs from. A macOS app is swapped for the release's; the Windows installer's install is
//! upgraded by the release's installer, which ends this launcher and starts the new one; inside the Flatpak the splash
//! says how to update it; a folder of the user's own (the Linux tar.gz, the Windows zip) has its files swapped in place
//! for the release's. Each file is checked against the signed manifest before anything is unpacked or run.

use crate::clients::{self, Event, Events};
use fastrsc_cli::package::{self, Package};
use fastrsc_cli::places::Places;
use fastrsc_cli::release::{self, Artifact, Release};
use fastrsc_cli::site::SiteApi;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// A folder of the user's own: the Linux tar.gz, the Windows zip, of `fastrsc-launcher/` and the programs in it.
pub const FOLDER: &str = "folder";
/// The top folder of a release's tar.gz and zip.
pub const TOP: &str = "fastrsc-launcher";
/// How long a launcher handing over waits for its successor's splash before it ends all the same.
pub const HANDOVER: Duration = Duration::from_secs(15);

/// What the update did.
pub enum Updated {
    /// The new launcher runs in this one's place: this one ends.
    HandedOver,
    /// The installer ran and ended 0: this one ends, if the installer has not ended it already.
    Installed,
}

fn kind(p: &Package) -> &'static str {
    match p {
        Package::MacosApp(_) => release::MACOS_APP,
        Package::WindowsInstaller(_) => release::WINDOWS_INSTALLER,
        _ => FOLDER,
    }
}

/// The Windows installer run as an update: its progress shown, nothing asked, no restart, its log beside it.
pub fn installer_command(exe: &Path, log: &Path) -> Vec<String> {
    vec![
        exe.to_string_lossy().into_owned(),
        "/passive".into(),
        "/norestart".into(),
        "/log".into(),
        log.to_string_lossy().into_owned(),
    ]
}

/// What the splash says of a Flatpak with a newer launcher out.
pub fn flatpak_advice(newer: &str) -> String {
    format!("FastRSC {} is out. Update it with: flatpak update {}", newer, package::FLATPAK_ID)
}

/// `a` downloaded into `to` and checked, the bar measuring both.
fn fetch(api: &SiteApi, a: &Artifact, to: &Path, events: Events) -> Result<(), String> {
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| e.to_string())?;
    rt.block_on(api.download_to(a, to, &mut |done, total| events(Event::At(0.9 * done as f64 / total.max(1) as f64))))
        .map_err(|e| e.to_string())?;
    clients::install::check(to, a, &mut |f| events(Event::At(0.9 + 0.1 * f)))
}

/// A new folder beside `dir`'s contents, for an update's files: `.fastrsc-update-<n>`.
fn work_folder(dir: &Path) -> Result<PathBuf, String> {
    for _ in 0..100 {
        let p = dir.join(format!(".fastrsc-update-{}", fastrsc_cli::files::random_u64() & 0x7FFF_FFFF_FFFF_FFFF));
        match std::fs::create_dir(&p) {
            Ok(()) => return Ok(p),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(fastrsc_cli::files::message(&e, dir)),
        }
    }
    Err(format!("{}: no folder name was free", dir.display()))
}

/// `release`'s launcher `newer` installed as the package `program` runs from, then started in this one's place with
/// `args` and `env` added to its environment (the splash it goes on from): what happened, or what the splash says.
pub fn update(
    api: &SiteApi,
    r: &Release,
    newer: &str,
    places: &Places,
    program: &Path,
    args: &[String],
    env: &dyn Fn() -> Vec<(String, String)>,
    events: Events,
) -> Result<Updated, String> {
    let pkg = package::of(program);
    if pkg == Package::Flatpak {
        return Err(flatpak_advice(newer));
    }
    let k = kind(&pkg);
    let (os, arch) = (fastrsc_cli::platform::os(), fastrsc_cli::platform::arch());
    let a = r
        .launcher
        .as_ref()
        .and_then(|l| l.package_for(k, os, arch))
        .map(|p| p.artifact.clone())
        .ok_or_else(|| format!("The launcher {} has no {} for {}-{}.", newer, k, os, arch))?;
    let failed = |m: String| format!("The launcher {} could not be installed: {}", newer, m);
    events(Event::Began(format!("Updating to {}…", newer)));
    let r = (|| match &pkg {
        Package::WindowsInstaller(_) => {
            let dir = places.data.join("launcher").join("installer");
            std::fs::create_dir_all(&dir).map_err(|e| failed(fastrsc_cli::files::message(&e, &dir)))?;
            let exe = dir.join(&a.asset);
            fetch(api, &a, &exe, events).map_err(failed)?;
            let log = dir.join("install.log");
            let cmd = installer_command(&exe, &log);
            // The installer ends this launcher before it replaces a file, and starts the new one once done.
            let status = std::process::Command::new(&cmd[0])
                .args(&cmd[1..])
                .status()
                .map_err(|e| failed(e.to_string()))?;
            if !status.success() {
                return Err(format!(
                    "The installer of {} exited with {} ({}).",
                    newer,
                    status.code().unwrap_or(-1),
                    log.display()
                ));
            }
            Ok(Updated::Installed)
        }
        Package::MacosApp(app) => {
            let dir = app.parent().ok_or_else(|| failed("the app has no folder".into()))?.to_path_buf();
            let work = work_folder(&dir).map_err(failed)?;
            let zip = work.join("app.zip");
            let r = fetch(api, &a, &zip, events)
                .and_then(|_| std::fs::read(&zip).map_err(|e| fastrsc_cli::files::message(&e, &zip)))
                .and_then(|bytes| package::swap_in_app(&bytes, app))
                .map_err(failed);
            let _ = std::fs::remove_dir_all(&work);
            r?;
            let next = program.to_path_buf();
            start_in_place(&next, args, env()).map_err(|_| format!("The launcher {} could not be started.", newer))?;
            Ok(Updated::HandedOver)
        }
        _ => {
            let root = program.parent().ok_or_else(|| failed("the program has no folder".into()))?.to_path_buf();
            let work = work_folder(&root).map_err(failed)?;
            let file = work.join(&a.asset);
            let r = fetch(api, &a, &file, events)
                .and_then(|_| unpack(&file, &work.join("x")))
                .and_then(|_| swap_folder(&work.join("x").join(TOP), &root, fastrsc_cli::VERSION))
                .map_err(failed);
            let _ = std::fs::remove_dir_all(&work);
            r?;
            start_in_place(program, args, env()).map_err(|_| format!("The launcher {} could not be started.", newer))?;
            Ok(Updated::HandedOver)
        }
    })();
    events(Event::Ended);
    r
}

/// A tar.gz or a zip unpacked into `into`.
pub fn unpack(archive: &Path, into: &Path) -> Result<(), String> {
    std::fs::create_dir_all(into).map_err(|e| fastrsc_cli::files::message(&e, into))?;
    if archive.to_string_lossy().ends_with(".zip") {
        return clients::install::unzip(archive, into, &mut |_| {});
    }
    let f = std::fs::File::open(archive).map_err(|e| fastrsc_cli::files::message(&e, archive))?;
    let mut t = tar::Archive::new(flate2::read::GzDecoder::new(f));
    t.set_preserve_permissions(true);
    for e in t.entries().map_err(|e| e.to_string())? {
        let mut e = e.map_err(|e| e.to_string())?;
        if !e.unpack_in(into).map_err(|e| e.to_string())? {
            return Err(format!("the archive's entry {} lands outside its folder", e.path().map(|p| p.display().to_string()).unwrap_or_default()));
        }
    }
    Ok(())
}

/// Each file of `new` moved over its place in `root`, folders made as needed: on Linux and macOS each renamed over its
/// old file in one step; on Windows, which cannot replace a running program but can rename it, each old file renamed
/// aside to `<name>.<own>.old` first (deleted at a later start, `fastrsc_cli::updater::delete_old`), the rename undone
/// if the new file's fails. Files of `root` the release no longer has are left.
pub fn swap_folder(new: &Path, root: &Path, own: &str) -> Result<(), String> {
    let mut files = Vec::new();
    collect(new, Path::new(""), &mut files).map_err(|e| fastrsc_cli::files::message(&e, new))?;
    if files.is_empty() {
        return Err(format!("the release's archive holds nothing in {}/", TOP));
    }
    for rel in files {
        let from = new.join(&rel);
        let to = root.join(&rel);
        if let Some(d) = to.parent() {
            std::fs::create_dir_all(d).map_err(|e| fastrsc_cli::files::message(&e, d))?;
        }
        replace(&from, &to, own).map_err(|e| fastrsc_cli::files::message(&e, &to))?;
    }
    Ok(())
}

fn collect(dir: &Path, rel: &Path, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
    let mut entries: Vec<_> = std::fs::read_dir(dir)?.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        let r = rel.join(e.file_name());
        if e.file_type()?.is_dir() {
            collect(&e.path(), &r, out)?;
        } else {
            out.push(r);
        }
    }
    Ok(())
}

#[cfg(not(windows))]
fn replace(from: &Path, to: &Path, _own: &str) -> std::io::Result<()> {
    std::fs::rename(from, to)
}

#[cfg(windows)]
fn replace(from: &Path, to: &Path, own: &str) -> std::io::Result<()> {
    if !to.exists() {
        return std::fs::rename(from, to);
    }
    let name = to.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let old = to.with_file_name(format!("{}.{}.old", name, own));
    let _ = std::fs::remove_file(&old);
    std::fs::rename(to, &old)?;
    if let Err(e) = std::fs::rename(from, to) {
        let _ = std::fs::rename(&old, to);
        return Err(e);
    }
    Ok(())
}

/// `program` started with `args` as the launcher in this one's place, `env` added to its environment.
pub fn start_in_place(program: &Path, args: &[String], env: Vec<(String, String)>) -> std::io::Result<()> {
    let mut c = std::process::Command::new(program);
    c.args(args)
        .env_remove(fastrsc_cli::updater::HANDED_OVER)
        .env_remove(crate::update::SPLASH)
        .env(crate::update::SUCCEEDS, std::process::id().to_string());
    for (k, v) in env {
        c.env(k, v);
    }
    c.spawn().map(|_| ())
}

/// The successor's splash waited for: until it has taken `state`, its predecessor's splash's file, at most `HANDOVER`.
pub fn await_taken(state: Option<&Path>) {
    let Some(state) = state else { return };
    let end = Instant::now() + HANDOVER;
    while state.exists() && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(50));
    }
    let _ = std::fs::remove_file(state);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_s_files_are_swapped_for_the_release_s_and_others_left() {
        let d = std::env::temp_dir().join(format!("fastrsc-swap-folder-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let (new, root) = (d.join("new"), d.join("root"));
        std::fs::create_dir_all(new.join("licences")).unwrap();
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(new.join("FastRSC"), "new window").unwrap();
        std::fs::write(new.join("fastrsc-cli"), "new cli").unwrap();
        std::fs::write(new.join("licences/slint.txt"), "GPL").unwrap();
        std::fs::write(root.join("FastRSC"), "old window").unwrap();
        std::fs::write(root.join("fastrsc-cli"), "old cli").unwrap();
        std::fs::write(root.join("notes.txt"), "the user's").unwrap();
        swap_folder(&new, &root, "0.1.0").unwrap();
        assert_eq!(std::fs::read_to_string(root.join("FastRSC")).unwrap(), "new window");
        assert_eq!(std::fs::read_to_string(root.join("fastrsc-cli")).unwrap(), "new cli");
        assert_eq!(std::fs::read_to_string(root.join("licences/slint.txt")).unwrap(), "GPL");
        assert_eq!(std::fs::read_to_string(root.join("notes.txt")).unwrap(), "the user's");
        assert!(swap_folder(&d.join("empty-none"), &root, "0.1.0").is_err());
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_tar_gz_is_unpacked_with_its_modes_and_nothing_outside_its_folder() {
        let d = std::env::temp_dir().join(format!("fastrsc-unpack-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let file = d.join("fastrsc-launcher-linux-x64.tar.gz");
        {
            let gz = flate2::write::GzEncoder::new(std::fs::File::create(&file).unwrap(), flate2::Compression::fast());
            let mut t = tar::Builder::new(gz);
            let mut h = tar::Header::new_gnu();
            h.set_size(3);
            h.set_mode(0o755);
            h.set_cksum();
            t.append_data(&mut h, "fastrsc-launcher/FastRSC", &b"exe"[..]).unwrap();
            t.into_inner().unwrap().finish().unwrap();
        }
        unpack(&file, &d.join("x")).unwrap();
        let p = d.join("x/fastrsc-launcher/FastRSC");
        assert_eq!(std::fs::read(&p).unwrap(), b"exe");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(&p).unwrap().permissions().mode() & 0o777, 0o755);
        }
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn the_installer_runs_with_its_progress_shown_nothing_asked_and_its_log() {
        assert_eq!(
            installer_command(Path::new("i.exe"), Path::new("l.log")),
            vec!["i.exe", "/passive", "/norestart", "/log", "l.log"]
        );
        assert_eq!(
            flatpak_advice("0.3.0"),
            "FastRSC 0.3.0 is out. Update it with: flatpak update io.github.fastrsc.Launcher"
        );
    }
}
