//! `fastrsc.server.ops.WorldMetrics`: one world's numbers for the metrics endpoint. The game thread records a tick's
//! duration and the players online once a tick, and a login's answer, a save's completion, a join and a leave as each
//! happens: an atomic add or store each, none of which waits. The endpoint reads them on its own thread.

use super::exposition::Exposition;
use super::histogram::Histogram;
use super::metrics::{self, Source};
use crate::protocol::client_profile::Family;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicI32, AtomicI64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

/// A live tick's duration, in seconds: the 430 and 640 ms ticks among the bounds.
pub const TICK_BOUNDS: [f64; 12] = [0.005, 0.01, 0.025, 0.05, 0.1, 0.2, 0.32, 0.43, 0.64, 1.0, 2.0, 5.0];
/// A save from the pass that asks for it to its completion on the game thread, in seconds.
pub const SAVE_BOUNDS: [f64; 13] = [0.002, 0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1.0, 2.5, 5.0, 10.0, 30.0];

/// How a save ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Saved {
    Written,
    Unreachable,
    SessionLost,
    Failed,
}

impl Saved {
    pub const VALUES: [Saved; 4] = [Saved::Written, Saved::Unreachable, Saved::SessionLost, Saved::Failed];

    fn name(self) -> &'static str {
        match self {
            Saved::Written => "written",
            Saved::Unreachable => "unreachable",
            Saved::SessionLost => "session_lost",
            Saved::Failed => "failed",
        }
    }
}

/// `BotTransport.LinkTotals`: the bot transport's open links together, as its host reads them.
#[derive(Clone, Copy, Debug, Default)]
pub struct LinkTotals {
    pub links: i32,
    pub channels: i32,
    pub channels_max: i32,
    pub opens_in_flight: i32,
    pub queue_peak_max: i64,
    pub writing_nanos_max: i64,
    pub since_write_nanos_max: i64,
    pub read_bytes: i64,
    pub written_bytes: i64,
}

type Read<T> = Mutex<Option<Box<dyn Fn() -> T + Send + Sync>>>;

/// Every world's metrics registered in this process, which a realm's totals are summed from.
static REGISTERED: Mutex<Vec<Arc<WorldMetrics>>> = Mutex::new(Vec::new());

pub struct WorldMetrics {
    world: String,
    realm: String,
    name: String,
    ticks: Histogram,
    late: AtomicI64,
    skipped: AtomicI64,
    online: AtomicI32,
    families: Vec<AtomicI32>,
    logins: AtomicI64,
    refusals: Vec<AtomicI64>,
    login_queue: AtomicI32,
    saves: Histogram,
    save_outcomes: Vec<AtomicI64>,
    saves_waiting: AtomicI32,
    saves_failing: AtomicI32,
    not_built: AtomicI64,
    unreachable: AtomicI64,
    plugin_exceptions: AtomicI64,
    engine_exceptions: AtomicI64,
    /// The world's open connections, TCP then WebSocket; read at each scrape.
    connections: Read<[i32; 2]>,
    bot_links: Read<Option<LinkTotals>>,
    /// The audit log's lines, bytes and failed writes so far; read at each scrape.
    audit: Read<[i64; 3]>,
}

impl WorldMetrics {
    /// `world` the world's number, as its `world_number` has it; `realm` the realm whose rules it runs; `name` its
    /// `server_name`.
    pub fn new(world: i32, realm: &str, name: &str) -> WorldMetrics {
        WorldMetrics {
            world: world.to_string(),
            realm: realm.to_string(),
            name: name.to_string(),
            ticks: Histogram::new(&TICK_BOUNDS),
            late: AtomicI64::new(0),
            skipped: AtomicI64::new(0),
            online: AtomicI32::new(0),
            families: Family::VALUES.iter().map(|_| AtomicI32::new(0)).collect(),
            logins: AtomicI64::new(0),
            refusals: (0..256).map(|_| AtomicI64::new(0)).collect(),
            login_queue: AtomicI32::new(0),
            saves: Histogram::new(&SAVE_BOUNDS),
            save_outcomes: Saved::VALUES.iter().map(|_| AtomicI64::new(0)).collect(),
            saves_waiting: AtomicI32::new(0),
            saves_failing: AtomicI32::new(0),
            not_built: AtomicI64::new(0),
            unreachable: AtomicI64::new(0),
            plugin_exceptions: AtomicI64::new(0),
            engine_exceptions: AtomicI64::new(0),
            connections: Mutex::new(None),
            bot_links: Mutex::new(None),
            audit: Mutex::new(None),
        }
    }

    pub fn audit(&self, counts: Box<dyn Fn() -> [i64; 3] + Send + Sync>) {
        *self.audit.lock().unwrap_or_else(PoisonError::into_inner) = Some(counts);
    }

    /// Shown at the endpoint from now on.
    pub fn register(self: &Arc<Self>) {
        let mut all = REGISTERED.lock().unwrap_or_else(PoisonError::into_inner);
        if !all.iter().any(|w| Arc::ptr_eq(w, self)) {
            all.push(self.clone());
        }
        drop(all);
        metrics::add(self.clone() as Arc<dyn Source>);
    }

    pub fn deregister(self: &Arc<Self>) {
        metrics::remove(&(self.clone() as Arc<dyn Source>));
        REGISTERED.lock().unwrap_or_else(PoisonError::into_inner).retain(|w| !Arc::ptr_eq(w, self));
    }

    pub fn realm(&self) -> &str {
        &self.realm
    }

    /// A live tick ran for `nanos`.
    pub fn tick(&self, nanos: i64, players_online: i32) {
        self.ticks.record(nanos);
        self.online.store(players_online, Ordering::Relaxed);
    }

    /// A live tick was late: the next one started more than a tenth of a tick after it was due (`LiveTicks`).
    pub fn late(&self) {
        self.late.fetch_add(1, Ordering::Relaxed);
    }

    /// The live driver skipped `count` ticks it fell behind by.
    pub fn skipped(&self, count: i64) {
        self.skipped.fetch_add(count, Ordering::Relaxed);
    }

    pub fn late_count(&self) -> i64 {
        self.late.load(Ordering::Relaxed)
    }

    pub fn skipped_count(&self) -> i64 {
        self.skipped.load(Ordering::Relaxed)
    }

    pub fn joined(&self, family: Family) {
        self.families[family.ordinal()].fetch_add(1, Ordering::Relaxed);
    }

    pub fn left(&self, family: Family) {
        self.families[family.ordinal()].fetch_sub(1, Ordering::Relaxed);
    }

    /// A login answered with `response`; `loads` when the player goes on to join.
    pub fn login_answered(&self, response: i32, loads: bool) {
        if loads {
            self.logins.fetch_add(1, Ordering::Relaxed);
        } else {
            self.refusals[(response & 0xFF) as usize].fetch_add(1, Ordering::Relaxed);
        }
    }

    /// Logins waiting for the lane, and the one it runs.
    pub fn login_queue(&self, length: i32) {
        self.login_queue.store(length, Ordering::Relaxed);
    }

    pub fn saved(&self, nanos: i64, outcome: Saved) {
        self.saves.record(nanos);
        self.save_outcomes[outcome as usize].fetch_add(1, Ordering::Relaxed);
    }

    /// Saves the database was out of reach for, to be written again.
    pub fn saves_waiting(&self, count: i32) {
        self.saves_waiting.store(count, Ordering::Relaxed);
    }

    /// Characters whose save the store refused for a reason other than an outage, being asked again.
    pub fn saves_failing(&self, count: i32) {
        self.saves_failing.store(count, Ordering::Relaxed);
    }

    pub fn not_built_contained(&self) {
        self.not_built.fetch_add(1, Ordering::Relaxed);
    }

    /// A guard no caller should take (`Unreachable`) that was reached, contained.
    pub fn unreachable_contained(&self) {
        self.unreachable.fetch_add(1, Ordering::Relaxed);
    }

    pub fn unreachable_count(&self) -> i64 {
        self.unreachable.load(Ordering::Relaxed)
    }

    /// A content plugin or block that threw, logged and gone past as upstream's handler does.
    pub fn plugin_exception(&self) {
        self.plugin_exceptions.fetch_add(1, Ordering::Relaxed);
    }

    /// An engine event, a player's stage or a view update that threw, logged and gone past.
    pub fn engine_exception(&self) {
        self.engine_exceptions.fetch_add(1, Ordering::Relaxed);
    }

    pub fn connections(&self, tcp_and_web_socket: Box<dyn Fn() -> [i32; 2] + Send + Sync>) {
        *self.connections.lock().unwrap_or_else(PoisonError::into_inner) = Some(tcp_and_web_socket);
    }

    /// The bot transport's open links together.
    pub fn bot_links(&self, links: Box<dyn Fn() -> Option<LinkTotals> + Send + Sync>) {
        *self.bot_links.lock().unwrap_or_else(PoisonError::into_inner) = Some(links);
    }

    pub fn online(&self) -> i32 {
        self.online.load(Ordering::Relaxed)
    }

    pub fn ticks(&self) -> i64 {
        self.ticks.count()
    }

    pub fn logins_accepted(&self) -> i64 {
        self.logins.load(Ordering::Relaxed)
    }

    pub fn refusals(&self, code: i32) -> i64 {
        self.refusals[(code & 0xFF) as usize].load(Ordering::Relaxed)
    }

    pub fn saved_count(&self, outcome: Saved) -> i64 {
        self.save_outcomes[outcome as usize].load(Ordering::Relaxed)
    }

    pub fn not_built_count(&self) -> i64 {
        self.not_built.load(Ordering::Relaxed)
    }

    pub fn plugin_exceptions(&self) -> i64 {
        self.plugin_exceptions.load(Ordering::Relaxed)
    }

    pub fn engine_exceptions(&self) -> i64 {
        self.engine_exceptions.load(Ordering::Relaxed)
    }

    fn labels(&self) -> [&str; 4] {
        ["world", &self.world, "realm", &self.realm]
    }

    fn with<'a>(&'a self, key: &'a str, value: &'a str) -> [&'a str; 6] {
        ["world", &self.world, "realm", &self.realm, key, value]
    }
}

fn read<T>(r: &Read<T>, none: T) -> T {
    match &*r.lock().unwrap_or_else(PoisonError::into_inner) {
        Some(f) => f(),
        None => none,
    }
}

impl Source for WorldMetrics {
    fn write(&self, out: &mut Exposition) {
        let labels = self.labels();
        out.gauge(
            "fastrsc_world_info",
            "A world of this JVM: its number, realm and name.",
            &["world", &self.world, "realm", &self.realm, "name", &self.name],
            1.0,
        );
        self.ticks.write(out, "fastrsc_tick_seconds", "Live ticks' durations on the game thread.", &labels);
        out.counter(
            "fastrsc_ticks_late_total",
            "Ticks after which the next started more than a tenth of a tick after it was due.",
            &labels,
            self.late.load(Ordering::Relaxed) as f64,
        );
        out.counter(
            "fastrsc_ticks_skipped_total",
            "Ticks skipped because the world fell whole ticks behind.",
            &labels,
            self.skipped.load(Ordering::Relaxed) as f64,
        );
        out.gauge(
            "fastrsc_players_online",
            "Players in the world list, as of the last tick.",
            &labels,
            f64::from(self.online.load(Ordering::Relaxed)),
        );
        for f in Family::VALUES {
            let n = self.families[f.ordinal()].load(Ordering::Relaxed);
            if n != 0 {
                let family = fastrsc_java::string::to_lower_case(f.name());
                out.gauge(
                    "fastrsc_players_by_family",
                    "Players in the world list by client family.",
                    &self.with("family", &family),
                    f64::from(n),
                );
            }
        }
        let c = read(&self.connections, [0, 0]);
        out.gauge(
            "fastrsc_connections",
            "Open connections, by transport.",
            &self.with("transport", "tcp"),
            f64::from(c[0]),
        );
        out.gauge(
            "fastrsc_connections",
            "Open connections, by transport.",
            &self.with("transport", "websocket"),
            f64::from(c[1]),
        );
        if let Some(l) = read(&self.bot_links, None) {
            out.gauge("fastrsc_bot_links", "Open bot transport links.", &labels, f64::from(l.links));
            out.gauge(
                "fastrsc_bot_link_channels",
                "Channels on the open bot transport links.",
                &labels,
                f64::from(l.channels),
            );
            out.gauge(
                "fastrsc_bot_link_channels_max",
                "The most channels on one open bot transport link.",
                &labels,
                f64::from(l.channels_max),
            );
            out.gauge(
                "fastrsc_bot_link_opens_in_flight",
                "Opens not yet answered on the open bot transport links.",
                &labels,
                f64::from(l.opens_in_flight),
            );
            out.gauge(
                "fastrsc_bot_link_queue_peak_bytes",
                "The most any open bot transport link has had waiting to be written since it opened.",
                &labels,
                l.queue_peak_max as f64,
            );
            out.gauge(
                "fastrsc_bot_link_write_seconds_max",
                "The longest any open bot transport link's write under way has taken; 0 for none.",
                &labels,
                l.writing_nanos_max as f64 / 1e9,
            );
            out.gauge(
                "fastrsc_bot_link_since_write_seconds_max",
                "The longest since any open bot transport link's last write ended.",
                &labels,
                l.since_write_nanos_max as f64 / 1e9,
            );
            out.counter(
                "fastrsc_bot_link_read_bytes_total",
                "Bytes the bot transport's links have read.",
                &labels,
                l.read_bytes as f64,
            );
            out.counter(
                "fastrsc_bot_link_written_bytes_total",
                "Bytes the bot transport's links have written, as sent.",
                &labels,
                l.written_bytes as f64,
            );
        }
        out.counter(
            "fastrsc_logins_total",
            "Logins answered with a success and loaded.",
            &labels,
            self.logins.load(Ordering::Relaxed) as f64,
        );
        for code in 0..256 {
            let n = self.refusals[code].load(Ordering::Relaxed);
            if n != 0 {
                let code = code.to_string();
                out.counter(
                    "fastrsc_login_refusals_total",
                    "Logins refused, by the answer's code (upstream's LoginResponse).",
                    &self.with("code", &code),
                    n as f64,
                );
            }
        }
        out.gauge(
            "fastrsc_login_queue",
            "Logins waiting for the login lane, with the one it runs.",
            &labels,
            f64::from(self.login_queue.load(Ordering::Relaxed)),
        );
        self.saves.write(out, "fastrsc_save_seconds", "Saves from the pass that asks to their completion.", &labels);
        for s in Saved::VALUES {
            out.counter(
                "fastrsc_saves_total",
                "Saves completed, by outcome.",
                &self.with("outcome", s.name()),
                self.save_outcomes[s as usize].load(Ordering::Relaxed) as f64,
            );
        }
        out.gauge(
            "fastrsc_saves_waiting",
            "Saves the database was out of reach for, waiting to be written again.",
            &labels,
            f64::from(self.saves_waiting.load(Ordering::Relaxed)),
        );
        out.gauge(
            "fastrsc_saves_failing",
            "Characters whose save fails for a reason other than an outage, asked again: each is at its last save \
             until one goes through.",
            &labels,
            f64::from(self.saves_failing.load(Ordering::Relaxed)),
        );
        let a = read(&self.audit, [0, 0, 0]);
        out.counter("fastrsc_audit_lines_total", "Lines written to the world's audit log.", &labels, a[0] as f64);
        out.counter(
            "fastrsc_audit_bytes_total",
            "Bytes written to the world's audit log, uncompressed.",
            &labels,
            a[1] as f64,
        );
        out.counter(
            "fastrsc_audit_write_failures_total",
            "Writes of the audit log that failed, each losing its lines.",
            &labels,
            a[2] as f64,
        );
        out.counter(
            "fastrsc_not_built_contained_total",
            "Actions that reached something fastrsc has not built, contained.",
            &labels,
            self.not_built.load(Ordering::Relaxed) as f64,
        );
        out.counter(
            "fastrsc_unreachable_contained_total",
            "Actions that reached a guard no caller should take, contained.",
            &labels,
            self.unreachable.load(Ordering::Relaxed) as f64,
        );
        out.counter(
            "fastrsc_exceptions_contained_total",
            "Exceptions logged and gone past, by where they were thrown.",
            &self.with("kind", "plugin"),
            self.plugin_exceptions.load(Ordering::Relaxed) as f64,
        );
        out.counter(
            "fastrsc_exceptions_contained_total",
            "Exceptions logged and gone past, by where they were thrown.",
            &self.with("kind", "engine"),
            self.engine_exceptions.load(Ordering::Relaxed) as f64,
        );
    }
}

/// Each realm's players across its worlds in this process.
pub fn write_realms(out: &mut Exposition) {
    let mut online: BTreeMap<String, i32> = BTreeMap::new();
    for w in REGISTERED.lock().unwrap_or_else(PoisonError::into_inner).iter() {
        *online.entry(w.realm.clone()).or_insert(0) += w.online();
    }
    for (realm, n) in online {
        out.gauge(
            "fastrsc_realm_players_online",
            "Players across the realm's worlds in this JVM.",
            &["realm", &realm],
            f64::from(n),
        );
    }
}
