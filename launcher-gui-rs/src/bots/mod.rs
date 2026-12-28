//! The window's Bots entry (docs/self-hosted-bots.md §7): the bot engine on this machine, `fastrsc-bots`, found running
//! in the data folder (`running::ENGINE`) or started from the release's install, and told what to run through its
//! control port (§4.1); the selected character's bot; the scripts folder, `~/FastRSC/lab`, made on first use as
//! `fastrsc_cli::lab` lays it out, the engine's examples offered beside its scripts and copied into it on asking, and its
//! sync with the account as the engine says it (§6). An update never restarts the engine: a newer one in the release shows `Update ready`, and Restart
//! bots stops the engine and starts the new one, which runs again each bot its `bots.json` wants running.

use crate::clients::{self, Context, Events};
use fastrsc_cli::json::{self, Map, Value};
use fastrsc_cli::places::Places;
use fastrsc_cli::release::Release;
use fastrsc_cli::running::{self, Running};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// The release's clients the Bots entry runs: the engine and the walker it is given.
pub const ID: &str = "bots";
pub const WALKER: &str = "walker";
/// How often the engine is asked for its bots while it runs.
pub const POLL: Duration = Duration::from_millis(500);
/// How long a started engine is given to answer on its control port: its sign-in and its realms' walker loaded.
pub const START_WAIT: Duration = Duration::from_secs(120);
/// How long a stopped engine is given to let its bots go and end.
pub const STOP_WAIT: Duration = Duration::from_secs(30);
const CALL: Duration = Duration::from_secs(10);

pub mod panel;

/// A bot of the engine's, as `GET /bots` gives it.
#[derive(Clone, Debug, PartialEq)]
pub struct Bot {
    pub character: String,
    pub realm: String,
    pub world: i64,
    /// Its script's entry in the scripts folder.
    pub script: String,
    /// Wanted running.
    pub running: bool,
    /// `starting`, `running`, `waiting` or `stopped`.
    pub state: String,
    pub why: String,
    /// The script's status line, where the engine gives one.
    pub status: Option<String>,
}

/// The scripts folder's sync with the account, as `GET /bots` gives it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ScriptSync {
    /// `on`, `off`, `waiting` (for the website) or `signed out`.
    pub state: String,
    /// The paths paused by a conflict, and their copies of the account's text.
    pub conflicts: Vec<(String, String)>,
    /// The files that stay in the folder alone, and why.
    pub local: Vec<(String, String)>,
}

impl ScriptSync {
    fn parse(o: &Map) -> Result<ScriptSync, String> {
        let pairs = |k: &str, a: &str, b: &str| -> Result<Vec<(String, String)>, String> {
            o.maps(k)?.into_iter().map(|m| Ok((m.string(a)?, m.string(b)?))).collect()
        };
        Ok(ScriptSync {
            state: o.string("state")?,
            conflicts: pairs("conflicts", "path", "copy")?,
            local: pairs("local", "path", "why")?,
        })
    }

    /// The panel's line: the sync's state, then its first conflict and its first file staying here, each with how
    /// many more. Empty while it is off.
    pub fn line(&self) -> String {
        let mut parts: Vec<String> = vec![match self.state.as_str() {
            "on" => "On".into(),
            "waiting" => "Waiting for the website".into(),
            "signed out" => "Signed out".into(),
            _ => return String::new(),
        }];
        let more = |n: usize| if n > 1 { format!(" (and {} more)", n - 1) } else { String::new() };
        if let Some((path, copy)) = self.conflicts.first() {
            parts.push(format!("{path} paused until {copy} is deleted{}", more(self.conflicts.len())));
        }
        if let Some((path, why)) = self.local.first() {
            parts.push(format!("{path} stays here: {why}{}", more(self.local.len())));
        }
        parts.join(" · ")
    }
}

/// `GET /bots`'s answer.
#[derive(Clone, Debug, PartialEq)]
pub struct Listing {
    /// The engine's release version.
    pub version: String,
    /// A server refused its protocol (ERROR 2).
    pub outdated: bool,
    pub bots: Vec<Bot>,
    pub sync: Option<ScriptSync>,
}

impl Listing {
    pub fn parse(text: &str) -> Result<Listing, String> {
        let o = json::object(text)?;
        let mut bots = Vec::new();
        for b in o.maps("bots")? {
            bots.push(Bot {
                character: b.string("character")?,
                realm: b.string("realm")?,
                world: b.number("world")?,
                script: b.string("script")?,
                running: b.is_true("running"),
                state: b.string("state")?,
                why: b.string_or("why", Some("")).unwrap_or_default(),
                status: b.string_or("status", None).filter(|s| !s.is_empty()),
            });
        }
        Ok(Listing {
            version: o.string_or("version", Some("")).unwrap_or_default(),
            outdated: o.is_true("outdated"),
            bots,
            sync: o.map("sync").ok().map(ScriptSync::parse).transpose()?,
        })
    }

    /// The bots not stopped: starting, running or waiting to log in again.
    pub fn at_work(&self) -> usize {
        self.bots.iter().filter(|b| b.state != "stopped").count()
    }

    /// `character`'s bot in `realm`, the name's case ignored.
    pub fn bot(&self, character: &str, realm: &str) -> Option<&Bot> {
        self.bots.iter().find(|b| b.character.eq_ignore_ascii_case(character) && b.realm.eq_ignore_ascii_case(realm))
    }
}

/// The engine as the panel shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Engine {
    Stopped,
    /// The launcher is starting it, or restarting it.
    Starting,
    /// Running, with this many bots at work.
    Running(usize),
    /// The release has a newer engine than the one running.
    UpdateReady,
    /// A server refused the running engine's protocol.
    OutOfDate,
}

impl Engine {
    /// What `listing` (None while no engine answers) shows, against `release`, the version of the release's engine.
    pub fn of(listing: Option<&Listing>, starting: bool, release: Option<&str>) -> Engine {
        if starting {
            return Engine::Starting;
        }
        let Some(l) = listing else { return Engine::Stopped };
        if l.outdated {
            Engine::OutOfDate
        } else if fastrsc_cli::release::newer(release, Some(&l.version)) {
            Engine::UpdateReady
        } else {
            Engine::Running(l.at_work())
        }
    }

    pub fn line(&self) -> String {
        match self {
            Engine::Stopped => "Stopped".into(),
            Engine::Starting => "Starting…".into(),
            Engine::Running(1) => "Running · 1 bot".into(),
            Engine::Running(n) => format!("Running · {} bots", crate::app::grouped(*n as i64)),
            Engine::UpdateReady => "Update ready".into(),
            Engine::OutOfDate => "This bot engine is out of date".into(),
        }
    }

    /// Whether Restart bots is offered.
    pub fn restart(&self) -> bool {
        matches!(self, Engine::UpdateReady | Engine::OutOfDate)
    }
}

/// The version of `release`'s engine, as the engine names its own: the release's tag less its `v`.
pub fn release_version(release: Option<&Release>) -> Option<String> {
    let c = release?.clients.iter().find(|c| c.id == ID)?;
    Some(c.version.strip_prefix('v').unwrap_or(&c.version).to_string())
}

/// Whether `release` has the engine and the walker for this system: the Bots entry is offered then.
pub fn offered(release: Option<&Release>, os: &str, arch: &str) -> bool {
    let Some(r) = release else { return false };
    [ID, WALKER].iter().all(|id| r.clients.iter().any(|c| c.id == *id && c.artifact(os, arch).is_some()))
}

/// A script's entry as the picker names it.
pub fn shown_script(entry: &str) -> String {
    entry.strip_suffix(".ts").unwrap_or(entry).to_string()
}

/// The selected character's bot, in a line: what it does, its script, and the script's status line or why it waits or
/// stopped. Empty for no bot.
pub fn bot_line(bot: Option<&Bot>) -> String {
    let Some(b) = bot else { return String::new() };
    let mut parts: Vec<String> = Vec::new();
    match b.state.as_str() {
        "starting" => parts.extend(["Starting".into(), shown_script(&b.script)]),
        "running" => {
            parts.extend(["Running".into(), shown_script(&b.script)]);
            parts.extend(b.status.clone());
        }
        "waiting" => parts.extend(["Waiting".into(), shown_script(&b.script), b.why.clone()]),
        _ => {
            parts.push("Stopped".into());
            if b.why != "stopped" {
                parts.push(b.why.clone());
            }
        }
    }
    parts.retain(|p| !p.is_empty());
    parts.join(" · ")
}

/// Whether the bot's button is Stop: it is wanted running and not stopped.
pub fn stoppable(bot: Option<&Bot>) -> bool {
    bot.is_some_and(|b| b.running && b.state != "stopped")
}

/// Sign out's question while `at_work` bots run on this machine; None for none, when it asks nothing.
pub fn sign_out_question(at_work: usize) -> Option<String> {
    match at_work {
        0 => None,
        1 => Some("This also stops 1 bot running on this machine.".into()),
        n => Some(format!("This also stops {} bots running on this machine.", crate::app::grouped(n as i64))),
    }
}

/// The scripts folder: `~/FastRSC/lab`.
pub fn lab(places: &Places) -> PathBuf {
    fastrsc_cli::lab::folder(places)
}

/// `folder` made as `fastrsc_cli::lab` lays it out where it does not exist: whether it was made.
pub fn make_lab(folder: &Path) -> Result<bool, String> {
    fastrsc_cli::lab::make(folder)
}

/// The picker's scripts: the engine's examples, `examples/<name>.ts`, then the folder's ([`scripts`]).
pub fn choices(folder: &Path) -> Vec<String> {
    let mut out = fastrsc_cli::lab::examples();
    out.extend(scripts(folder));
    out
}

/// Whether `entry` is one of the engine's examples, which Copy to my scripts copies into the folder.
pub fn is_example(entry: &str) -> bool {
    fastrsc_cli::lab::example(entry).is_some()
}

/// The scripts in `folder` the engine compiles a bot's from: its `.ts` files but declarations, by their paths there,
/// in its folders too but dot folders and `node_modules`, sorted.
pub fn scripts(folder: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let mut todo = vec![(folder.to_path_buf(), String::new())];
    while let Some((dir, prefix)) = todo.pop() {
        let Ok(read) = std::fs::read_dir(&dir) else { continue };
        for e in read.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') || name == "node_modules" {
                continue;
            }
            match e.file_type() {
                Ok(t) if t.is_dir() => todo.push((e.path(), format!("{}{}/", prefix, name))),
                Ok(t) if t.is_file() && name.ends_with(".ts") && !name.ends_with(".d.ts") => {
                    out.push(format!("{}{}", prefix, name))
                }
                _ => {}
            }
        }
    }
    out.sort();
    out
}

/// The engine's control port.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Control {
    pub port: u16,
    pub secret: String,
}

impl From<&Running> for Control {
    fn from(r: &Running) -> Control {
        Control { port: r.port, secret: r.secret.clone() }
    }
}

impl Control {
    fn call(&self, method: &str, path: &str, body: Option<Map>) -> Result<String, String> {
        let body = body.map(|m| json::write(&Value::Map(m)));
        let (status, text) = running::call_with(self.port, &self.secret, method, path, body.as_deref(), CALL)
            .map_err(|e| format!("the bot engine did not answer: {}", e))?;
        if status == 200 {
            return Ok(text);
        }
        let why = json::object(&text)
            .ok()
            .and_then(|o| o.string_or("message", None))
            .unwrap_or_else(|| format!("the bot engine answered {}", status));
        Err(why)
    }

    pub fn list(&self) -> Result<Listing, String> {
        Listing::parse(&self.call("GET", "/bots", None)?)
    }

    /// `character`'s bot run on `realm`'s `world` with `script`, an entry of the scripts folder.
    pub fn run(&self, character: &str, realm: &str, world: i64, script: &str) -> Result<(), String> {
        let m = Map::new()
            .with("character", character)
            .with("realm", realm)
            .with("world", Value::Long(world))
            .with("script", script);
        self.call("POST", "/bots/run", Some(m)).map(|_| ())
    }

    pub fn stop(&self, character: &str) -> Result<(), String> {
        self.call("POST", "/bots/stop", Some(Map::new().with("character", character))).map(|_| ())
    }

    /// The engine asked to let its bots go and end.
    pub fn stop_engine(&self) -> Result<(), String> {
        self.call("POST", "/engine/stop", None).map(|_| ())
    }

    /// The local bots page (docs/self-hosted-bots.md §5.1): the secret in the fragment, which the page keeps.
    pub fn page(&self) -> String {
        format!("http://127.0.0.1:{}/#{}", self.port, self.secret)
    }

    /// The local lab on the scripts folder.
    pub fn lab_page(&self) -> String {
        format!("http://127.0.0.1:{}/lab#{}", self.port, self.secret)
    }
}

/// The release's engine and walker installed for this system.
#[derive(Clone, Debug, PartialEq)]
pub struct Installed {
    pub program: PathBuf,
    pub walker: PathBuf,
    pub walker_sha256: String,
}

/// The release's engine and walker installed, as a client is (docs/launcher.md §6.6), the bar measuring each download.
pub fn install(cx: &Context, release: &Release, events: Events) -> Result<Installed, String> {
    let of =
        |id: &str| release.clients.iter().find(|c| c.id == id).ok_or_else(|| format!("The release has no {}.", id));
    let (engine, walker) = (of(ID)?, of(WALKER)?);
    let engine_dir = clients::install_one(cx, engine, events)?;
    let walker_dir = clients::install_one(cx, walker, events)?;
    let program = clients::launch::command(engine, &engine_dir, None, None)?.remove(0);
    let sha = walker.artifact(&cx.places.os, &cx.places.arch).map(|a| a.sha256.clone()).unwrap_or_default();
    Ok(Installed {
        program: PathBuf::from(program),
        walker: clients::resolve(&walker_dir, &walker.main),
        walker_sha256: sha,
    })
}

/// The command that runs the engine on `folder` for `site`; with the window's `--home`, the engine's too, so that it
/// signs in and records itself where the window does.
pub fn command(i: &Installed, site: &str, folder: &Path, home: Option<&Path>) -> Vec<String> {
    let p = |p: &Path| p.display().to_string();
    let mut cmd = vec![
        p(&i.program),
        "run".into(),
        "--site".into(),
        site.into(),
        "--folder".into(),
        p(folder),
        "--walker".into(),
        p(&i.walker),
        "--walker-sha256".into(),
        i.walker_sha256.clone(),
    ];
    if let Some(h) = home {
        cmd.extend(["--home".into(), p(h)]);
    }
    cmd
}

/// The engine's log in the launcher's.
pub fn log(places: &Places) -> PathBuf {
    clients::logs(places).join("fastrsc-bots.log")
}

/// `cmd` started apart from the window, which it outlives, its output appended to `log`; then waited for until it
/// answers on its control port, at most `within`. Where it ends first, its log's last line says why.
pub fn start(places: &Places, cmd: &[String], log: &Path, within: Duration) -> Result<Running, String> {
    if let Some(parent) = log.parent() {
        std::fs::create_dir_all(parent).map_err(|e| fastrsc_cli::files::message(&e, parent))?;
    }
    let from = std::fs::metadata(log).map(|m| m.len()).unwrap_or(0);
    let out = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log)
        .map_err(|e| fastrsc_cli::files::message(&e, log))?;
    let err = out.try_clone().map_err(|e| fastrsc_cli::files::message(&e, log))?;
    let mut b = std::process::Command::new(&cmd[0]);
    b.args(&cmd[1..]).stdin(std::process::Stdio::null()).stdout(out).stderr(err);
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        b.process_group(0);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        b.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = b.spawn().map_err(|e| format!("Cannot run program \"{}\": {}", cmd[0], e))?;
    let end = Instant::now() + within;
    let found = loop {
        if let Some(r) = running::find(places, running::ENGINE).filter(|r| r.pid == child.id()) {
            break Ok(r);
        }
        if let Ok(Some(status)) = child.try_wait() {
            let said = std::fs::read(log)
                .ok()
                .map(|b| String::from_utf8_lossy(&b[(from as usize).min(b.len())..]).into_owned());
            let last = said.as_deref().and_then(|s| s.lines().rev().find(|l| !l.trim().is_empty())).map(str::trim);
            break Err(match last {
                Some(l) => format!("The bot engine ended: {}", l),
                None => format!("The bot engine ended ({}).", status),
            });
        }
        if Instant::now() >= end {
            break Err("The bot engine did not start in time.".into());
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    std::thread::Builder::new()
        .name("engine-reaper".into())
        .spawn(move || {
            let _ = child.wait();
        })
        .map_err(|e| e.to_string())?;
    found
}

/// The engine `r` asked to stop, and waited for until its process has ended, at most `within`.
pub fn stop(r: &Running, within: Duration) -> Result<(), String> {
    Control::from(r).stop_engine()?;
    let end = Instant::now() + within;
    while running::pid_alive(r.pid) {
        if Instant::now() >= end {
            return Err("The bot engine did not stop in time.".into());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    Ok(())
}

/// The engine running in `places`' data folder followed on a thread of its own: `news` hears its bots each time they
/// change, and None, with no engine, once it is gone.
pub fn watch(places: Places, news: impl Fn(Option<(Running, Listing)>) + Send + 'static) {
    std::thread::Builder::new()
        .name("bots".into())
        .spawn(move || {
            let mut last: Option<Option<(Running, Listing)>> = None;
            let mut engine: Option<Running> = None;
            loop {
                if engine.is_none() {
                    engine = running::find(&places, running::ENGINE);
                }
                let now = engine.clone().and_then(|r| {
                    let mut failures = 0;
                    loop {
                        match Control::from(&r).list() {
                            Ok(l) => return Some((r, l)),
                            Err(_) if failures < 2 && running::pid_alive(r.pid) => failures += 1,
                            Err(_) => return None,
                        }
                        std::thread::sleep(POLL);
                    }
                });
                if now.is_none() {
                    engine = None;
                }
                if last.as_ref() != Some(&now) {
                    last = Some(now.clone());
                    news(now);
                }
                std::thread::sleep(POLL);
            }
        })
        .expect("a thread");
}

#[cfg(test)]
mod tests;
