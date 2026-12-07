//! The window's tunnel (docs/launcher-tunnel.md §10.2, §10.3), in the window's own process: launcher-rs's `control::run`
//! signs in, reads the website, binds the realms' ports and carries every client, and the window reads its state from
//! it directly and asks it to sign out, bind the ports again or stop. A tunnel that cannot start, or ends without being
//! asked, is started again, after 0.5 s doubling to 8 s, and why told to the window. A tunnel already running in the data
//! folder (a headless `fastrsc-cli tunnel`) is attached to instead, through its control port: the window shows it and
//! leaves it running; once it stops, the window starts its own.

use fastrsc_cli::control::{self, Control};
use fastrsc_cli::headless::Headless;
use fastrsc_cli::json::{self, Value};
use fastrsc_cli::running::{self, Running};
use fastrsc_cli::site;
use fastrsc_cli::sync::Locked;
use fastrsc_cli::tunnel::directory::Directory;
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// What the window shows of the tunnel: its state as the control port gives it, the website's last word in it.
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
/// A tunnel that ran this long before it ended starts again after the first backoff.
pub const STEADY: Duration = Duration::from_secs(60);
/// The longest a stop is waited for.
pub const STOP_WAIT: Duration = Duration::from_secs(10);
const LOG_MAX: u64 = 1 << 20;

/// The window's own tunnel while it runs.
struct Own {
    control: Arc<Control>,
    /// Set once it has started.
    tunnel: Option<(Arc<fastrsc_cli::tunnel::Tunnel>, tokio::runtime::Handle)>,
}

struct Inner {
    own: Option<Own>,
    /// The control port and the secret it takes; None while no tunnel answers.
    control: Option<(u16, String)>,
    /// The tunnel attached to, a running one not this window's.
    attached: Option<Running>,
}

pub struct Tunnel {
    headless: Headless,
    inner: Mutex<Inner>,
    /// Whether the window's own tunnel runs: its ports and its claim on the data folder held.
    running: AtomicBool,
    state: Mutex<State>,
    last_error: Mutex<Option<String>>,
    stopping: AtomicBool,
    /// How many times a tunnel ended unasked.
    ends: AtomicUsize,
    news: Box<dyn Fn(News) + Send + Sync>,
}

/// The log the tunnel's lines go to, besides the window's own output.
static LOG: Mutex<Option<PathBuf>> = Mutex::new(None);

impl Tunnel {
    /// The tunnel `headless` describes (its website, data folder and machine token), its lines to `log`; `news` hears
    /// each state.
    pub fn new(headless: Headless, log: PathBuf, news: impl Fn(News) + Send + Sync + 'static) -> Arc<Tunnel> {
        *LOG.locked() = Some(log);
        fastrsc_cli::copy_output(|line, _| {
            let path = LOG.locked();
            if let Some(f) = path.as_ref().and_then(|p| std::fs::OpenOptions::new().create(true).append(true).open(p).ok()) {
                let _ = writeln!(&f, "{}", line);
            }
        });
        Arc::new(Tunnel {
            headless,
            inner: Mutex::new(Inner { own: None, control: None, attached: None }),
            running: AtomicBool::new(false),
            state: Mutex::new(State::none()),
            last_error: Mutex::new(None),
            stopping: AtomicBool::new(false),
            ends: AtomicUsize::new(0),
            news: Box::new(news),
        })
    }

    /// Whether the tunnel shown is one already running, not this window's: closing the window leaves it running.
    pub fn attached(&self) -> bool {
        self.inner.locked().attached.is_some()
    }

    /// Whether the window's own tunnel runs.
    pub fn own(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }

    pub fn state(&self) -> State {
        self.state.locked().clone()
    }

    /// The control port shown now, the window's own tunnel's or the one attached to; None while no tunnel answers.
    pub fn control_port(&self) -> Option<u16> {
        self.inner.locked().control.as_ref().map(|c| c.0)
    }

    /// Why the window's own tunnel last failed to start or ended; None for no failure.
    pub fn last_error(&self) -> Option<String> {
        self.last_error.locked().clone()
    }

    /// The tunnel started, or attached to, and watched on a thread of its own.
    pub fn start(self: &Arc<Tunnel>) {
        let t = self.clone();
        std::thread::Builder::new().name("tunnel".into()).spawn(move || t.supervise()).expect("a thread");
    }

    fn supervise(&self) {
        let mut backoff = FIRST_BACKOFF;
        while !self.stopping.load(Ordering::SeqCst) {
            if let Some(r) = running::find(&self.headless.places, running::TUNNEL) {
                self.follow(&r);
                if self.stopping.load(Ordering::SeqCst) {
                    return;
                }
                self.ends.fetch_add(1, Ordering::SeqCst);
                (self.news)(News::Ended(format!("pid {} ended", r.pid)));
                continue;
            }
            let started = Instant::now();
            let why = self.run_own();
            if self.stopping.load(Ordering::SeqCst) {
                return;
            }
            if running::find(&self.headless.places, running::TUNNEL).is_some() {
                // Another tunnel claimed the data folder first: that one is attached to.
                continue;
            }
            self.ends.fetch_add(1, Ordering::SeqCst);
            (self.news)(News::Ended(why));
            if started.elapsed() > STEADY {
                backoff = FIRST_BACKOFF;
            }
            std::thread::sleep(backoff);
            backoff = (backoff * 2).min(MAX_BACKOFF);
        }
    }

    /// The window's own tunnel, run on this thread until it ends: why it did.
    fn run_own(&self) -> String {
        let c = Control::new(running::secret(), &self.headless.places);
        {
            let mut inner = self.inner.locked();
            if self.stopping.load(Ordering::SeqCst) {
                return "stopped".into();
            }
            inner.own = Some(Own { control: c.clone(), tunnel: None });
        }
        self.running.store(true, Ordering::SeqCst);
        rotate();
        // A panic in the tunnel outside a session's or a link's task ends this run alone: it is said, and started again.
        let run = || match tokio::runtime::Builder::new_current_thread().enable_all().build() {
            Ok(rt) => {
                let (tx, rx) = tokio::sync::oneshot::channel();
                let r = rt.block_on(async {
                    let run = control::run(&self.headless, c.clone(), |t, port| {
                        let mut inner = self.inner.locked();
                        inner.control = Some((port, c.secret.clone()));
                        if let Some(o) = inner.own.as_mut() {
                            o.tunnel = Some((t.clone(), tokio::runtime::Handle::current()));
                        }
                        let _ = tx.send(t);
                    });
                    let follow = async {
                        match rx.await {
                            Ok(t) => self.forward(&c, &t).await,
                            Err(_) => std::future::pending().await,
                        }
                    };
                    tokio::select! {
                        r = run => r,
                        _ = follow => Ok(()),
                    }
                });
                rt.shutdown_timeout(Duration::from_millis(100));
                r
            }
            Err(e) => Err(e.to_string()),
        };
        let mut failed = None;
        let ended = fastrsc_cli::sync::call(run, |m| failed = Some(m));
        {
            let mut inner = self.inner.locked();
            inner.own = None;
            inner.control = None;
        }
        self.running.store(false, Ordering::SeqCst);
        let why = match ended {
            Some(Ok(())) => "the tunnel ended".to_string(),
            Some(Err(m)) => format!("the tunnel could not start: {}", m),
            None => format!("the tunnel failed: {}", failed.unwrap_or_default()),
        };
        *self.last_error.locked() = Some(why.clone());
        why
    }

    /// The window's own tunnel's state followed as the control port's long polls give it, never ending.
    async fn forward(&self, c: &Control, t: &fastrsc_cli::tunnel::Tunnel) {
        let mut since = None;
        let mut shown = String::new();
        loop {
            let body = json::write(&c.state_after(t, since).await);
            if let Ok(s) = State::parse(&body) {
                since = Some(s.version as u64);
                self.heard(s, &body, &mut shown);
            }
        }
    }

    /// The running tunnel `r` followed, its state the window's, until it stops: its pid gone, or its control port not
    /// answering three times a second apart.
    fn follow(&self, r: &Running) {
        {
            let mut inner = self.inner.locked();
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
        let mut inner = self.inner.locked();
        inner.control = None;
        inner.attached = None;
    }

    /// A state kept, and told to the window when it says something new: the website's poll gives a new version each
    /// time, and an idle window draws nothing.
    fn heard(&self, s: State, body: &str, shown: &mut String) {
        *self.state.locked() = s.clone();
        let said = body.split_once(',').map(|b| b.1).unwrap_or(body);
        if said != shown {
            *shown = said.to_string();
            (self.news)(News::State(s));
        }
    }

    /// The window's own tunnel once it has started: its control and itself, with its runtime.
    fn own_tunnel(&self) -> Option<(Arc<Control>, Arc<fastrsc_cli::tunnel::Tunnel>, tokio::runtime::Handle)> {
        let inner = self.inner.locked();
        let o = inner.own.as_ref()?;
        let (t, h) = o.tunnel.clone()?;
        Some((o.control.clone(), t, h))
    }

    /// A call to the control port of the tunnel attached to: its answer's body.
    fn call(&self, method: &str, path: &str, timeout: Duration) -> Result<String, String> {
        let (port, key) = self.inner.locked().control.clone().ok_or("the tunnel is not running")?;
        let (status, body) = running::call(port, &key, method, path, timeout).map_err(|e| e.to_string())?;
        if status != 200 {
            return Err(format!("the tunnel answered {}: {}", status, body.trim()));
        }
        Ok(body)
    }

    /// Signed out: the session ended on the website and forgotten; the next code follows in the state.
    pub fn sign_out(&self) -> Result<(), String> {
        if let Some((c, _, _)) = self.own_tunnel() {
            c.ask_signout();
            return Ok(());
        }
        self.call("POST", "/control/signout", Duration::from_secs(10)).map(|_| ())
    }

    /// Each realm's port bound again from the settings: the state after, what could not be bound in it.
    pub fn rebind(&self) -> Result<State, String> {
        let body = match self.own_tunnel() {
            Some((c, t, h)) => {
                let (tx, rx) = std::sync::mpsc::channel();
                h.spawn(async move {
                    let _ = tx.send(json::write(&c.rebind(&t)));
                });
                rx.recv_timeout(Duration::from_secs(10)).map_err(|_| "the tunnel did not answer".to_string())?
            }
            None => self.call("POST", "/control/ports", Duration::from_secs(10))?,
        };
        let s = State::parse(&body)?;
        *self.state.locked() = s.clone();
        (self.news)(News::State(s.clone()));
        Ok(s)
    }

    /// The window's own tunnel stopped, every client let go and the ports with them, and not started again (`resume`
    /// starts it): true once it has ended. A tunnel attached to is left running.
    pub fn stop(&self) -> bool {
        self.stopping.store(true, Ordering::SeqCst);
        if let Some(o) = self.inner.locked().own.as_ref() {
            o.control.ask_stop();
        }
        let end = Instant::now() + STOP_WAIT;
        while self.own() && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(10));
        }
        !self.own()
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

/// The log kept under 1 MiB: past it, the last start's moved aside.
fn rotate() {
    let Some(log) = LOG.locked().clone() else { return };
    if let Some(dir) = log.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if std::fs::metadata(&log).is_ok_and(|m| m.is_file() && m.len() > LOG_MAX) {
        let mut old = log.clone().into_os_string();
        old.push(".old");
        let _ = std::fs::rename(&log, old);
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
