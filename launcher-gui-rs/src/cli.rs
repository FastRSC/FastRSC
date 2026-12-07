//! The window's tunnel, as the Java window's `CliTunnel` runs it (docs/launcher-tunnel.md §10.2): `fastrsc-cli tunnel
//! --control` as a child, its state read from its control port by long polls, a sign-out, the ports bound again or a stop
//! asked of it. A child that ends without being asked is started again after 0.5 s, doubling to 8 s.

use fastrsc_cli::json::{self, Value};
use fastrsc_cli::site;
use fastrsc_cli::tunnel::directory::Directory;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Clone, Default)]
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
    /// The game connections open, which Restart to update waits on.
    #[allow(dead_code)]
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
            games: o.number("games").unwrap_or(0),
        })
    }

    /// Whether the window can open on it: the website read, and signed in or the sign-in under way.
    pub fn started(&self) -> bool {
        self.read && (self.signed_in || self.code.is_some() || self.sign_in_failure.is_some())
    }

    pub fn port(&self, realm: &str) -> i64 {
        self.ports.iter().find(|p| p.0 == realm).map(|p| p.1).unwrap_or(0)
    }
}

pub enum News {
    State(State),
    /// The child ended unasked, and is started again: why.
    Ended(String),
}

pub struct Tunnel {
    command: Vec<String>,
    log: PathBuf,
    secret: String,
    control: Mutex<Option<u16>>,
    child: Mutex<Option<Child>>,
    last_error: Mutex<Option<String>>,
    stopping: AtomicBool,
}

const FIRST_BACKOFF: Duration = Duration::from_millis(500);
const MAX_BACKOFF: Duration = Duration::from_secs(8);
const STEADY: Duration = Duration::from_secs(60);

fn secret() -> String {
    let mut b = [0u8; 24];
    fastrsc_cli::files::random_bytes(&mut b);
    b.iter().map(|x| format!("{:02x}", x)).collect()
}

impl Tunnel {
    pub fn new(program: PathBuf, options: Vec<String>, log: PathBuf) -> Arc<Tunnel> {
        let mut command = vec![program.to_string_lossy().into_owned(), "tunnel".into(), "--control".into()];
        command.extend(options);
        Arc::new(Tunnel {
            command,
            log,
            secret: secret(),
            control: Mutex::new(None),
            child: Mutex::new(None),
            last_error: Mutex::new(None),
            stopping: AtomicBool::new(false),
        })
    }

    /// The child started and followed on a thread of its own, each state and end given to `news`.
    pub fn start(self: &Arc<Tunnel>, news: impl Fn(News) + Send + 'static) {
        let t = self.clone();
        std::thread::Builder::new()
            .name("fastrsc-cli".into())
            .spawn(move || {
                let mut backoff = FIRST_BACKOFF;
                while !t.stopping.load(Ordering::SeqCst) {
                    let started = Instant::now();
                    let why = t.run_once(&news);
                    if t.stopping.load(Ordering::SeqCst) {
                        return;
                    }
                    let last = t.last_error.lock().expect("last").clone();
                    news(News::Ended(last.unwrap_or(why)));
                    if started.elapsed() > STEADY {
                        backoff = FIRST_BACKOFF;
                    }
                    std::thread::sleep(backoff);
                    backoff = (backoff * 2).min(MAX_BACKOFF);
                }
            })
            .expect("a thread");
    }

    fn run_once(self: &Arc<Tunnel>, news: &impl Fn(News)) -> String {
        *self.last_error.lock().expect("last") = None;
        if let Some(dir) = self.log.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let mut c = Command::new(&self.command[0]);
        c.args(&self.command[1..])
            .env("FASTRSC_NO_UPDATE", "1")
            .env("FASTRSC_CONTROL_TOKEN", &self.secret)
            .env_remove("FASTRSC_BIND")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            c.creation_flags(0x0800_0000);
        }
        let mut child = match c.spawn() {
            Ok(ch) => ch,
            Err(e) => return format!("fastrsc-cli could not be started: {}", e),
        };
        let out = child.stdout.take().expect("stdout");
        let err = child.stderr.take().expect("stderr");
        *self.child.lock().expect("child") = Some(child);
        let (tx, rx) = std::sync::mpsc::channel::<u16>();
        {
            let t = self.clone();
            std::thread::spawn(move || t.copy(out, Some(tx), false));
        }
        {
            let t = self.clone();
            std::thread::spawn(move || t.copy(err, None, true));
        }
        let port = match rx.recv_timeout(Duration::from_secs(20)) {
            Ok(p) => p,
            Err(_) => {
                let code = self.kill();
                return format!("fastrsc-cli gave no control port (exit {})", code);
            }
        };
        *self.control.lock().expect("control") = Some(port);
        let mut since = -1;
        let mut shown = String::new();
        while self.alive() {
            match self.call("GET", &format!("/control/state?since={}", since), Duration::from_secs(15)) {
                Ok(body) => match State::parse(&body) {
                    Ok(s) => {
                        since = s.version;
                        // The website's poll gives a new version each time: only a state that says something new is
                        // shown, so an idle window draws nothing.
                        let said = body.split_once(',').map(|b| b.1).unwrap_or(&body).to_string();
                        if said != shown {
                            shown = said;
                            news(News::State(s));
                        }
                    }
                    Err(_) => std::thread::sleep(Duration::from_millis(500)),
                },
                Err(_) => std::thread::sleep(Duration::from_millis(500)),
            }
        }
        *self.control.lock().expect("control") = None;
        format!("fastrsc-cli ended (exit {})", self.wait())
    }

    fn alive(&self) -> bool {
        match self.child.lock().expect("child").as_mut() {
            Some(c) => matches!(c.try_wait(), Ok(None)),
            None => false,
        }
    }

    fn wait(&self) -> i32 {
        match self.child.lock().expect("child").as_mut() {
            Some(c) => c.wait().ok().and_then(|s| s.code()).unwrap_or(-1),
            None => -1,
        }
    }

    fn kill(&self) -> i32 {
        match self.child.lock().expect("child").as_mut() {
            Some(c) => {
                let _ = c.kill();
                c.wait().ok().and_then(|s| s.code()).unwrap_or(-1)
            }
            None => -1,
        }
    }

    /// The child's output to the log; its first line, the control port, to `port`; its errors' last line kept.
    fn copy(&self, from: impl Read, mut port: Option<std::sync::mpsc::Sender<u16>>, errors: bool) {
        let mut log = std::fs::OpenOptions::new().create(true).append(true).open(&self.log).ok();
        for line in BufReader::new(from).lines() {
            let Ok(line) = line else { break };
            if let Some(tx) = port.take() {
                if let Some(p) = line.strip_prefix("control 127.0.0.1:").and_then(|p| p.trim().parse::<u16>().ok()) {
                    let _ = tx.send(p);
                    continue;
                }
                port = Some(tx);
            }
            if errors && !line.trim().is_empty() {
                *self.last_error.lock().expect("last") = Some(line.clone());
            }
            if let Some(l) = log.as_mut() {
                let _ = writeln!(l, "{}", line);
            }
        }
    }

    /// A call to the control port: its answer's body. A plain HTTP/1.1 request on a socket of its own.
    pub fn call(&self, method: &str, path: &str, timeout: Duration) -> Result<String, String> {
        let port = self.control.lock().expect("control").ok_or("fastrsc-cli is not running")?;
        let mut s = TcpStream::connect_timeout(&SocketAddr::from((Ipv4Addr::LOCALHOST, port)), timeout)
            .map_err(|e| e.to_string())?;
        s.set_read_timeout(Some(timeout)).map_err(|e| e.to_string())?;
        write!(
            s,
            "{} {} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nAuthorization: Bearer {}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            method, path, port, self.secret
        )
        .map_err(|e| e.to_string())?;
        let mut answer = Vec::new();
        s.read_to_end(&mut answer).map_err(|e| e.to_string())?;
        let answer = String::from_utf8_lossy(&answer).into_owned();
        let head = answer.find("\r\n\r\n").ok_or("fastrsc-cli gave no answer")?;
        let body = answer[head + 4..].to_string();
        if !answer.starts_with("HTTP/1.1 200 ") {
            return Err(format!("fastrsc-cli answered {}: {}", answer.get(9..12).unwrap_or("?"), body.trim()));
        }
        Ok(body)
    }

    pub fn sign_out(&self) -> Result<(), String> {
        self.call("POST", "/control/signout", Duration::from_secs(10)).map(|_| ())
    }

    /// Each realm's port bound again from the settings: the state after.
    pub fn rebind(&self) -> Result<State, String> {
        State::parse(&self.call("POST", "/control/ports", Duration::from_secs(10))?)
    }

    /// The child stopped and not started again.
    pub fn stop(&self) {
        self.stopping.store(true, Ordering::SeqCst);
        if self.call("POST", "/control/stop", Duration::from_secs(2)).is_err() {
            self.kill();
            return;
        }
        let end = Instant::now() + Duration::from_secs(10);
        while self.alive() && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(20));
        }
        if self.alive() {
            self.kill();
        }
    }
}

/// The realms' keys of a state's directory, lowercase as the files and ports name them.
pub fn realm_keys(d: &Directory) -> Vec<String> {
    d.realms.iter().map(|r| r.key.to_lowercase()).collect()
}
