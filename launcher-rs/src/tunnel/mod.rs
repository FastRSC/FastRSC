//! The launcher as the local server every client connects to (docs/launcher-tunnel.md, the launcher's `Tunnel`): a port
//! a realm, the website's worlds and characters polled, the characters' files, and a link to each world JVM a login needs.

pub mod conn;
pub mod directory;
pub mod http_api;
pub mod port;
pub mod session;
pub mod world_command;

use crate::botlink::link::{self, Batching, BotLink, End, LinkErr, OpenRequest, Options, Receiver};
use crate::botlink::pool::{LinkPool, Listener};
use crate::characters::Characters;
use crate::folder_files;
use crate::places;
use crate::prelogin::channel_frames;
use crate::prelogin::rsa::RsaKeys;
use crate::site::{Realm, SiteApi, SiteError};
use crate::store::Machine;
use crate::sync::Locked;
use crate::token::MachineToken;
use directory::Directory;
use port::LocalPort;
use session::Carried;
use std::collections::HashMap;
use std::future::Future;
use std::net::IpAddr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

/// The first realm's port: the stock clients' own (upstream's `server_port`).
pub const FIRST_PORT: u16 = 43594;
/// The most links to one world JVM: a second opens when the first's channels are all taken, so a launcher carries more
/// than one link's channels to a JVM, up to what the server takes from one host (docs/bot-transport.md §3.8).
pub const LINKS_PER_JVM: usize = 4;
/// The bot transport's ERROR for a JVM that is stopping (docs/bot-transport.md §12.2).
pub const ERROR_STOPPING: i64 = 7;
/// How long a client's connection waits for what is not there yet: its realm's worlds, which the website has not told
/// since the sign-in or while it restarts, or its world's JVM while it restarts.
pub const WAIT: Duration = Duration::from_secs(20);
/// The first pause between two tries a client waits on, doubled after each up to `RETRY_MAX`.
const RETRY_FIRST: Duration = Duration::from_millis(250);
const RETRY_MAX: Duration = Duration::from_secs(2);

/// The launcher's login key pair, published: the login it decrypts crossed this machine's loopback alone.
pub fn launcher_keys() -> RsaKeys {
    static K: OnceLock<RsaKeys> = OnceLock::new();
    K.get_or_init(|| {
        RsaKeys::from_pem(
            include_str!("../../resources/login-rsa.pem"),
            include_str!("../../resources/login-rsa.pub.pem"),
        )
        .expect("the launcher's login key")
    })
    .clone()
}

/// How the links batch the clients' frames, unless `FASTRSC_LINK_BATCHING` says (`Batching::parse`).
pub const BATCHING: Batching = Batching::Predicted;

/// The links' options: plaintext and certificates as bot-link takes them, zstd offered unless on this machine, the
/// clients' frames held until just before their world's tick reads them, and a THROTTLED open the login's answer at once.
pub fn link_options(log: link::Log) -> Options {
    let mut o = Options::defaults(&format!("fastrsc-launcher/{}", crate::VERSION));
    o.batching = std::env::var("FASTRSC_LINK_BATCHING").ok().and_then(|v| Batching::parse(&v)).unwrap_or(BATCHING);
    o.wait_out_throttled = false;
    o.log = log;
    o
}

/// The default port of each realm: from `FIRST_PORT` on, the realms whose worlds take the authentic clients first, then
/// the rest, each in the site's order.
pub fn default_ports(realms: &[Realm]) -> Vec<(String, u16)> {
    let mut out = Vec::new();
    let mut next = FIRST_PORT;
    for authentic in [true, false] {
        for r in realms {
            if r.authentic == authentic {
                out.push((crate::jstr::lower_root(&r.key), next));
                next += 1;
            }
        }
    }
    out
}

/// A realm's port that could not be bound.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PortFailure {
    pub realm: String,
    pub port: i64,
    /// None when another program holds it, else why.
    pub why: Option<String>,
}

/// Where a port is changed: the window's Settings, or `fastrsc-cli ports`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fix {
    Settings,
    Cli,
}

const IN_USE: &str = "in use, perhaps by another FastRSC launcher. Stop it, or change";

impl PortFailure {
    pub fn of(realm: &str, port: i64, e: &std::io::Error) -> PortFailure {
        let why = match e.kind() {
            std::io::ErrorKind::AddrInUse => None,
            _ => Some(e.to_string()),
        };
        PortFailure { realm: realm.to_string(), port, why }
    }

    /// What to say of this port alone.
    pub fn say(&self, fix: Fix) -> String {
        say_all(std::slice::from_ref(self), fix).unwrap_or_default()
    }
}

/// What to say of the ports that could not be bound, in one line: those another program holds together; None for none.
pub fn say_all(failures: &[PortFailure], fix: Fix) -> Option<String> {
    let mut held: Vec<&PortFailure> = failures.iter().filter(|f| f.why.is_none()).collect();
    held.sort_by_key(|f| f.port);
    let mut out: Vec<String> = Vec::new();
    if !held.is_empty() {
        let ports: Vec<String> = held.iter().map(|f| f.port.to_string()).collect();
        let (named, one) = match ports.len() {
            1 => (format!("Port {} is", ports[0]), true),
            n => (format!("Ports {} and {} are", ports[..n - 1].join(", "), ports[n - 1]), false),
        };
        let how = match (fix, one) {
            (Fix::Settings, true) => "it in Settings.".to_string(),
            (Fix::Settings, false) => "them in Settings.".to_string(),
            (Fix::Cli, true) => format!("it: fastrsc-cli ports {} <port>", held[0].realm),
            (Fix::Cli, false) => "them: fastrsc-cli ports <realm> <port>".to_string(),
        };
        out.push(format!("{} {} {}", named, IN_USE, how));
    }
    for f in failures.iter().filter(|f| f.why.is_some()) {
        out.push(format!("Port {} could not be opened: {}.", f.port, f.why.as_deref().unwrap_or("")));
    }
    if out.is_empty() { None } else { Some(out.join(" ")) }
}

pub struct Tunnel {
    api: Arc<SiteApi>,
    session: Arc<Mutex<Option<Machine>>>,
    token: Arc<MachineToken>,
    characters: Characters,
    log: link::Log,
    rsa: RsaKeys,
    directory: Mutex<Arc<Directory>>,
    ports: Mutex<Vec<Arc<LocalPort>>>,
    link_options: Options,
    links: tokio::sync::Mutex<HashMap<String, Arc<LinkPool>>>,
    configs: Mutex<HashMap<String, Vec<u8>>>,
    address: IpAddr,
    wanted: Mutex<Option<Vec<(String, u16)>>>,
    published: AtomicBool,
    reading: tokio::sync::Mutex<()>,
    read_ended: Mutex<Option<Instant>>,
    wait: Mutex<Duration>,
    closed: AtomicBool,
}

impl http_api::Backend for Tunnel {
    fn token_matches(&self, offered: &str) -> bool {
        self.token.matches(offered)
    }
    fn directory(&self) -> Arc<Directory> {
        self.directory.locked().clone()
    }
    fn characters(&self) -> &Characters {
        &self.characters
    }
}

impl Tunnel {
    pub fn new(
        api: Arc<SiteApi>,
        session: Arc<Mutex<Option<Machine>>>,
        token: Arc<MachineToken>,
        characters: Characters,
        log: link::Log,
        link_options: Options,
        address: IpAddr,
    ) -> Arc<Tunnel> {
        let mut link_options = link_options;
        link_options.log = log.clone();
        Arc::new(Tunnel {
            api,
            session,
            token,
            characters,
            log,
            rsa: launcher_keys(),
            directory: Mutex::new(Arc::new(Directory::default())),
            ports: Mutex::new(Vec::new()),
            link_options,
            links: tokio::sync::Mutex::new(HashMap::new()),
            configs: Mutex::new(HashMap::new()),
            address,
            wanted: Mutex::new(None),
            published: AtomicBool::new(false),
            reading: tokio::sync::Mutex::new(()),
            read_ended: Mutex::new(None),
            wait: Mutex::new(WAIT),
            closed: AtomicBool::new(false),
        })
    }

    pub fn log(&self, line: &str) {
        (self.log)(line)
    }
    pub fn log_fn(&self) -> link::Log {
        self.log.clone()
    }
    pub fn rsa(&self) -> &RsaKeys {
        &self.rsa
    }
    pub fn characters(&self) -> &Characters {
        &self.characters
    }
    pub fn token_matches(&self, offered: &str) -> bool {
        self.token.matches(offered)
    }
    pub fn directory(&self) -> Arc<Directory> {
        self.directory.locked().clone()
    }

    /// The website read again: the realms, the worlds and, signed in, the user's characters, each given a file in each
    /// realm it is in if it has none there. One read at a time.
    pub async fn refresh(&self) -> Result<(), SiteError> {
        let _one = self.reading.lock().await;
        let r = self.read_site().await;
        *self.read_ended.locked() = Some(Instant::now());
        r
    }

    /// The website read again for a client waiting on it, unless a read ended less than `RETRY_FIRST` before it asked
    /// or while it waited its turn: the clients waiting at once share one read, and the poll's.
    async fn read_again(&self) {
        let asked = Instant::now();
        let _one = self.reading.lock().await;
        if self.read_ended.locked().is_some_and(|e| e + RETRY_FIRST > asked) {
            return;
        }
        let _ = self.read_site().await;
        *self.read_ended.locked() = Some(Instant::now());
    }

    /// When a client's connection that begins to wait now stops waiting.
    fn deadline(&self) -> Instant {
        Instant::now() + *self.wait.locked()
    }

    /// For the tests alone: how long a client's connection waits, in place of `WAIT`.
    #[doc(hidden)]
    pub fn set_wait(&self, wait: Duration) {
        *self.wait.locked() = wait;
    }

    /// The directory once `ready` holds of it: the website read again at once while it does not, then after a pause
    /// doubling from `RETRY_FIRST` to `RETRY_MAX`, until `deadline`; at the deadline the last one read, whatever it holds.
    async fn directory_where(&self, deadline: Instant, ready: impl Fn(&Directory) -> bool) -> Arc<Directory> {
        let mut pause = RETRY_FIRST;
        loop {
            let d = self.directory();
            if ready(&d) || self.closed.load(Ordering::SeqCst) || Instant::now() >= deadline {
                return d;
            }
            let _ = tokio::time::timeout_at(deadline.into(), self.read_again()).await;
            if ready(&self.directory()) {
                continue;
            }
            tokio::time::sleep_until(std::cmp::min(Instant::now() + pause, deadline).into()).await;
            pause = std::cmp::min(pause * 2, RETRY_MAX);
        }
    }

    async fn read_site(&self) -> Result<(), SiteError> {
        let known = self.directory().realms.clone();
        let realms = if known.is_empty() { self.api.realms().await? } else { known };
        let worlds = self.api.worlds().await?;
        let s = self.session.locked().clone();
        let me = match s {
            Some(m) => Some(self.api.me(&m.token).await?),
            None => None,
        };
        let d = Arc::new(Directory { realms, worlds, me });
        *self.directory.locked() = d.clone();
        if d.me.is_some() {
            for realm in d.realm_keys() {
                self.characters.ensure(&realm, &d.character_names(Some(&realm))).map_err(SiteError::Io)?;
            }
        }
        self.publish();
        Ok(())
    }

    /// Signed out: the user's characters forgotten, every link closed.
    pub async fn signed_out(&self) {
        {
            let mut d = self.directory.locked();
            *d = Arc::new(Directory { realms: d.realms.clone(), worlds: d.worlds.clone(), me: None });
        }
        let all: Vec<Arc<LinkPool>> = self.links.lock().await.drain().map(|(_, v)| v).collect();
        for p in all {
            p.close().await;
        }
    }

    /// Each realm's port bound as `wanted` says; what could not be bound.
    pub fn listen(self: &Arc<Self>, wanted: &[(String, u16)]) -> Vec<PortFailure> {
        *self.wanted.locked() = Some(wanted.to_vec());
        let mut failed = Vec::new();
        for (realm, port) in wanted {
            {
                let mut ports = self.ports.locked();
                if let Some(i) = ports.iter().position(|p| &p.realm == realm) {
                    if ports[i].port == *port {
                        continue;
                    }
                    ports.remove(i).close();
                }
            }
            match LocalPort::open(self.address, *port, realm, self.clone()) {
                Ok(p) => self.ports.locked().push(Arc::new(p)),
                Err(e) => failed.push(PortFailure::of(realm, *port as i64, &e)),
            }
        }
        self.publish();
        failed
    }

    /// The launcher's files in `~/FastRSC` rewritten where they differ, by a launcher that holds a port.
    fn publish(&self) {
        let wanted = self.wanted.locked().clone();
        let ports: Vec<(String, u16)> = self.ports.locked().iter().map(|p| (p.realm.clone(), p.port)).collect();
        let Some(wanted) = wanted else { return };
        if ports.is_empty() && !self.published.load(Ordering::SeqCst) {
            return;
        }
        let mut realms = Vec::new();
        for r in &self.directory().realms {
            let key = crate::jstr::lower_root(&r.key);
            let want = wanted.iter().find(|w| w.0 == key).map(|w| w.1);
            let held = ports.iter().find(|p| p.0 == key).map(|p| p.1);
            if want.is_some() || held.is_some() {
                realms.push(folder_files::Realm {
                    key: key.clone(),
                    authentic: r.authentic,
                    port: held.or(want).expect("a port") as i64,
                    listening: held.is_some(),
                });
            }
        }
        let folders = self.characters.folders().to_path_buf();
        let r = (|| -> Result<(), String> {
            let readme = folders.join(places::README_FILE);
            if folder_files::write_changed(&readme, folder_files::README)? {
                self.log(&format!("Wrote {}", readme.display()));
            }
            let values = folder_files::values(crate::VERSION, &folders, self.token.file(), &self.rsa, &realms);
            folder_files::write_changed(&folders.join(places::LAUNCHER_FILE), values.as_bytes())?;
            self.published.store(!ports.is_empty(), Ordering::SeqCst);
            Ok(())
        })();
        if let Err(e) = r {
            self.log(&format!("The launcher's files in {} could not be written: {}", folders.display(), e));
        }
    }

    /// The realm's configs frame, its RSA key the launcher's.
    pub async fn configs(&self, realm: &str) -> Result<Vec<u8>, String> {
        if let Some(c) = self.configs.locked().get(realm) {
            return Ok(c.clone());
        }
        let pools: Vec<Arc<LinkPool>> = self.links.lock().await.values().cloned().collect();
        for p in pools {
            if p.links().await > 0 {
                if let Ok(w) = p.welcome().await {
                    if crate::jstr::eq_ignore_case(realm, &w.realm) {
                        return self.keep(realm, &w.configs);
                    }
                }
            }
        }
        let deadline = self.deadline();
        let d = self.directory_where(deadline, |d| d.default_world(realm).is_some()).await;
        let Some(w) = d.default_world(realm) else {
            return Err(format!("java.io.IOException: no world of {} is known", realm));
        };
        let welcome =
            self.on_link(&w.link, deadline, |p| async move { p.welcome().await }).await.map_err(|e| java_class(&e))?;
        self.keep(realm, &welcome.configs)
    }

    fn keep(&self, realm: &str, frame: &[u8]) -> Result<Vec<u8>, String> {
        let mine = channel_frames::with_key(frame, &self.rsa.exponent, &self.rsa.modulus)
            .map_err(|e| format!("java.lang.IllegalArgumentException: {}", e))?;
        self.configs.locked().insert(realm.to_string(), mine.clone());
        Ok(mine)
    }

    /// `r`'s channel on the link of the world JVM at `address`, connected if it is not (`on_link`), kept across a lost
    /// link.
    pub async fn open(
        &self,
        address: &str,
        deadline: Instant,
        r: OpenRequest,
        receiver: Receiver,
        listener: Arc<dyn Listener>,
    ) -> Result<Carried, LinkErr> {
        let wrapper = Arc::new(Stopping { listener, managed: Mutex::new(None), ended: AtomicBool::new(false) });
        let m = self
            .on_link(address, deadline, |pool| {
                let (r, receiver, listener) = (r.clone(), receiver.clone(), wrapper.clone() as Arc<dyn Listener>);
                async move { pool.open_managed(r, receiver, listener).await }
            })
            .await?;
        *wrapper.managed.locked() = Some(Arc::downgrade(&m));
        let code = m.current().map(|c| c.code()).unwrap_or(0);
        Ok(Carried { code, managed: m })
    }

    /// `attempt` on the pool of the world JVM whose link is `address` until it succeeds, fails as a JVM that is up
    /// fails, or the pool's next connect would begin past `deadline`: a JVM out of reach for a moment, or restarting, is
    /// tried again after a pause doubling from `RETRY_FIRST` to `RETRY_MAX`, or the pool's backoff if longer.
    async fn on_link<T, F, Fut>(&self, address: &str, deadline: Instant, attempt: F) -> Result<T, LinkErr>
    where
        F: Fn(Arc<LinkPool>) -> Fut,
        Fut: Future<Output = Result<T, LinkErr>>,
    {
        let mut pause = RETRY_FIRST;
        loop {
            let pool = self.pool(address).await.map_err(LinkErr::io)?;
            let e = match attempt(pool.clone()).await {
                Ok(t) => return Ok(t),
                Err(e) => e,
            };
            if !passing(&e) || self.closed.load(Ordering::SeqCst) {
                return Err(e);
            }
            let now = Instant::now();
            let next = std::cmp::max(now + pause, pool.next_connect().await.unwrap_or(now));
            if next >= deadline {
                return Err(e);
            }
            tokio::time::sleep_until(next.into()).await;
            pause = std::cmp::min(pause * 2, RETRY_MAX);
        }
    }

    /// The pool of the world JVM whose link is `address`, which every world naming that link shares.
    async fn pool(&self, address: &str) -> Result<Arc<LinkPool>, String> {
        let mut links = self.links.lock().await;
        if self.closed.load(Ordering::SeqCst) {
            return Err("the tunnel closed".to_string());
        }
        if let Some(p) = links.get(address) {
            return Ok(p.clone());
        }
        let s = self.session.locked().clone().ok_or_else(|| "not signed in".to_string())?;
        let mut options = self.link_options.clone();
        options.tick = self.directory().tick(address);
        let p = LinkPool::new(address, &s.token, options, LINKS_PER_JVM);
        links.insert(address.to_string(), p.clone());
        Ok(p)
    }

    /// The realms' ports bound now, by realm.
    pub fn ports(&self) -> Vec<(String, u16)> {
        self.ports.locked().iter().map(|p| (p.realm.clone(), p.port)).collect()
    }

    /// The game connections open on the realms' ports now.
    pub fn games(&self) -> usize {
        self.ports.locked().iter().map(|p| p.games()).sum()
    }

    pub async fn close(&self) {
        self.closed.store(true, Ordering::SeqCst);
        let ports: Vec<Arc<LocalPort>> = std::mem::take(&mut *self.ports.locked());
        for p in &ports {
            p.close();
        }
        self.publish();
        let all: Vec<Arc<LinkPool>> = self.links.lock().await.drain().map(|(_, v)| v).collect();
        for p in all {
            p.close().await;
        }
    }
}

/// An error as Java prints its exception: its class, then its message.
pub fn java_class(e: &LinkErr) -> String {
    match e {
        LinkErr::Server { .. } => format!("openrsc.botlink.BotLink$LinkError: {}", e.message()),
        LinkErr::Refused { .. } => format!("openrsc.botlink.BotLink$OpenRefused: {}", e.message()),
        _ => format!("java.io.IOException: {}", e.message()),
    }
}

/// A link's failure that a JVM starting, stopping or out of reach for a moment gives: the connect's, or its ERROR 7.
fn passing(e: &LinkErr) -> bool {
    match e {
        LinkErr::Io { .. } => true,
        LinkErr::Server { code, .. } => *code == ERROR_STOPPING,
        _ => false,
    }
}

/// A channel's listener, its world's JVM stopping (ERROR 7) ending the client's connection at once.
struct Stopping {
    listener: Arc<dyn Listener>,
    managed: Mutex<Option<std::sync::Weak<crate::botlink::pool::Managed>>>,
    ended: AtomicBool,
}

impl Listener for Stopping {
    fn lost(&self) {
        let m = self.managed.locked().as_ref().and_then(|m| m.upgrade());
        if let Some(m) = m {
            let cause = m.current().and_then(|c| c.link().lost());
            if let Some(e @ LinkErr::Server { code: ERROR_STOPPING, .. }) = cause {
                // The world's JVM stopped, its players with it: the client's connection ends now, as the world's own
                // socket would close, rather than wait out the reopens on a world that is gone.
                m.close();
                self.ended(End::LinkLost, Some(e));
                return;
            }
        }
        self.listener.lost();
    }

    fn reattached(&self, c: &Arc<crate::botlink::link::Channel>) {
        self.listener.reattached(c);
    }

    fn ended(&self, why: End, error: Option<LinkErr>) {
        if !self.ended.swap(true, Ordering::SeqCst) {
            self.listener.ended(why, error);
        }
    }
}

#[allow(dead_code)]
fn _uses(_: &BotLink) {}

#[cfg(test)]
mod tests {
    use super::*;

    fn held(realm: &str, port: i64) -> PortFailure {
        PortFailure { realm: realm.into(), port, why: None }
    }

    #[test]
    fn ports_another_program_holds_are_named_with_where_to_change_them() {
        assert_eq!(say_all(&[], Fix::Settings), None);
        assert_eq!(
            held("kimchi", 43594).say(Fix::Settings),
            "Port 43594 is in use, perhaps by another FastRSC launcher. Stop it, or change it in Settings."
        );
        assert_eq!(
            held("kimchi", 43594).say(Fix::Cli),
            "Port 43594 is in use, perhaps by another FastRSC launcher. Stop it, or change it: fastrsc-cli ports kimchi <port>"
        );
        let both = [held("kimchi", 43595), held("radium", 43594)];
        assert_eq!(
            say_all(&both, Fix::Settings).unwrap(),
            "Ports 43594 and 43595 are in use, perhaps by another FastRSC launcher. Stop it, or change them in Settings."
        );
        assert_eq!(
            say_all(&both, Fix::Cli).unwrap(),
            "Ports 43594 and 43595 are in use, perhaps by another FastRSC launcher. Stop it, or change them: fastrsc-cli ports <realm> <port>"
        );
        let other =
            PortFailure { realm: "kimchi".into(), port: 80, why: Some("Permission denied (os error 13)".into()) };
        assert_eq!(other.say(Fix::Settings), "Port 80 could not be opened: Permission denied (os error 13).");
    }

    #[test]
    fn a_port_bound_elsewhere_is_told_as_in_use() {
        let taken = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = taken.local_addr().unwrap().port();
        let e = std::net::TcpListener::bind(("127.0.0.1", port)).unwrap_err();
        assert_eq!(PortFailure::of("kimchi", port as i64, &e).why, None, "{}", e);
    }
}
