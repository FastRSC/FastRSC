//! The game clients installed and started (docs/launcher.md §6.6, §9; docs/launcher-tunnel.md §8): Play
//! and Folder, apart from the window. Each call here blocks, downloading on a runtime of its own: the window
//! calls it from a worker thread, outside any tokio runtime. What the window shows comes back as text and paths, and as
//! `Event`s while a download installs.

pub mod configs;
pub mod install;
pub mod launch;
pub mod old_installs;

use configs::Setup;
use fastrsc_cli::places::{self, Places};
use fastrsc_cli::release::{Client, Release};
use fastrsc_cli::site::SiteApi;
use fastrsc_cli::tunnel::directory::Directory;
use install::Installer;
use std::path::{Path, PathBuf};

/// An install that downloads, as the window shows it.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// It began: the status line says the text (`Installing <client>…`, `Installing the runtime…`), and the bar
    /// measures from empty.
    Began(String),
    /// How far it is, 0 to 1.
    At(f64),
    /// It ended, done or failed: the bar goes idle, and the status line says again what it said before.
    Ended,
}

pub type Events<'a> = &'a dyn Fn(Event);

/// Where the installs and the users' folders go, the website the files come from, and `--client-java`, the Java every
/// Java client runs on in place of the release's runtime.
pub struct Context<'a> {
    pub site: &'a SiteApi,
    pub places: &'a Places,
    pub client_java: Option<&'a Path>,
}

/// The user's side of a client's folder: the machine token and its file, and the characters the folder is made for.
pub struct Login<'a> {
    pub token: &'a str,
    pub token_file: &'a Path,
    pub directory: &'a Directory,
}

/// What Play did.
#[derive(Clone, Debug, PartialEq)]
pub enum PlayOutcome {
    /// The client started: the status line says `said` (`<client>: <character>.`).
    Started { said: String, pid: u32 },
    /// A client the user runs by hand, its folder ready: the status line says `said`, and the window opens `folder`,
    /// saying `unopened` where nothing opens it.
    ByHand { said: String, folder: PathBuf, unopened: String },
}

/// A folder Open folder opens: the status line says `said` first where there is one, and `unopened` where nothing opens
/// it.
#[derive(Clone, Debug, PartialEq)]
pub struct Opened {
    pub folder: PathBuf,
    pub said: Option<String>,
    pub unopened: String,
}

/// `base` and a release's relative path (plain names joined by `/`), a name at a time, as `Path.resolve` makes it on
/// every system.
pub(crate) fn resolve(base: &Path, relative: &str) -> PathBuf {
    let mut p = base.to_path_buf();
    for part in relative.split('/').filter(|s| !s.is_empty()) {
        p.push(part);
    }
    p
}

/// `<folders>/<realm's folder>`: the folder of a realm's client folders.
pub fn realm_folders(places: &Places, realm: &str) -> PathBuf {
    places.folders.join(places::realm_folder(realm))
}

/// The folder of the launcher's logs, a client's among them.
pub fn logs(places: &Places) -> PathBuf {
    places.data.join("logs")
}

/// The folder of the installed runtimes.
pub fn runtimes(places: &Places) -> PathBuf {
    places.data.join("runtimes")
}

/// Why a Play or Open folder failed: a sentence said as it is, or a failure the caller puts in its own sentence.
enum Failure {
    Said(String),
    Failed(String),
}

impl From<String> for Failure {
    fn from(m: String) -> Failure {
        Failure::Failed(m)
    }
}

impl Failure {
    fn said(self, sentence: impl FnOnce(String) -> String) -> String {
        match self {
            Failure::Said(s) => s,
            Failure::Failed(m) => sentence(m),
        }
    }
}

/// What Play says, on the window's thread, before any work, where it cannot start: signed out, no release, no character
/// picked, or the realm of no port. None where it can.
pub fn refusal(signed_in: bool, release: bool, character: bool, realm: &str, port: u16) -> Option<String> {
    if !signed_in || !release || !character {
        return Some(
            if !signed_in {
                "Sign in first."
            } else if !release {
                "No release of the clients."
            } else {
                "Pick a character."
            }
            .into(),
        );
    }
    if port == 0 {
        return Some(format!("{} has no port: see Settings.", fastrsc_cli::jstr::capitalize(realm)));
    }
    None
}

/// What the status line says while Play works.
pub fn starting(client: &Client) -> String {
    format!("Starting {}…", client.name)
}

/// One install that downloads, as the window shows it: `Began(began)`, its fractions, `Ended`.
fn shown<T>(events: Events, began: String, work: impl FnOnce(&dyn Fn(&fastrsc_cli::release::Artifact, f64)) -> T) -> T {
    events(Event::Began(began));
    let r = work(&|_, f| events(Event::At(f)));
    events(Event::Ended);
    r
}

/// `client` installed for this system: its folder.
fn install_client(cx: &Context, client: &Client, events: Events) -> Result<PathBuf, Failure> {
    let Some(a) = client.artifact(&cx.places.os, &cx.places.arch) else {
        return Err(Failure::Said(format!("{} has no build for this system.", client.name)));
    };
    let quiet = Installer::new(cx.site, &cx.places.clients(), &|_, _| {});
    if quiet.installed(client, a) {
        return Ok(quiet.install(client, a)?);
    }
    Ok(shown(events, format!("Installing {}…", client.name), |p| {
        Installer::new(cx.site, &cx.places.clients(), p).install(client, a)
    })?)
}

/// `client` installed for this system, as Play installs it: its folder; where it fails, why in a sentence.
pub fn install_one(cx: &Context, client: &Client, events: Events) -> Result<PathBuf, String> {
    install_client(cx, client, events)
        .map_err(|f| f.said(|m| format!("{} could not be installed: {}", client.name, m)))
}

/// The Java `client` runs on: `--client-java`, else the release's runtime for this system, installed first; None for a
/// native client.
fn runtime_for(cx: &Context, client: &Client, release: &Release, events: Events) -> Result<Option<PathBuf>, Failure> {
    let Some(id) = &client.runtime else { return Ok(None) };
    if let Some(j) = cx.client_java {
        return Ok(Some(j.to_path_buf()));
    }
    let Some(rt) = release.runtime(id, &cx.places.os, &cx.places.arch) else {
        return Err(Failure::Said(launch::no_runtime(client)));
    };
    let runtimes = runtimes(cx.places);
    if install::runtime_installed(rt, &runtimes) {
        return Ok(Some(Installer::new(cx.site, &cx.places.clients(), &|_, _| {}).install_runtime(rt, &runtimes)?));
    }
    Ok(Some(shown(events, "Installing the runtime…".into(), |p| {
        Installer::new(cx.site, &cx.places.clients(), p).install_runtime(rt, &runtimes)
    })?))
}

/// The runtime each of `release`'s clients runs on, for this system, installed as one measure; none with
/// `--client-java`. Where it fails, the splash says `The runtime could not be installed: <why>`.
pub fn install_runtimes(cx: &Context, release: &Release, events: Events) -> Result<(), String> {
    if cx.client_java.is_some() {
        return Ok(());
    }
    let runtimes = runtimes(cx.places);
    let mut needed: Vec<&fastrsc_cli::release::Runtime> = Vec::new();
    for c in &release.clients {
        if let Some(rt) = c.runtime.as_deref().and_then(|id| release.runtime(id, &cx.places.os, &cx.places.arch))
            && !needed.iter().any(|n| n.id == rt.id)
        {
            needed.push(rt);
        }
    }
    let downloads: Vec<_> =
        needed.iter().filter(|rt| !install::runtime_installed(rt, &runtimes)).map(|rt| rt.artifact.clone()).collect();
    let work = |p: &dyn Fn(&fastrsc_cli::release::Artifact, f64)| -> Result<(), String> {
        let installer = Installer::new(cx.site, &cx.places.clients(), p);
        for rt in &needed {
            installer.install_runtime(rt, &runtimes)?;
        }
        Ok(())
    };
    if downloads.is_empty() {
        return work(&|_, _| {});
    }
    events(Event::Began("Installing the runtime…".into()));
    let measure = install::across(downloads, |f| events(Event::At(f)));
    let r = work(&measure);
    events(Event::Ended);
    r.map_err(|e| format!("The runtime could not be installed: {}", e))
}

/// What `client`'s folder in `realm`'s is made for: the token, the realm's port, the user's characters in that realm,
/// the one played.
pub fn setup(login: &Login, realm: &str, port: u16, played: Option<&str>) -> Setup {
    Setup::of(login.directory, realm, login.token, port, played)
}

/// `client` installed, its runtime too, and its folder in `realm`'s readied as Play readies it: the install, the Java
/// it runs on, and the folder.
fn prepare(
    cx: &Context,
    release: &Release,
    client: &Client,
    realm: &str,
    setup: &Setup,
    events: Events,
) -> Result<(PathBuf, Option<PathBuf>, PathBuf), Failure> {
    let dir = install_client(cx, client, events)?;
    let java = runtime_for(cx, client, release, events)?;
    let windows = cx.places.os == "windows";
    let folder = launch::folder(client, &dir, java.as_deref(), &realm_folders(cx.places, realm), Some(setup), windows)?;
    Ok((dir, java, folder))
}

/// `client`'s folder in `realm`'s in `~/FastRSC`, readied as Play readies it, with nobody played: the folder.
pub fn prepare_folder(
    cx: &Context,
    release: &Release,
    client: &Client,
    realm: &str,
    port: u16,
    login: &Login,
    events: Events,
) -> Result<PathBuf, String> {
    prepare(cx, release, client, realm, &setup(login, realm, port, None), events)
        .map(|(_, _, folder)| folder)
        .map_err(|f| f.said(|m| format!("{}'s folder could not be made: {}", client.name, m)))
}

/// Play: `client` installed (its runtime too), its folder in `realm`'s readied for `character`, and the client started
/// there for `character`, its output in the logs' `<id>-<realm>-<character>.log`; or, for one the user runs by hand, its
/// folder ready. The status line says `starting` meanwhile, and on an error what the error says.
#[allow(clippy::too_many_arguments)]
pub fn play(
    cx: &Context,
    release: &Release,
    client: &Client,
    realm: &str,
    port: u16,
    character: &str,
    login: &Login,
    events: Events,
) -> Result<PlayOutcome, String> {
    let r = (|| -> Result<PlayOutcome, Failure> {
        let (dir, java, folder) =
            prepare(cx, release, client, realm, &setup(login, realm, port, Some(character)), events)?;
        if client.by_hand {
            let run = launch::run_script(client, cx.places.os == "windows");
            let f = folder.display();
            return Ok(PlayOutcome::ByHand {
                said: format!("{} is ready in {}: run {} there.", client.name, f, run),
                unopened: format!("{} is ready in {}, which could not be opened: run {} there.", client.name, f, run),
                folder,
            });
        }
        let log = logs(cx.places).join(format!("{}-{}-{}.log", client.id, realm, character));
        let pid = launch::start(
            client,
            &dir,
            &folder,
            java.as_deref(),
            Some(&folder),
            login.token_file,
            Some(character),
            &log,
        )?;
        Ok(PlayOutcome::Started { said: format!("{}: {}.", client.name, character), pid })
    })();
    r.map_err(|f| f.said(|m| format!("{} could not start: {}", client.name, m)))
}

/// Open folder: `client`'s folder in `realm`'s, readied as Play readies it; `~/FastRSC` itself, made where missing, for
/// a custom client (None) or no realm. None where there is nothing to open: a client of no folder, or no release.
pub fn open_folder(
    cx: &Context,
    release: Option<&Release>,
    client: Option<&Client>,
    realm: Option<&str>,
    port: u16,
    login: &Login,
    events: Events,
) -> Result<Option<Opened>, String> {
    let folders = &cx.places.folders;
    let (Some(client), Some(realm)) = (client, realm) else {
        std::fs::create_dir_all(folders).map_err(|e| {
            format!("{} could not be made: {}", folders.display(), fastrsc_cli::files::message(&e, folders))
        })?;
        return Ok(Some(Opened {
            folder: folders.clone(),
            said: None,
            unopened: format!("Open {} in your file manager.", folders.display()),
        }));
    };
    let Some(release) = release.filter(|_| client.folder.is_some()) else { return Ok(None) };
    let folder = prepare_folder(cx, release, client, realm, port, login, events)?;
    Ok(Some(Opened {
        said: Some(format!("{}'s folder: {}", client.name, folder.display())),
        unopened: format!("Open {} in your file manager.", folder.display()),
        folder,
    }))
}

#[cfg(test)]
pub(crate) mod tests;
