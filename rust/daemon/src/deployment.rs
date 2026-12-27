//! `fastrsc.backbone.Main` and `Worlds`: the worlds of one process of a deployment, live, on the deployment's
//! Postgres.
//!
//! ```text
//! fastrsc-deployment <deployment.properties>
//! ```
//!
//! [`DeploymentConfig`] reads the file. Every world it lists is checked before any boots (`live_check`: no test
//! capability, no `not_built=stop`), and each data root against its manifest; a config that fails exits 2, as a usage
//! error does. A world on its own, on a Postgres database it names, is `fastrsc-server`'s.
//!
//! Each world is registered as a new instance of its number, its heartbeat started, booted on the deployment's store
//! and backbone, ticking. The worlds of one realm stand together, as the worlds of one realm's JVM did: a world that
//! fails fast, or finds itself fenced, stops its realm (the others with their saves, each instance then marked down,
//! which frees its sessions), and the realm boots again in the process from the database as its unit started a JVM of
//! it again ([`Restarts`]), the other realms ticking on. A stop of the process stops every realm.
//!
//! What runs beside the worlds in their process ([`Beside`], [`main_with`]) starts once they are up, on their hosted
//! engine hubs, and stops before they do: the hosted engine, which the deployment's own binary brings.

use fastrsc_backbone::bus::memory_bus::MemoryBus;
use fastrsc_backbone::bus::pg_bus::PgBus;
use fastrsc_backbone::bus::{Bus, Mode};
use fastrsc_backbone::database::Database;
use fastrsc_backbone::deployment::Deployment;
use fastrsc_backbone::deployment_config::{self, DeploymentConfig};
use fastrsc_backbone::deployment_host::DeploymentHost;
use fastrsc_backbone::world_node::Node;
use fastrsc_server::countdown;
use fastrsc_server::host::live_check;
use fastrsc_server::host::metrics_endpoint::MetricsEndpoint;
use fastrsc_server::host::server_log::ServerLog;
use fastrsc_server::host::world_thread::{self, Boot, EngineHub, HostedOwners, WorldThread};
use fastrsc_server::host::{BotHost, BotTransports};
use fastrsc_server::net::engine_links;
use fastrsc_server::ops::exposition::Exposition;
use fastrsc_server::ops::journal::{self, Level};
use fastrsc_server::ops::metrics;
use std::collections::{BTreeMap, VecDeque};
use std::path::Path;
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// How often a live reader of the Postgres bus reads when no doorbell has rung.
const BUS_POLL: Duration = Duration::from_millis(200);

/// How often a realm's worlds are looked at for a countdown that ran out (Server.java:231-248).
const WATCH: Duration = Duration::from_millis(1000);

/// One booted world.
pub struct World {
    pub config: deployment_config::World,
    pub node: Node,
    pub host: Arc<Mutex<DeploymentHost>>,
    pub server: Arc<WorldThread>,
}

impl World {
    /// Its final saves, then its store's writes, then its instance down.
    fn close(&self) {
        self.server.close();
        self.host.lock().unwrap_or_else(PoisonError::into_inner).close();
        self.node.close();
    }
}

/// How a realm that stopped boots again in the process, as the unit of a realm's JVM had systemd start the JVM again
/// (deploy/fastrsc@.service): `Restart=on-failure` with `RestartPreventExitStatus=2` and `RestartForceExitStatus=3`
/// ([`restarted`]), after `RestartSec`, at most `StartLimitBurst` starts within `StartLimitIntervalSec`, and a stop
/// bounded by `TimeoutStopSec`. Read from the deployment's `realm_restart_seconds`,
/// `realm_start_limit_burst`, `realm_start_limit_interval_seconds` and `realm_stop_timeout_seconds`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Restarts {
    /// How long a stopped realm stays down before it boots again (`RestartSec=40`).
    pub delay: Duration,
    /// How many boots of a realm `interval` holds; one more is refused, and the realm stays down
    /// (`StartLimitBurst=5`, the process's unit's).
    pub burst: usize,
    /// `StartLimitIntervalSec=1800`, the process's unit's.
    pub interval: Duration,
    /// How long a realm's stop takes at most before the process exits in its place, as systemd kills a JVM whose stop
    /// outlasts its unit's `TimeoutStopSec=420`.
    pub stop_within: Duration,
}

impl Default for Restarts {
    fn default() -> Restarts {
        Restarts {
            delay: Duration::from_secs(40),
            burst: 5,
            interval: Duration::from_secs(1800),
            stop_within: Duration::from_secs(420),
        }
    }
}

impl Restarts {
    /// The deployment's keys over [`Restarts::default`].
    pub fn of(keys: &BTreeMap<String, String>) -> Result<Restarts, String> {
        let d = Restarts::default();
        let seconds = |key: &str, default: Duration| -> Result<Duration, String> {
            match keys.get(key) {
                None => Ok(default),
                Some(v) => v
                    .trim()
                    .parse::<u64>()
                    .map(Duration::from_secs)
                    .map_err(|_| format!("{key} is a whole number of seconds, not {v}")),
            }
        };
        let burst = match keys.get("realm_start_limit_burst") {
            None => d.burst,
            Some(v) => match v.trim().parse::<usize>() {
                Ok(n) if n > 0 => n,
                _ => return Err(format!("realm_start_limit_burst is a number of boots, at least 1, not {v}")),
            },
        };
        Ok(Restarts {
            delay: seconds("realm_restart_seconds", d.delay)?,
            burst,
            interval: seconds("realm_start_limit_interval_seconds", d.interval)?,
            stop_within: seconds("realm_stop_timeout_seconds", d.stop_within)?,
        })
    }
}

/// Whether a realm that stopped with `status` boots again: every status but 0 (`::shutdown`, `::update`) and 2 (a
/// config the boot refused), as `Restart=on-failure` with `RestartPreventExitStatus=2` starts a realm's JVM again; 3,
/// the daily shutdown's, among them (`RestartForceExitStatus=3`).
pub fn restarted(status: i32) -> bool {
    status != 0 && status != 2
}

/// Where a realm stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Phase {
    /// Its worlds up.
    Up,
    /// Stopped with `status`, to boot again at `at`.
    Restarting { status: i32, at: Instant },
    /// Stopped with `status`, and not to boot again while the process runs, for `why`.
    Down { status: i32, why: String },
}

/// What an operator reads of a realm.
#[derive(Clone, Debug)]
pub struct RealmStatus {
    pub name: String,
    pub phase: Phase,
    /// Its boots since the process started, the first among them.
    pub starts: u64,
    /// The statuses it stopped with, in order.
    pub exits: Vec<i32>,
}

/// What reaches a realm's supervisor.
enum Event {
    /// A world of its boot `generation` exits with `status` (failed fast, fenced).
    Exit { generation: u64, status: i32 },
    /// The process stops.
    Close,
}

/// What a realm's boot holds, a JVM's: its worlds, the countdowns over them, and the panic window they share.
struct RealmState {
    worlds: Vec<Arc<World>>,
    process: Arc<countdown::Process>,
    /// Which boot of the realm the worlds are: an exit of an earlier one's is past.
    generation: u64,
    phase: Phase,
    /// The boots within the start limit's interval.
    recent: VecDeque<Instant>,
    starts: u64,
    exits: Vec<i32>,
}

/// One realm's worlds in the process, which stop and boot again together, as a realm's JVM did.
struct Realm {
    name: String,
    configs: Vec<deployment_config::World>,
    state: Mutex<RealmState>,
    /// Held while the realm stops or boots: the process's stop waits for either.
    busy: Mutex<()>,
    events: Sender<Event>,
    inbox: Mutex<Option<Receiver<Event>>>,
}

impl Realm {
    fn lock(&self) -> MutexGuard<'_, RealmState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn busy(&self) -> MutexGuard<'_, ()> {
        self.busy.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A world's exit, for boot `generation`: handed to the realm's supervisor. Returns at once.
    fn exit_of(&self, generation: u64) -> Arc<dyn Fn(i32) + Send + Sync> {
        let to = self.events.clone();
        Arc::new(move |status| {
            let _ = to.send(Event::Exit { generation, status });
        })
    }

    fn status(&self) -> RealmStatus {
        let s = self.lock();
        RealmStatus { name: self.name.clone(), phase: s.phase.clone(), starts: s.starts, exits: s.exits.clone() }
    }
}

/// What the realms of the process share: the deployment, the hosted engine's hubs and the bot transports.
struct Inner {
    config: DeploymentConfig,
    deployment: Deployment,
    realms: Vec<Arc<Realm>>,
    closing: AtomicBool,
    restarts: Restarts,
    /// The process's exit, for a fault no realm can hold: a realm's stop that leaves a thread behind or outlasts its
    /// bound, a panic of a realm's supervisor.
    exit: Arc<dyn Fn(i32) + Send + Sync>,
    /// The hosted engine's hubs, one a realm, the process's worlds share.
    engines: Arc<engine_links::Shared>,
    /// The bot transports and the WebSocket ports the process's worlds share.
    bots: Arc<BotTransports>,
}

/// The worlds one process of a deployment runs, live (design §8), a realm at a time: each realm's worlds stop and
/// boot again together, apart from the other realms', as each realm's JVM did under its unit.
pub struct Worlds {
    inner: Arc<Inner>,
    supervisors: Mutex<Vec<JoinHandle<()>>>,
    gauges: Arc<dyn metrics::Source>,
}

impl Worlds {
    /// [`Worlds::boot_with`] with the units' restarts.
    pub fn boot(c: DeploymentConfig, exit: Arc<dyn Fn(i32) + Send + Sync>) -> Result<Worlds, String> {
        Worlds::boot_with(c, Restarts::default(), exit)
    }

    /// The deployment's worlds booted, a realm at a time. A world that fails fast or is fenced stops its realm: every
    /// world of it with its saves, as a stop of its JVM did, then the realm boots again as `restarts` has it, the other
    /// realms ticking on. `exit` is the process's, for what no realm can hold. A realm whose first boot fails boots
    /// again as one that stopped; none booting is an error.
    pub fn boot_with(
        c: DeploymentConfig,
        restarts: Restarts,
        exit: Arc<dyn Fn(i32) + Send + Sync>,
    ) -> Result<Worlds, String> {
        let db = Database::open(c.database.clone()).map_err(|e| e.to_string())?;
        let bus: Arc<dyn Bus> = if c.memory_bus {
            Arc::new(MemoryBus::new(Mode::Live))
        } else {
            Arc::new(PgBus::new(db.clone(), Mode::Live, BUS_POLL))
        };
        let deployment = Deployment::new(db, bus, c.expiry, c.bus_retention);
        let mut names: Vec<String> = Vec::new();
        for w in &c.worlds {
            if !names.contains(&w.realm) {
                names.push(w.realm.clone());
            }
        }
        let realms = names
            .into_iter()
            .map(|name| {
                let (events, inbox) = channel();
                Arc::new(Realm {
                    configs: c.worlds.iter().filter(|w| w.realm == name).cloned().collect(),
                    name,
                    state: Mutex::new(RealmState {
                        worlds: Vec::new(),
                        process: Arc::default(),
                        generation: 0,
                        phase: Phase::Down { status: 0, why: "not booted".to_string() },
                        recent: VecDeque::new(),
                        starts: 0,
                        exits: Vec::new(),
                    }),
                    busy: Mutex::new(()),
                    events,
                    inbox: Mutex::new(Some(inbox)),
                })
            })
            .collect();
        let inner = Arc::new(Inner {
            config: c,
            deployment,
            realms,
            closing: AtomicBool::new(false),
            restarts,
            exit,
            engines: Arc::default(),
            bots: BotTransports::new(),
        });
        // The ports open with the worlds' endpoints, and the world list and cards are routed on them once every realm
        // has booted (realm_site::serve): until then their paths answer an error no cache keeps.
        inner.bots.web_sockets().await_http(&fastrsc_realm_http::PREFIXES);
        let gauges: Arc<dyn metrics::Source> = Arc::new(Gauges(Arc::downgrade(&inner)));
        let out = Worlds { inner, supervisors: Mutex::new(Vec::new()), gauges };
        let booted = (|| {
            for realm in &out.inner.config.realms {
                out.inner.deployment.define_realm(realm).map_err(|e| e.to_string())?;
            }
            let mut first = None;
            for r in &out.inner.realms {
                let _busy = r.busy();
                if let Err((status, why)) = out.inner.start(r, false) {
                    out.inner.stopped(r, status, &format!("its boot failed: {why}"));
                    first.get_or_insert(why);
                }
            }
            match first {
                Some(why) if out.inner.realms.iter().all(|r| r.lock().phase != Phase::Up) => Err(why),
                _ => Ok(()),
            }
        })();
        if let Err(e) = booted {
            out.close();
            return Err(e);
        }
        metrics::add(out.gauges.clone());
        for r in &out.inner.realms {
            let (inner, realm) = (out.inner.clone(), r.clone());
            let inbox = r.inbox.lock().unwrap_or_else(PoisonError::into_inner).take().expect("a realm's inbox");
            let supervisor = std::thread::Builder::new()
                .name(format!("realm {}", r.name))
                .spawn(move || {
                    let run =
                        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| inner.supervise(&realm, &inbox)));
                    if let Err(panic) = run {
                        let why = fastrsc_server::host::crash_reports::panic_message(&*panic);
                        eprintln!("ALERT realm {}'s supervisor panicked: {why}: the process stops", realm.name);
                        (inner.exit)(world_thread::FATAL_STATUS);
                    }
                })
                .map_err(|e| format!("realm {}'s supervisor: {e}", r.name));
            match supervisor {
                Ok(t) => out.supervisors.lock().unwrap_or_else(PoisonError::into_inner).push(t),
                Err(e) => {
                    out.close();
                    return Err(e);
                }
            }
        }
        Ok(out)
    }

    /// Every world up, a realm's in its file's order, the realms in theirs.
    pub fn worlds(&self) -> Vec<Arc<World>> {
        self.inner.realms.iter().flat_map(|r| r.lock().worlds.clone()).collect()
    }

    /// Each realm as it stands.
    pub fn realms(&self) -> Vec<RealmStatus> {
        self.inner.realms.iter().map(|r| r.status()).collect()
    }

    pub fn deployment(&self) -> &Deployment {
        &self.inner.deployment
    }

    /// The bot transports and the WebSocket ports the process's worlds share.
    pub fn bots(&self) -> &Arc<BotTransports> {
        &self.inner.bots
    }

    /// The hosted engine's hubs, one a realm.
    pub fn engines(&self) -> &Arc<engine_links::Shared> {
        &self.inner.engines
    }

    /// Whether the process is stopping.
    pub fn closing(&self) -> bool {
        self.inner.closing.load(Ordering::SeqCst)
    }

    /// Returns once every realm is down for good, or the process stops: each realm's supervisor ended.
    pub fn watch(&self) {
        let supervisors = std::mem::take(&mut *self.supervisors.lock().unwrap_or_else(PoisonError::into_inner));
        for s in supervisors {
            let _ = s.join();
        }
    }

    /// The status a process whose realms are all down for good exits with: the first realm's that its unit would
    /// start again (one past its start limit), else 2 where a realm's config was refused, else 0 or the daily
    /// shutdown's 3, as one realm's JVM exited (Server.java:246-248).
    pub fn exit_status(&self) -> i32 {
        let downs: Vec<i32> = self
            .realms()
            .into_iter()
            .filter_map(|r| match r.phase {
                Phase::Down { status, .. } => Some(status),
                _ => None,
            })
            .collect();
        downs.iter().copied().find(|&s| restarted(s)).or_else(|| downs.iter().copied().find(|&s| s == 2)).unwrap_or(0)
    }

    /// Every world stopped, last booted first: its final saves, then its instance down. A world with
    /// `stop_countdown_seconds` runs its countdown first, every world's at once. A realm stopping or booting finishes
    /// first, and none boots again.
    pub fn close(&self) {
        metrics::remove(&self.gauges);
        let inner = &self.inner;
        inner.closing.store(true, Ordering::SeqCst);
        for r in &inner.realms {
            let _ = r.events.send(Event::Close);
        }
        let _busy: Vec<MutexGuard<'_, ()>> = inner.realms.iter().map(|r| r.busy()).collect();
        let worlds: Vec<Arc<World>> = inner.realms.iter().flat_map(|r| std::mem::take(&mut r.lock().worlds)).collect();
        count_down(&worlds);
        for w in worlds.iter().rev() {
            w.close();
        }
        inner.engines.close();
        inner.bots.close();
        inner.deployment.close();
    }
}

/// Each world's stop countdown at once, waited for.
fn count_down(worlds: &[Arc<World>]) {
    std::thread::scope(|s| {
        for w in worlds {
            let w = w.clone();
            let name = format!("countdown {}", w.config.number);
            std::thread::Builder::new()
                .name(name)
                .spawn_scoped(s, move || {
                    // Without a countdown the world is closed after at once.
                    let _ = w.server.count_down_to_stop();
                })
                .expect("a countdown's thread");
        }
    });
}

impl Inner {
    fn closing(&self) -> bool {
        self.closing.load(Ordering::SeqCst)
    }

    /// Realm `r` booted as a fresh JVM of it boots, under its busy lock: its worlds' confs checked again where
    /// `check` (a refusal is status 2), a new countdown and panic window, and each world registered as a new instance
    /// of its number and booted. A world that fails to boot stops the ones booted before it: status 1.
    fn start(&self, r: &Arc<Realm>, check: bool) -> Result<(), (i32, String)> {
        if check {
            for w in &r.configs {
                let name = format!("world {} ({})", w.number, w.name);
                live_check::check(&name, &w.data_root, &w.conf, &w.overrides_map(), true).map_err(|e| (2, e.line()))?;
                live_check::data_root(&w.data_root).map_err(|e| (2, e.line()))?;
            }
        }
        let process: Arc<countdown::Process> = Arc::default();
        let generation = {
            let mut s = r.lock();
            s.generation += 1;
            s.process = process.clone();
            s.starts += 1;
            s.recent.push_back(Instant::now());
            s.generation
        };
        let exit = r.exit_of(generation);
        let mut booted: Vec<Arc<World>> = Vec::new();
        for w in &r.configs {
            match self.boot_one(w, &process, &exit) {
                Ok(world) => booted.push(Arc::new(world)),
                Err(e) => {
                    for b in booted.iter().rev() {
                        b.close();
                    }
                    self.release(r);
                    return Err((1, format!("world {} ({}): {e}", w.number, w.name)));
                }
            }
        }
        let mut s = r.lock();
        s.worlds = booted;
        s.phase = Phase::Up;
        Ok(())
    }

    /// One world registered as a new instance of its number, its heartbeat started, booted and ticking: in its slot
    /// ([`tick_slot`]) of the process's one tick clock, so that the worlds' ticks start apart within a tick and not
    /// all at once, on the cores they share.
    fn boot_one(
        &self,
        w: &deployment_config::World,
        process: &Arc<countdown::Process>,
        exit: &Arc<dyn Fn(i32) + Send + Sync>,
    ) -> Result<World, String> {
        let c = &self.config;
        let node = self.deployment.register(w.number, &w.name, &w.realm, w.take_over).map_err(|e| e.to_string())?;
        node.game_log_retention(c.game_log_retention_days);
        node.login_history_retention(c.login_history_retention_days);
        let host =
            Arc::new(Mutex::new(DeploymentHost::new(node.clone(), w.store_lanes.max(1) as usize, w.lazy_autosaves)));
        node.start_heartbeat(c.heartbeat);
        let server = match boot_server(w, process, exit.clone(), &host, &self.engines, &self.bots) {
            Ok(s) => s,
            Err(e) => {
                host.lock().unwrap_or_else(PoisonError::into_inner).close();
                node.close();
                return Err(e);
            }
        };
        let (slot, slots) = tick_slot(&c.realms, &c.worlds, w.number);
        if let Err(e) = server.start_live_ticks(slot, slots) {
            server.close();
            host.lock().unwrap_or_else(PoisonError::into_inner).close();
            node.close();
            return Err(e);
        }
        Ok(World { config: w.clone(), node, host, server })
    }

    /// What the realm's worlds shared in the process let go of once they are all stopped, as its JVM's end let go
    /// of it: its hosted engine hub, its bot transports and their endpoints, its bcrypt threads, its players per
    /// host. The realm's next boot makes its own.
    fn release(&self, r: &Realm) {
        self.engines.close_realm(&r.name);
        self.bots.close_realm(&r.name);
        world_thread::drop_hashing(&r.name);
        self.deployment.forget_realm(&r.name);
    }

    /// Realm `r` stopped as its JVM stopped (Worlds.java:154-175), under its busy lock: each world's stop countdown at
    /// once, then each stopped with its saves and its instance down, last booted first, then what the realm shared
    /// let go of. A world whose threads did not end, or a stop past [`Restarts::stop_within`], leaves the realm as no
    /// boot of it may start from: the process exits with `status` in its place, every other realm stopping with it.
    fn stop(&self, r: &Arc<Realm>, status: i32) {
        let worlds = std::mem::take(&mut r.lock().worlds);
        let (done, ended) = channel::<()>();
        let (exit, name, within) = (self.exit.clone(), r.name.clone(), self.restarts.stop_within);
        std::thread::Builder::new()
            .name(format!("realm {name} stop watchdog"))
            .spawn(move || {
                if ended.recv_timeout(within) == Err(RecvTimeoutError::Timeout) {
                    eprintln!(
                        "ALERT realm {name}'s stop has not ended within {} s: the process exits with {status} in its \
                         place",
                        within.as_secs()
                    );
                    exit(status);
                }
            })
            .expect("a realm's stop watchdog");
        count_down(&worlds);
        for w in worlds.iter().rev() {
            w.close();
        }
        self.release(r);
        drop(done);
        if worlds.iter().any(|w| w.server.left_threads_behind()) {
            eprintln!(
                "ALERT realm {}'s stop left a world's thread running: the process exits with {status} in its place",
                r.name
            );
            (self.exit)(status);
        }
    }

    /// Realm `r` stopped with `status`, for `why`: booted again after the restart delay where its unit would have
    /// started its JVM again ([`restarted`]) within the start limit, else down while the process runs.
    fn stopped(&self, r: &Realm, status: i32, why: &str) {
        let now = Instant::now();
        let mut s = r.lock();
        s.exits.push(status);
        let interval = self.restarts.interval;
        while s.recent.front().is_some_and(|&at| now.saturating_duration_since(at) >= interval) {
            s.recent.pop_front();
        }
        let line = if !restarted(status) {
            s.phase = Phase::Down { status, why: why.to_string() };
            format!("realm {} stopped with status {status} ({why}): it stays down while the process runs", r.name)
        } else if s.recent.len() >= self.restarts.burst {
            let why = format!("{why}; booted {} times within {} s", s.recent.len(), interval.as_secs());
            s.phase = Phase::Down { status, why: why.clone() };
            format!(
                "ALERT realm {} stopped with status {status} ({why}): past its start limit, it stays down while the \
                 process runs, the other realms running on",
                r.name
            )
        } else {
            let delay = self.restarts.delay;
            s.phase = Phase::Restarting { status, at: now + delay };
            format!(
                "ALERT realm {} stopped with status {status} ({why}): it boots again in {} s, the other realms running \
                 on",
                r.name,
                delay.as_secs()
            )
        };
        drop(s);
        journal::eprint(if restarted(status) { Level::Error } else { Level::Info }, &line);
    }

    /// Realm `r`'s supervisor until it is down for good or the process stops: upstream's main thread
    /// (Server.java:231-248) over its worlds, once a second, a world whose countdown has run out stopped, with its
    /// final saves and then its instance down (Server.java:320-329), and booted again as a new instance of its number
    /// when it was a restart's; the realm stopped once none is left, or once a world of it exits; and booted again as
    /// [`Inner::stopped`] has it.
    fn supervise(&self, r: &Arc<Realm>, inbox: &Receiver<Event>) {
        loop {
            let phase = r.lock().phase.clone();
            match phase {
                Phase::Down { .. } => return,
                Phase::Restarting { at, .. } => {
                    match inbox.recv_timeout(at.saturating_duration_since(Instant::now())) {
                        Ok(Event::Close) | Err(RecvTimeoutError::Disconnected) => return,
                        Ok(Event::Exit { .. }) => continue,
                        Err(RecvTimeoutError::Timeout) => {}
                    }
                    let _busy = r.busy();
                    if self.closing() {
                        return;
                    }
                    let start = r.lock().starts + 1;
                    match self.start(r, true) {
                        Ok(()) => println!(
                            "realm {} booted again (boot {start}): {}",
                            r.name,
                            r.lock()
                                .worlds
                                .iter()
                                .map(|w| format!("world {} listening on {}", w.config.number, w.server.port()))
                                .collect::<Vec<_>>()
                                .join(", ")
                        ),
                        Err((status, why)) => self.stopped(r, status, &format!("its boot failed: {why}")),
                    }
                }
                Phase::Up => match inbox.recv_timeout(WATCH) {
                    Ok(Event::Close) | Err(RecvTimeoutError::Disconnected) => return,
                    Ok(Event::Exit { generation, status }) => {
                        if generation != r.lock().generation {
                            continue;
                        }
                        let _busy = r.busy();
                        if self.closing() {
                            return;
                        }
                        self.stop(r, status);
                        self.stopped(r, status, &exit_why(status));
                    }
                    Err(RecvTimeoutError::Timeout) => {
                        let _busy = r.busy();
                        if self.closing() {
                            return;
                        }
                        if let Some(status) = self.watch_once(r) {
                            self.release(r);
                            self.stopped(r, status, "every world stopped by its countdown");
                        }
                    }
                },
            }
        }
    }

    /// One look at realm `r`'s worlds: each whose countdown has run out stopped, and booted again in its place when it
    /// was a restart's. The status the realm stops with once none is left: its countdowns' ([`countdown::Process`]).
    fn watch_once(&self, r: &Arc<Realm>) -> Option<i32> {
        let (worlds, process, generation) = {
            let s = r.lock();
            (s.worlds.clone(), s.process.clone(), s.generation)
        };
        for w in worlds {
            if self.closing() || !w.server.shutting_down() {
                continue;
            }
            let restart = w.server.restarting();
            w.close();
            let at = r.lock().worlds.iter().position(|o| Arc::ptr_eq(o, &w));
            let Some(at) = at else { continue };
            if !restart {
                r.lock().worlds.remove(at);
                continue;
            }
            match self.boot_one(&w.config, &process, &r.exit_of(generation)) {
                Ok(next) => r.lock().worlds[at] = Arc::new(next),
                Err(e) => {
                    journal::eprint(
                        Level::Error,
                        &format!("world {} ({}) could not boot again: {e}", w.config.number, w.config.name),
                    );
                    r.lock().worlds.remove(at);
                }
            }
        }
        (!self.closing() && r.lock().worlds.is_empty()).then(|| process.exit_status())
    }
}

/// Why a world's exit with `status` stopped its realm.
fn exit_why(status: i32) -> String {
    match status {
        world_thread::FATAL_STATUS => "a world failed fast".to_string(),
        world_thread::FENCED_STATUS => "a world was fenced".to_string(),
        s => format!("a world exited with {s}"),
    }
}

/// Each realm's gauges at a scrape: whether it is up, and its boots.
struct Gauges(Weak<Inner>);

impl metrics::Source for Gauges {
    fn write(&self, out: &mut Exposition) {
        let Some(inner) = self.0.upgrade() else { return };
        for r in &inner.realms {
            let s = r.status();
            let up = if s.phase == Phase::Up { 1.0 } else { 0.0 };
            out.gauge(
                "fastrsc_realm_up",
                "Whether the realm's worlds are up in this process.",
                &["realm", &s.name],
                up,
            );
            out.counter(
                "fastrsc_realm_starts_total",
                "The realm's boots in this process, its first among them.",
                &["realm", &s.name],
                s.starts as f64,
            );
        }
    }
}

/// The world's engine on a thread of its own, its store and socials the deployment's.
fn boot_server(
    w: &deployment_config::World,
    process: &Arc<countdown::Process>,
    exit: Arc<dyn Fn(i32) + Send + Sync>,
    host: &Arc<Mutex<DeploymentHost>>,
    engines: &Arc<engine_links::Shared>,
    bots: &Arc<BotTransports>,
) -> Result<Arc<WorldThread>, String> {
    let link_host = host.clone();
    let bot_host = BotHost {
        transports: bots.clone(),
        realm: w.realm.clone(),
        link_endpoint: Arc::new(move |name, port| {
            link_host.lock().unwrap_or_else(std::sync::PoisonError::into_inner).link_endpoint(name, port)
        }),
    };
    let hub_host = host.clone();
    let engine_hub: EngineHub = Arc::new(move |links, log| {
        hub_host.lock().unwrap_or_else(std::sync::PoisonError::into_inner).engine_hub(links, log);
    });
    let owners_host = host.clone();
    let hosted_owners: HostedOwners =
        Arc::new(move |log| owners_host.lock().unwrap_or_else(std::sync::PoisonError::into_inner).hosted_owners(log));
    let log = ServerLog::open(&w.log_dir, &w.name).map_err(|e| format!("the log in {}: {e}", w.log_dir.display()))?;
    let world = WorldThread::start(Boot {
        data_root: w.data_root.clone(),
        conf: w.conf.clone(),
        overrides: w.overrides_map(),
        log: Arc::new(log),
        process: process.clone(),
        exit: Some(exit.clone()),
        zone: None,
        content: Some(crate::content::installer()),
        engines: Some((engines.clone(), w.realm.clone())),
        engine_hub: Some(engine_hub),
        hosted_owners: Some(hosted_owners),
        bot_host: Some(bot_host),
    })?;
    let host = host.clone();
    // A live world's wall clock is the host's.
    let wall: Arc<dyn Fn() -> i64 + Send + Sync> = Arc::new(|| {
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
    });
    let world = Arc::new(world);
    let data_root = w.data_root.clone();
    let node = host.lock().unwrap_or_else(std::sync::PoisonError::into_inner).node().clone();
    // A panic in the world's store lanes or its bus writer fails the world fast, as one on its game thread does.
    node.fails_fast_by(world.fails_fast());
    let attaching = host.clone();
    let attached = world
        .call(move |server| {
            attaching.lock().unwrap_or_else(std::sync::PoisonError::into_inner).attach(server, &data_root, wall)
        })
        // A world that finds itself fenced stops on its own without saving anyone (GameServer.java:1437-1453).
        .and_then(|()| world.fenced_by(Arc::new(move || node.fenced()), exit));
    if let Err(e) = attached {
        world.close();
        return Err(e);
    }
    // The website's memory asks go through the store the world was just given (GameServer.java:741).
    let store = host.lock().unwrap_or_else(std::sync::PoisonError::into_inner).store().cloned();
    if let Some(store) = store {
        world.store_attached(store);
    }
    Ok(world)
}

/// What runs beside a deployment's worlds in their process.
pub trait Beside: Send + Sync {
    /// Started once every world is up: `hubs` the worlds' hosted engine hubs, by realm; `keys` the deployment's
    /// properties, their relative paths from `base`; `realms` each realm whose worlds the process runs, in order;
    /// `exit` the process's exit with a status, through its shutdown, every world stopped with its saves.
    fn start(
        &self,
        hubs: &Arc<engine_links::Shared>,
        keys: &BTreeMap<String, String>,
        base: &Path,
        realms: &[String],
        exit: Arc<dyn Fn(i32) + Send + Sync>,
    ) -> Result<(), String>;

    /// Stopped, before the worlds are: what it holds in them let go of while they still tick.
    fn stop(&self);

    /// For `fastrsc-ctl status`: each realm it serves, and what it is doing for it.
    fn status(&self) -> Vec<(String, String)> {
        Vec::new()
    }
}

pub fn main(args: &[String]) -> ExitCode {
    main_with(args, None)
}

/// The slot of world `number`'s ticks, of how many slots within its tick: a realm's worlds evenly over the realm's
/// tick, and each realm's between the others', in `realms`' order. Worlds of one tick length then tick apart, and those
/// of another drift past them, never all at once; where within the wall clock a world's ticks fall no player sees.
fn tick_slot(realms: &[String], worlds: &[deployment_config::World], number: i32) -> (i32, i32) {
    let Some(w) = worlds.iter().find(|o| o.number == number) else { return (0, 1) };
    let realm = realms.iter().position(|r| *r == w.realm).unwrap_or(0) as i32;
    let of_realm: Vec<i32> = worlds.iter().filter(|o| o.realm == w.realm).map(|o| o.number).collect();
    let place = of_realm.iter().position(|&n| n == number).unwrap_or(0) as i32;
    let spread = realms.len().max(1) as i32;
    (place * spread + realm, of_realm.len() as i32 * spread)
}

/// [`main`], with `beside` run beside the worlds. It hands the server the allocator's counts first, so every binary
/// built on it traces each tick's allocation.
/// The deployment file's keys and values.
fn deployment_keys(file: &Path) -> Result<BTreeMap<String, String>, String> {
    let text = std::fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let p = fastrsc_java::properties::Properties::load(&text)?;
    Ok(p.string_property_names().into_iter().filter_map(|k| Some((k.clone(), p.get(&k)?.to_string()))).collect())
}

pub fn main_with(args: &[String], beside: Option<Box<dyn Beside>>) -> ExitCode {
    crate::allocator::install();
    if let Some(line) = crate::cpu::refusal() {
        eprintln!("{line}");
        return ExitCode::from(2);
    }
    if args.len() != 1 {
        eprintln!("usage: fastrsc-deployment <deployment.properties>");
        return ExitCode::from(2);
    }
    let file = Path::new(&args[0]);
    let checked = DeploymentConfig::read(file).map_err(|e| e.to_string()).and_then(|config| {
        let mut each = Vec::new();
        for w in &config.worlds {
            let name = format!("world {} ({})", w.number, w.name);
            let c = live_check::check(&name, &w.data_root, &w.conf, &w.overrides_map(), true).map_err(|e| e.line())?;
            each.push((name, c));
        }
        live_check::shared_ports(&each).map_err(|e| e.line())?;
        let mut roots: Vec<&Path> = Vec::new();
        for w in &config.worlds {
            if !roots.contains(&w.data_root.as_path()) {
                roots.push(&w.data_root);
            }
        }
        for root in roots {
            live_check::data_root(root).map_err(|e| e.line())?;
        }
        let site = crate::realm_site::settings(file)?;
        Ok((config, site))
    });
    let (config, site) = match checked {
        Ok(c) => c,
        Err(line) => {
            eprintln!("{line}");
            return ExitCode::from(2);
        }
    };
    let keys = match deployment_keys(file) {
        Ok(k) => k,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(2);
        }
    };
    let restarts = match Restarts::of(&keys) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(2);
        }
    };
    let base = std::path::absolute(file).ok().and_then(|f| f.parent().map(Path::to_path_buf)).unwrap_or_default();
    match crate::ops::OpsSettings::of(&keys, &base) {
        Ok(s) => crate::ops::start(&s),
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(2);
        }
    }
    let metrics = config.metrics_listen.clone();
    let site_config = config.clone();
    let realms: Vec<String> = {
        let mut r: Vec<String> = Vec::new();
        for w in &config.worlds {
            if !r.contains(&w.realm) {
                r.push(w.realm.clone());
            }
        }
        r
    };
    // A world that fails fast has written whom it could; its realm stops, the realm's other worlds with their saves
    // (Main.java:42-44), and boots again. What no realm can hold exits the process, every realm stopping.
    // deploy/fastrsc.service stops the process for at most 900 s.
    let shutdown = crate::shutdown::Shutdown::start(Duration::from_secs(870));
    let worlds = match Worlds::boot_with(config, restarts, shutdown.exits()) {
        Ok(w) => Arc::new(w),
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(1);
        }
    };
    let beside: Option<Arc<dyn Beside>> = beside.map(Arc::from);
    if let Some(b) = &beside {
        let started = b.start(worlds.engines(), &keys, &base, &realms, shutdown.exits());
        if let Err(e) = started {
            eprintln!("{e}");
            worlds.close();
            return ExitCode::from(2);
        }
    }
    // A stop of the process saves every player, a deliberate deviation (design §2, U21).
    {
        let (worlds, beside) = (worlds.clone(), beside.clone());
        shutdown.closing(move || {
            if let Some(b) = &beside {
                b.stop();
            }
            worlds.close();
        });
    }
    shutdown.on_signals();
    crate::ops::worlds(&worlds);
    if let Some(b) = &beside {
        crate::ops::beside(b);
    }
    for w in worlds.worlds() {
        println!("world {} ({}) listening on {}", w.config.number, w.config.name, w.server.port());
    }
    // The routes' ports stay open while the process runs, a realm's restart among it.
    let _site = match crate::realm_site::serve(&worlds, &site_config, &site) {
        Ok(ports) => ports,
        Err(e) => {
            eprintln!("{e}");
            worlds.close();
            return ExitCode::from(1);
        }
    };
    // The endpoint serves until the process ends; one that cannot listen is logged, and the worlds run on without it.
    let _metrics = match MetricsEndpoint::start(&metrics) {
        Ok(Some(endpoint)) => {
            println!("metrics on {metrics}/metrics");
            Some(endpoint)
        }
        Ok(None) => None,
        Err(e) => {
            journal::eprint(Level::Error, &format!("ERROR: the metrics endpoint at {metrics} is not started: {e}"));
            None
        }
    };
    // Every realm down for good, none to boot again: the process exits (Server.java:246-248), with the status its
    // unit starts again where a realm went past its start limit.
    worlds.watch();
    if worlds.closing() {
        // The shutdown thread exits the process.
        loop {
            std::thread::park();
        }
    }
    println!("Exiting server process...");
    ExitCode::from(worlds.exit_status() as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world(number: i32, realm: &str) -> deployment_config::World {
        deployment_config::World {
            number,
            name: number.to_string(),
            realm: realm.to_string(),
            data_root: std::path::PathBuf::new(),
            conf: String::new(),
            overrides: Vec::new(),
            take_over: false,
            store_lanes: 1,
            log_dir: std::path::PathBuf::new(),
            lazy_autosaves: false,
        }
    }

    /// Where within its tick each world starts its ticks, as a fraction of the tick.
    fn phases(realms: &[&str], worlds: &[(i32, &str)]) -> Vec<(i32, f64)> {
        let realms: Vec<String> = realms.iter().map(|r| r.to_string()).collect();
        let worlds: Vec<_> = worlds.iter().map(|&(n, r)| world(n, r)).collect();
        worlds
            .iter()
            .map(|w| {
                let (slot, slots) = tick_slot(&realms, &worlds, w.number);
                (w.number, f64::from(slot) / f64::from(slots))
            })
            .collect()
    }

    #[test]
    fn a_realms_worlds_spread_over_its_whole_tick_and_the_realms_between_one_another() {
        let five = |r, from| (from..from + 5).map(move |n| (n, r));
        let worlds: Vec<_> = five("radium", 1).chain(five("kimchi", 1001)).collect();
        assert_eq!(
            phases(&["radium", "kimchi"], &worlds),
            vec![
                (1, 0.0),
                (2, 0.2),
                (3, 0.4),
                (4, 0.6),
                (5, 0.8),
                (1001, 0.1),
                (1002, 0.3),
                (1003, 0.5),
                (1004, 0.7),
                (1005, 0.9),
            ]
        );
    }

    #[test]
    fn realms_of_other_sizes_each_spread_over_their_own_tick() {
        let worlds = [(1, "a"), (2, "a"), (3, "b"), (4, "b"), (5, "b"), (6, "b")];
        assert_eq!(
            phases(&["a", "b"], &worlds),
            vec![(1, 0.0), (2, 0.5), (3, 0.125), (4, 0.375), (5, 0.625), (6, 0.875)]
        );
    }

    #[test]
    fn a_world_alone_ticks_at_the_start_of_its_tick() {
        assert_eq!(phases(&["radium"], &[(1, "radium")]), vec![(1, 0.0)]);
    }
}
