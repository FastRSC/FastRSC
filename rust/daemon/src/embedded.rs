//! The server contract a test host drives (record/replay §4.4 and §10.8), `Embedded`'s (Embedded.java): one world
//! booted in this process on a game thread of its own, stepped tick by tick, its rows in a scratch database of its own.
//! The replay target ([`crate`]'s `fastrsc-server` with no argument) answers the harness's control protocol with it.
//!
//! Where the Java contract reads the JVM's (`fastrsc.store.host`, `fastrsc.store.user`, `fastrsc.view.live`, the
//! default zone), a host names them in its [`Environment`].

use crate::store;
use fastrsc_bot_transport::MemoryLink;
use fastrsc_net::event::Transport;
use fastrsc_net::socket::SocketTransport;
use fastrsc_server::countdown;
use fastrsc_server::host::server_log::ServerLog;
use fastrsc_server::host::world_thread::{Boot, WorldThread};
use std::collections::{BTreeMap, HashMap};
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

/// The embedded servers this process has started: each one's name carries its number, from 1.
static SEQUENCE: AtomicU32 = AtomicU32::new(0);

/// How long a host's call on the store waits (GameServer.java:3221).
const STORE_CALL: Duration = Duration::from_secs(60);

/// The Postgres server every embedded world keeps its rows on, each in a scratch database of its own made through
/// the server's `postgres` database (`fastrsc.store.host`, `fastrsc.store.user`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Store {
    /// `host:port`.
    pub host: String,
    /// The role it is reached as.
    pub user: String,
}

impl Store {
    /// `user`, `postgres` when none is named (Embedded.java:101).
    pub fn at(host: &str, user: Option<&str>) -> Store {
        Store { host: host.to_string(), user: user.unwrap_or("postgres").to_string() }
    }
}

/// What `init` gives every world started from it, with what the Java contract reads of its JVM.
#[derive(Clone, Debug)]
pub struct Environment {
    /// Upstream's working directory, absolute and normalised.
    pub data_root: PathBuf,
    /// Where each world's own log goes.
    pub log_dir: PathBuf,
    /// The IANA zone the world's calendar reads in, the JVM's default zone's place; none for the host's.
    pub zone: Option<String>,
    /// The worlds' Postgres server; a world started without one is refused.
    pub store: Option<Store>,
    /// `fastrsc.view.live`: a world started here runs its view without the test capability's self-checks, so it
    /// serves each region's players and NPCs, and each player's packed entry, from the epoch's caches as a live world
    /// does.
    pub live_view: bool,
}

impl Environment {
    /// `Embedded.init`: every data path at `data_root`, the logs at `log_dir`.
    pub fn init(data_root: &Path, log_dir: &Path) -> Result<Environment, String> {
        Ok(Environment {
            data_root: normalize(&std::path::absolute(data_root).map_err(|e| format!("data_root: {e}"))?),
            log_dir: std::path::absolute(log_dir).map_err(|e| format!("log_dir: {e}"))?,
            zone: None,
            store: None,
            live_view: false,
        })
    }

    /// `init` again: refused for another data root, else the logs from now on at `log_dir`.
    pub fn again(&mut self, data_root: &Path, log_dir: &Path) -> Result<(), String> {
        let next = Environment::init(data_root, log_dir)?;
        if next.data_root != self.data_root {
            return Err(format!(
                "already initialised with data root {}, not {}",
                self.data_root.display(),
                next.data_root.display()
            ));
        }
        self.log_dir = next.log_dir;
        Ok(())
    }
}

/// `Path.normalize`: each `.` dropped, each `..` taking the name before it away.
fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in path.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir if matches!(out.components().next_back(), Some(Component::Normal(_))) => {
                out.pop();
            }
            other => out.push(other),
        }
    }
    out
}

/// The settings `Embedded.start` lays over a conf (Embedded.java:90-102): those of an embedded boot
/// ([`fastrsc_server::boot::embedded_overrides`]), then the store's, which no override replaces.
pub fn settings(sequence: u32, overrides: &BTreeMap<String, String>, store: &Store) -> BTreeMap<String, String> {
    let mut s = fastrsc_server::boot::embedded_overrides(sequence, overrides);
    s.insert("store_host".to_string(), store.host.clone());
    s.insert("store_database".to_string(), "postgres".to_string());
    s.insert("store_scratch".to_string(), "true".to_string());
    s.insert("store_user".to_string(), store.user.clone());
    s.remove("store_password_file");
    s
}

/// One world under the contract.
pub struct Embedded {
    world: Option<WorldThread>,
    transport: Arc<SocketTransport>,
    /// The world's own rows; none for a world a host booted itself ([`Embedded::of`]).
    store: Option<store::WorldStore>,
    /// The bytes the host has written on each connection, by client port: the next tick waits for them.
    wrote: HashMap<u16, u64>,
    /// The connections the host has closed, by client port: the next tick waits for each close.
    closing: Vec<u16>,
    /// The host's launcher links in memory ([`Embedded::link_open`]), by ordinal.
    links: BTreeMap<i32, Arc<MemoryLink>>,
}

impl Embedded {
    /// `Embedded.of`: the contract over a world a host booted itself, under the test capability.
    pub fn of(world: WorldThread) -> Result<Embedded, String> {
        if world.require_test_capability().is_err() {
            world.close();
            return Err("a world a host drives runs with test_capability".to_string());
        }
        let transport = world.transport().clone();
        Ok(Embedded {
            world: Some(world),
            transport,
            store: None,
            wrote: HashMap::new(),
            closing: Vec::new(),
            links: BTreeMap::new(),
        })
    }

    /// `Embedded.start`: boots `conf` with `overrides` on top, as [`settings`] lays them, its rows in a scratch
    /// database of its own on the environment's store, dropped when it stops.
    pub fn start(
        environment: &Environment,
        conf: &str,
        overrides: &BTreeMap<String, String>,
    ) -> Result<Embedded, String> {
        let Some(store) = &environment.store else {
            return Err("an embedded world keeps its rows on a Postgres server: name its store_host".to_string());
        };
        let settings = settings(SEQUENCE.fetch_add(1, Ordering::SeqCst) + 1, overrides, store);
        let name = settings.get("server_name").cloned().unwrap_or_default();
        let log = ServerLog::open(&environment.log_dir, &name)
            .map_err(|e| format!("the log in {}: {e}", environment.log_dir.display()))?;
        let world = WorldThread::start(Boot {
            data_root: environment.data_root.clone(),
            conf: conf.to_string(),
            overrides: settings,
            log: Arc::new(log),
            process: Arc::new(countdown::Process::default()),
            exit: None,
            zone: environment.zone.clone(),
            content: Some(crate::content::installer()),
            engines: None,
            engine_hub: None,
            hosted_owners: None,
            bot_host: None,
        })?;
        let rows = match world
            .call(store::Boot::of)
            .and_then(|boot| store::WorldStore::open(&store.host, &store.user, boot))
        {
            Ok(rows) => rows,
            Err(e) => {
                world.close();
                return Err(format!("the store: {e}"));
            }
        };
        let (characters, auctions, clans) = (rows.characters(), rows.auctions(), rows.clans());
        let live_view = environment.live_view;
        let attached = world.call(move |server| {
            server.logins.store_at(characters);
            server.stores_at(Some(auctions), Some(Box::new(clans))).map_err(|e| e.to_string())?;
            if live_view {
                Embedded::view_checks(server, false);
            }
            Ok(())
        });
        if let Err(e) = attached {
            world.close();
            rows.close();
            return Err(format!("the store: {e}"));
        }
        let transport = world.transport().clone();
        Ok(Embedded {
            world: Some(world),
            transport,
            store: Some(rows),
            wrote: HashMap::new(),
            closing: Vec::new(),
            links: BTreeMap::new(),
        })
    }

    /// `GameServer.viewChecks` (GameServer.java:804-808).
    fn view_checks(server: &mut fastrsc_server::GameServer, on: bool) {
        server.view.borrow_mut().check_packed(on);
        server.world.log_line(&format!("the view's self-checks {}", if on { "on" } else { "off" }));
    }

    /// The world under the contract.
    pub fn server(&self) -> &WorldThread {
        self.world.as_ref().expect("a world until the contract is dropped")
    }

    pub fn port(&self) -> u16 {
        self.transport.port()
    }

    pub fn log_file(&self) -> String {
        self.server().log_file()
    }

    /// fastrsc ticks in lockstep only when asked, so the host always holds the world.
    pub fn host_exclusive(&self, _on: bool) {}

    /// `GameServer.tickOnce` (GameServer.java:2989-3001): waits for the input reported ([`Embedded::wrote_on`],
    /// [`Embedded::closed_on`]), then runs one tick; false if it did not finish in time.
    pub fn tick_once(&mut self, timeout_ms: i64) -> Result<bool, String> {
        self.server().require_test_capability()?;
        let deadline = Instant::now() + Duration::from_millis(timeout_ms.max(0) as u64);
        if !self.await_input(deadline) {
            return Ok(false);
        }
        let left = deadline.saturating_duration_since(Instant::now()).max(Duration::from_millis(1));
        self.server().tick(left)
    }

    /// Whether the world has taken in what the host told of, by `deadline` (GameServer.java:3003-3034).
    fn await_input(&mut self, deadline: Instant) -> bool {
        loop {
            let listen = self.transport.port();
            let mut ready = true;
            for (&port, &total) in &self.wrote {
                match self.transport.connection_from(listen, port) {
                    Some(c) if c.bytes_handled() >= total || c.closed() => {}
                    _ => {
                        ready = false;
                        break;
                    }
                }
            }
            if ready {
                while let Some(&port) = self.closing.first() {
                    match self.transport.connection_from(listen, port) {
                        Some(c) if c.closed() => {}
                        _ => {
                            ready = false;
                            break;
                        }
                    }
                    self.closing.remove(0);
                    self.wrote.remove(&port);
                    // The host is done with it: the system may hand its client port to a later connection.
                    self.transport.forget(listen, port);
                }
            }
            if ready {
                return true;
            }
            if Instant::now() >= deadline {
                return false;
            }
            std::thread::sleep(Duration::from_micros(200));
        }
    }

    /// The accept ordinal of the connection from `client_port` to the game port; -1 for none by the timeout.
    pub fn await_accepted(&self, client_port: u16, timeout_ms: i64) -> Result<i32, String> {
        self.server().require_test_capability()?;
        let listen = self.transport.port();
        let c = self.transport.await_accepted(listen, client_port, Duration::from_millis(timeout_ms.max(0) as u64));
        Ok(c.map_or(-1, |c| c.ordinal() as i32))
    }

    pub fn wrote_on(&mut self, client_port: u16, total_bytes: i64) -> Result<(), String> {
        self.server().require_test_capability()?;
        self.wrote.insert(client_port, total_bytes.max(0) as u64);
        Ok(())
    }

    pub fn closed_on(&mut self, client_port: u16) -> Result<(), String> {
        self.server().require_test_capability()?;
        if !self.closing.contains(&client_port) {
            self.closing.push(client_port);
        }
        Ok(())
    }

    /// The last finished tick's outbound offsets on the connection from `client_port`, as a host records its fences.
    pub fn fences(&self, _client_port: u16) -> Result<[i64; 3], String> {
        Err("fences: the outbound fences are not built".to_string())
    }

    /// The relabelled packets no command read into since the last call: `tick player opcode why`
    /// (GameServer.java:3136-3144).
    pub fn engine_relabel_misses(&self) -> Result<Vec<String>, String> {
        self.server().require_test_capability()?;
        self.server().call(|server| Ok(std::mem::take(&mut *server.packets.relabel_misses.borrow_mut())))
    }

    /// The facts of `frames`, a custom client's packets where `custom`, else a seat's records, with this world's
    /// items and bank notes (GameServer.java:3152-3168). A deliberate deviation (design §2, D-hosted-engine).
    pub fn engine_facts(&self, frames: Vec<u8>, custom: bool) -> Result<Vec<String>, String> {
        use fastrsc_server::protocol::hosted_facts::{self, Reading};
        self.server().require_test_capability()?;
        self.server().call(move |server| {
            let image = server.world.image.clone();
            let reading = Reading {
                stackable: std::rc::Rc::new(move |id| image.definitions.item(id).is_some_and(|d| d.is_stackable)),
                notes: server.config.bank.want_bank_notes,
            };
            let mut out = Vec::new();
            for f in hosted_facts::frames(&frames).map_err(|e| e.to_string())? {
                if custom {
                    out.extend(hosted_facts::custom(&f, &reading).map_err(|e| e.to_string())?);
                } else {
                    out.push(hosted_facts::hosted(&f).map_err(|e| e.to_string())?);
                }
            }
            Ok(out)
        })
    }

    /// Keeps `token` as a hosted bot's token for `username`'s character, open for a day, as the website mints one:
    /// false for no such account (GameServer.java:3217-3227). A deliberate deviation (design §2, D-hosted-engine).
    pub fn hosted_token(&self, username: &str, token: &str) -> Result<bool, String> {
        self.server().require_test_capability()?;
        let store = self.server().call(|server| Ok(server.logins.store().clone()))?;
        let (tx, rx) = std::sync::mpsc::channel();
        store.keep_hosted_token(username, token, 86_400_000, 86_400_000).when_complete(move |r| {
            let _ = tx.send(r);
        });
        match rx.recv_timeout(STORE_CALL) {
            Ok(Ok(kept)) => Ok(kept),
            Ok(Err(e)) => Err(format!("keeping a hosted token for {username}: {e}")),
            Err(_) => Err("java.util.concurrent.TimeoutException".to_string()),
        }
    }

    /// Opens a launcher link in memory (bot-transport §6.5), its number the next accept ordinal: the host writes the
    /// client's bytes ([`Embedded::link_write`]), preamble and HELLO first, and reads the server's
    /// ([`Embedded::link_read`]) (GameServer.java:3318-3332).
    pub fn link_open(&mut self) -> Result<i32, String> {
        self.server().require_test_capability()?;
        let Some(bots) = self.server().bot_transport().cloned() else {
            return Err("java.lang.IllegalStateException: no bot transport: bot_transport_enabled is off".to_string());
        };
        let ordinal = self.transport.take_ordinal();
        self.links.insert(ordinal as i32, bots.memory_link(ordinal));
        Ok(ordinal as i32)
    }

    fn link(&self, ordinal: i32) -> Result<&Arc<MemoryLink>, String> {
        self.links.get(&ordinal).ok_or_else(|| format!("java.lang.IllegalArgumentException: no memory link {ordinal}"))
    }

    /// The client's `bytes` on link `ordinal`, handed to the world before this returns.
    pub fn link_write(&self, ordinal: i32, bytes: &[u8]) -> Result<(), String> {
        self.server().require_test_capability()?;
        self.link(ordinal)?.feed(bytes);
        Ok(())
    }

    /// What the server wrote on link `ordinal` since the last call; none once it ended and all of it was read.
    pub fn link_read(&self, ordinal: i32) -> Result<Option<Vec<u8>>, String> {
        self.server().require_test_capability()?;
        Ok(self.link(ordinal)?.read())
    }

    /// The client closes link `ordinal`: its channels lost, in id order.
    pub fn link_close(&self, ordinal: i32) -> Result<(), String> {
        self.server().require_test_capability()?;
        self.link(ordinal)?.lost();
        Ok(())
    }

    /// The last finished tick's fences of link `ordinal`, as [`Embedded::fences`] gives a connection's: not built, as
    /// a connection's are not.
    pub fn link_fences(&self, _ordinal: i32) -> Result<[i64; 3], String> {
        Err("linkFences: the outbound fences are not built".to_string())
    }

    /// Keeps `token` as a launcher's session token of `username`'s user, as the launcher's sign-in mints one, for every
    /// realm and open for a day: false for no such account (GameServer.java:3370-3384).
    pub fn link_token(&self, username: &str, token: &str) -> Result<bool, String> {
        self.server().require_test_capability()?;
        let store = self.server().call(|server| Ok(server.logins.store().clone()))?;
        let (tx, rx) = std::sync::mpsc::channel();
        store.keep_link_token(username, token, 86_400_000, 86_400_000).when_complete(move |r| {
            let _ = tx.send(r);
        });
        match rx.recv_timeout(STORE_CALL) {
            Ok(Ok(kept)) => Ok(kept),
            Ok(Err(e)) => Err(format!("keeping a link token for {username}: {e}")),
            Err(_) => Err("java.util.concurrent.TimeoutException".to_string()),
        }
    }

    /// The digest exists from boot whenever the test capability is on.
    pub fn init_digest(&self) {}

    pub fn digest(&self) -> Result<Vec<u8>, String> {
        self.server().call(|server| server.digest())
    }

    pub fn dump(&self) -> Result<String, String> {
        self.server().call(|server| server.dump())
    }

    /// The saved characters' digests (record/replay §10.6, SAVED), after saving everyone online, as [`encode_saved`]
    /// encodes `GameServer.saved`'s JSON.
    pub fn saved(&self) -> Result<Vec<u8>, String> {
        encode_saved(&self.server().call(|server| server.saved())?)
    }

    pub fn seed(&self, seed: i64) -> Result<(), String> {
        self.server().call(move |server| server.seed(seed))
    }

    /// The character `username` plays as the lab's panel reads it; none for none in the world
    /// (GameServer.java:3246-3252).
    pub fn lab_character(&self, username: &str) -> Result<Option<String>, String> {
        let username = username.to_string();
        self.server().call(move |server| server.lab_character(&username))
    }

    /// `edit`, a staff edit's JSON object, made to the character `username` plays (GameServer.java:3264-3282).
    pub fn lab_edit(&self, username: &str, edit: &str) -> Result<String, String> {
        let (username, edit) = (username.to_string(), edit.to_string());
        self.server().call(move |server| server.lab_edit(&username, &edit))
    }

    /// The character `username` plays killed with no opponent (GameServer.java:3332-3344).
    pub fn lab_kill(&self, username: &str) -> Result<String, String> {
        let username = username.to_string();
        self.server().call(move |server| server.lab_kill(&username))
    }

    /// What the lab's calls made at this tick boundary shown to every player's client now (GameServer.java:3293-3323).
    pub fn lab_show(&self) -> Result<(), String> {
        self.server().call(|server| server.lab_show())
    }

    /// NPC `id` spawned at a tile, wandering within `radius`, never respawning, removed after `minutes`
    /// (GameServer.java:3351-3368).
    pub fn lab_spawn_npc(&self, id: i32, x: i32, y: i32, radius: i32, minutes: i32) -> Result<String, String> {
        self.server().call(move |server| server.lab_spawn_npc(id, x, y, radius, minutes))
    }

    /// The NPC at `index` killed by no player's hand (GameServer.java:3375-3387).
    pub fn lab_kill_npc(&self, index: i32) -> Result<String, String> {
        self.server().call(move |server| server.lab_kill_npc(index))
    }

    /// The NPC at `index`, waiting to respawn, respawned now (GameServer.java:3393-3399).
    pub fn lab_respawn_npc(&self, index: i32) -> Result<String, String> {
        self.server().call(move |server| server.lab_respawn_npc(index))
    }

    /// The NPCs waiting to respawn, as JSON (GameServer.java:3402-3420).
    pub fn lab_respawns(&self) -> Result<String, String> {
        self.server().call(|server| server.lab_respawns())
    }

    /// Each player's look as the world feed shows it, as JSON (GameServer.java:3426-3440).
    pub fn lab_looks(&self) -> Result<String, String> {
        self.server().call(|server| server.lab_looks())
    }

    /// Stops the world: everyone in it saved, its scratch database dropped.
    pub fn stop(mut self) {
        self.close();
    }

    fn close(&mut self) {
        if let Some(world) = self.world.take() {
            world.close();
        }
        if let Some(rows) = self.store.take() {
            rows.close();
        }
    }
}

impl Drop for Embedded {
    fn drop(&mut self) {
        self.close();
    }
}

/// `Embedded.encodeSaved` (Embedded.java:256-299): `GameServer.saved`'s JSON,
/// `{"<username>":{"mask":m,"hashes":["<16 hex>",…]},…}`, as a host answers SAVED (record/replay §10.8), in the
/// JSON's order: a uvarint count, then per character its name (a uvarint length and UTF-8), its category mask as a
/// uvarint and one big-endian u64 per category in the mask. A failure is the Java contract's exception's message.
pub fn encode_saved(json: &str) -> Result<Vec<u8>, String> {
    let mut c = Cursor { s: json, units: json.encode_utf16().collect(), i: 0 };
    let mut body = Vec::new();
    let mut count: u64 = 0;
    c.expect('{')?;
    if !c.eat('}') {
        loop {
            let name = c.string()?;
            c.expect(':')?;
            c.expect('{')?;
            c.key("mask")?;
            let digits = c.digits()?;
            let mask = fastrsc_java::number::parse_int(&digits, 10)
                .map_err(|_| fastrsc_java::number::parse_message(&digits, 10))?;
            c.expect(',')?;
            c.key("hashes")?;
            c.expect('[')?;
            uvarint(&mut body, name.len() as u64);
            body.extend_from_slice(name.as_bytes());
            uvarint(&mut body, mask as i64 as u64);
            let mut hashes = 0u32;
            if !c.eat(']') {
                loop {
                    body.extend_from_slice(&parse_unsigned_hex(&c.string()?)?.to_be_bytes());
                    hashes += 1;
                    if !c.eat(',') {
                        break;
                    }
                }
                c.expect(']')?;
            }
            if hashes != mask.count_ones() {
                return Err(format!("saved character {name}: mask {mask} with {hashes} hashes"));
            }
            c.expect('}')?;
            count += 1;
            if !c.eat(',') {
                break;
            }
        }
        c.expect('}')?;
    }
    c.end()?;
    let mut out = Vec::with_capacity(body.len() + 5);
    uvarint(&mut out, count);
    out.extend_from_slice(&body);
    Ok(out)
}

fn uvarint(out: &mut Vec<u8>, mut v: u64) {
    while v & !0x7F != 0 {
        out.push((v & 0x7F) as u8 | 0x80);
        v >>= 7;
    }
    out.push(v as u8);
}

/// `Long.parseUnsignedLong(s, 16)`: one optional `+`, then digits as `Character.digit` reads them, read in order;
/// a failure is its `NumberFormatException`'s message.
fn parse_unsigned_hex(s: &str) -> Result<u64, String> {
    if s.starts_with('-') {
        return Err(format!("Illegal leading minus sign on unsigned string {s}."));
    }
    let digits = s.strip_prefix('+').unwrap_or(s);
    if digits.is_empty() {
        return Err(fastrsc_java::number::parse_message(s, 16));
    }
    let mut value: u64 = 0;
    for unit in digits.encode_utf16() {
        let d = fastrsc_java::character::digit(u32::from(unit), 16);
        if d < 0 {
            return Err(fastrsc_java::number::parse_message(s, 16));
        }
        value = value
            .checked_mul(16)
            .and_then(|v| v.checked_add(d as u64))
            .ok_or_else(|| format!("String value {s} exceeds range of unsigned long."))?;
    }
    Ok(value)
}

/// A reader of the JSON `GameServer.saved` writes: no whitespace, no escapes. Its positions count UTF-16 units, as
/// the Java reader's do.
struct Cursor<'a> {
    s: &'a str,
    units: Vec<u16>,
    i: usize,
}

impl Cursor<'_> {
    fn eat(&mut self, ch: char) -> bool {
        if self.units.get(self.i).is_some_and(|&u| u32::from(u) == ch as u32) {
            self.i += 1;
            return true;
        }
        false
    }

    fn expect(&mut self, ch: char) -> Result<(), String> {
        if self.eat(ch) { Ok(()) } else { Err(format!("saved(): expected '{ch}' at {} of {}", self.i, self.s)) }
    }

    fn string(&mut self) -> Result<String, String> {
        self.expect('"')?;
        let end = self.units[self.i..].iter().position(|&u| u == u16::from(b'"')).map(|n| self.i + n);
        let out = end.map(|end| &self.units[self.i..end]);
        match out {
            Some(out) if !out.contains(&u16::from(b'\\')) => {
                // Cut at a quote, so no surrogate pair is split.
                let text = String::from_utf16(out).expect("whole UTF-16 between two quotes");
                self.i = end.unwrap_or(self.i) + 1;
                Ok(text)
            }
            _ => Err(format!("saved(): an unterminated or escaped string at {} of {}", self.i, self.s)),
        }
    }

    fn digits(&mut self) -> Result<String, String> {
        let start = self.i;
        while self.units.get(self.i).is_some_and(|&u| fastrsc_java::character::is_digit(u32::from(u))) {
            self.i += 1;
        }
        if self.i == start {
            return Err(format!("saved(): expected a number at {start} of {}", self.s));
        }
        Ok(String::from_utf16(&self.units[start..self.i]).expect("digits are whole UTF-16"))
    }

    fn key(&mut self, name: &str) -> Result<(), String> {
        if self.string()? != name {
            return Err(format!("saved(): expected \"{name}\" before {} of {}", self.i, self.s));
        }
        self.expect(':')
    }

    fn end(&self) -> Result<(), String> {
        if self.i != self.units.len() {
            return Err(format!("saved(): trailing text at {} of {}", self.i, self.s));
        }
        Ok(())
    }
}
