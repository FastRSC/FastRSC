//! One world's game thread and what its host asks of it: it boots the world, takes what the network read and what
//! the host asks in arrival order, and runs the pass between ticks whenever its inbox is empty. A lockstep world
//! ticks when its host asks; a live one on its driver's thread, a tick's length apart.

use super::audit_writer::AuditWriter;
use super::bot_links::{BotLinks, WorldHooks};
use super::carrier_watch::Unwatch;
use super::crash_reports::{CrashReports, Kept, Thrown};
use super::host_settings::HostSettings;
use super::inbox::Inbox;
use super::server_log::ServerLog;
use crate::GameServer;
use crate::audit::audit_log::AuditLog;
use crate::countdown::{self, Countdown, Work};
use crate::feed::feed_settings::FeedSettings;
use crate::feed::world_feed::{Identity, WorldFeed};
use crate::game_server::Host;
use crate::login::pre_login::SessionIdTimers;
use crate::model::game_world::TlsReload;
use crate::net::disk_lists::DiskLists;
use crate::net::engine_links::EngineLinks;
use crate::net::engine_world::{self, EngineWorld};
use crate::net::hosted_seat::HostedSeat;
use crate::net::{Connection, Frame, NetEvent, Wakes};
use crate::ops::ops_event::{EventSink, OpsEvent};
use crate::ops::world_metrics::{Saved, WorldMetrics};
use crate::tick::{LiveTicks, TickEvent, TickSink, TickTimes, Ticks, WallClock};
use fastrsc_bot_transport::BotSettings;
use fastrsc_net::event::{Connection as NetConnection, NetEvent as NetEventIn, Sink, Transport};
use fastrsc_net::gate::PreLoginGate;
use fastrsc_net::socket::{SocketTransport, WebSocketWire};
use fastrsc_net::tls::Tls;
use fastrsc_net::ws::handshake::Options;
use fastrsc_prelogin::families::OpcodeCheck;
use fastrsc_prelogin::frame_reader::{Client, Framing};
use fastrsc_prelogin::isaac::Isaac;
use fastrsc_world::config::ServerConfig;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// `EX_SOFTWARE`: the exit status of a world that failed fast, for its supervisor to start the realm again, a
/// deliberate deviation (design §2, D-fail-fast).
pub const FATAL_STATUS: i32 = 70;
/// `EX_TEMPFAIL`: the exit status of a process whose world was fenced.
pub const FENCED_STATUS: i32 = 75;
/// How long after a panic in a player's turn that one of the process's worlds played on past another stops its
/// world, as every other panic does.
pub const CAUGHT_WITHIN: Duration = Duration::from_secs(10 * 60);

/// How long a call from another thread waits for the game thread.
pub const CALL: Duration = Duration::from_secs(60);
/// How long a world's stop waits for its game thread to end, and for its live tick thread (GameServer.java:4192).
pub const THREAD_WAIT: Duration = Duration::from_secs(10);

pub(super) type Call = Box<dyn FnOnce(&mut GameServer, &Option<String>) + Send>;

pub(super) enum Item {
    Net(NetEventIn),
    /// Work done off the game thread, applied between ticks.
    Completion(Work),
    Call(Call),
    /// The bot transport's work on the game thread (`Hooks.onGameThread`), which reaches the server through
    /// [`on_game_thread`] alone.
    Hook(Box<dyn FnOnce() + Send>),
    Stop,
}

/// What the game thread holds while it runs: the server, and the transport's connections by ordinal, for the bot
/// transport's hooks that run on it and look a session up or queue a read (`Hooks.online`, `Hooks.queue`) with no
/// server handed to them. The server is borrowed for each item but a [`Item::Hook`], whose work borrows it in turn.
#[derive(Default)]
struct GameThread {
    server: Option<GameServer>,
    connections: HashMap<u32, Arc<dyn NetConnection>>,
    /// What a hook's work threw.
    fault: Option<String>,
}

thread_local! {
    static GAME: std::cell::RefCell<GameThread> = std::cell::RefCell::default();
}

/// `work` with the server and the connections, on the game thread between its items; none on any other thread, or
/// while an item that is not a hook holds the server.
pub(super) fn on_game_thread<V>(
    work: impl FnOnce(&mut GameServer, &HashMap<u32, Arc<dyn NetConnection>>) -> Result<V, String>,
) -> Option<V> {
    GAME.with(|g| {
        let Ok(mut g) = g.try_borrow_mut() else {
            panic!("a bot transport hook reached the game thread's server while an item held it")
        };
        let g = &mut *g;
        let server = g.server.as_mut()?;
        match work(server, &g.connections) {
            Ok(v) => Some(v),
            Err(e) => {
                g.fault.get_or_insert(e);
                None
            }
        }
    })
}

/// The game thread's server for `work`, held across it.
fn with_server<V>(work: impl FnOnce(&mut GameServer) -> V) -> V {
    GAME.with(|g| work(g.borrow_mut().server.as_mut().expect("the game thread's server")))
}

struct SystemClock;

impl WallClock for SystemClock {
    fn millis(&self) -> i64 {
        SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
    }
}

/// The transport's connection, as the engine uses it, with the hosted seat it is where it is one.
struct Adapter(Arc<dyn NetConnection>, Option<Arc<HostedSeat>>);

impl Adapter {
    fn of(c: Arc<dyn NetConnection>) -> Adapter {
        let seat = c.opened().and_then(|o| o.downcast::<HostedSeat>().ok());
        Adapter(c, seat)
    }
}

impl Connection for Adapter {
    fn ordinal(&self) -> u32 {
        self.0.ordinal()
    }
    fn describe(&self) -> String {
        self.0.describe()
    }
    fn host_address(&self) -> String {
        self.0.host_address()
    }
    fn write(&self, bytes: Vec<u8>) {
        self.0.write(bytes);
    }
    fn write_lent(&self, buf: Vec<u8>, length: usize, sent: Box<dyn FnOnce(Vec<u8>) + Send>) {
        self.0.write_lent(buf, length, sent);
    }
    fn close(&self) {
        self.0.close();
    }
    fn client(&self) -> Client {
        self.0.client()
    }
    fn bot_channel(&self) -> bool {
        self.0.bot_channel()
    }

    fn browser_channel(&self) -> bool {
        self.0.browser_channel()
    }

    fn map_channel(&self) -> bool {
        self.0.map_channel()
    }
    fn close_after_writes(&self) {
        self.0.close_after_writes();
    }
    fn joined(&self, joined: bool) {
        self.0.joined(joined);
    }
    fn named(&self, player: &str) {
        self.0.named(player);
    }
    fn authentic(&self, isaac: Isaac, check: Option<OpcodeCheck>) {
        self.0.authentic(isaac, check);
    }
    fn plain(&self, framing: Framing) {
        self.0.plain(framing);
    }
    fn bytes_written(&self) -> u64 {
        self.0.bytes_written()
    }
    fn closing(&self) -> bool {
        self.0.closing()
    }
    fn client_port(&self) -> u16 {
        self.0.client_port()
    }
    fn web_socket(&self) -> bool {
        self.0.web_socket()
    }
    fn handshake(&self) -> Option<crate::net::Handshake> {
        self.0.handshake().map(|h| crate::net::Handshake {
            tls: h.tls,
            user_agent: h.user_agent.clone(),
            origin: h.origin.clone(),
            forwarded_for: h.forwarded_for.clone(),
        })
    }
    fn hosted(&self) -> bool {
        self.1.is_some() || self.0.hosted()
    }
    fn trusted(&self) -> bool {
        self.1.is_some()
    }
    fn views_checked(&self) -> bool {
        self.1.as_ref().is_some_and(|s| s.views_checked())
    }
    fn interests(&self) -> i32 {
        self.1.as_ref().map_or_else(|| if self.0.hosted() { self.0.interests() } else { 0 }, |s| s.interests())
    }
    fn closing_for(&self, code: i32) {
        match &self.1 {
            Some(s) => s.closing_for(code),
            None => self.0.closing_for(code),
        }
    }
    fn closes_with(&self, code: Arc<std::sync::atomic::AtomicI32>) {
        match &self.1 {
            Some(s) => s.closes_with(code),
            None => self.0.closes_with(code),
        }
    }
    fn hosted_memory(&self) -> Option<Arc<dyn crate::persist::hosted_memory::Source>> {
        self.1.clone().map(|s| s as Arc<dyn crate::persist::hosted_memory::Source>)
    }
}

struct ShardWakes;

impl Wakes for ShardWakes {
    fn hold(&self) {
        fastrsc_net::shard::hold_wakes();
    }
    fn wake_held(&self) {
        fastrsc_net::shard::wake_held();
    }
}

/// Each tick's timings into the flight recorder ([`fastrsc_frec::schema::TICK`]), the game thread registered with it
/// under the world's name. Beside the phases: the tick's start (epoch milliseconds), its whole length, and the game
/// thread's time on a CPU and waiting on a run queue in it (`/proc/thread-self/schedstat`), all in nanoseconds, and the
/// bytes it allocated where the process's allocator counts them (-1 where not); then the tick's packets summed
/// ([`fastrsc_frec::schema::TICK_PACKETS`]).
struct RecordedTicks {
    world: i64,
    from: Instant,
    start_ms: i64,
    start: i64,
    sched: [i64; 2],
    allocated: Option<u64>,
}

impl RecordedTicks {
    /// On the game thread.
    fn new(world: i32, name: &str) -> RecordedTicks {
        fastrsc_frec::thread(name, "world");
        RecordedTicks {
            world: i64::from(world),
            from: Instant::now(),
            start_ms: 0,
            start: 0,
            sched: [0; 2],
            allocated: None,
        }
    }

    /// The calling thread's nanoseconds on a CPU and on a run queue; zeros where the kernel keeps no schedstat.
    fn sched() -> [i64; 2] {
        let text = std::fs::read_to_string("/proc/thread-self/schedstat").unwrap_or_default();
        let mut f = text.split_ascii_whitespace().map(|v| v.parse::<i64>().unwrap_or(0));
        [f.next().unwrap_or(0), f.next().unwrap_or(0)]
    }
}

impl TickSink for RecordedTicks {
    fn nanos(&self) -> i64 {
        self.from.elapsed().as_nanos() as i64
    }

    fn begin(&mut self) {
        self.start_ms = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64);
        self.sched = RecordedTicks::sched();
        self.allocated = super::allocations::thread_allocated();
        self.start = self.nanos();
    }

    fn tick(&mut self, e: &TickEvent) {
        let nanos = self.nanos() - self.start;
        let sched = RecordedTicks::sched();
        let allocated = match (self.allocated, super::allocations::thread_allocated()) {
            (Some(a), Some(b)) => b.wrapping_sub(a) as i64,
            _ => -1,
        };
        fastrsc_frec::event(
            fastrsc_frec::schema::TICK,
            &[
                self.world,
                e.tick,
                self.start_ms,
                nanos,
                sched[0] - self.sched[0],
                sched[1] - self.sched[1],
                allocated,
                i64::from(e.players),
                i64::from(e.npcs),
                e.between,
                e.events,
                e.npc_ai,
                e.player_ticks,
                e.global,
                e.logouts,
                e.updates,
                e.cleanup,
                e.flushed,
                i64::from(e.scenery_settled),
                i64::from(e.scenery_cell),
                i64::from(e.scenery_regions),
                i64::from(e.scenery_objects),
            ],
        );
        let [count, sum, max] = crate::recorded::take_packets();
        if count > 0 {
            fastrsc_frec::event(fastrsc_frec::schema::TICK_PACKETS, &[self.world, count, sum, max]);
        }
    }
}

/// How long a live world's game thread may go without finishing a tick before the stall watch reports it.
pub const STALL: Duration = Duration::from_secs(10);

/// A live world's game thread stalled ([`fastrsc_frec::watch`]): every thread's stack and the recorder's last minute
/// in a report of the world's own (`<time>-<server name>-stalled`), and an alert naming it, once a stall.
struct Stalled {
    log: Arc<ServerLog>,
    reports: Option<Arc<CrashReports>>,
}

impl fastrsc_frec::watch::Watched for Stalled {
    fn stalled(&self, tid: i32, seconds: i64) {
        let why = format!("the game thread (tid {tid}) has not finished a tick for {seconds} s");
        let stacks = fastrsc_frec::stacks::capture(Duration::from_secs(2));
        let dump = fastrsc_frec::enabled().then(|| fastrsc_frec::dump_named("stall"));
        let recorded = match &dump {
            Some(Ok(d)) => format!("; the recorder's last minute in {}", d.path.display()),
            Some(Err(e)) => format!("; the recorder's dump failed: {e}"),
            None => String::new(),
        };
        let written = self.reports.as_ref().and_then(|r| {
            r.write_now(
                "stalled",
                &why,
                vec![(
                    STACKS,
                    Box::new(|| {
                        let mut symbols = fastrsc_frec::symbols::Symbolizer::of_process();
                        fastrsc_frec::stacks::print(&stacks, &mut symbols)
                    }),
                )],
            )
        });
        self.log.line(&match written {
            Some(at) => format!("ALERT {why}; every thread's stack in {}{recorded}", at.join(STACKS).display()),
            None => format!("ALERT {why}; no report written{recorded}"),
        });
    }

    fn resumed(&self, seconds: i64) {
        self.log.line(&format!("the game thread finished a tick again after {seconds} s"));
    }
}

/// A stall report's file of every thread's stack.
pub const STACKS: &str = "stacks.txt";

type Gates = Arc<Mutex<HashMap<u32, Arc<PreLoginGate>>>>;

/// Off lockstep each connection's gate sends its session id on a timer of its own, once the world has drawn it.
struct GateTimers(Gates);

impl SessionIdTimers for GateTimers {
    fn drawn(&mut self, ordinal: u32, id: i32) {
        let gate = self.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get(&ordinal).cloned();
        if let Some(gate) = gate {
            gate.id(id);
        }
    }
}

/// What the transport reads, on its IO threads: to the inbox, but a frame with no player that changes nothing. Off
/// lockstep a connection's session id is sent by a timer of its own from its accept, as upstream's thread sends it
/// (RSCConnectionHandler.java:37-46, RSCSessionIdSender.java:26-44), and whether it is sent, and how, follows the
/// frames read before it; the reference's lockstep sends it at a tick start.
fn sink(inbox: Arc<Inbox<Item>>, gates: Gates, lockstep: bool, timer_ms: i32, quiet_reads: Arc<AtomicBool>) -> Sink {
    Arc::new(move |e: NetEventIn| {
        let locked = || gates.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        match &e {
            NetEventIn::Accepted(c) if !lockstep && timer_ms > 0 && !c.bot_channel() => {
                let decided_for = c.clone();
                let decided_to = inbox.clone();
                let gate = PreLoginGate::sending_session_id(
                    c.clone(),
                    c.accepted(),
                    Duration::from_millis(timer_ms as u64),
                    Box::new(move |_id| {
                        decided_to.add(Item::Net(NetEventIn::SessionIdDecided(decided_for.clone())));
                    }),
                );
                locked().insert(c.ordinal(), gate);
            }
            NetEventIn::Read(c, frame) if !frame.joined => {
                let gate = locked().entry(c.ordinal()).or_insert_with(|| Arc::new(PreLoginGate::silent())).clone();
                // Under the gate's lock, so its timer's decision lands in the inbox in order with the frames read
                // around it.
                gate.pass(&frame.clone(), || inbox.add(Item::Net(e)));
                return;
            }
            NetEventIn::Closed(c) => {
                if let Some(gate) = locked().remove(&c.ordinal()) {
                    gate.cancel();
                }
            }
            _ => {}
        }
        // A read for a player only queues its packet for the player's tick, so it is handled at the next item the
        // game thread is woken for, which it comes before: the tick it lands on is the same.
        if quiet_reads.load(Ordering::SeqCst) && matches!(&e, NetEventIn::Read(_, f) if f.joined) {
            inbox.add_quietly(Item::Net(e));
        } else {
            inbox.add(Item::Net(e));
        }
    })
}

pub(super) fn to_engine(e: NetEventIn) -> NetEvent {
    match e {
        NetEventIn::Accepted(c) => NetEvent::Accepted(Box::new(Adapter::of(c))),
        NetEventIn::Read(c, f) => {
            let mut frame = Frame::read(f.opcode, f.payload, f.length, f.joined);
            frame.hosted = f.hosted;
            frame.relabel = f.relabel;
            frame.map = f.map;
            NetEvent::Read(c.ordinal(), frame)
        }
        NetEventIn::SessionIdDecided(c) => NetEvent::SessionIdDecided(c.ordinal()),
        NetEventIn::Closed(c) => NetEvent::Closed(c.ordinal()),
    }
}

/// The hosted engine's links, the world on them, and whether the links are the world's own (`ownEngineLinks`), which
/// its stop closes; a realm's shared ones are their host's to close.
type Engine = (Arc<EngineLinks>, Arc<EngineWorld>, bool);

/// `WorldHost.engineHub`: what the host does with the world's engine links once they are made or got, before the
/// world attaches (GameServer.java:592), given the world's log.
pub type EngineHub = Arc<dyn Fn(&Arc<EngineLinks>, Arc<dyn Fn(&str) + Send + Sync>) + Send + Sync>;

/// `WorldHost.hostedOwners`: what watches the realm's hosted bots for their owners' pages on the process's map links
/// (docs/hosted-engine.md §13), made once a realm, given the world's log; none for a host that keeps none.
/// A deliberate deviation (design §2, D-hosted-engine).
pub type HostedOwners =
    Arc<dyn Fn(Arc<dyn Fn(&str) + Send + Sync>) -> Option<Arc<dyn crate::net::map_links::Owners>> + Send + Sync>;

/// The custom client version a hosted seat logs in as on a world whose `client_version` is an authentic client's: a
/// hosted bot speaks the custom client's protocol on every realm (D-hosted-engine).
const HOSTED_CLIENT_VERSION: i32 = 10009;

/// The custom client's version a hosted seat logs in at: the world's own `version`, where that is a custom client's.
fn hosted_client_version(version: i32) -> i32 {
    if crate::protocol::client_profile::Family::of(version) == Some(crate::protocol::client_profile::Family::Custom) {
        version
    } else {
        HOSTED_CLIENT_VERSION
    }
}

/// What the hosted engine's links ask of a world off the game thread (`EngineWorld.Hooks`, GameServer's).
struct EngineHooks {
    inbox: Arc<Inbox<Item>>,
    client_version: i32,
    limits: Vec<u8>,
    log: Arc<ServerLog>,
    image: Arc<fastrsc_world::WorldImage>,
    idle_ms: i64,
}

impl engine_world::Hooks for EngineHooks {
    fn client_version(&self) -> i32 {
        self.client_version
    }

    fn idle_ms(&self) -> i64 {
        self.idle_ms
    }

    fn limits(&self) -> Vec<u8> {
        self.limits.clone()
    }

    fn reattach(&self, seat: u32, done: Box<dyn FnOnce(bool) + Send>) {
        let log = self.log.clone();
        self.inbox.add(Item::Call(Box::new(move |server, failed| {
            if failed.is_some() {
                done(false);
                return;
            }
            let ok = match server.reattach(seat) {
                Ok(ok) => ok,
                Err(e) => {
                    let c = server
                        .pre_login
                        .session(seat)
                        .map_or_else(|| format!("hosted seat {seat}"), |s| s.connection.describe());
                    log.line(&format!("the reattach of {c} failed: {e}"));
                    false
                }
            };
            done(ok);
        })));
    }

    fn def_name(&self, kind: i32, id: i32) -> Option<String> {
        let d = &self.image.definitions;
        let at = usize::try_from(id).ok();
        match kind {
            0 => d.item(id).and_then(|x| x.name.clone()),
            1 => d.npc(id).and_then(|x| x.name.clone()),
            2 => d.scenery(id).and_then(|x| x.name.clone()),
            3 => d.boundary(id).and_then(|x| x.name.clone()),
            4 => at.and_then(|i| d.prayers.get(i)).and_then(|x| x.name.clone()),
            5 => at.and_then(|i| d.spells.get(i)).and_then(|x| x.name.clone()),
            _ => None,
        }
    }

    fn log(&self, line: &str) {
        self.log.line(line);
    }
}

/// The world on the hosted engine's links (docs/hosted-engine.md, GameServer.java:586-593): its own, or its realm's
/// that `engines` holds, the first world of the realm asking making them; the host's `engine_hub` given them; the
/// world attached, its seats' events to the world's inbox as the transport's are, their ordinals the transport's;
/// and the links listening at `hosted_engine_socket` when the host names one. A world with links of its own, no hub
/// and no socket has none: nothing could reach them. A deliberate deviation (design §2, D-hosted-engine).
fn engine_links(
    inbox: &Arc<Inbox<Item>>,
    transport: &Arc<SocketTransport>,
    events: Sink,
    b: &Booted,
    boot: &Boot,
) -> Result<Option<Engine>, String> {
    let log = &boot.log;
    if b.host.hosted_engine_socket.is_none() && boot.engines.is_none() && boot.engine_hub.is_none() {
        return Ok(None);
    }
    let to = log.clone();
    let line: Arc<dyn Fn(&str) + Send + Sync> = Arc::new(move |line: &str| to.line(line));
    let (links, own) = match &boot.engines {
        None => (EngineLinks::new(line.clone()), true),
        Some((shared, realm)) => (shared.get(realm, || EngineLinks::new(line.clone())), false),
    };
    if let Some(hub) = &boot.engine_hub {
        hub(&links, line.clone());
    }
    let client_version = hosted_client_version(b.config.game.client_version);
    let hooks = EngineHooks {
        inbox: inbox.clone(),
        client_version,
        limits: b.limits.clone(),
        log: log.clone(),
        image: b.image.clone(),
        idle_ms: i64::from(b.config.game.idle_timer),
    };
    let ordinals = transport.clone();
    let world = links.attach(
        b.config.game.world_number,
        b.config.game.game_tick,
        events,
        Box::new(move || ordinals.take_ordinal()),
        Box::new(hooks),
    )?;
    let engine = world.clone();
    inbox.add(Item::Call(Box::new(move |server, _| {
        server.engine = Some(engine as Arc<dyn crate::net::hosted_engine::HostedEngine>);
    })));
    let Some(path) = &b.host.hosted_engine_socket else { return Ok(Some((links, world, own))) };
    let to = log.clone();
    let listened = links.listen(path, || {
        crate::net::engine_socket::EngineSocket::listen(
            &links,
            Path::new(path),
            Arc::new(move |line: &str| to.line(line)),
        )
        .map_err(|e| format!("the hosted engine's socket at {path}: {e}"))
    })?;
    if listened {
        log.line(&format!("the hosted engine's links are taken at {path}"));
    } else {
        log.line(&format!(
            "WARNING the JVM's hosted engine links are taken elsewhere: this world's hosted_engine_socket {path} is not opened"
        ));
    }
    Ok(Some((links, world, own)))
}

fn secret() -> Result<[u8; 16], String> {
    use std::io::Read;
    let mut key = [0u8; 16];
    std::fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut key))
        .map_err(|e| format!("the host's entropy: {e}"))?;
    Ok(key)
}

/// A live world's key, as it boots: a line `<epoch ms> <server name> key=<32 hex digits>` appended to `<server
/// name>.keys` beside its log, so that the draws of an incident can be worked out again from it and the inbound log.
fn keep_key(log: &ServerLog, server_name: &str, key: &[u8; 16]) -> Result<(), String> {
    let path = log.path().with_file_name(format!("{server_name}.keys"));
    let hex: String = key.iter().map(|b| format!("{b:02x}")).collect();
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64);
    let line = format!("{now} {server_name} key={hex}\n");
    std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .and_then(|mut f| std::io::Write::write_all(&mut f, line.as_bytes()))
        .map_err(|e| format!("the world's key in {}: {e}", path.display()))
}

/// `%.1f` of a `java.util.Formatter`: one decimal, a tie rounded away from zero.
fn one_decimal(x: f64) -> String {
    let tenths = x * 10.0;
    if (tenths.fract().abs() - 0.5).abs() == 0.0 {
        return format!("{:.1}", (tenths + 0.5f64.copysign(tenths)).trunc() / 10.0);
    }
    format!("{x:.1}")
}

/// A minute of live ticks, for the summary line.
#[derive(Default)]
struct Minute {
    ticks: i64,
    nanos: i64,
    max: i64,
    /// The counts at the last line: logins, saves, failed saves, not built, exceptions, late, skipped.
    from: [i64; 7],
}

/// What a world boots from, and what it runs on.
pub struct Boot {
    pub data_root: PathBuf,
    pub conf: String,
    pub overrides: BTreeMap<String, String>,
    /// The world's log file.
    pub log: Arc<ServerLog>,
    /// Every world's countdown in this process.
    pub process: Arc<countdown::Process>,
    /// Where a world that failed fast exits: the process's exit for a world of its own, none for an embedded one.
    pub exit: Option<Arc<dyn Fn(i32) + Send + Sync>>,
    /// The IANA zone the server's calendar reads in, a replay's; none for the host's own.
    pub zone: Option<String>,
    /// What installs the world's content, on the game thread once the world has booted: the content module's
    /// entry, which the Java engine finds at boot (`ContentModule.triggers`). None leaves the world without.
    pub content: Option<ContentInstaller>,
    /// `WorldHost.engineLinks` and `WorldHost.realm`: the engine links the realm's worlds in this process share,
    /// got by the realm; none for links of the world's own.
    pub engines: Option<(Arc<crate::net::engine_links::Shared>, String)>,
    /// `WorldHost.engineHub`; none for none.
    pub engine_hub: Option<EngineHub>,
    /// `WorldHost.hostedOwners`; none for none.
    pub hosted_owners: Option<HostedOwners>,
    /// `WorldHost.botTransports` and `WorldHost.linkEndpoint`: the bot transports of a process of many worlds, and
    /// where the world's endpoint is published; none for a transport of the world's own.
    pub bot_host: Option<super::bot_links::BotHost>,
}

/// Installs a booted world's content.
pub type ContentInstaller = Arc<dyn Fn(&mut GameServer) -> Result<(), crate::fault::Fault> + Send + Sync>;

/// What every thread of the host shares of the world.
struct Core {
    inbox: Arc<Inbox<Item>>,
    log: Arc<ServerLog>,
    countdown: Countdown,
    config: Arc<ServerConfig>,
    /// The world stops: its game thread takes nothing more.
    stopping: AtomicBool,
    /// The stop saved everyone: the audit log ends with its line of a clean stop.
    saved: AtomicBool,
    /// The game thread has ended.
    ended: AtomicBool,
    /// The world failed fast: its stop counts nothing down.
    failed: AtomicBool,
    tick_times: TickTimes,
    metrics: Arc<WorldMetrics>,
    /// The world's operator events' sink, which the live driver's late ticks go to and the stop closes.
    ops_events: Arc<dyn EventSink>,
    minute: Mutex<Minute>,
    /// The world's crash reports; none under the test capability, whose failures stop the tick instead.
    reports: Option<Arc<CrashReports>>,
    /// The game thread's beat on the stall watch, from its first live tick until the world stops.
    beat: Mutex<Option<Arc<fastrsc_frec::watch::Beat>>>,
}

impl Core {
    /// Runs `work` on the game thread, in order with what the network read, and waits for it. A world that has
    /// failed answers with its failure.
    fn call<V: Send + 'static>(
        &self,
        work: impl FnOnce(&mut GameServer) -> Result<V, String> + Send + 'static,
        timeout: Duration,
    ) -> Result<Option<V>, String> {
        let ended = || "the game thread has ended".to_string();
        if self.ended.load(Ordering::SeqCst) {
            return Err(ended());
        }
        let (answer, answered) = channel();
        let work: Call = Box::new(move |server, failed| {
            let _ = answer.send(match failed {
                Some(why) => Err(why.clone()),
                None => work(server),
            });
        });
        self.inbox.add(Item::Call(work));
        let deadline = Instant::now() + timeout;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            match answered.recv_timeout(left.min(Duration::from_millis(100))) {
                Ok(done) => return done.map(Some),
                Err(RecvTimeoutError::Disconnected) => return Err(ended()),
                Err(RecvTimeoutError::Timeout) if self.ended.load(Ordering::SeqCst) => {
                    return answered.try_recv().map_err(|_| ended())?.map(Some);
                }
                Err(RecvTimeoutError::Timeout) if left.is_zero() => return Ok(None),
                Err(RecvTimeoutError::Timeout) => {}
            }
        }
    }

    /// [`Core::call`] within [`CALL`], a call that does not end in time a failure.
    fn ask<V: Send + 'static>(
        &self,
        work: impl FnOnce(&mut GameServer) -> Result<V, String> + Send + 'static,
    ) -> Result<V, String> {
        self.call(work, CALL)?.ok_or_else(|| "java.util.concurrent.TimeoutException".to_string())
    }

    /// `GameServer.crashReport` (GameServer.java:3726-3735): a report of `why`, every player's state in it, where
    /// the world keeps reports.
    fn crash_report(&self, server: &GameServer, kind: &str, why: &str, thrown: Option<&Thrown>) {
        self.crash_report_of(server, kind, why, thrown, None);
    }

    /// [`Core::crash_report`] of `involved`'s state and packets, every player's for none.
    fn crash_report_of(
        &self,
        server: &GameServer,
        kind: &str,
        why: &str,
        thrown: Option<&Thrown>,
        involved: Option<&[crate::model::PlayerId]>,
    ) {
        if let Some(reports) = &self.reports {
            super::crash_reports::report(reports, server, kind, why, thrown, involved);
        }
    }

    /// A live tick on the game thread (GameServer.java:3605-3632): its time kept, `late` the nanoseconds it started
    /// after it was due, and once a minute of ticks one line of what the minute held, for an operator grepping the
    /// log. The world feed's recorder of the tick, still the world's after it, is handed the tick's time and the bytes
    /// it allocated, -1 where the process's allocator does not count them.
    fn live_tick(&self, server: &mut GameServer, late: i64) {
        let feed = server.world.feed.as_deref().map(std::ptr::from_ref);
        let before = server.world.tick();
        let allocated = super::allocations::thread_allocated();
        let start = Instant::now();
        let thrown = server.live_tick_reporting(&mut |server, t| {
            self.crash_report(server, "tick-exception", "an exception in the server tick", Some(&Thrown::fault(t)));
        });
        if thrown.is_some() {
            self.metrics.engine_exception();
        }
        let nanos = start.elapsed().as_nanos() as i64;
        server.world.last_tick_nanos = nanos;
        self.tick_times.add(nanos);
        let players = server.world.roster.players().len() as i32;
        if let Some(f) = server.world.feed.as_deref_mut()
            && feed == Some(std::ptr::from_ref(f))
        {
            let allocated = match (allocated, super::allocations::thread_allocated()) {
                (Some(a), Some(b)) => b.wrapping_sub(a) as i64,
                _ => -1,
            };
            f.timed(before, nanos, late, allocated, players);
        }
        self.metrics.tick(nanos, players);
        self.summary(players, nanos);
        self.beat();
    }

    /// The game thread's beat on the stall watch, the first one its watch's start.
    fn beat(&self) {
        let mut beat = self.beat.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(b) = beat.as_ref() {
            b.beat();
            return;
        }
        let stalled = Stalled { log: self.log.clone(), reports: self.reports.clone() };
        *beat = Some(fastrsc_frec::watch::watch(STALL, Box::new(stalled)));
    }

    /// `GameServer.summary` (GameServer.java:3644-3664).
    fn summary(&self, players: i32, nanos: i64) {
        let mut m = self.minute.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        m.ticks += 1;
        m.nanos += nanos;
        m.max = m.max.max(nanos);
        if m.ticks < i64::from(60_000 / self.config.game.game_tick) {
            return;
        }
        let metrics = &self.metrics;
        let now = [
            metrics.logins_accepted(),
            metrics.saved_count(Saved::Written),
            metrics.saved_count(Saved::Unreachable) + metrics.saved_count(Saved::Failed),
            metrics.not_built_count(),
            metrics.plugin_exceptions() + metrics.engine_exceptions(),
            metrics.late_count(),
            metrics.skipped_count(),
        ];
        self.log.line(&format!(
            "summary players={players} ticks={} mean_ms={} max_ms={} late={} skipped={} logins={} saves={} \
             save_failures={} not_built={} exceptions={}",
            m.ticks,
            one_decimal(m.nanos as f64 / 1e6 / m.ticks as f64),
            one_decimal(m.max as f64 / 1e6),
            now[5] - m.from[5],
            now[6] - m.from[6],
            now[0] - m.from[0],
            now[1] - m.from[1],
            now[2] - m.from[2],
            now[3] - m.from[3],
            now[4] - m.from[4]
        ));
        *m = Minute { from: now, ..Minute::default() };
    }
}

/// The instant every world's live tick clock counts from: one for the process, as `System.nanoTime`'s origin is one
/// for a JVM, so that the slots worlds tick in ([`WorldThread::start_live_ticks`]) are slots of one clock, whenever
/// each world started.
pub fn live_clock_origin() -> Instant {
    *PROCESS_ORIGIN.get_or_init(Instant::now)
}

/// The process's clock origin: [`nano_time`]'s and the live ticks'.
static PROCESS_ORIGIN: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();

/// What the live driver runs: each on the game thread, between what the network read; the instant its clock counts
/// from.
struct Driven(Arc<Core>, Instant);

impl Driven {
    fn on_game_thread(&self, work: impl FnOnce(&Core, &mut GameServer) + Send + 'static) {
        let core = self.0.clone();
        let asked = self.0.ask(move |server| {
            work(&core, server);
            Ok(())
        });
        if let Err(e) = asked
            && !self.0.stopping.load(Ordering::SeqCst)
        {
            self.0.log.line(&format!("live tick: {e}"));
        }
    }
}

impl Ticks for Driven {
    fn tick(&mut self, due_nanos: i64) {
        let from = self.1;
        self.on_game_thread(move |core, server| core.live_tick(server, from.elapsed().as_nanos() as i64 - due_nanos));
    }

    fn skip(&mut self, ticks: i64) {
        self.0.metrics.skipped(ticks);
        self.on_game_thread(move |_, server| server.world.skip_ticks(ticks));
    }

    fn current_tick(&mut self) -> i64 {
        self.0.ask(|server| Ok(server.world.tick())).unwrap_or(0)
    }

    fn late(&mut self, _tick: i64, _slip_nanos: i64, _duration_nanos: i64) {
        self.0.metrics.late();
    }
}

struct Live {
    stopper: Arc<AtomicBool>,
    thread: JoinHandle<()>,
}

/// What the game thread hands back of its boot.
struct Booted {
    config: Arc<ServerConfig>,
    /// The custom client's limits a hosted seat's login carries (`LoginRequest.worldLimits`).
    limits: Vec<u8>,
    /// The world's defs, which the hosted engine's notes name.
    image: Arc<fastrsc_world::WorldImage>,
    /// The custom configs frame (`ServerConfigs.frame`), as a bot link's WELCOME carries it.
    config_frame: Vec<u8>,
    host: HostSettings,
    bot_transport: BotSettings,
    test_capability: bool,
    lockstep: bool,
    metrics: Arc<WorldMetrics>,
    /// The world's operator events' sink, which the live driver's late ticks go to and the stop closes.
    ops_events: Arc<dyn EventSink>,
    world_feed: Option<Arc<WorldFeed>>,
    /// What the world keeps of its failures; none under the test capability.
    kept: Option<Kept>,
}

/// A live world's host for a panic in one player's turn (D-fail-fast): its crash report and its alert, as a stop's,
/// and the world plays on without the player, unless a world of the process played on past another within
/// [`CAUGHT_WITHIN`].
struct Caught {
    core: Arc<Core>,
    process: Arc<countdown::Process>,
}

impl crate::game_server::PlayerPanics for Caught {
    fn caught(&self, server: &GameServer, p: crate::model::PlayerId, panic: &(dyn std::any::Any + Send)) -> bool {
        if !self.process.catch_panic(Instant::now(), CAUGHT_WITHIN) {
            return false;
        }
        let message = super::crash_reports::panic_message(panic);
        let why = format!("a programming bug in the turn of {}: {message}", server.world.player(p).username);
        self.core.log.line(&format!("ALERT logging a player out unsaved for {why}"));
        let thrown = Thrown::panic(&message);
        self.core.crash_report_of(server, super::crash_reports::PLAYER_PANIC, &why, Some(&thrown), Some(&[p]));
        true
    }
}

/// A world's host for its fail-fast (`GameServer.failFast`, GameServer.java:3745-3754): the crash report, then the
/// process's exit with [`FATAL_STATUS`], whose stop stops this world at once with its saves, every player's but
/// those the logins hold unwritable and those whose saves go with theirs.
struct FailFast {
    core: Arc<Core>,
    exit: Option<Arc<dyn Fn(i32) + Send + Sync>>,
}

impl crate::game_server::FailsFast for FailFast {
    fn failed(
        &self,
        server: &GameServer,
        why: &str,
        thrown: Option<&crate::fault::Fault>,
        involved: &[crate::model::PlayerId],
    ) {
        let thrown = thrown.map(Thrown::fault);
        self.core.crash_report_of(server, "fail-fast", why, thrown.as_ref(), Some(involved));
        self.core.failed.store(true, Ordering::SeqCst);
        if let Some(exit) = &self.exit {
            exit(FATAL_STATUS);
        }
    }
}

pub struct WorldThread {
    core: Arc<Core>,
    transport: Arc<SocketTransport>,
    /// The hosted engine's links and the world on them, the world's own (`ownEngineLinks`); none without
    /// `hosted_engine_socket`.
    engine_links: Option<Engine>,
    /// The world's bot transport, its own; none unless `bot_transport_enabled`.
    bot_links: Option<BotLinks>,
    thread: Mutex<Option<JoinHandle<()>>>,
    live: Mutex<Option<Live>>,
    /// One stop at a time.
    stop: Mutex<()>,
    test_capability: bool,
    lockstep: bool,
    stop_countdown_seconds: i32,
    web_socket_port: Option<u16>,
    quiet_reads: Arc<AtomicBool>,
    /// The world's feed (`WorldFeed`), closed after the game thread's stop; none with it off.
    world_feed: Option<Arc<WorldFeed>>,
    /// The world's log on the carrier watch's, taken off as it stops.
    unwatch: Mutex<Option<Unwatch>>,
    /// Set where its stop left its game thread or its live ticks' thread running past [`THREAD_WAIT`].
    left_behind: AtomicBool,
}

impl WorldThread {
    /// Boots the world on its own thread and starts its transport on its port; returns once it listens, the world
    /// standing before its first tick.
    pub fn start(boot: Boot) -> Result<WorldThread, String> {
        let inbox: Arc<Inbox<Item>> = Arc::new(Inbox::new());
        let (booted, boots) = channel::<Result<Booted, String>>();
        let gates: Gates = Arc::new(Mutex::new(HashMap::new()));
        let completions = inbox.clone();
        let answers = inbox.clone();
        let countdown =
            Countdown::new(boot.process.clone(), Box::new(move |work: Work| completions.add(Item::Completion(work))));
        let (core_to, core_from) = channel::<Arc<Core>>();
        let (timers, items, log, exit) = (gates.clone(), inbox.clone(), boot.log.clone(), boot.exit.clone());
        let (data_root, conf, overrides, counting) =
            (boot.data_root.clone(), boot.conf.clone(), boot.overrides.clone(), countdown.clone());
        let zone = boot.zone.clone();
        let content = boot.content.clone();
        let process = boot.process.clone();
        // `WorldHost.realm`: a deployment's world's is its realm's key, the world's own host's the default.
        let host_realm = boot.bot_host.as_ref().map(|h| h.realm.clone());
        // The world's WebSocket certificate, once its port listens: the listener starts after the world boots.
        let tls_slot: Arc<std::sync::OnceLock<Arc<Tls>>> = Arc::new(std::sync::OnceLock::new());
        let world_tls = tls_slot.clone();
        let thread = std::thread::Builder::new()
            .name("game".to_string())
            .stack_size(crate::stack::GAME_STACK)
            .spawn(move || {
                crate::stack::sized(crate::stack::GAME_STACK, crate::stack::GAME_RESERVE);
                let server = (|| {
                    let loaded = crate::boot::load(&data_root, &conf, &overrides)?;
                    let raw = super::live_check::confs(&data_root, &conf, &overrides).map_err(|e| e.to_string())?;
                    let host_settings = HostSettings::read(&raw).map_err(|e| e.to_string())?;
                    let bot_transport = BotSettings::read(&raw).map_err(|e| e.to_string())?;
                    BotSettings::check_overrides(&overrides, &bot_transport).map_err(|e| e.to_string())?;
                    let feed_settings = FeedSettings::read(&raw).map_err(|e| e.to_string())?;
                    let lockstep = loaded.settings.lockstep;
                    let timer = loaded.config.game.session_id_sender_timer;
                    let key = secret()?;
                    if !lockstep && !loaded.settings.test_capability {
                        keep_key(&log, &loaded.config.game.server_name, &key)?;
                    }
                    let host = Host {
                        secret: key,
                        wall: Box::new(SystemClock),
                        log: Box::new(log.clone()),
                        sanction_lists: Box::new(DiskLists::new(data_root.clone())),
                        keys: loaded.keys,
                        store: None,
                        jag_words: crate::protocol::JagWords::load(&data_root),
                        june: super::local_time::june(zone.as_deref())?,
                        stamp: super::local_time::stamp(zone.as_deref())?,
                        zone: super::local_time::zone(zone.as_deref())?,
                        session_id_timers: (!lockstep && timer > 0)
                            .then(|| Box::new(GateTimers(timers)) as Box<dyn SessionIdTimers>),
                    };
                    let config = loaded.config.clone();
                    let mut server =
                        GameServer::boot(loaded.config, loaded.settings, loaded.image, loaded.census, host)
                            .map_err(|e| e.to_string())?;
                    server.world.started_nanos = nano_time();
                    // GameServer.java:266-274: a live world never waits for its store or its logins' CPU work.
                    if !lockstep && !server.settings.test_capability {
                        let answers = answers.clone();
                        let bug = fails_fast_from(&answers, &log);
                        let realm = host_realm.clone().unwrap_or_else(|| server.world.metrics.realm().to_string());
                        let bcrypt = hashing(&realm);
                        let hashing = crate::login::hashing::Hashing {
                            bound: bcrypt.bound,
                            threads: caught(bcrypt.threads, bug.clone()),
                        };
                        server.go_live(
                            Arc::new(move |c| answers.add(Item::Completion(c))),
                            caught(workers(), bug),
                            hashing,
                        );
                    }
                    // GameServer.java:197-199: the metrics' realm is the host's.
                    if let Some(realm) = &host_realm {
                        server.world.metrics = Arc::new(crate::ops::world_metrics::WorldMetrics::new(
                            config.game.world_number,
                            realm,
                            &config.game.server_name,
                        ));
                    }
                    // Server's constructor and start (Server.java:285, :437): the Discord service where the conf
                    // wants it, its sender started (GameServer.java:220-227).
                    if super::discord_webhooks::wanted(&config.discord) {
                        let line = log.clone();
                        let webhooks = super::discord_webhooks::DiscordWebhooks::new(
                            &config.discord,
                            &config.game.server_name,
                            &data_root,
                            Arc::new(move |l: &str| line.line(l)),
                        )?;
                        server.world.ops_events = Arc::new(webhooks);
                    }
                    if config.discord.monitor_ip != "localhost" {
                        log.line(&format!(
                            "monitor_ip is unsupported: this server has no offline monitor (Server.java:799-860) and \
                             never probes {}",
                            config.discord.monitor_ip
                        ));
                    }
                    if let Some(install) = &content {
                        install(&mut server).map_err(|e| e.to_string())?;
                    }
                    server.sleep_words_at(&data_root)?;
                    server.world.nano_clock = Some(nano_time);
                    server.world.tls_reload = Some(Box::new(move || reload_tls(&world_tls)));
                    server.world.file_exists = Some(|path| Path::new(path).exists());
                    server.world.process_figures = Some(super::metrics_endpoint::process_figures);
                    let map_root = data_root.clone();
                    server.world.map_reader = Some(Box::new(move |w: &crate::model::GameWorld| {
                        fastrsc_world::map::WorldMap::landscape(&map_root, &w.config, &w.image.definitions)
                            .map_err(|e| e.to_string())
                    }));
                    server.countdown = counting;
                    server.world.countdown = server.countdown.clone();
                    server.word_lists(Box::new(crate::player::word_filter::DiskFiles::new(data_root.clone())));
                    server.wakes = Some(Box::new(ShardWakes));
                    // GameServer.java:200-202: `platform.live`, a world without the test capability.
                    let kept = if server.settings.test_capability {
                        None
                    } else {
                        Some(super::crash_reports::keep_reports(&mut server, &host_settings, &log)?)
                    };
                    if host_settings.audit_log {
                        // GameServer.java:203-211: the audit log in `audit` beside the world's log.
                        let line = log.clone();
                        let writer = AuditWriter::open(
                            &log.path().with_file_name("audit"),
                            &config.game.server_name,
                            Box::new(move |l: &str| line.line(l)),
                        );
                        server.world.audit =
                            AuditLog::open(writer.file(), config.game.world_number, host_settings.audit_movements);
                        let counts = writer.clone();
                        server
                            .world
                            .metrics
                            .audit(Box::new(move || [counts.lines(), counts.bytes(), counts.failures()]));
                    }
                    {
                        let mut filter = server.pre_login.filter();
                        filter.login_reads_per_second = host_settings.login_reads_per_second;
                        filter.public_only = host_settings.client_addresses.public_only;
                    }
                    server.world.public_clients_only = host_settings.client_addresses.public_only;
                    if fastrsc_frec::enabled() {
                        let ticks = RecordedTicks::new(config.game.world_number, &config.game.server_name);
                        server.tick_sink = Some(Box::new(ticks));
                    }
                    // The feed reads the world at the tick's cleanup and hands it to its own thread (design §5); it
                    // changes nothing (GameServer.java:305-316). The game log's rows reach it through the world's
                    // recorder ([`crate::model::GameWorld::game_log_row`]).
                    let feed_on = feed_settings.on || feed_settings.watch > 0 || bot_transport.enabled;
                    let world_feed = feed_on.then(|| {
                        let line = log.clone();
                        let feed = Arc::new(WorldFeed::start(
                            Identity {
                                world: config.game.world_number,
                                realm: server.world.metrics.realm().to_string(),
                                name: config.game.server_name.clone(),
                                interval: feed_settings.interval,
                            },
                            config.game.game_tick,
                            Arc::new(move |l: &str| line.line(l)),
                        ));
                        if feed_settings.watch > 0 {
                            feed.watch_first(feed_settings.watch);
                        }
                        let mut recorder = feed.recorder(&mut server.world);
                        recorder.memory_source = Box::new(super::feed_memory::ProcessMemory);
                        server.world.feed = Some(Box::new(recorder));
                        feed
                    });
                    let limits = crate::login::login_request::world_limits(
                        &server.world.image.definitions,
                        server.world.skills.count() as i32,
                    );
                    let booted = Booted {
                        config,
                        limits,
                        image: server.world.image.clone(),
                        config_frame: server.pre_login.config_frame().to_vec(),
                        host: host_settings,
                        bot_transport,
                        test_capability: server.settings.test_capability,
                        lockstep,
                        metrics: server.world.metrics.clone(),
                        ops_events: server.world.ops_events.clone(),
                        world_feed,
                        kept,
                    };
                    Ok((server, booted))
                })();
                let server = match server {
                    Err(e) => {
                        let _ = booted.send(Err(e));
                        return;
                    }
                    Ok((server, b)) => {
                        let _ = booted.send(Ok(b));
                        server
                    }
                };
                let Ok(core) = core_from.recv() else { return };
                let running = core.clone();
                // A bug in the engine's own code is a panic: the world fails fast,
                // a deliberate deviation (design §2, D-fail-fast). A live world plays on past one in a player's turn,
                // once in a while.
                let mut server = server;
                // As the boot went live (GameServer.java:266-274).
                if !server.settings.lockstep && !server.settings.test_capability {
                    server.catch_player_panics(Box::new(Caught { core: core.clone(), process }));
                }
                server.fails_fast_by(Box::new(FailFast { core: core.clone(), exit: exit.clone() }));
                GAME.with(|g| g.borrow_mut().server = Some(server));
                let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(&running)));
                core.ended.store(true, Ordering::SeqCst);
                while items.poll().is_some() {}
                if let Err(panic) = ran {
                    let why = super::crash_reports::panic_message(&*panic);
                    core.log.line(&format!("ALERT stopping the world for a programming bug: {why}"));
                    core.failed.store(true, Ordering::SeqCst);
                    // GameServer.java:3716: its crash report, the world as the panic left it.
                    let thrown = Thrown::panic(&why);
                    with_server(|server| core.crash_report(server, "fail-fast", &why, Some(&thrown)));
                    // GameServer.java:3747-3752: the stop's saves, as a world failing fast stops, then the process's
                    // exit.
                    let stopped = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        with_server(|server| server.stop_failed(&why));
                    }));
                    if let Err(again) = stopped {
                        let again = super::crash_reports::panic_message(&*again);
                        core.log.line(&format!("ALERT the stop of the world failing fast panicked: {again}"));
                    }
                    core.log.drain();
                    if let Some(exit) = exit {
                        exit(FATAL_STATUS);
                    }
                }
                // The server as the loop, the panic or its stop left it, with the connections the hooks reached.
                drop(GAME.with(|g| std::mem::take(&mut *g.borrow_mut())));
            })
            .map_err(|e| format!("the game thread: {e}"))?;
        let mut b = boots.recv().map_err(|_| "the game thread ended at its boot".to_string())??;
        let (reports, unwatch) = match b.kept.take() {
            Some(k) => (Some(k.reports), k.unwatch),
            None => (None, None),
        };
        let core = Arc::new(Core {
            inbox: inbox.clone(),
            log: boot.log.clone(),
            countdown: countdown.clone(),
            config: b.config.clone(),
            stopping: AtomicBool::new(false),
            saved: AtomicBool::new(false),
            ended: AtomicBool::new(false),
            failed: AtomicBool::new(false),
            tick_times: TickTimes::new(1 << 16),
            metrics: b.metrics.clone(),
            ops_events: b.ops_events.clone(),
            minute: Mutex::new(Minute::default()),
            reports,
            beat: Mutex::new(None),
        });
        let log = boot.log.clone();
        let transport = Arc::new(SocketTransport::new(b.test_capability, Arc::new(move |line: &str| log.line(line))));
        transport.trust(Arc::new(b.host.client_addresses.clone()));
        // GameServer.java:700: the open connections by wire, read at each scrape.
        let open = Arc::downgrade(&transport);
        b.metrics.connections(Box::new(move || {
            open.upgrade().map_or([0, 0], |t| t.open_by_wire().map(|n| i32::try_from(n).unwrap_or(i32::MAX)))
        }));
        transport.bind_to(b.host.bind_address);
        if b.host.client_addresses.public_only && b.host.bind_address.is_none() {
            // A port bound to every interface takes connections that pass no proxy: from the LAN or the box, where
            // an operator-local account's name plays unrecorded. Told, not refused: a deliberate deviation (design §2, D-public-clients).
            boot.log.line(
                "WARNING public_clients_only is on and bind_address is unset: the game, WebSocket and bot transport \
                 ports bind every interface; set bind_address to the address the proxy reaches them at, 127.0.0.1 \
                 behind one on the box",
            );
        }
        let quiet_reads = Arc::new(AtomicBool::new(false));
        let timer = b.config.game.session_id_sender_timer;
        let port =
            u16::try_from(b.config.game.server_port).map_err(|_| format!("server_port {}", b.config.game.server_port));
        let events = sink(inbox.clone(), gates, b.lockstep, timer, quiet_reads.clone());
        let started = port
            .and_then(|port| transport.start(port, events.clone()).map_err(|e| format!("the game port {port}: {e}")));
        if let Err(e) = started {
            drop(core_to);
            let _ = thread.join();
            return Err(e);
        }
        let engine_links = match engine_links(&inbox, &transport, events.clone(), &b, &boot) {
            Ok(links) => links,
            Err(e) => {
                drop(core_to);
                let _ = thread.join();
                return Err(e);
            }
        };
        let tls = certificate(&b.config, &boot.log);
        let bot_links = b.bot_transport.enabled.then(|| {
            let hooks = WorldHooks {
                world: b.config.game.world_number,
                inbox: inbox.clone(),
                log: boot.log.clone(),
                client_version: b.config.game.client_version,
                hosted_client_version: hosted_client_version(b.config.game.client_version),
                idle_ms: b.config.game.idle_timer,
                config_frame: b.config_frame.clone(),
                map_limits: b.limits.clone(),
                tls: tls.clone(),
                peers: b.host.client_addresses.clone(),
            };
            let ordinals = transport.clone();
            let public_only = b.host.client_addresses.public_only;
            let ordinals = Box::new(move || ordinals.take_ordinal());
            BotLinks::start(&b.bot_transport, hooks, events, ordinals, public_only, &b.metrics, boot.bot_host.clone())
        });
        // upstream_websocket: false opens no world's own WebSocket port: the bot links have their endpoint.
        // A deliberate deviation (design §2, D-ws-bot-links-only).
        let web_socket_port = (b.config.game.want_feature_websockets && b.bot_transport.upstream_web_socket)
            .then(|| listen_web_socket(&transport, &b.config, &b.host, tls.clone(), &boot.log, &tls_slot))
            .flatten();
        if let (Some(bots), Some((links, _, _))) = (&bot_links, &engine_links) {
            // One order for a world's slots: its held hosted-family OPENs wait with the hub's bots.
            bots.world.share_slots(links.slots().clone());
        }
        if let Some(bots) = &bot_links {
            let opened = bots.listen_endpoint(&b.bot_transport, &b.host, tls.is_some(), &boot.log).and_then(|()| {
                let engine = engine_links.as_ref().map(|(links, _, _)| links);
                bots.feed_the_map(
                    b.world_feed.as_ref(),
                    b.config.game.world_number,
                    engine,
                    boot.hosted_owners.as_ref(),
                    &boot.log,
                );
                bots.listen(&b.bot_transport, b.host.bind_address, tls.is_some(), &boot.log)
            });
            if let Err(e) = opened {
                bots.close();
                drop(core_to);
                let _ = thread.join();
                return Err(e);
            }
            if !b.bot_transport.compression {
                boot.log.line(
                    "bot_transport_compression: off: no bot link is compressed, and links from every host are taken \
                     uncompressed",
                );
            }
        }
        if !b.bot_transport.upstream_web_socket {
            boot.log.line(
                "upstream_websocket: false: no WebSocket port of the world's own; the game's WebSocket is not served",
            );
        }
        let _ = core_to.send(core.clone());
        countdown.register();
        Ok(WorldThread {
            core,
            transport,
            engine_links,
            bot_links,
            thread: Mutex::new(Some(thread)),
            live: Mutex::new(None),
            stop: Mutex::new(()),
            test_capability: b.test_capability,
            lockstep: b.lockstep,
            stop_countdown_seconds: b.host.stop_countdown_seconds,
            web_socket_port,
            quiet_reads,
            world_feed: b.world_feed,
            unwatch: Mutex::new(unwatch),
            left_behind: AtomicBool::new(false),
        })
    }

    pub fn transport(&self) -> &Arc<SocketTransport> {
        &self.transport
    }

    pub fn port(&self) -> u16 {
        self.transport.port()
    }

    /// The world's store, attached after its boot: the map links ask the users' kept memory through it
    /// (GameServer.java:720).
    pub fn store_attached(&self, store: Arc<dyn crate::persist::character_store::CharacterStore>) {
        if let Some(bots) = &self.bot_links {
            bots.store_attached(self.engine_links.as_ref().map(|(links, _, _)| links), store);
        }
    }

    /// The world's fail-fast for a programming bug its host finds off the game thread: a panic in its store's lanes or
    /// its bus writer.
    pub fn fails_fast(&self) -> Arc<dyn Fn(String) + Send + Sync> {
        fails_fast_from(&self.core.inbox, &self.core.log)
    }

    /// The map links of the world's bot transport, whose hub holds its rows as the map feed reads them; none without
    /// a bot transport.
    pub fn map_links(&self) -> Option<&Arc<crate::net::map_links::MapLinks>> {
        self.bot_links.as_ref().map(|b| &b.maps)
    }

    /// The world's bot transport; none unless `fastrsc_websocket`.
    pub fn bot_transport(&self) -> Option<&Arc<fastrsc_bot_transport::BotTransport>> {
        self.bot_links.as_ref().map(|b| &b.transport)
    }

    /// The world's own WebSocket port; none when it serves none.
    pub fn web_socket_port(&self) -> Option<u16> {
        self.web_socket_port
    }

    pub fn require_test_capability(&self) -> Result<(), String> {
        if self.test_capability { Ok(()) } else { Err("needs test_capability".to_string()) }
    }

    /// Runs `work` on the game thread between ticks and waits for it.
    pub fn call<V: Send + 'static>(
        &self,
        work: impl FnOnce(&mut GameServer) -> Result<V, String> + Send + 'static,
    ) -> Result<V, String> {
        self.core.ask(work)
    }

    /// One tick; false when it has not ended within `timeout`.
    pub fn tick(&self, timeout: Duration) -> Result<bool, String> {
        Ok(self.core.call(|server| server.tick().map_err(|e| e.to_string()), timeout)?.is_some())
    }

    /// How long the live ticks took on the game thread.
    pub fn tick_times(&self) -> &TickTimes {
        &self.core.tick_times
    }

    /// The world's log file, once every line logged so far is in it; off the game thread, which never waits on the
    /// disk.
    pub fn log_file(&self) -> String {
        self.core.log.drain();
        self.core.log.path().display().to_string()
    }

    /// Ticks on the live driver from now on, for a world without lockstep: with this world's ticks at `slot` of
    /// `slots` evenly spaced instants within a tick, `slots` 0 for the instant it starts. A tick that throws is
    /// logged and the next one follows, as upstream's tick catches what it throws and advances regardless
    /// (Server.java:757-770).
    pub fn start_live_ticks(&self, slot: i32, slots: i32) -> Result<(), String> {
        if self.lockstep {
            return Err("a lockstep world ticks only when its host asks".to_string());
        }
        let from = live_clock_origin();
        let clock = Box::new(move || from.elapsed().as_nanos() as i64);
        let (behind, events) = (self.core.log.clone(), self.core.ops_events.clone());
        let server_name = self.core.config.game.server_name.clone();
        let log = Box::new(move |line: &str| {
            behind.line(line);
            // sendMonitoringWarning (Server.java:964-980): each warning to the monitoring webhook too.
            let at = SystemClock.millis();
            events.accept(OpsEvent::ServerBehind { at, world: server_name.clone(), line: line.to_string() });
        });
        let game_tick = self.core.config.game.game_tick;
        let driven = Driven(self.core.clone(), from);
        let mut ticks = if slots == 0 {
            LiveTicks::new(driven, clock, game_tick, log)
        } else {
            LiveTicks::in_slot(driven, clock, game_tick, slot, slots, log).map_err(|e| e.to_string())?
        };
        // A pcap log stamps each packet with the wall clock as the game thread takes it (Pcap.record).
        self.quiet_reads.store(!self.record_sessions(), Ordering::SeqCst);
        let stopper = ticks.stopper();
        let thread = std::thread::Builder::new()
            .name("live ticks".to_string())
            .spawn(move || ticks.drive(|nanos| std::thread::park_timeout(Duration::from_nanos(nanos as u64))))
            .map_err(|e| format!("the live ticks' thread: {e}"))?;
        *self.live.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(Live { stopper, thread });
        self.core.metrics.register();
        Ok(())
    }

    /// Whether each session is recorded (`want_pcap_logging`), which a world with the test capability never does.
    fn record_sessions(&self) -> bool {
        self.core.config.game.want_pcap_logging && !self.test_capability
    }

    /// `isShuttingDown`: the world's countdown has run out, so its host is to stop it (Server.java:320-329).
    pub fn shutting_down(&self) -> bool {
        self.core.countdown.shutting_down()
    }

    /// `isRestarting`: the countdown that ran out was a restart's, so its host is to boot the world again.
    pub fn restarting(&self) -> bool {
        self.core.countdown.restarting()
    }

    /// `::update`'s countdown on this world, called from outside a command (a stop of the process, an operator's
    /// tool): its players shown "The server will be shutting down for updates in …" with `reason` after ": % %"
    /// when one is given (Admins.java:891-920, Server.java:169-194), then the shutdown, after which the world's host
    /// stops it. Runs on the game thread between ticks; false, and nothing started, while a countdown runs already
    /// or the world is stopping.
    pub fn update(&self, seconds: i32, reason: &str) -> Result<bool, String> {
        if self.core.stopping.load(Ordering::SeqCst) {
            return Ok(false);
        }
        let message = countdown::update_message(seconds, Some(reason));
        let log = self.core.log.clone();
        self.core.ask(move |server| {
            if server.countdown.time_until_shutdown(&server.world) >= 0 {
                return Ok(false);
            }
            log.line(&format!("Server update requested from outside the game: {seconds} s"));
            let countdown = server.countdown.clone();
            countdown.shutdown_with_message(&mut server.world, seconds, Some(&message));
            Ok(true)
        })
    }

    /// `::restart`'s countdown on this world (Server.java:1012-1042), called from outside a command: no message, the
    /// system update shown, then the host boots the world again. False while a countdown runs already.
    pub fn restart(&self, seconds: i32) -> Result<bool, String> {
        if self.core.stopping.load(Ordering::SeqCst) {
            return Ok(false);
        }
        self.core.ask(move |server| {
            let countdown = server.countdown.clone();
            Ok(countdown.restart(&mut server.world, seconds))
        })
    }

    /// A stop of the process with `stop_countdown_seconds`: [`WorldThread::update`] with no reason, unless a
    /// countdown runs already, then a wait until it runs out. False, and no wait, without the setting, without
    /// live ticks to run the countdown, or on a world that failed fast, which ticks no more.
    pub fn count_down_to_stop(&self) -> bool {
        let seconds = self.stop_countdown_seconds;
        let live = self.live.lock().unwrap_or_else(std::sync::PoisonError::into_inner).is_some();
        let failed = self.core.failed.load(Ordering::SeqCst);
        if seconds == 0 || !live || failed || self.core.stopping.load(Ordering::SeqCst) {
            return false;
        }
        // False: a countdown runs already, which stops the world as this one would.
        if let Err(e) = self.update(seconds, "") {
            self.core.log.line(&format!("could not start the stop's countdown: {e}"));
            return false;
        }
        let deadline = Instant::now() + Duration::from_secs(seconds as u64 + 60);
        while !self.shutting_down() && !self.core.stopping.load(Ordering::SeqCst) && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(100));
        }
        true
    }

    /// Whether its stop left its game thread or its live ticks' thread running: the world is not all gone, and no
    /// boot of its number in this process may stand beside what is left of it.
    pub fn left_threads_behind(&self) -> bool {
        self.left_behind.load(Ordering::SeqCst)
    }

    /// Stops the world, saving everyone in it.
    pub fn close(&self) {
        self.stop(true);
    }

    /// Stops without saving anyone, as a fenced world must (design §8): what it holds is no longer its to write.
    pub fn halt(&self) {
        self.stop(false);
    }

    /// `WorldHost.fenced` for this world (GameServer.java:1437-1453, [`GameServer::fenced_by`]): `fenced` read at the
    /// head of each tick; once it holds, the world stops without saving anyone on a thread of its own, then the
    /// process exits through `exit` with [`FENCED_STATUS`].
    pub fn fenced_by(
        self: &Arc<Self>,
        fenced: crate::game_server::Fenced,
        exit: Arc<dyn Fn(i32) + Send + Sync>,
    ) -> Result<(), String> {
        let world = Arc::downgrade(self);
        let name = format!("{} : fenced", self.core.config.game.server_name);
        let stop: Box<dyn Fn() + Send> = Box::new(move || {
            let (world, exit) = (world.clone(), exit.clone());
            let spawned = std::thread::Builder::new().name(name.clone()).spawn(move || {
                if let Some(world) = world.upgrade() {
                    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| world.halt()));
                }
                exit(FENCED_STATUS);
            });
            drop(spawned);
        });
        self.call(move |server| {
            server.fenced_by(fenced, stop);
            Ok(())
        })
    }

    /// `Server.stop`: no more ticks, everyone still in the world logged out and saved (Server.java:590,
    /// World.java:432-462) on the game thread ([`GameServer::stop`]), then the ports, the game log and the log
    /// closed.
    fn stop(&self, save: bool) {
        let _one = self.stop.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        // The stop's saves may hold the game thread longer than a tick: no stall of a world that is stopping.
        drop(self.core.beat.lock().unwrap_or_else(std::sync::PoisonError::into_inner).take());
        self.core.countdown.deregister();
        self.core.metrics.deregister();
        let live = self.live.lock().unwrap_or_else(std::sync::PoisonError::into_inner).take();
        if let Some(live) = &live {
            live.stopper.store(true, Ordering::SeqCst);
            live.thread.thread().unpark();
        }
        if self.core.stopping.load(Ordering::SeqCst) {
            return;
        }
        self.core.saved.store(save, Ordering::SeqCst);
        let core = self.core.clone();
        let stopped = self.core.ask(move |server| {
            server.stop(save);
            core.stopping.store(true, Ordering::SeqCst);
            Ok(())
        });
        if stopped.is_err() {
            self.core.stopping.store(true, Ordering::SeqCst);
        }
        if let Some(bots) = &self.bot_links {
            bots.close();
        }
        if let Some((links, world, own)) = &self.engine_links {
            crate::net::hosted_engine::HostedEngine::close(&**world);
            if *own {
                links.close();
            }
        }
        self.transport.close();
        if self.record_sessions() {
            crate::net::pcap::drain(10_000);
        }
        // Server.stop (Server.java:609-611): what the Discord service still holds sent once more.
        self.core.ops_events.close();
        // The game thread closes what the world's stores keep open as it ends, the ports closed before
        // (GameServer.java:3311-3323).
        self.core.inbox.add(Item::Stop);
        // GameServer.java:4192: the game thread waited for at most THREAD_WAIT, the stop going on past it.
        let thread = self.thread.lock().unwrap_or_else(std::sync::PoisonError::into_inner).take();
        let threads = thread.into_iter().map(|t| ("game", t)).chain(live.map(|l| ("live tick", l.thread)));
        for (which, t) in threads {
            if !join_within(t, THREAD_WAIT) {
                self.left_behind.store(true, Ordering::SeqCst);
                self.core.log.line(&format!(
                    "ALERT the {which} thread has not ended {} s into the world's stop: stopping without it",
                    THREAD_WAIT.as_secs()
                ));
            }
        }
        // GameServer.java:4142-4152: the feed's thread stopped, each reader handed the close.
        if let Some(feed) = &self.world_feed {
            feed.close();
        }
        // GameServer.java:4167-4170: the world's log off the carrier watch's, then closed.
        drop(self.unwatch.lock().unwrap_or_else(std::sync::PoisonError::into_inner).take());
        // A report still being written names itself in this log.
        super::crash_reports::flush(super::crash_reports::FLUSH_WAIT);
        self.core.log.close();
    }
}

/// `GameServer.certificate` (GameServer.java:857-869): the world's certificate (`ssl_server_cert_path`,
/// `ssl_server_key_path`), for its WebSocket port, the JVM's WebSocket endpoint and the bot transport's TCP port; none
/// without both files, or when they cannot be read, which is logged.
fn certificate(config: &ServerConfig, log: &ServerLog) -> Option<Arc<Tls>> {
    let cert = fastrsc_java::string::trim(&config.database.ssl_server_cert_path);
    let key = fastrsc_java::string::trim(&config.database.ssl_server_key_path);
    if cert.is_empty() || key.is_empty() {
        return None;
    }
    match Tls::load(Path::new(cert), Path::new(key)) {
        Ok(tls) => Some(Arc::new(tls)),
        Err(e) => {
            log.line(&format!("ERROR: the certificate {cert} cannot be read: {e}"));
            None
        }
    }
}

/// The world's own WebSocket port (`want_feature_websockets`), served under the world's certificate
/// (`ssl_server_cert_path`, `ssl_server_key_path`): without one it does not start, and says why,
/// a deliberate deviation (design §2, U57). None, and why logged, when it is not started.
fn listen_web_socket(
    transport: &SocketTransport,
    config: &ServerConfig,
    host: &HostSettings,
    tls: Option<Arc<Tls>>,
    log: &ServerLog,
    tls_slot: &std::sync::OnceLock<Arc<Tls>>,
) -> Option<u16> {
    let port = config.game.ws_server_port;
    let cert = fastrsc_java::string::trim(&config.database.ssl_server_cert_path);
    let key = fastrsc_java::string::trim(&config.database.ssl_server_key_path);
    let not_started = format!("ERROR: the WebSocket listener on port {port} is not started: ");
    if cert.is_empty() || key.is_empty() {
        let needs = match (cert.is_empty(), key.is_empty()) {
            (true, true) => "ssl_server_cert_path and ssl_server_key_path",
            (true, false) => "ssl_server_cert_path",
            _ => "ssl_server_key_path",
        };
        log.line(&format!("{not_started}want_feature_websockets needs {needs}"));
        return None;
    }
    let Some(tls) = tls else {
        log.line(&format!("{not_started}its certificate cannot be read"));
        return None;
    };
    let headers: Vec<&str> = host.client_addresses.headers.iter().map(String::as_str).collect();
    let origins: Vec<&str> = host.ws_origins.iter().map(String::as_str).collect();
    let options = Options::new(&host.ws_server_path, &headers, &origins);
    let served = tls.clone();
    let wire = WebSocketWire::new(Arc::new(move || Some(served.get())), options);
    let listened = u16::try_from(port)
        .map_err(|_| format!("port {port}"))
        .and_then(|p| transport.listen(p, wire).map_err(|e| e.to_string()));
    match listened {
        Ok(took) => {
            let _ = tls_slot.set(tls);
            Some(took)
        }
        Err(e) => {
            log.line(&format!("{not_started}{e}"));
            None
        }
    }
}

/// `Tls.reloadNow` of the world's WebSocket certificate (Server.java:1342-1398): the first certificate's end of
/// validity, in ms.
fn reload_tls(slot: &std::sync::OnceLock<Arc<Tls>>) -> Result<i64, TlsReload> {
    let tls = slot.get().ok_or(TlsReload::NotListening)?;
    match tls.reload_now() {
        Ok(not_after) => Ok(match not_after.duration_since(UNIX_EPOCH) {
            Ok(d) => d.as_millis() as i64,
            Err(e) => -(e.duration().as_millis() as i64),
        }),
        Err(e) if e.not_yet_valid() => Err(TlsReload::NotYetValid(e.to_string())),
        Err(e @ fastrsc_net::tls::Error::Validity(_)) => Err(TlsReload::Expired(e.to_string())),
        Err(e) => Err(TlsReload::Failed(e.to_string())),
    }
}

/// The game thread's loop: an item, then every other that waits, then the pass between ticks. What the pass or a
/// read throws outside a tick ends the world's work: every later call answers with it.
fn run(core: &Core) {
    serve(core);
    // GameServer.java:4160-4164: the audit log closed with its line of a clean stop, or halted as a death leaves it.
    with_server(|server| {
        if core.saved.load(Ordering::SeqCst) {
            server.world.audit.close();
        } else {
            server.world.audit.halt();
        }
    });
}

fn serve(core: &Core) {
    let mut failed: Option<String> = None;
    let died = |failed: &mut Option<String>, e: crate::fault::Fault| {
        core.log.line(&format!("game thread died: {e}"));
        with_server(|server| {
            core.crash_report(server, "game-thread-died", "the game thread died", Some(&Thrown::fault(&e)));
        });
        *failed = Some(e.to_string());
    };
    while !core.stopping.load(Ordering::SeqCst) {
        let mut item = core.inbox.take();
        loop {
            match item {
                Item::Stop => {
                    with_server(GameServer::close_stores);
                    return;
                }
                Item::Call(work) => with_server(|server| work(server, &failed)),
                Item::Completion(work) => {
                    if failed.is_none() {
                        with_server(work);
                    }
                }
                Item::Hook(work) => {
                    if failed.is_none() {
                        work();
                        // A failure is logged and the next item runs, as a completion's is (GameServer.java:1384-1392).
                        if let Some(e) = GAME.with(|g| g.borrow_mut().fault.take()) {
                            core.log.line(&format!("Error executing login executor run(): {e}"));
                        }
                    }
                }
                Item::Net(e) => {
                    if failed.is_none() {
                        GAME.with(|g| {
                            let connections = &mut g.borrow_mut().connections;
                            match &e {
                                NetEventIn::Accepted(c) => {
                                    connections.insert(c.ordinal(), c.clone());
                                }
                                NetEventIn::Closed(c) => {
                                    connections.remove(&c.ordinal());
                                }
                                _ => {}
                            }
                        });
                        if let Err(e) = with_server(|server| server.received(to_engine(e))) {
                            died(&mut failed, e);
                        }
                    }
                }
            }
            if core.stopping.load(Ordering::SeqCst) {
                return;
            }
            match core.inbox.poll() {
                Some(next) => item = next,
                None => break,
            }
        }
        if failed.is_none()
            && let Err(e) = with_server(GameServer::between_ticks)
        {
            died(&mut failed, e);
        }
    }
}

/// A world's fail-fast from another thread, for a programming bug found off the game thread (a panic in its store's
/// lanes, its bus writer or its CPU work): `why` handed to the game thread, which fails fast on it between its ticks
/// ([`GameServer::fail_fast`]), its report written and the process's exit with [`FATAL_STATUS`] asked. A world whose
/// game thread has ended is stopping already: the alert alone is logged.
/// A deliberate deviation (design §2, D-fail-fast).
fn fails_fast_from(inbox: &Arc<Inbox<Item>>, log: &Arc<ServerLog>) -> Arc<dyn Fn(String) + Send + Sync> {
    let (inbox, log) = (Arc::downgrade(inbox), log.clone());
    Arc::new(move |why: String| {
        log.line(&format!("ALERT a programming bug off the game thread: {why}"));
        if let Some(inbox) = inbox.upgrade() {
            inbox.add(Item::Call(Box::new(move |server, failed| {
                if failed.is_none() {
                    let _ = server.fail_fast(why, None, &[]);
                }
            })));
        }
    })
}

/// `pool` for one world: a job that panics answers its work as failed (its completer dropped) and fails the world
/// fast through `bug`.
fn caught(pool: crate::handoff::Workers, bug: Arc<dyn Fn(String) + Send + Sync>) -> crate::handoff::Workers {
    Arc::new(move |job: Box<dyn FnOnce() + Send>| {
        let bug = bug.clone();
        pool(Box::new(move || {
            if let Err(panic) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(job)) {
                bug(format!("a panic in CPU work: {}", super::crash_reports::panic_message(&*panic)));
            }
        }));
    })
}

/// The process's workers for its worlds' CPU work off the game threads (RSA), one per CPU the process may run on and
/// shared by its worlds, as Java's per-task virtual threads share their carriers (GameServer.java:270-272). A job's
/// panic is caught where the world hands it ([`caught`]); the pool's threads go on past one.
fn workers() -> crate::handoff::Workers {
    static POOL: std::sync::OnceLock<crate::handoff::Workers> = std::sync::OnceLock::new();
    POOL.get_or_init(|| pool("worker", std::thread::available_parallelism().map_or(2, std::num::NonZero::get))).clone()
}

/// `threads` threads named `name` taking jobs in turn, each job's panic caught there; they end once the pool is let go
/// of.
fn pool(name: &str, threads: usize) -> crate::handoff::Workers {
    type Job = Box<dyn FnOnce() + Send>;
    let (to, from) = channel::<Job>();
    let from = Arc::new(Mutex::new(from));
    for i in 0..threads {
        let from = from.clone();
        std::thread::Builder::new()
            .name(format!("{name} {i}"))
            .spawn(move || {
                loop {
                    let job = from.lock().unwrap_or_else(std::sync::PoisonError::into_inner).recv();
                    match job {
                        Ok(job) => {
                            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(job));
                        }
                        Err(_) => return,
                    }
                }
            })
            .expect("a worker thread");
    }
    let to = Mutex::new(to);
    Arc::new(move |job: Job| {
        // The pool's threads live as long as it does: a send never fails.
        let _ = to.lock().unwrap_or_else(std::sync::PoisonError::into_inner).send(job);
    })
}

/// The bcrypt threads and bound of `realm`, made at its first world's go-live: [`hashing::THREADS`] threads of the
/// realm's own, apart from the CPU workers the game threads share their cores with, and [`hashing::MOST`] checks and
/// hashes waiting or running, as Java's JVM of one realm has (Hashing.java:18-21).
///
/// [`hashing::THREADS`]: crate::login::hashing::THREADS
/// [`hashing::MOST`]: crate::login::hashing::MOST
pub fn hashing(realm: &str) -> crate::login::hashing::Hashing {
    use crate::login::hashing::{Bound, MOST, THREADS};
    HASHING
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .entry(realm.to_string())
        .or_insert_with(|| crate::login::hashing::Hashing {
            bound: Bound::new(MOST),
            threads: pool(&format!("bcrypt {realm}"), THREADS),
        })
        .clone()
}

/// Each realm's bcrypt threads and bound ([`hashing`]).
static HASHING: Mutex<BTreeMap<String, crate::login::hashing::Hashing>> = Mutex::new(BTreeMap::new());

/// `realm`'s bcrypt threads and bound let go of once its worlds have stopped, as its JVM's end let go of them: its
/// next world's go-live makes its own. The threads end once the last world holding them is gone.
pub fn drop_hashing(realm: &str) {
    HASHING.lock().unwrap_or_else(std::sync::PoisonError::into_inner).remove(realm);
}

/// Whether `thread` ended within `within`, joined if it did; one still running is let go of.
pub fn join_within(thread: JoinHandle<()>, within: Duration) -> bool {
    let deadline = Instant::now() + within;
    while !thread.is_finished() {
        if Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    let _ = thread.join();
    true
}

/// `System.nanoTime`: the process's monotonic clock, in ns from an origin of its own.
pub fn nano_time() -> i64 {
    live_clock_origin().elapsed().as_nanos() as i64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn worlds_started_apart_read_one_live_clock() {
        let first = live_clock_origin();
        std::thread::sleep(Duration::from_millis(60));
        let second = live_clock_origin();
        let (a, b) = (first.elapsed(), second.elapsed());
        assert!(a.abs_diff(b) < Duration::from_millis(20), "the first world's clock reads {a:?}, the second's {b:?}");
    }

    /// Each realm's bcrypt runs on its own two threads (Hashing.java:18), held to its own bound: a realm's checks
    /// waiting or running at most, the next refused, while another realm's are still taken.
    #[test]
    fn a_realms_bcrypt_runs_on_two_threads_of_its_own_held_to_its_bound() {
        use crate::login::hashing::{MOST, THREADS};
        let realm = hashing("bound test one");
        assert!(Arc::ptr_eq(&realm.bound, &hashing("bound test one").bound), "the realm's worlds share it");
        let release = Arc::new((Mutex::new(false), std::sync::Condvar::new()));
        let (running, ran) = channel::<String>();
        for _ in 0..MOST {
            let h = realm.bound.take().expect("a place within the bound");
            let (release, running) = (release.clone(), running.clone());
            (realm.threads)(Box::new(move || {
                let _h = h;
                let _ = running.send(std::thread::current().name().unwrap_or("").to_string());
                let (m, cv) = &*release;
                let mut go = m.lock().unwrap();
                while !*go {
                    go = cv.wait(go).unwrap();
                }
            }));
        }
        assert!(realm.bound.take().is_none(), "the realm's next check refused at once");
        assert!(hashing("bound test two").bound.take().is_some(), "another realm's taken");
        let mut names = Vec::new();
        for _ in 0..THREADS {
            names.push(ran.recv_timeout(Duration::from_secs(30)).expect("a check runs"));
        }
        assert!(ran.recv_timeout(Duration::from_millis(300)).is_err(), "no more than {THREADS} run at once");
        names.sort();
        assert_eq!(vec!["bcrypt bound test one 0", "bcrypt bound test one 1"], names);
        {
            let (m, cv) = &*release;
            *m.lock().unwrap() = true;
            cv.notify_all();
        }
        for _ in THREADS..MOST {
            ran.recv_timeout(Duration::from_secs(30)).expect("the rest run");
        }
        let deadline = Instant::now() + Duration::from_secs(30);
        while realm.bound.held() > 0 && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(0, realm.bound.held(), "each place given back");
    }

    #[test]
    fn a_job_that_panics_fails_its_work_and_the_world_fast() {
        let (bugs, found) = channel::<String>();
        let bugs = Mutex::new(bugs);
        let pool = caught(workers(), Arc::new(move |why| bugs.lock().unwrap().send(why).unwrap()));
        let (pending, completer) = crate::handoff::Pending::<i32>::new();
        pool(Box::new(move || {
            let _c = completer;
            panic!("a programming bug in the job");
        }));
        assert!(pending.join().is_err(), "the work answered failed");
        let why = found.recv_timeout(Duration::from_secs(30)).expect("the world told");
        assert_eq!("a panic in CPU work: a programming bug in the job", why);
        let (pending, completer) = crate::handoff::Pending::new();
        pool(Box::new(move || completer.complete(Ok(1))));
        assert_eq!(Ok(1), pending.join(), "the pool takes jobs after it");
    }

    #[test]
    fn a_thread_past_its_wait_is_let_go_of() {
        let (_release, hung) = channel::<()>();
        let t = std::thread::spawn(move || {
            let _ = hung.recv();
        });
        assert!(!join_within(t, Duration::from_millis(100)));
        assert!(join_within(std::thread::spawn(|| {}), Duration::from_secs(30)));
    }
}
