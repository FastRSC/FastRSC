//! `tunnel --control`: the tunnel as the launcher's window runs it, a child that ends with it (docs/launcher-tunnel.md
//! §10.2). Before anything else it binds a control port on loopback and prints `control 127.0.0.1:<port>`, and claims its
//! data folder (`running`, §10.3); then it reads the website, binds the realms' ports, and signs in by device codes until
//! one is approved, never ending on a failure but saying it in its state. The window reads that state and asks for a
//! sign-out, the ports bound again, or a stop. A headless `tunnel` serves the same port, for a window that attaches:
//!
//! ```text
//! GET  /control/state[?since=<version>]  the state, once its version is past `since` (at most 5 s on)
//! POST /control/signout                   the session ended on the website and forgotten; a new code follows
//! POST /control/ports                     each realm's port bound again from the settings; the state after
//! POST /control/stop                      every client let go, then the program ends 0
//! ```
//!
//! Every call carries `Authorization: Bearer <secret>`, the secret the window makes for each child
//! (`FASTRSC_CONTROL_TOKEN`) or a headless tunnel makes for itself, both in the data folder's `tunnel.properties`; and
//! follows the realm ports' API's rules: a loopback `Host` with a port, no `Origin`.

use crate::characters::Characters;
use crate::headless::{self, Headless, SignInNews};
use crate::json::{self, Map, Value};
use crate::site::{Me, Realm, SiteError, World};
use crate::store::{Machine, MachineStore};
use crate::tunnel::directory::Directory;
use crate::tunnel::http_api::{self, Response};
use crate::tunnel::port::Socket;
use crate::tunnel::{self, Fix, PortFailure, Tunnel};
use std::net::{IpAddr, Ipv4Addr};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::AsyncWriteExt;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{Notify, watch};

/// The control port's secret, in the child's environment.
pub const SECRET_ENV: &str = "FASTRSC_CONTROL_TOKEN";
/// How often the website is read, as the window's poll.
pub const POLL: Duration = Duration::from_secs(5);
/// The longest a state request waits for a change.
pub const LONG_POLL: Duration = Duration::from_secs(5);

/// What the window shows.
#[derive(Clone, Default)]
struct State {
    version: u64,
    signed_in: bool,
    /// The code waiting for approval on the website's `/link` page, while signed out.
    code: Option<String>,
    sign_in_failure: Option<String>,
    /// Whether the website was read once.
    read: bool,
    site_failure: Option<String>,
    directory: Arc<Directory>,
    ports: Vec<(String, u16)>,
    port_failures: Vec<PortFailure>,
}

pub struct Control {
    state: watch::Sender<State>,
    pub secret: String,
    /// The main loop's next round now: signed in or out, or the ports to bind again.
    wake: Notify,
    stop: Notify,
    stopping: AtomicBool,
    signout: AtomicBool,
    places: crate::places::Places,
}

impl Control {
    pub fn new(secret: String, places: &crate::places::Places) -> Arc<Control> {
        Arc::new(Control {
            state: watch::channel(State::default()).0,
            secret,
            wake: Notify::new(),
            stop: Notify::new(),
            stopping: AtomicBool::new(false),
            signout: AtomicBool::new(false),
            places: places.clone(),
        })
    }

    fn change(&self, f: impl FnOnce(&mut State)) {
        self.state.send_modify(|s| {
            f(s);
            s.version += 1;
        });
    }

    /// Completes once a stop is asked for, by a signal or on the control port.
    pub async fn stopped(&self) {
        tokio::select! {
            _ = crate::signals::stopped() => {}
            _ = self.stop.notified() => {}
        }
    }

    /// Completes once a sign-out or the ports are asked for on the control port.
    pub async fn woken(&self) {
        self.wake.notified().await
    }

    /// Whether a sign-out was asked for since the last call.
    pub fn take_signout(&self) -> bool {
        self.signout.swap(false, Ordering::SeqCst)
    }

    pub fn signed_in(&self, signed_in: bool) {
        self.change(|s| {
            s.signed_in = signed_in;
            s.code = None;
            s.sign_in_failure = None;
        });
    }

    pub fn code(&self, code: &str) {
        let code = code.to_string();
        self.change(|s| {
            s.code = Some(code);
            s.sign_in_failure = None;
        });
    }

    pub fn sign_in_failed(&self, m: &str) {
        let m = m.to_string();
        self.change(|s| {
            s.code = None;
            s.sign_in_failure = Some(m);
        });
    }

    /// The website read: its answers in the state.
    pub fn read(&self, t: &Tunnel) {
        let d = t.directory();
        self.change(|s| {
            s.read = true;
            s.site_failure = None;
            s.directory = d;
        });
    }

    pub fn site_failed(&self, e: &SiteError) {
        let m = match e {
            SiteError::Failed { .. } => e.to_string(),
            _ => format!("The website cannot be reached: {}", e),
        };
        self.change(|s| s.site_failure = Some(m));
    }

    /// The ports bound now, and those that could not be.
    pub fn bound(&self, t: &Tunnel, failed: Vec<PortFailure>) {
        let ports = t.ports();
        self.change(|s| {
            s.ports = ports;
            s.port_failures = failed;
        });
    }
}

/// The control port, on loopback: its listener and its number.
pub async fn bind() -> Result<(TcpListener, u16), String> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.map_err(|e| format!("the control port: {}", e))?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    Ok((listener, port))
}

/// The control port's calls answered, each on a task of its own.
pub fn serve(listener: TcpListener, c: Arc<Control>, t: Arc<Tunnel>) {
    tokio::spawn(async move {
        while let Ok((s, _)) = listener.accept().await {
            let c = c.clone();
            let t = t.clone();
            tokio::spawn(async move { answer_on(s, &c, &t).await });
        }
    });
}

pub async fn run(h: &Headless) -> Result<headless::Status, String> {
    let secret = std::env::var(SECRET_ENV).unwrap_or_default();
    if secret.is_empty() {
        return Err(format!("--control takes its secret from {}", SECRET_ENV));
    }
    let (listener, port) = bind().await?;
    crate::say(&format!("control 127.0.0.1:{}", port));
    let _claim = crate::running::claim(&h.places, crate::running::TUNNEL, port, &secret)?;
    crate::signals::hook();
    let c = Control::new(secret, &h.places);
    let store = Arc::new(MachineStore::new(&h.places.machine_file()));
    let session: Arc<Mutex<Option<Machine>>> = Arc::new(Mutex::new(None));
    match store.load(&h.api.site) {
        Ok(m) => {
            let signed_in = m.is_some();
            *session.lock().expect("session") = m;
            c.change(|s| s.signed_in = signed_in);
        }
        Err(m) => c.change(|s| s.sign_in_failure = Some(format!("Your sign-in could not be read: {}", m))),
    }
    let log: crate::botlink::link::Log = Arc::new(|l: &str| crate::say(l));
    let t = Tunnel::new(
        h.api.clone(),
        session.clone(),
        h.token.clone(),
        Characters::new(&h.places.folders),
        log.clone(),
        tunnel::link_options(log),
        IpAddr::V4(Ipv4Addr::LOCALHOST),
    );
    serve(listener, c.clone(), t.clone());
    let signing_in = Arc::new(AtomicBool::new(false));
    let mut bound = false;
    loop {
        if c.signout.swap(false, Ordering::SeqCst) {
            let m = session.lock().expect("session").take();
            if let Some(m) = m {
                // Signed out here all the same when the website cannot be told: its list still shows the session to revoke.
                let _ = h.api.sign_out(&m.token).await;
            }
            forget(&c, &store, &t).await;
        }
        match t.refresh().await {
            Ok(()) => {
                c.read(&t);
                if !bound {
                    bound = true;
                    listen(&c, &t);
                }
            }
            Err(SiteError::Failed { status: 401, .. }) if session.lock().expect("session").is_some() => {
                crate::say("Signed out by the website.");
                session.lock().expect("session").take();
                forget(&c, &store, &t).await;
                continue;
            }
            Err(e) => c.site_failed(&e),
        }
        if session.lock().expect("session").is_none() && !signing_in.swap(true, Ordering::SeqCst) {
            sign_in(h, &c, &store, &session, &signing_in);
        }
        tokio::select! {
            _ = c.stopped() => break,
            _ = c.wake.notified() => {}
            _ = tokio::time::sleep(POLL) => {}
        }
        if c.stopping.load(Ordering::SeqCst) {
            break;
        }
    }
    t.close().await;
    Ok(0)
}

/// The session forgotten: the sign-in's file cleared, the user's characters and links let go.
async fn forget(c: &Control, store: &MachineStore, t: &Tunnel) {
    let failure = store.clear().err().map(|m| format!("Your sign-in could not be removed: {}", m));
    t.signed_out().await;
    let d = t.directory();
    c.change(|s| {
        s.signed_in = false;
        s.code = None;
        s.sign_in_failure = failure;
        s.directory = d;
    });
}

/// Sign-ins on a task of their own until one is approved, each code and failure in the state; approved, the session
/// kept and the website read at once.
fn sign_in(
    h: &Headless,
    c: &Arc<Control>,
    store: &Arc<MachineStore>,
    session: &Arc<Mutex<Option<Machine>>>,
    signing_in: &Arc<AtomicBool>,
) {
    let h = Headless {
        api: h.api.clone(),
        places: h.places.clone(),
        trusted: h.trusted.clone(),
        token: h.token.clone(),
        label: h.label.clone(),
        version: h.version.clone(),
        bind: h.bind,
        args: h.args.clone(),
    };
    let (c, store, session, signing_in) = (c.clone(), store.clone(), session.clone(), signing_in.clone());
    tokio::spawn(async move {
        let news = |n: SignInNews| match n {
            SignInNews::Code(code) => {
                crate::say(&format!("Sign in: open {} and enter {}", h.api.at("/link"), code));
                c.code(code);
            }
            SignInNews::Failed(m) => {
                let m = format!("Not signed in: {}", m);
                crate::warn(&m);
                c.sign_in_failed(&m);
            }
            SignInNews::Approved => crate::say("Signed in."),
        };
        let m = h.sign_in(&store, &news).await;
        *session.lock().expect("session") = Some(m);
        signing_in.store(false, Ordering::SeqCst);
        c.signed_in(true);
        c.wake.notify_one();
    });
}

/// Each realm's port bound as the settings say, else its default; what could not be said in the log.
pub fn listen(c: &Control, t: &Arc<Tunnel>) {
    let realms = t.directory().realms.clone();
    let mut wanted = Vec::new();
    let mut failed = Vec::new();
    for (realm, p) in headless::ports(&headless::settings(&c.places), &realms) {
        match u16::try_from(p) {
            Ok(p) if p > 0 => wanted.push((realm, p)),
            _ => failed.push(PortFailure { realm: realm.clone(), port: p as i64, why: Some("out of range".into()) }),
        }
    }
    failed.extend(t.listen(&wanted));
    if let Some(m) = tunnel::say_all(&failed, Fix::Cli) {
        t.log(&m);
    }
    c.bound(t, failed);
}

async fn answer_on(mut s: TcpStream, c: &Arc<Control>, t: &Arc<Tunnel>) {
    let r = {
        let mut src = Socket::new(Vec::new(), &mut s);
        match http_api::read(&mut src).await {
            Ok(Some(q)) => answer(c, t, &q).await,
            Ok(None) => resp(400, http_api::error("bad_request", "not an HTTP request")),
            Err(http_api::ReadError::TooLarge(m)) => resp(413, http_api::error("too_large", &m)),
            Err(http_api::ReadError::Io) => return,
        }
    };
    let _ = s.write_all(&http_api::bytes(&r)).await;
    let _ = s.flush().await;
}

fn resp(status: u16, json: String) -> Response {
    Response { status, json, world: None }
}

async fn answer(c: &Arc<Control>, t: &Arc<Tunnel>, q: &http_api::Request) -> Response {
    let header = |n: &str| q.headers.iter().find(|h| h.0 == n).map(|h| h.1.as_str());
    if header("origin").is_some() {
        return resp(403, http_api::error("origin", "a request from a web page is refused"));
    }
    if !header("host").is_some_and(http_api::loopback_host) {
        return resp(421, http_api::error("host", "Host must be 127.0.0.1, [::1] or localhost, with a port"));
    }
    let offered = header("authorization").and_then(|a| a.strip_prefix("Bearer ")).unwrap_or("");
    if !crate::token::equal(Some(offered), Some(&c.secret)) {
        return resp(401, http_api::error("token", "the control port's secret is wanted"));
    }
    let (path, query) = q.target.split_once('?').unwrap_or((&q.target, ""));
    let post = |then: &dyn Fn()| {
        if q.method != "POST" {
            return resp(405, http_api::error("method", "not a method of this route"));
        }
        then();
        resp(200, "{}".into())
    };
    match path {
        "/control/state" => {
            if q.method != "GET" {
                return resp(405, http_api::error("method", "not a method of this route"));
            }
            let since = query.strip_prefix("since=").and_then(|v| v.parse::<u64>().ok());
            let mut rx = c.state.subscribe();
            if let Some(since) = since {
                let _ = tokio::time::timeout(LONG_POLL, rx.wait_for(|s| s.version > since)).await;
            }
            let s = rx.borrow().clone();
            resp(200, json::write(&state_json(&s, t.games())))
        }
        "/control/signout" => post(&|| {
            c.signout.store(true, Ordering::SeqCst);
            c.wake.notify_one();
        }),
        "/control/ports" => {
            if q.method != "POST" {
                return resp(405, http_api::error("method", "not a method of this route"));
            }
            listen(c, t);
            let s = c.state.borrow().clone();
            resp(200, json::write(&state_json(&s, t.games())))
        }
        "/control/stop" => post(&|| {
            c.stopping.store(true, Ordering::SeqCst);
            c.stop.notify_one();
        }),
        _ => resp(404, http_api::error("not_found", "no such route")),
    }
}

fn pairs<T: Clone + Into<Value>>(v: &[(String, T)]) -> Value {
    let mut m = Map::new();
    for (k, x) in v {
        m.put(k, x.clone().into());
    }
    Value::Map(m)
}

/// The state, the website's own answers in its own shapes (`/api/site`'s realms, `/api/worlds`, `/api/launcher/me`).
fn state_json(s: &State, games: usize) -> Value {
    let d = &s.directory;
    let ports: Vec<(String, i64)> = s.ports.iter().map(|(k, p)| (k.clone(), *p as i64)).collect();
    let failures: Vec<(String, String)> =
        s.port_failures.iter().map(|f| (f.realm.clone(), f.say(Fix::Settings))).collect();
    Value::Map(
        Map::new()
            .with("version", s.version as i64)
            .with("signedIn", s.signed_in)
            .with("code", s.code.clone())
            .with("signInFailure", s.sign_in_failure.clone())
            .with("read", s.read)
            .with("siteFailure", s.site_failure.clone())
            .with("realms", d.realms.iter().map(realm_json).collect::<Vec<_>>())
            .with("worlds", d.worlds.iter().map(world_json).collect::<Vec<_>>())
            .with("me", d.me.as_ref().map(me_json))
            .with("ports", pairs(&ports))
            .with("portFailures", pairs(&failures))
            .with("portFailure", tunnel::say_all(&s.port_failures, Fix::Settings))
            .with("games", games as i64),
    )
}

fn realm_json(r: &Realm) -> Value {
    Value::Map(
        Map::new().with("realm", r.key.as_str()).with("label", r.label.as_str()).with("authenticClients", r.authentic),
    )
}

fn world_json(w: &World) -> Value {
    Value::Map(
        Map::new()
            .with("world", w.world as i64)
            .with("realm", w.realm.as_str())
            .with("name", w.name.as_str())
            .with("live", w.live)
            .with("players", w.players as i64)
            .with("full", w.full),
    )
}

fn me_json(m: &Me) -> Value {
    let characters: Vec<Value> = m
        .characters
        .iter()
        .map(|c| {
            Value::Map(
                Map::new()
                    .with("account", c.account.as_str())
                    .with("realm", c.realm.as_str())
                    .with("combatLevel", c.combat_level as i64)
                    .with("totalLevel", c.total_level as i64)
                    .with("online", c.online.map(|w| w as i64)),
            )
        })
        .collect();
    let worlds: Vec<Value> = m
        .worlds
        .iter()
        .map(|w| {
            Value::Map(
                Map::new().with("world", w.world as i64).with("realm", w.realm.as_str()).with("link", w.link.as_str()),
            )
        })
        .collect();
    Value::Map(
        Map::new()
            .with("user", Map::new().with("name", m.user.as_str()))
            .with("session", Map::new().with("label", m.session_label.as_str()))
            .with("characters", characters)
            .with("worlds", worlds),
    )
}
