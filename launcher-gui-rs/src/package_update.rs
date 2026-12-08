//! The window updating itself at its start (docs/launcher.md §6.5, §6.9): a newer launcher in the release is taken as
//! the whole package the window runs from. A macOS app is swapped for the release's; the Windows installer's install is
//! upgraded by the release's installer, which ends this launcher and starts the new one; the Flatpak is updated by
//! Flatpak's portal, which starts the new one; the window alone (Linux, Windows) is replaced by the release's program,
//! whatever the user named its file. Each file is checked against the signed manifest before anything is unpacked or run.

use crate::clients::{self, Event, Events};
use fastrsc_cli::package::{self, Package};
use fastrsc_cli::places::Places;
use fastrsc_cli::release::{self, Artifact, Release};
use fastrsc_cli::site::SiteApi;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// How long a launcher handing over waits for its successor's splash before it ends all the same.
pub const HANDOVER: Duration = Duration::from_secs(15);

/// What the update did.
pub enum Updated {
    /// The new launcher runs in this one's place: this one ends.
    HandedOver,
    /// The installer ran and ended 0: this one ends, if the installer has not ended it already.
    Installed,
    /// The Flatpak's update failed, as the line says, for a reason `flatpak update` would not mend: the start goes on.
    Skipped(String),
    /// A start unseen inside the Flatpak: the portal may ask the user, so nothing is installed and the start goes on,
    /// the window offering Restart to update once it is opened.
    Deferred,
}

fn kind(p: &Package) -> &'static str {
    match p {
        Package::MacosApp(_) => release::MACOS_APP,
        Package::WindowsInstaller(_) => release::WINDOWS_INSTALLER,
        _ => release::PROGRAM,
    }
}

/// The Windows installer (Inno Setup's) run as an update: its window and bar shown, or nothing for a launcher started
/// unseen (`hidden`); nothing asked, no restart, its log beside it.
pub fn installer_command(exe: &Path, log: &Path, hidden: bool) -> Vec<String> {
    vec![
        exe.to_string_lossy().into_owned(),
        if hidden { "/VERYSILENT" } else { "/SILENT" }.into(),
        "/SUPPRESSMSGBOXES".into(),
        "/NORESTART".into(),
        format!("/LOG={}", log.to_string_lossy()),
    ]
}

/// The file that has the launcher the Windows installer starts, with no arguments, start unseen as the one that ran
/// the installer did: in the data folder's `launcher/`, taken by the next start within `HIDDEN_FOR`.
pub fn hidden_file(places: &Places) -> PathBuf {
    places.data.join("launcher").join("start-unseen")
}

pub const HIDDEN_FOR: Duration = Duration::from_secs(600);

/// Whether this start is the one an update started for a launcher that ran unseen: the file taken.
pub fn take_hidden(places: &Places) -> bool {
    let f = hidden_file(places);
    let fresh = std::fs::metadata(&f)
        .and_then(|m| m.modified())
        .is_ok_and(|t| t.elapsed().is_ok_and(|e| e < HIDDEN_FOR));
    std::fs::remove_file(&f).is_ok() && fresh
}

/// What the splash says of a Flatpak with a newer launcher out that Flatpak's portal does not update.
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
        return flatpak_update(newer, program, args, env, events);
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
            let hidden = args.iter().any(|a| a == fastrsc_cli::login_item::HIDDEN);
            if hidden {
                let f = hidden_file(places);
                std::fs::write(&f, b"").map_err(|e| failed(fastrsc_cli::files::message(&e, &f)))?;
            }
            let cmd = installer_command(&exe, &log, hidden);
            // The installer ends this launcher before it replaces a file, and starts the new one once done.
            let status = std::process::Command::new(&cmd[0])
                .args(&cmd[1..])
                .status()
                .map_err(|e| failed(e.to_string()))?;
            if !status.success() {
                let _ = std::fs::remove_file(hidden_file(places));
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
            replace_program(api, &a, program, fastrsc_cli::VERSION, events).map_err(failed)?;
            start_in_place(program, args, env()).map_err(|_| format!("The launcher {} could not be started.", newer))?;
            Ok(Updated::HandedOver)
        }
    })();
    events(Event::Ended);
    r
}

/// The Flatpak's newest commit installed through Flatpak's portal, the bar measuring it, then the newest version started
/// in this one's place with `args` and `env` added to its environment. Where the portal does not update it (it is
/// missing, the new version needs more permissions, updates are denied) the splash says to run `flatpak update`; any
/// other failure is one line, and the start goes on. A start unseen (`--hidden` in `args`) asks the portal nothing, as
/// its first update asks the user: `Updated::Deferred`.
#[cfg(target_os = "linux")]
pub fn flatpak_update(
    newer: &str,
    program: &Path,
    args: &[String],
    env: &dyn Fn() -> Vec<(String, String)>,
    events: Events,
) -> Result<Updated, String> {
    use crate::flatpak::{self, Installed};
    if args.iter().any(|a| a == fastrsc_cli::login_item::HIDDEN) {
        return Ok(Updated::Deferred);
    }
    events(Event::Began(format!("Updating to {}…", newer)));
    let r = flatpak::install(&mut |f| events(Event::At(f)));
    events(Event::Ended);
    match r {
        Installed::Done => {
            flatpak::spawn_latest(program, args, &env())
                .map_err(|_| format!("The launcher {} could not be started.", newer))?;
            Ok(Updated::HandedOver)
        }
        Installed::ByHand(why) => {
            fastrsc_cli::warn(&format!("Flatpak's portal does not update the launcher: {}", why));
            Err(flatpak_advice(newer))
        }
        Installed::Failed(m) => Ok(Updated::Skipped(format!("The launcher {} could not be installed: {}", newer, m))),
    }
}

#[cfg(not(target_os = "linux"))]
fn flatpak_update(
    newer: &str,
    _: &Path,
    _: &[String],
    _: &dyn Fn() -> Vec<(String, String)>,
    _: Events,
) -> Result<Updated, String> {
    Err(flatpak_advice(newer))
}

/// The release's file `a` downloaded beside `program` and checked, made the one program it holds
/// (`fastrsc_cli::package::program_in_place`), and renamed over `program`, whatever the user named it
/// (`fastrsc_cli::updater::place`: on Windows the running one renamed aside to `<name>.<own>.old` first).
pub fn replace_program(api: &SiteApi, a: &Artifact, program: &Path, own: &str, events: Events) -> Result<(), String> {
    let dir = program.parent().ok_or_else(|| "the program has no folder".to_string())?;
    let name = program.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let (tmp, f) = fastrsc_cli::files::temp_file(dir, &format!(".{}", name), ".new")
        .map_err(|e| fastrsc_cli::files::message(&e, dir))?;
    drop(f);
    let r = fetch(api, a, &tmp, events).and_then(|_| package::program_in_place(&a.asset, &tmp)).and_then(|_| {
        fastrsc_cli::updater::place(&tmp, program, own).map_err(|e| fastrsc_cli::files::message(&e, program))
    });
    if r.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    r
}

/// `program` started with `args` as the launcher in this one's place, `env` added to its environment.
pub fn start_in_place(program: &Path, args: &[String], env: Vec<(String, String)>) -> std::io::Result<()> {
    let mut c = std::process::Command::new(program);
    c.args(args)
        .env_remove(fastrsc_cli::updater::HANDED_OVER)
        .env_remove(crate::update::SPLASH)
        .env_remove(crate::login::MOVED)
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
    fn the_installer_runs_with_its_progress_shown_nothing_asked_and_its_log() {
        let home = std::env::temp_dir().join(format!("fastrsc-gui-unseen-{}", std::process::id()));
        let places = fastrsc_cli::places::Places::current(Some(&home));
        assert!(!take_hidden(&places));
        std::fs::create_dir_all(hidden_file(&places).parent().unwrap()).unwrap();
        std::fs::write(hidden_file(&places), b"").unwrap();
        assert!(take_hidden(&places), "the installer's start is unseen");
        assert!(!take_hidden(&places), "once");
        let _ = std::fs::remove_dir_all(&home);
        assert_eq!(
            installer_command(Path::new("i.exe"), Path::new("l.log"), false),
            vec!["i.exe", "/SILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/LOG=l.log"]
        );
        assert_eq!(installer_command(Path::new("i.exe"), Path::new("l.log"), true)[1], "/VERYSILENT");
        assert_eq!(
            flatpak_advice("0.3.0"),
            "FastRSC 0.3.0 is out. Update it with: flatpak update io.github.fastrsc.Launcher"
        );
    }
}
