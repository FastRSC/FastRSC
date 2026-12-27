//! fastrsc-bots: the bot engine on the player's own machine (docs/self-hosted-bots.md §4, engine::selfhosted).
//!
//! `run` runs the bots of the scripts folder `--folder` (its `.fastrsc/bots.json`) on the worlds of the website
//! `--site`, signed in with the launcher's one sign-in on this machine (`selfhosted::signin`): the launcher's token,
//! taken again whenever its file changes; with none, the launcher's window's sign-in while it runs, else a device code
//! of the engine's own on standard output. Each bot is a hosted-family channel of its world's JVM's link, the links the
//! world list's (`/api/launcher/me`). `signout --site <url>` ends the machine's session on the website and clears it.
//! `--walker` is the release's walker.zip (docs/self-hosted-bots.md §10), taken only at `--walker-sha256`: the walker's
//! module, run in a sandbox (`engine::walker::wasm`), and each realm's files, which the realms its `walker.json` names
//! walk with. For development, `--walker` may be a module alone (`.wasm`, the realms then each a `--realm`), a
//! `--realm <name>:nav=<dir>,placement=<file>[,kimchi]` takes a realm's files from there, and `--defs` and
//! `--sleepwords` stand in for the defs and sleep words built in.
//! The engine records itself in the launcher's data folder (`engine.properties`: its pid, its control port and that
//! port's secret, the owner's alone) and serves its control port (`selfhosted::control`) until SIGTERM, SIGINT or
//! `POST /engine/stop`; then its bots are let go of, their players held in the world as lost connections, which the
//! next start takes up.

use engine::selfhosted::control::{self, ENGINE};
use engine::selfhosted::driver::{Config, Engine};
use engine::selfhosted::signin;
use engine::selfhosted::walker_zip::walker_zip;
use engine::serve::{RealmSettings, Settings, load};
use fastrsc_botlink::client::link::Options;
use fastrsc_cli::places::Places;
use fastrsc_cli::signin::SignInNews;
use fastrsc_cli::site::SiteApi;
use fastrsc_cli::store::MachineStore;
use std::collections::HashMap;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;

const USAGE: &str = "usage: fastrsc-bots run --site <url> --folder <dir> --walker <walker.zip | walk.wasm> \
                     --walker-sha256 <hex> [--realm REALM]... [--defs <defs.ts>] [--sleepwords <file>] | \
                     signout --site <url>\n  REALM: <name>:nav=<dir>,placement=<file>[,kimchi]";

/// The defs and the sleep words of the tree the program is built from: the lab's, and Plutonium's dictionary (the
/// public tree's; the bot's `sleep/words.json` has the same words).
const DEFS: &str = include_str!("../../../../../web/frontend/src/lab/bots/gamedata/defs.ts");
const SLEEP_WORDS: &str = include_str!("../../../../../clients/plutonium/data/Words.json");

struct Args {
    signout: bool,
    site: String,
    folder: PathBuf,
    settings: Settings,
}

fn args() -> Result<Args, String> {
    let mut a = std::env::args().skip(1);
    let signout = match a.next().as_deref() {
        Some("run") => false,
        Some("signout") => true,
        _ => return Err("the command is run or signout".into()),
    };
    let (mut site, mut folder) = (None, None);
    let mut s = Settings { command: "run".into(), ..Settings::default() };
    while let Some(k) = a.next() {
        let mut v = || a.next().ok_or(format!("{k} wants a value"));
        match k.as_str() {
            "--site" => site = Some(v()?),
            "--folder" => folder = Some(PathBuf::from(v()?)),
            "--realm" => {
                let r = RealmSettings::parse(&v()?)?;
                if r.socket.is_some() {
                    return Err(format!("realm {}: no socket= here", r.name));
                }
                s.realms.push(r);
            }
            "--walker" => s.walker = Some(PathBuf::from(v()?)),
            "--walker-sha256" => s.walker_sha256 = Some(v()?),
            "--defs" => s.defs = Some(PathBuf::from(v()?)),
            "--sleepwords" => s.sleepwords = Some(PathBuf::from(v()?)),
            _ => return Err(format!("unknown option {k}")),
        }
    }
    let site = site.ok_or("--site is wanted")?;
    if signout {
        return Ok(Args { signout, site, folder: PathBuf::new(), settings: s });
    }
    let (Some(walker), Some(sha)) = (s.walker.clone(), s.walker_sha256.clone()) else {
        return Err("--walker and --walker-sha256 are wanted".into());
    };
    if walker.extension().is_some_and(|e| e == "zip") {
        walker_zip(&walker, &sha, &mut s)?;
    }
    if s.realms.is_empty() {
        return Err("a --realm is wanted".into());
    }
    s.defs_built_in = Some(DEFS);
    Ok(Args { signout, site, folder: folder.ok_or("--folder is wanted")?, settings: s })
}

fn main() -> ExitCode {
    let r = args().and_then(|a| if a.signout { signout(a) } else { run(a) });
    match r {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("fastrsc-bots: {e}\n{USAGE}");
            ExitCode::FAILURE
        }
    }
}

fn runtime() -> Result<tokio::runtime::Runtime, String> {
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .map_err(|e| format!("the runtime: {e}"))
}

/// What a sign-in tells, on standard output and error.
fn news(api: &SiteApi) -> impl Fn(SignInNews) + Send + Sync + '_ {
    move |n| match n {
        SignInNews::Code(code) => println!("Sign in: open {} and enter {code}", api.at("/link")),
        SignInNews::Failed(m) => eprintln!("fastrsc-bots: not signed in: {m}"),
        SignInNews::Approved => println!("Signed in."),
    }
}

/// The machine's session ended on the website, the launcher's too (it is the one session), and the store cleared.
fn signout(a: Args) -> Result<(), String> {
    let store = MachineStore::new(&Places::current(None).machine_file());
    let Some(m) = store.load(&a.site)? else { return Ok(()) };
    let api = SiteApi::new(&a.site, env!("CARGO_PKG_VERSION"), None);
    if let Err(e) = runtime()?.block_on(api.sign_out(&m.token)) {
        eprintln!("fastrsc-bots: the website was not told: {e}");
    }
    store.forget(&m.token)
}

fn run(a: Args) -> Result<(), String> {
    let places = Places::current(None);
    let store = Arc::new(MachineStore::new(&places.machine_file()));
    let rt = runtime()?;
    let api = Arc::new(SiteApi::new(&a.site, env!("CARGO_PKG_VERSION"), None));
    // Signals heard from here, a stop during the sign-in ending the program at once.
    let _guard = rt.enter();
    fastrsc_cli::signals::install();
    let (machine, me) = rt.block_on(signin::signed_in(&api, &store, &places, &news(&api)))?;
    let loaded = load(&a.settings)?;
    let realms: HashMap<String, &'static engine::Realm<'static>> =
        a.settings.realms.iter().map(|r| r.name.clone()).zip(loaded).collect();
    let links = signin::links(&me);
    let sleep_words = match &a.settings.sleepwords {
        Some(p) => {
            let text = std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))?;
            engine::sleepword::SleepWords::parse(&text).map_err(|e| format!("{}: {e}", p.display()))?
        }
        None => {
            engine::sleepword::SleepWords::parse(SLEEP_WORDS).map_err(|e| format!("the sleep words built in: {e}"))?
        }
    };
    let sleep_words = Some(Arc::new(sleep_words));
    let mut link = Options::defaults("fastrsc-bots");
    link.log = Arc::new(|l: &str| eprintln!("{l}"));
    let cfg = Config {
        folder: a.folder,
        session: machine.token.clone(),
        user: me.user,
        realms,
        links,
        sleep_words,
        link,
        compile: Arc::new(engine::serve::compile_in),
    };
    rt.block_on(async move {
        fastrsc_cli::signals::hook();
        let listener = tokio::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0))
            .await
            .map_err(|e| format!("the control port: {e}"))?;
        let port = listener.local_addr().map_err(|e| e.to_string())?.port();
        let secret = fastrsc_cli::running::secret();
        let _claim = fastrsc_cli::running::claim(&places, ENGINE, port, &secret)?;
        let engine = Engine::start(cfg, tokio::runtime::Handle::current())?;
        eprintln!("fastrsc-bots: control port 127.0.0.1:{port}");
        tokio::spawn(control::serve(listener, engine.clone(), secret));
        tokio::spawn(follow(engine.clone(), api, store, places.clone(), machine.token));
        fastrsc_cli::signals::stopped().await;
        let e = engine.clone();
        tokio::task::spawn_blocking(move || e.quit()).await.map_err(|e| e.to_string())?;
        Ok(())
    })
}

/// The machine's session followed (docs/self-hosted-bots.md §8.2): the store's token taken whenever its file changes,
/// and one the website turns away replaced by a sign-in, the launcher's or the engine's own.
async fn follow(engine: Arc<Engine>, api: Arc<SiteApi>, store: Arc<MachineStore>, places: Places, mut token: String) {
    let mut stamp = store.stamp();
    loop {
        let next = tokio::select! {
            now = store.watch(stamp) => {
                stamp = now;
                match store.load(&api.site) {
                    Ok(Some(m)) => m,
                    _ => continue,
                }
            }
            _ = engine.rejected() => {
                eprintln!("fastrsc-bots: the website turned the session away");
                let _ = store.forget(&token);
                let m = signin::session(&api, &store, &places, Some(&token), &news(&api)).await;
                stamp = store.stamp();
                m
            }
        };
        if next.token != token {
            token = next.token;
            engine.set_session(&token).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sleep_words_built_in_parse() {
        engine::sleepword::SleepWords::parse(SLEEP_WORDS).unwrap();
    }
}
