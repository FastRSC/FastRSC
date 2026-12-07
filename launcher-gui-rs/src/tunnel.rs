//! The window's tunnel (docs/launcher-tunnel.md §10.2, §10.3): `fastrsc-cli tunnel --control` run as a child, which signs
//! in, reads the website, binds the realms' ports and carries every client; the window reads its state from its control
//! port by long polls and asks it to sign out, bind the ports again or stop. A child that ends without being asked is
//! started again, after 0.5 s doubling to 8 s, and its last line of error told to the window. A tunnel already running in
//! the data folder (a headless `fastrsc-cli tunnel`, or another window's child) is attached to instead, through its
//! control port: the window shows it and leaves it running; once it stops, the window starts its own child.

use fastrsc_cli::json::{self, Value};
use fastrsc_cli::places::Places;
use fastrsc_cli::running::{self, Running};
use fastrsc_cli::site;
use fastrsc_cli::tunnel::directory::Directory;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// What the window shows of the tunnel: its control port's state, the website's last word in it.
#[derive(Clone, Debug, Default)]
pub struct State {
    pub version: i64,
    pub signed_in: bool,
    pub code: Option<String>,
    pub sign_in_failure: Option<String>,
    pub read: bool,
    pub site_failure: Option<String>,
    pub directory: Arc<Directory>,
    pub ports: Vec<(String, i64)>,
    pub port_failures: Vec<(String, String)>,
    /// All the ports' failures in one line; None for none.
    pub port_failure: Option<String>,
    /// The game connections open, which Restart to update waits on.
    pub games: i64,
}

impl State {
    pub fn none() -> State {
        State { version: -1, ..State::default() }
    }

    /// `GET /control/state`'s answer.
    pub fn parse(text: &str) -> Result<State, String> {
        let o = json::object(text)?;
        let me = match o.get("me") {
            Some(Value::Map(m)) => Some(site::parse_me(m)?),
            _ => None,
        };
        let worlds = site::parse_worlds(o.get("worlds").unwrap_or(&Value::Null))?;
        let pairs = |k: &str| -> Vec<(String, Value)> {
            match o.get(k) {
                Some(Value::Map(m)) => m.0.clone(),
                _ => Vec::new(),
            }
        };
        Ok(State {
            version: o.number("version")?,
            signed_in: o.is_true("signedIn"),
            code: o.string_or("code", None),
            sign_in_failure: o.string_or("signInFailure", None),
            read: o.is_true("read"),
            site_failure: o.string_or("siteFailure", None),
            directory: Arc::new(Directory { realms: site::parse_realms(&o)?, worlds, me }),
            ports: pairs("ports")
                .into_iter()
                .filter_map(|(k, v)| if let Value::Long(p) = v { Some((k, p)) } else { None })
                .collect(),
            port_failures: pairs("portFailures")
                .into_iter()
                .map(|(k, v)| (k, if let Value::Str(s) = v { s } else { json::write(&v) }))
                .collect(),
            port_failure: o.string_or("portFailure", None),
            games: o.number("games").unwrap_or(0),
        })
    }

    /// Whether the window can open on it: the website read, and signed in or the sign-in under way, its code or its
    /// failure shown.
    pub fn started(&self) -> bool {
        self.read && (self.signed_in || self.code.is_some() || self.sign_in_failure.is_some())
    }

    /// The port `realm` is on now; 0 for none.
    pub fn port(&self, realm: &str) -> i64 {
        self.ports.iter().find(|p| p.0 == realm).map(|p| p.1).unwrap_or(0)
    }

    /// The realms' keys, lowercase as the files and ports name them, in the site's order.
    pub fn realm_keys(&self) -> Vec<String> {
        self.directory.realms.iter().map(|r| r.key.to_lowercase()).collect()
    }
}

/// What the window hears, on the tunnel's thread.
pub enum News {
    State(State),
    /// The tunnel ended without being asked, and is started again: why, its last line of error.
    Ended(String),
}

pub const FIRST_BACKOFF: Duration = Duration::from_millis(500);
pub const MAX_BACKOFF: Duration = Duration::from_secs(8);
/// A child that ran this long before it ended starts again after the first backoff.
pub const STEADY: Duration = Duration::from_secs(60);
/// The longest the control port is waited for after the child's start.
pub const CONTROL_LINE: Duration = Duration::from_secs(20);
const LOG_MAX: u64 = 1 << 20;

struct Inner {
    child: Option<Child>,
    /// The control port and the secret it takes; None while no tunnel answers.
    control: Option<(u16, String)>,
    /// The tunnel attached to, a running one not this window's.
    attached: Option<Running>,
}

pub struct Tunnel {
    command: Vec<String>,
    places: Places,
    log: PathBuf,
    /// The secret of this window's own child.
    secret: String,
    inner: Mutex<Inner>,
    state: Mutex<State>,
    last_error: Mutex<Option<String>>,
    stopping: AtomicBool,
    /// How many times a tunnel ended unasked.
    ends: AtomicUsize,
    news: Box<dyn Fn(News) + Send + Sync>,
}

/// The native fastrsc-cli the window runs: the one named, else the one beside this program (the packages'), else the
/// newest of the tree's cargo builds (a source build's).
pub fn program(given: Option<PathBuf>) -> Option<PathBuf> {
    let name = if cfg!(windows) { "fastrsc-cli.exe" } else { "fastrsc-cli" };
    if given.is_some() {
        return given;
    }
    let own = std::env::current_exe().ok()?;
    let own = std::fs::canonicalize(&own).unwrap_or(own);
    let beside = own.parent()?.join(name);
    if beside.is_file() {
        return Some(beside);
    }
    let mut up = own.parent();
    while let Some(d) = up {
        let target = d.join("launcher-rs/target");
        if target.is_dir() {
            let mut c: Vec<PathBuf> =
                ["release", "debug"].iter().map(|k| target.join(k).join(name)).filter(|p| p.is_file()).collect();
            c.sort_by_key(|p| std::cmp::Reverse(std::fs::metadata(p).and_then(|m| m.modified()).ok()));
            return c.into_iter().next();
        }
        up = d.parent();
    }
    None
}

impl Tunnel {
    /// `program` run with the window's own `options` (`--site`, `--home`), its output to `log`; `news` hears each state.
    pub fn new(
        program: &Path,
        options: Vec<String>,
        places: Places,
        log: PathBuf,
        news: impl Fn(News) + Send + Sync + 'static,
    ) -> Arc<Tunnel> {
        let mut command = vec![program.to_string_lossy().into_owned(), "tunnel".into(), "--control".into()];
        command.extend(options);
        Arc::new(Tunnel {
            command,
            places,
            log,
            secret: running::secret(),
            inner: Mutex::new(Inner { child: None, control: None, attached: None }),
            state: Mutex::new(State::none()),
            last_error: Mutex::new(None),
            stopping: AtomicBool::new(false),
            ends: AtomicUsize::new(0),
            news: Box::new(news),
        })
    }

    /// Whether the tunnel shown is one already running, not this window's child: closing the window leaves it running.
    pub fn attached(&self) -> bool {
        self.inner.lock().unwrap().attached.is_some()
    }

    pub fn state(&self) -> State {
        self.state.lock().unwrap().clone()
    }

    /// The control port shown now; None while no tunnel answers.
    pub fn control_port(&self) -> Option<u16> {
        self.inner.lock().unwrap().control.as_ref().map(|c| c.0)
    }

    /// The pid of this window's own child, while it runs.
    pub fn child_pid(&self) -> Option<u32> {
        let mut inner = self.inner.lock().unwrap();
        let c = inner.child.as_mut()?;
        matches!(c.try_wait(), Ok(None)).then(|| c.id())
    }

    /// The last line the child wrote to its standard error; None for none.
    pub fn last_error(&self) -> Option<String> {
        self.last_error.lock().unwrap().clone()
    }

    /// The tunnel started, or attached to, and watched on a thread of its own.
    pub fn start(self: &Arc<Tunnel>) {
        let t = self.clone();
        std::thread::Builder::new().name("fastrsc-cli".into()).spawn(move || t.supervise()).expect("a thread");
    }

    fn supervise(&self) {
        let mut backoff = FIRST_BACKOFF;
        while !self.stopping.load(Ordering::SeqCst) {
            if let Some(r) = running::find(&self.places, running::TUNNEL) {
                self.follow(&r);
                if self.stopping.load(Ordering::SeqCst) {
                    return;
                }
                self.ends.fetch_add(1, Ordering::SeqCst);
                (self.news)(News::Ended(format!("pid {} ended", r.pid)));
                continue;
            }
            let started = Instant::now();
            let why = self.run_once();
            if self.stopping.load(Ordering::SeqCst) {
                return;
            }
            if running::find(&self.places, running::TUNNEL).is_some() {
                // Another tunnel claimed the data folder first: this child was refused, and that one is attached to.
                continue;
            }
            self.ends.fetch_add(1, Ordering::SeqCst);
            (self.news)(News::Ended(self.last_error().unwrap_or(why)));
            if started.elapsed() > STEADY {
                backoff = FIRST_BACKOFF;
            }
            std::thread::sleep(backoff);
            backoff = (backoff * 2).min(MAX_BACKOFF);
        }
    }

    /// One child, started and followed until it ends: why it did.
    fn run_once(&self) -> String {
        *self.last_error.lock().unwrap() = None;
        self.rotate();
        let mut c = Command::new(&self.command[0]);
        c.args(&self.command[1..])
            .env("FASTRSC_NO_UPDATE", "1")
            .env("FASTRSC_CONTROL_TOKEN", &self.secret)
            .env_remove("FASTRSC_BIND")
            .env_remove(fastrsc_cli::updater::HANDED_OVER)
            .env_remove(crate::update::SPLASH)
            .env_remove(crate::update::SUCCEEDS)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            // CREATE_NO_WINDOW: no console for the child of a window.
            c.creation_flags(0x0800_0000);
        }
        let (out, err) = {
            let mut inner = self.inner.lock().unwrap();
            if self.stopping.load(Ordering::SeqCst) {
                return "stopped".into();
            }
            let mut child = match c.spawn() {
                Ok(ch) => ch,
                Err(e) => return format!("fastrsc-cli could not be started: {}", e),
            };
            let pipes = (child.stdout.take().expect("stdout"), child.stderr.take().expect("stderr"));
            inner.child = Some(child);
            inner.control = None;
            pipes
        };
        let (tx, rx) = std::sync::mpsc::channel::<u16>();
        let log = Arc::new(Mutex::new(self.log.clone()));
        {
            let log = log.clone();
            std::thread::spawn(move || copy(out, Some(tx), None, &log));
        }
        let (etx, erx) = std::sync::mpsc::channel::<String>();
        {
            let log = log.clone();
            std::thread::spawn(move || copy(err, None, Some(etx), &log));
        }
        let errors = || {
            while let Ok(l) = erx.try_recv() {
                *self.last_error.lock().unwrap() = Some(l);
            }
        };
        let port = match rx.recv_timeout(CONTROL_LINE) {
            Ok(p) => p,
            Err(_) => {
                let code = self.kill();
                errors();
                return format!("fastrsc-cli gave no control port (exit {})", code);
            }
        };
        self.inner.lock().unwrap().control = Some((port, self.secret.clone()));
        let mut since = -1;
        let mut shown = String::new();
        while self.alive() {
            errors();
            match self.call("GET", &format!("/control/state?since={}", since), Duration::from_secs(15)) {
                Ok(body) => match State::parse(&body) {
                    Ok(s) => {
                        since = s.version;
                        self.heard(s, &body, &mut shown);
                    }
                    Err(_) => std::thread::sleep(Duration::from_millis(500)),
                },
                Err(_) => std::thread::sleep(Duration::from_millis(500)),
            }
        }
        let code = self.wait();
        // The child's last words, which its pipes give once it has ended.
        std::thread::sleep(Duration::from_millis(50));
        errors();
        self.inner.lock().unwrap().control = None;
        format!("fastrsc-cli ended (exit {})", code)
    }

    /// The running tunnel `r` followed, its state the window's, until it stops: its pid gone, or its control port not
    /// answering three times a second apart.
    fn follow(&self, r: &Running) {
        {
            let mut inner = self.inner.lock().unwrap();
            inner.control = Some((r.port, r.secret.clone()));
            inner.attached = Some(r.clone());
        }
        let mut since = -1;
        let mut failures = 0;
        let mut shown = String::new();
        while !self.stopping.load(Ordering::SeqCst) {
            match self.call("GET", &format!("/control/state?since={}", since), Duration::from_secs(15)).and_then(|b| {
                let s = State::parse(&b)?;
                Ok((s, b))
            }) {
                Ok((s, body)) => {
                    since = s.version;
                    failures = 0;
                    self.heard(s, &body, &mut shown);
                }
                Err(_) => {
                    failures += 1;
                    if !running::pid_alive(r.pid) || failures >= 3 {
                        break;
                    }
                    std::thread::sleep(Duration::from_secs(1));
                }
            }
        }
        let mut inner = self.inner.lock().unwrap();
        inner.control = None;
        inner.attached = None;
    }

    /// A state kept, and told to the window when it says something new: the website's poll gives a new version each
    /// time, and an idle window draws nothing.
    fn heard(&self, s: State, body: &str, shown: &mut String) {
        *self.state.lock().unwrap() = s.clone();
        let said = body.split_once(',').map(|b| b.1).unwrap_or(body);
        if said != shown {
            *shown = said.to_string();
            (self.news)(News::State(s));
        }
    }

    fn alive(&self) -> bool {
        match self.inner.lock().unwrap().child.as_mut() {
            Some(c) => matches!(c.try_wait(), Ok(None)),
            None => false,
        }
    }

    fn wait(&self) -> i32 {
        loop {
            {
                let mut inner = self.inner.lock().unwrap();
                match inner.child.as_mut() {
                    Some(c) => {
                        if let Ok(Some(s)) = c.try_wait() {
                            return s.code().unwrap_or(-1);
                        }
                    }
                    None => return -1,
                }
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn kill(&self) -> i32 {
        if let Some(c) = self.inner.lock().unwrap().child.as_mut() {
            let _ = c.kill();
        }
        self.wait()
    }

    /// The log kept under 1 MiB: past it, the last start's moved aside.
    fn rotate(&self) {
        if let Some(dir) = self.log.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if std::fs::metadata(&self.log).is_ok_and(|m| m.is_file() && m.len() > LOG_MAX) {
            let mut old = self.log.clone().into_os_string();
            old.push(".old");
            let _ = std::fs::rename(&self.log, old);
        }
    }

    /// A call to the control port: its answer's body.
    fn call(&self, method: &str, path: &str, timeout: Duration) -> Result<String, String> {
        let (port, key) = self.inner.lock().unwrap().control.clone().ok_or("fastrsc-cli is not running")?;
        let (status, body) = running::call(port, &key, method, path, timeout).map_err(|e| e.to_string())?;
        if status != 200 {
            return Err(format!("fastrsc-cli answered {}: {}", status, body.trim()));
        }
        Ok(body)
    }

    /// Signed out: the session ended on the website and forgotten; the next code follows in the state.
    pub fn sign_out(&self) -> Result<(), String> {
        self.call("POST", "/control/signout", Duration::from_secs(10)).map(|_| ())
    }

    /// Each realm's port bound again from the settings: the state after, what could not be bound in it.
    pub fn rebind(&self) -> Result<State, String> {
        let s = State::parse(&self.call("POST", "/control/ports", Duration::from_secs(10))?)?;
        *self.state.lock().unwrap() = s.clone();
        (self.news)(News::State(s.clone()));
        Ok(s)
    }

    /// The child stopped, every client let go and the ports with them, and not started again (`resume` starts it):
    /// true once it has ended. A tunnel attached to is left running.
    pub fn stop(&self) -> bool {
        self.stopping.store(true, Ordering::SeqCst);
        if !self.alive() {
            return true;
        }
        if self.call("POST", "/control/stop", Duration::from_secs(2)).is_err() {
            if let Some(c) = self.inner.lock().unwrap().child.as_mut() {
                let _ = c.kill();
            }
        }
        let end = Instant::now() + Duration::from_secs(10);
        while self.alive() && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(20));
        }
        if self.alive() {
            self.kill();
        }
        !self.alive()
    }

    /// After `stop`: the tunnel started again, as at the start.
    pub fn resume(self: &Arc<Tunnel>) {
        self.stopping.store(false, Ordering::SeqCst);
        self.start();
    }

    /// The first state the window opens on (`State::started`), or one past `after` whose website read failed; None
    /// when the tunnel ended first, or nothing came `within`.
    pub fn await_start(&self, after: i64, within: Duration) -> Option<State> {
        let end = Instant::now() + within;
        let ends = self.ends.load(Ordering::SeqCst);
        while Instant::now() < end && self.ends.load(Ordering::SeqCst) == ends {
            let s = self.state();
            if s.started() || !s.read && s.site_failure.is_some() && s.version > after {
                return Some(s);
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        None
    }
}

/// The child's output to the log; its first line, the control port, to `port`; each line of its errors to `errors`.
fn copy(
    from: impl Read,
    mut port: Option<std::sync::mpsc::Sender<u16>>,
    errors: Option<std::sync::mpsc::Sender<String>>,
    log: &Mutex<PathBuf>,
) {
    for line in BufReader::new(from).lines() {
        let Ok(line) = line else { break };
        if let Some(tx) = port.take() {
            if let Some(p) = line.strip_prefix("control 127.0.0.1:").and_then(|p| p.trim().parse::<u16>().ok()) {
                let _ = tx.send(p);
                continue;
            }
            port = Some(tx);
        }
        if let Some(e) = &errors {
            if !line.trim().is_empty() {
                let _ = e.send(line.clone());
            }
        }
        let path = log.lock().unwrap();
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&*path) {
            let _ = writeln!(f, "{}", line);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_state_is_read_as_the_control_port_gives_it() {
        let s = State::parse(
            r#"{"version":7,"signedIn":false,"code":"ABCD-EFGH","signInFailure":null,"read":true,"siteFailure":null,"realms":[],"worlds":[],"me":null,"ports":{"radium":43594,"kimchi":43595},"portFailures":{"kimchi":"Port 43595 is in use"},"portFailure":"Port 43595 is in use","games":2}"#,
        )
        .unwrap();
        assert_eq!(s.version, 7);
        assert!(!s.signed_in && s.read && s.started());
        assert_eq!(s.code.as_deref(), Some("ABCD-EFGH"));
        assert_eq!(s.port("radium"), 43594);
        assert_eq!(s.port("nowhere"), 0);
        assert_eq!(s.port_failure.as_deref(), Some("Port 43595 is in use"));
        assert_eq!(s.port_failures, vec![("kimchi".to_string(), "Port 43595 is in use".to_string())]);
        assert_eq!(s.games, 2);
        assert!(!State::none().started());
    }
}
