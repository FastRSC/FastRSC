//! The window's side of the launcher's updates (docs/launcher.md §6.5): while it is open it looks for a later release
//! every 10 minutes and offers Restart to update, never restarting by itself; pressed, it starts itself again as a fresh
//! start, whose splash updates.

use fastrsc_cli::places::Places;
use fastrsc_cli::release::{self, Release, Seen};
use fastrsc_cli::site::SiteApi;
use std::time::Duration;

/// Set in the environment of a launcher started in this one's place: the file its splash goes on from.
pub const SPLASH: &str = "FASTRSC_LAUNCHER_SPLASH";
/// Set in the environment of a launcher started in this one's place (an update, Restart to update): this one's pid,
/// whose window it waits for rather than shows.
pub const SUCCEEDS: &str = "FASTRSC_LAUNCHER_SUCCEEDS";

/// How often an open window looks for a later release; `FASTRSC_RELEASE_CHECK_SECONDS` for a test.
pub fn check_every() -> Duration {
    Duration::from_secs(
        std::env::var("FASTRSC_RELEASE_CHECK_SECONDS").ok().and_then(|v| v.trim().parse().ok()).unwrap_or(600),
    )
}

/// The latest release fetched and checked against `trusted` and the newest taken before; neither recorded nor saved.
pub fn fetch(api: &SiteApi, trusted: &[Vec<u8>], places: &Places) -> Result<Release, String> {
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| e.to_string())?;
    rt.block_on(async {
        let seen = Seen::read(&places.seen_file())?;
        let manifest = api.download(release::FILE, release::MAX_BYTES).await.map_err(|e| e.to_string())?;
        let sig = api.download(release::SIGNATURE, 4096).await.map_err(|e| e.to_string())?;
        if !sig.is_ascii() {
            return Err("the release's signature is not ASCII".to_string());
        }
        release::verify(&manifest, &String::from_utf8_lossy(&sig), trusted, &seen)
    })
}

/// Whether a window open on release `shown` offers to restart for `latest`, a later release.
pub fn offers_restart(shown: Option<&Release>, latest: Option<&Release>) -> bool {
    matches!((shown, latest), (Some(s), Some(l)) if l.serial > s.serial)
}

/// This launcher started again, as a fresh start, with `args`; true when it started, and this one is to end. Inside the
/// Flatpak the new one is started by Flatpak's portal at the newest version installed, so a `flatpak update` done since
/// this one started is what runs.
pub fn relaunch(args: &[String]) -> bool {
    let Ok(program) = fastrsc_cli::updater::own_program() else { return false };
    #[cfg(target_os = "linux")]
    if fastrsc_cli::package::of(&program) == fastrsc_cli::package::Package::Flatpak {
        return flatpak_spawn(&program, args).is_ok();
    }
    let mut c = std::process::Command::new(program);
    c.args(args)
        .env_remove(fastrsc_cli::updater::HANDED_OVER)
        .env_remove(SPLASH)
        .env_remove(crate::login::MOVED)
        .env(SUCCEEDS, std::process::id().to_string());
    c.spawn().is_ok()
}

/// `program` with `args` started by `org.freedesktop.portal.Flatpak`'s `Spawn`, in a new sandbox of the newest version
/// installed (`FLATPAK_SPAWN_FLAGS_LATEST_VERSION`).
#[cfg(target_os = "linux")]
fn flatpak_spawn(program: &std::path::Path, args: &[String]) -> zbus::Result<u32> {
    use std::collections::HashMap;
    use zbus::zvariant::{Fd, Value};
    const LATEST_VERSION: u32 = 2;
    let bytes = |s: &str| s.bytes().chain(std::iter::once(0)).collect::<Vec<u8>>();
    let cwd = bytes(&std::env::current_dir().map(|d| d.to_string_lossy().into_owned()).unwrap_or_else(|_| "/".into()));
    let mut argv = vec![bytes(&program.to_string_lossy())];
    argv.extend(args.iter().map(|a| bytes(a)));
    let fds: HashMap<u32, Fd> = HashMap::new();
    let mut envs: HashMap<String, String> = HashMap::new();
    envs.insert(SUCCEEDS.into(), std::process::id().to_string());
    let options: HashMap<String, Value> = HashMap::new();
    let c = zbus::blocking::Connection::session()?;
    let p = zbus::blocking::Proxy::new(
        &c,
        "org.freedesktop.portal.Flatpak",
        "/org/freedesktop/portal/Flatpak",
        "org.freedesktop.portal.Flatpak",
    )?;
    p.call("Spawn", &(cwd, argv, fds, envs, LATEST_VERSION, options))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(serial: i64) -> Release {
        Release { format: 1, serial, tag: "v0.1.0".into(), launcher: None, runtimes: vec![], clients: vec![] }
    }

    #[test]
    fn restart_is_offered_only_for_a_later_release() {
        assert!(offers_restart(Some(&r(3)), Some(&r(4))));
        assert!(!offers_restart(Some(&r(4)), Some(&r(4))));
        assert!(!offers_restart(None, Some(&r(4))));
        assert!(!offers_restart(Some(&r(4)), None));
    }
}
