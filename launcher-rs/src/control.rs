//! The control port of a running tunnel (docs/launcher-tunnel.md §10.2, §10.3), and the tunnel as the launcher's window
//! runs it in its own process (`run`). Each tunnel binds a control port on loopback and records it in its data folder's
//! `tunnel.properties` (`running`), so that a window attaches to a headless `fastrsc-cli tunnel` and a second tunnel is
//! refused. The window's own tunnel reads the website, binds the realms' ports, and signs in by device codes until one is
//! approved, never ending on a failure but saying it in its state, which the window reads from the `Control` directly.
//!
//! ```text
//! GET  /control/state[?since=<version>]  the state, once its version is past `since` (at most 5 s on)
//! POST /control/signout                   the session ended on the website and forgotten; a new code follows
//! POST /control/ports                     each realm's port bound again from the settings; the state after
//! POST /control/stop                      every client let go, then the tunnel ends
//! ```
//!
//! Every call carries `Authorization: Bearer <secret>`, the secret the tunnel makes for itself, in `tunnel.properties`;
//! and follows the realm ports' API's rules: a loopback `Host` with a port, no `Origin`.

use crate::characters::Characters;
use crate::headless::{self, Headless, SignInNews};
use crate::json::{self, Map, Value};
use crate::site::{Me, Realm, SiteError, World};
use crate::store::{Machine, MachineStore};
use crate::sync::Locked;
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
    /// The token the website last turned away: a sign-in takes no store's token that is it.
    refused: Mutex<Option<String>>,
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
            refused: Mutex::new(None),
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

    /// A sign-out asked for: the session ended on the website and forgotten, and a new code follows.
    pub fn ask_signout(&self) {
        self.signout.store(true, Ordering::SeqCst);
        self.wake.notify_one();
    }

    /// A stop asked for: every client let go, then the tunnel ends.
    pub fn ask_stop(&self) {
        self.stopping.store(true, Ordering::SeqCst);
        self.stop.notify_one();
    }

    /// The state as `GET /control/state` gives it, once its version is past `since` (at most `LONG_POLL` on).
    pub async fn state_after(&self, t: &Tunnel, since: Option<u64>) -> Value {
        let mut rx = self.state.subscribe();
        if let Some(since) = since {
            let _ = tokio::time::timeout(LONG_POLL, rx.wait_for(|s| s.version > since)).await;
        }
        let s = rx.borrow().clone();
        state_json(&s, t.games())
    }

    /// Each realm's port bound again from the settings: the state after, as `POST /control/ports` gives it.
    pub fn rebind(&self, t: &Arc<Tunnel>) -> Value {
        listen(self, t);
        let s = self.state.borrow().clone();
        state_json(&s, t.games())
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

/// The tunnel in this process, as the window runs it, until a stop is asked for (`Control::ask_stop`): the data folder
/// claimed (a running tunnel refuses it), the control port served, then the website read every `POLL`, the ports bound
/// once it is, and sign-ins by device code while signed out. `started` is given the tunnel and its control port.
pub async fn run(h: &Headless, c: Arc<Control>, started: impl FnOnce(Arc<Tunnel>, u16)) -> Result<(), String> {
    let (listener, port) = bind().await?;
    let _claim = crate::running::claim(&h.places, crate::running::TUNNEL, port, &c.secret)?;
    let store = Arc::new(MachineStore::new(&h.places.machine_file()));
    let session: Arc<Mutex<Option<Machine>>> = Arc::new(Mutex::new(None));
    match store.load(&h.api.site) {
        Ok(m) => {
            let signed_in = m.is_some();
            *session.locked() = m;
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
    started(t.clone(), port);
    let signing_in = Arc::new(AtomicBool::new(false));
    let mut bound = false;
    while !c.stopping.load(Ordering::SeqCst) {
        if c.signout.swap(false, Ordering::SeqCst) {
            let m = session.locked().take();
            if let Some(m) = &m {
                // Signed out here all the same when the website cannot be told: its list still shows the session to revoke.
                let _ = h.api.sign_out(&m.token).await;
            }
            forget(&c, &store, &t, m.map(|m| m.token)).await;
        }
        let refreshed = tokio::select! {
            r = t.refresh() => r,
            _ = c.stopped() => break,
        };
        match refreshed {
            Ok(()) => {
                c.read(&t);
                if !bound {
                    bound = true;
                    listen(&c, &t);
                }
            }
            Err(SiteError::Failed { status: 401, .. }) if session.locked().is_some() => {
                crate::say("Signed out by the website.");
                let m = session.locked().take();
                forget(&c, &store, &t, m.map(|m| m.token)).await;
                continue;
            }
            Err(e) => c.site_failed(&e),
        }
        if session.locked().is_none() && !signing_in.swap(true, Ordering::SeqCst) {
            sign_in(h, &c, &store, &session, &signing_in);
        }
        tokio::select! {
            _ = c.stopped() => break,
            _ = c.wake.notified() => {}
            _ = tokio::time::sleep(POLL) => {}
        }
    }
    t.close().await;
    Ok(())
}

/// The session forgotten: the sign-in's file cleared while it still holds `token` (the bot engine may have signed in
/// since), the user's characters and links let go; the next sign-in takes no store's token that is `token`.
async fn forget(c: &Control, store: &MachineStore, t: &Tunnel, token: Option<String>) {
    let cleared = match &token {
        Some(k) => store.forget(k),
        None => store.clear(),
    };
    let failure = cleared.err().map(|m| format!("Your sign-in could not be removed: {}", m));
    *c.refused.locked() = token;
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
        let refused = c.refused.locked().clone();
        let m = h.sign_in(&store, refused.as_deref(), &news).await;
        *session.locked() = Some(m);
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
            resp(200, json::write(&c.state_after(t, since).await))
        }
        "/control/signout" => post(&|| c.ask_signout()),
        "/control/ports" => {
            if q.method != "POST" {
                return resp(405, http_api::error("method", "not a method of this route"));
            }
            resp(200, json::write(&c.rebind(t)))
        }
        "/control/stop" => post(&|| c.ask_stop()),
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
