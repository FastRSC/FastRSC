//! `fastrsc.server.net.MapLinks`: a bot transport's map links (docs/2026-11-24-world-map.md §7): pages' live maps of
//! the JVM's worlds of the realm, over the JVM's WebSocket endpoint with the subprotocol `fastrsc-map.1`. A map link is
//! never a game session: it opens no channel, and nothing it sends reaches a world but as the map hub's reads.
//! A deliberate deviation (design §2, D-map-link).
//!
//! Its limits, past the endpoint's own (the upgrade's, and the bot transport's pending links of a host): [`PER_HOST`]
//! links of a host, [`PER_LOGIN`] of a login, [`MAX_LINKS`] of the JVM; the website's own links (the token's audience
//! `site`) are held to none of the per-host or per-login ones.

use super::bot_watch::BotWatch;
use super::hosted_memory_asks::HostedMemoryAsks;
use super::map_controls::MapControls;
use super::map_link::MapLink;
use crate::social::map_session::MapSession;
use fastrsc_bot_transport::wire;
use fastrsc_bot_transport::{BotTransport, World};
use fastrsc_map::feed_world::FeedWorld;
use fastrsc_map::json::{Node, Value};
use fastrsc_map::map_hub::MapHub;
use fastrsc_map::map_token::{self, Audience, MapToken, TokenError};
use fastrsc_map::own::Taps;
use fastrsc_map::public_ids::PublicIds;
use fastrsc_map::view_scope::ViewScope;
use fastrsc_net::socket::PendingLink;
use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, RwLock, Weak};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// A host's map links at once: a few tabs of one household.
pub const PER_HOST: i32 = 8;
/// A login's map links at once, every host's.
pub const PER_LOGIN: i32 = 16;
/// The JVM's map links at once.
pub const MAX_LINKS: i32 = 8_192;
/// How often a page asks for a link's token again, as WELCOME says: before half its lifetime is gone.
pub const TOKEN_SECONDS: i64 = map_token::LIFETIME_S;
/// The shortest wait before a key id not found is looked up again.
const KEY_RETRY_NANOS: i64 = 1_000_000_000;
/// How long a key's read is waited for (MapLinks.java:328).
const KEY_WAIT: Duration = Duration::from_secs(10);
/// How long a session's news ([`MapLinks::session`]) is kept to refuse its tokens by: past the website's longest
/// belief in an answer (30 s) and a token's lifetime and skew, every token it would refuse has lapsed.
pub const NEWS_KEPT_MS: i64 = 5 * 60_000;
/// The most sessions' news kept; the oldest goes first.
pub const NEWS_KEPT: usize = 65_536;
/// How long before the news a token of a session whose scope changed may have been answered for and still be taken:
/// the website's and the writer's clocks, and the answer read as the change commits.
pub const NEWS_SKEW_MS: i64 = 2_000;

/// The website's asks of a user's kept memory (docs/hosted-engine.md §10.1): `msg` the MSG, whose `id` its answer
/// carries; `answer` takes the `memory` event's data, once, on any thread.
pub trait Memory: Send + Sync {
    fn ask(&self, msg: &Node, answer: Box<dyn FnOnce(String) + Send>);
}

impl Memory for HostedMemoryAsks {
    fn ask(&self, msg: &Node, answer: Box<dyn FnOnce(String) + Send>) {
        HostedMemoryAsks::ask(self, msg, answer);
    }
}

/// A page's watch of its login's hosted bots of the realm (docs/hosted-engine.md §13): the bots of `characters`, the
/// login's own, as their owner's list has them, given to `to` as a `hosted` event's data: all of them at once from the
/// start and again at each change of any, until the returned stop is run. `to` never blocks.
pub trait Owners: Send + Sync {
    fn watch(&self, characters: Vec<String>, to: Arc<dyn Fn(Value) + Send + Sync>) -> Box<dyn FnOnce() + Send>;

    /// Closed with the links.
    fn close(&self) {}
}

/// What watches the owners' bots before the first world gives one: none, whose pages are sent nothing.
struct NoOwners;

impl Owners for NoOwners {
    fn watch(&self, _characters: Vec<String>, _to: Arc<dyn Fn(Value) + Send + Sync>) -> Box<dyn FnOnce() + Send> {
        Box::new(|| {})
    }
}

/// What answers before the engine hub's is given: none.
struct Unavailable;

impl Memory for Unavailable {
    fn ask(&self, msg: &Node, answer: Box<dyn FnOnce(String) + Send>) {
        answer(format!("{{\"id\":{},\"outcome\":\"unavailable\"}}", msg.path("id").as_long_or(0)));
    }
}

pub(crate) fn epoch_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

/// The links of each host, and of each login, counted while they hold a place.
#[derive(Default)]
struct Counts {
    per_host: HashMap<String, i32>,
    per_login: HashMap<String, i32>,
    total: i32,
}

/// Each website session's latest news, by its key, oldest first.
#[derive(Default)]
struct News {
    by_key: HashMap<String, (u64, MapSession)>,
    order: BTreeMap<u64, String>,
    next: u64,
}

impl News {
    fn remove(&mut self, key: &str) -> Option<MapSession> {
        let (at, s) = self.by_key.remove(key)?;
        self.order.remove(&at);
        Some(s)
    }

    fn put(&mut self, s: MapSession) {
        self.next += 1;
        self.order.insert(self.next, s.key.clone());
        self.by_key.insert(s.key.clone(), (self.next, s));
    }
}

/// A world's map controls, and the world they are of.
type WorldControls = (Weak<World>, Arc<Mutex<MapControls>>);

pub struct MapLinks {
    me: Weak<MapLinks>,
    pub(crate) transport: Weak<BotTransport>,
    pub(crate) realm: String,
    hub: Arc<MapHub>,
    /// The links up, by id.
    links: Mutex<BTreeMap<u32, Arc<MapLink>>>,
    /// The keys read, by id.
    keys: Mutex<HashMap<i64, Vec<u8>>>,
    /// The ids looked up and not found, each with when.
    missed: Mutex<HashMap<i64, i64>>,
    counts: Mutex<Counts>,
    news: Mutex<News>,
    /// The JVM's worlds' owner taps (§7.5), by world.
    taps: Mutex<HashMap<i32, Arc<dyn Taps>>>,
    /// The realm's hosted bots as their owners watch them, the engine hub's, given by the first world; a watch of
    /// none before.
    bots: RwLock<Arc<BotWatch>>,
    /// What answers the website's memory asks, the engine hub's, given by the first world; none before.
    memory: RwLock<Arc<dyn Memory>>,
    /// What watches the owners' bots of the realm, made by the first world that has one; none before.
    owners: RwLock<Arc<dyn Owners>>,
    owners_made: Mutex<bool>,
    /// Each world's map controls, as `BotTransport.World.controls` holds them.
    controls: Mutex<HashMap<i32, WorldControls>>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// 64 bits of the host's entropy, as `new PublicIds()`'s `SecureRandom` draws them.
fn entropy() -> u64 {
    use std::io::Read;
    let mut b = [0u8; 8];
    std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut b)).expect("the host's entropy");
    u64::from_le_bytes(b)
}

impl MapLinks {
    /// The map links of `transport`, which it takes from now on, in place of the stand-in that refuses each.
    pub fn install(transport: &Arc<BotTransport>) -> Arc<MapLinks> {
        let log = transport.log();
        let hub_log = log.clone();
        let hub = Arc::new(MapHub::new(
            ViewScope::Public,
            PublicIds::drawn(&mut entropy),
            Arc::new(epoch_ms),
            Arc::new(move |line: &str| hub_log(line)),
        ));
        let links = Arc::new_cyclic(|me| MapLinks {
            me: me.clone(),
            transport: Arc::downgrade(transport),
            realm: transport.realm.clone(),
            hub,
            links: Mutex::new(BTreeMap::new()),
            keys: Mutex::new(HashMap::new()),
            missed: Mutex::new(HashMap::new()),
            counts: Mutex::new(Counts::default()),
            news: Mutex::new(News::default()),
            taps: Mutex::new(HashMap::new()),
            bots: RwLock::new(Arc::new(BotWatch::new(Arc::new(|_: &str| {})))),
            memory: RwLock::new(Arc::new(Unavailable)),
            owners: RwLock::new(Arc::new(NoOwners)),
            owners_made: Mutex::new(false),
            controls: Mutex::new(HashMap::new()),
        });
        let watched = Arc::downgrade(&links);
        transport.every(Duration::from_secs(1), move || match watched.upgrade() {
            Some(l) => {
                l.watch();
                true
            }
            None => false,
        });
        let broadcast = Arc::downgrade(&links);
        transport.every(Duration::from_secs(5), move || match broadcast.upgrade() {
            Some(l) => {
                l.hub.broadcast_worlds();
                true
            }
            None => false,
        });
        transport.set_maps(links.clone());
        links
    }

    pub(crate) fn me(&self) -> Arc<MapLinks> {
        self.me.upgrade().expect("map links in use are held")
    }

    pub(crate) fn transport(&self) -> Option<Arc<BotTransport>> {
        self.transport.upgrade()
    }

    /// The JVM's map hub, which each world's map feed publishes to.
    pub fn hub(&self) -> &Arc<MapHub> {
        &self.hub
    }

    /// A world of the JVM, from now on on the map.
    pub fn attach(&self, world: FeedWorld) {
        self.hub.attach(world);
    }

    pub fn memory(&self, m: Arc<dyn Memory>) {
        *self.memory.write().unwrap_or_else(PoisonError::into_inner) = m;
    }

    /// What answers the website's memory asks now.
    pub fn memory_now(&self) -> Arc<dyn Memory> {
        self.memory.read().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// What watches the owners' bots of the realm, `made` by the first world to give one; closed with the links.
    pub fn owners(&self, made: impl FnOnce() -> Option<Arc<dyn Owners>>) {
        {
            let mut m = lock(&self.owners_made);
            if *m {
                return;
            }
            *m = true;
        }
        if let Some(o) = made() {
            *self.owners.write().unwrap_or_else(PoisonError::into_inner) = o;
        }
    }

    pub(crate) fn owners_now(&self) -> Arc<dyn Owners> {
        self.owners.read().unwrap_or_else(PoisonError::into_inner).clone()
    }

    pub fn bots(&self, watch: Arc<BotWatch>) {
        *self.bots.write().unwrap_or_else(PoisonError::into_inner) = watch;
    }

    pub(crate) fn bots_now(&self) -> Arc<BotWatch> {
        self.bots.read().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// World `t.world()`'s owner taps, from now on what its links' INTERESTs ask.
    pub fn tap(&self, t: Arc<dyn Taps>) {
        lock(&self.taps).insert(t.world(), t);
    }

    /// `t` gone with its world.
    pub fn untap(&self, t: &Arc<dyn Taps>) {
        let mut taps = lock(&self.taps);
        if taps.get(&t.world()).is_some_and(|x| std::ptr::addr_eq(Arc::as_ptr(x), Arc::as_ptr(t))) {
            taps.remove(&t.world());
        }
    }

    /// World `world`'s owner taps; none for a world with none.
    pub(crate) fn taps(&self, world: i32) -> Option<Arc<dyn Taps>> {
        lock(&self.taps).get(&world).cloned()
    }

    /// World `w`'s map controls: every change reaches them on its game thread.
    pub fn controls(&self, w: &Arc<World>) -> Arc<Mutex<MapControls>> {
        let mut all = lock(&self.controls);
        if let Some((at, c)) = all.get(&w.number)
            && at.upgrade().is_some_and(|x| Arc::ptr_eq(&x, w))
        {
            return c.clone();
        }
        let c = MapControls::new(w);
        all.insert(w.number, (Arc::downgrade(w), c.clone()));
        c
    }

    /// A map link upgraded from `host`, a trusted proxy's or from loopback when `secure`.
    pub fn take_link(&self, pending: PendingLink, host: String, secure: bool) -> Arc<MapLink> {
        let l = MapLink::new(&self.me(), pending, host);
        if !self.place(&l) {
            l.refuse_unread(wire::TOO_MANY, "too many map links");
            return l;
        }
        l.set_placed();
        lock(&self.links).insert(l.id, l.clone());
        l.start();
        if !secure {
            l.fail(wire::TLS_REQUIRED, "a map link is taken from a trusted proxy or from loopback alone");
        }
        l
    }

    /// A website session's news (§7.2), from the bus at a world's tick boundary: its tokens are refused from now on,
    /// an ended session's all, a changed one's those the website answered for before the change ([`MapLinks::refusal`]),
    /// and the links they signed in end at once, ERROR 11. A link signed in by a token answered for since the change
    /// goes on. Never blocks. A deliberate deviation (design §2, D-map-link).
    pub fn session(&self, s: MapSession) {
        {
            let mut news = lock(&self.news);
            let had = news.remove(&s.key);
            let kept = match had {
                Some(had) if !(s.ended || !had.ended && s.at_ms >= had.at_ms) => had,
                _ => s.clone(),
            };
            news.put(kept);
            let now = epoch_ms();
            while let Some((&at, key)) = news.order.iter().next() {
                let o = &news.by_key[key].1;
                if news.by_key.len() <= NEWS_KEPT && now - o.at_ms <= NEWS_KEPT_MS {
                    break;
                }
                let key = key.clone();
                news.order.remove(&at);
                news.by_key.remove(&key);
            }
        }
        for l in self.up() {
            let Some(t) = l.token() else { continue };
            if t.session.as_deref() == Some(&s.key) && self.refusal(&t).is_some() {
                if s.ended {
                    // Its controls' players logged out first: a deliberate deviation (design §2, D-map-control).
                    l.sign_out("signed out: ask the website for another token");
                } else {
                    l.fail(wire::SESSION_REJECTED, "your sign-in changed: ask the website for another token");
                }
            }
        }
    }

    /// Why `t` is refused for its session's news; none when it is not. A link asks again once its token is set, so
    /// news that came as it was verified is not missed.
    pub(crate) fn refusal(&self, t: &MapToken) -> Option<&'static str> {
        let session = t.session.as_ref()?;
        let s = lock(&self.news).by_key.get(session).map(|(_, s)| s.clone())?;
        if s.ended {
            return Some("the token's sign-in has ended: ask the website for another");
        }
        (t.checked_ms < s.at_ms - NEWS_SKEW_MS)
            .then_some("the token's sign-in has changed: ask the website for another")
    }

    /// A place for `l`, counted as its host's until its HELLO says whose it is; one past its host's cap waits for its
    /// HELLO uncounted, which only the website's own token passes. False past the JVM's cap.
    fn place(&self, l: &MapLink) -> bool {
        let exempt = self.transport().is_some_and(|t| t.settings.exempt(&l.host));
        let mut c = lock(&self.counts);
        if c.total >= MAX_LINKS {
            return false;
        }
        c.total += 1;
        let h = c.per_host.get(&l.host).copied().unwrap_or(0);
        if h < PER_HOST || exempt {
            c.per_host.insert(l.host.clone(), h + 1);
            l.set_host_counted(true);
        }
        true
    }

    /// `l`'s HELLO taken, its token `t`: the website's own link let go of its host's place, a login's counted; why
    /// not, and nothing changed, when its host or its login holds as many as it may.
    pub(crate) fn admit(&self, l: &MapLink, t: &MapToken) -> Option<&'static str> {
        let mut c = lock(&self.counts);
        if t.audience == Audience::Site {
            if l.host_counted() {
                down(&mut c.per_host, &l.host);
                l.set_host_counted(false);
            }
            return None;
        }
        if !l.host_counted() {
            return Some("too many map links from your address");
        }
        if let Some(login) = &t.login {
            let n = c.per_login.get(login).copied().unwrap_or(0);
            if n >= PER_LOGIN {
                return Some("too many map links of your login");
            }
            c.per_login.insert(login.clone(), n + 1);
        }
        None
    }

    /// `l` is gone: its places given back.
    pub(crate) fn lost(&self, l: &MapLink) {
        let was = lock(&self.links).remove(&l.id);
        if was.is_none() || !l.placed() {
            return;
        }
        let mut c = lock(&self.counts);
        c.total -= 1;
        if l.host_counted() {
            down(&mut c.per_host, &l.host);
        }
        if let Some(login) = l.token().and_then(|t| t.login.clone()) {
            down(&mut c.per_login, &login);
        }
    }

    /// `token` read for this realm, its key looked up in the store the first time an id is named, again no sooner
    /// than a second after one was not found. Blocks: a link's reader alone asks.
    pub fn verify(&self, token: &str) -> Result<MapToken, TokenError> {
        MapToken::verify(token, &self.realm, epoch_ms().div_euclid(1000), &|id| self.key(id))
    }

    fn key(&self, id: i64) -> Option<Vec<u8>> {
        if let Some(k) = lock(&self.keys).get(&id) {
            return Some(k.clone());
        }
        let now = super::map_link::nanos();
        if lock(&self.missed).get(&id).is_some_and(|&at| now - at < KEY_RETRY_NANOS) {
            return None;
        }
        let t = self.transport()?;
        let w = t.first_world()?;
        let (tx, rx) = std::sync::mpsc::channel();
        w.hooks.map_key(
            id,
            Box::new(move |k| {
                let _ = tx.send(k);
            }),
        );
        let k = match await_key(&rx, KEY_WAIT) {
            Ok(k) => k,
            Err(e) => {
                t.log()(&format!("map links: reading map token key {id} failed: {e}"));
                return None;
            }
        };
        let Some(k) = k.filter(|k| k.len() == map_token::KEY_BYTES) else {
            lock(&self.missed).insert(id, super::map_link::nanos());
            return None;
        };
        lock(&self.missed).remove(&id);
        lock(&self.keys).insert(id, k.clone());
        Some(k)
    }

    /// Links whose HELLO is overdue, which are silent too long or whose token lapsed, ended; once a second.
    fn watch(&self) {
        let now = super::map_link::nanos();
        let heartbeat = self.transport().map_or(15, |t| t.settings.heartbeat_seconds);
        let silence = 3 * i64::from(heartbeat) * 1_000_000_000;
        let now_s = epoch_ms().div_euclid(1000);
        for l in self.up() {
            if !l.welcomed() && now - l.opened > 10_000_000_000 {
                l.kill("no HELLO in 10 s");
            } else if now - l.last_read() > silence {
                l.kill(&format!("nothing read in {} s", silence / 1_000_000_000));
            } else if l.welcomed() && l.token().is_some_and(|t| t.expires < now_s) {
                l.fail(wire::SESSION_REJECTED, "the map token lapsed: ask the website for another");
            }
        }
        lock(&self.missed).retain(|_, at| now - *at <= 60_000_000_000);
    }

    /// The map links up, by id; for a test.
    pub fn up(&self) -> Vec<Arc<MapLink>> {
        lock(&self.links).values().cloned().collect()
    }

    /// How many map links are up, for the metrics.
    pub fn links(&self) -> usize {
        lock(&self.links).len()
    }
}

fn down(counts: &mut HashMap<String, i32>, key: &str) {
    if let Some(n) = counts.get_mut(key) {
        if *n <= 1 {
            counts.remove(key);
        } else {
            *n -= 1;
        }
    }
}

/// The key's answer as `CompletableFuture.get(wait)` gives it (MapLinks.java:328): the store's failure as an
/// ExecutionException's cause, no answer within `wait` as a TimeoutException, which a hook that let its answer go
/// also is once `wait` has passed, as the future it never completes is.
fn await_key(
    rx: &std::sync::mpsc::Receiver<Result<Option<Vec<u8>>, String>>,
    wait: Duration,
) -> Result<Option<Vec<u8>>, String> {
    let asked = std::time::Instant::now();
    match rx.recv_timeout(wait) {
        Ok(Ok(k)) => Ok(k),
        Ok(Err(e)) => Err(format!("java.util.concurrent.ExecutionException: {e}")),
        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => Err("java.util.concurrent.TimeoutException".to_string()),
        Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
            std::thread::sleep(wait.saturating_sub(asked.elapsed()));
            Err("java.util.concurrent.TimeoutException".to_string())
        }
    }
}

impl fastrsc_bot_transport::map::MapLinks for MapLinks {
    fn take(&self, link: PendingLink, host: String, secure: bool) {
        self.take_link(link, host, secure);
    }

    /// Every link ended, as the JVM stops.
    fn close(&self) {
        for l in self.up() {
            l.fail(wire::STOPPING, "the server is stopping");
        }
        self.owners_now().close();
    }
}

#[cfg(test)]
mod key_tests {
    use super::await_key;
    use std::time::{Duration, Instant};

    /// A hook that lets its answer go is waited out as one that never answers.
    #[test]
    fn an_answer_let_go_is_waited_for_as_none() {
        let wait = Duration::from_millis(200);
        let (tx, rx) = std::sync::mpsc::channel();
        drop(tx);
        let asked = Instant::now();
        assert_eq!(await_key(&rx, wait), Err("java.util.concurrent.TimeoutException".to_string()));
        assert!(asked.elapsed() >= wait, "{:?}", asked.elapsed());
        let (tx, rx) = std::sync::mpsc::channel();
        tx.send(Err("java.lang.IllegalStateException: down".to_string())).unwrap();
        assert_eq!(
            await_key(&rx, wait),
            Err("java.util.concurrent.ExecutionException: java.lang.IllegalStateException: down".to_string())
        );
        let (tx, rx) = std::sync::mpsc::channel();
        tx.send(Ok(Some(vec![1]))).unwrap();
        assert_eq!(await_key(&rx, wait), Ok(Some(vec![1])));
    }
}
