//! `fastrsc.backbone.WorldNode`: one booted world's place in its deployment: its number, name and realm, the
//! instance this boot holds, and its endpoint on the bus. Its heartbeat keeps the instance up; a heartbeat that finds
//! the instance down (reaped while this world could not reach the database, or replaced by a newer boot) fences the
//! world, which must then stop without saving anyone.
//!
//! A live heartbeat reaps nobody for one expiry after its world boots, and again after each beat of its own that
//! comes late: a world that could not reach the database for a while cannot tell whether the others could, and after
//! an outage of the database itself every instance's heartbeat is stale at once. Each world back from it refreshes its
//! own before any judges another, so they all resume. A world cut off alone is still reaped by the others, whose beats
//! never stopped, and then finds itself fenced.
//!
//! The heartbeat runs on a thread of its own and a connection of its own, outside the pool, opened again at the first
//! beat after the server ended it: each world's first beat back then comes within a beat of the database answering
//! again, which the grace relies on.
//!
//! While its heartbeat beats live, the world's place in the deployment is on the process's metrics endpoint
//! ([`Node::metrics`], WorldNode.java:294-306).

use crate::bus::endpoint::{Endpoint, Log};
use crate::database::{Database, Line};
use crate::deployment::{Deployment, seconds};
use crate::outage::Outage;
use crate::partitions::{self, DAY};
use crate::sql::{P, get};
use fastrsc_server::ops::exposition::Exposition;
use fastrsc_server::ops::metrics::Source;
use fastrsc_server::persist::StoreError;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, Weak};
use std::time::{Duration, Instant};

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// What the metrics endpoint shows of a world's place in the deployment, while its heartbeat beats live.
#[derive(Clone, Debug, PartialEq)]
pub struct Metrics {
    /// `fastrsc_database_up`: whether the world's last heartbeat reached the database.
    pub database_up: bool,
    /// `fastrsc_heartbeat_age_seconds`.
    pub heartbeat_age_seconds: f64,
    /// `fastrsc_fenced`.
    pub fenced: bool,
    /// `fastrsc_worlds_reaped_total`.
    pub worlds_reaped_total: u64,
    /// `fastrsc_bus_lag_messages` and `fastrsc_bus_lag_seconds`, at the last heartbeat.
    pub bus_lag_messages: i64,
    pub bus_lag_seconds: f64,
    /// `fastrsc_bus_backlog_bytes`: what the world has posted that its bus writer has not written ([`Endpoint::backlog`]).
    pub bus_backlog_bytes: usize,
}

/// What runs after each beat.
type AfterBeat = Arc<dyn Fn() + Send + Sync>;

pub use crate::bus::endpoint::Bug;

/// The partitions' upkeep's state, under its lock: whether a pass runs, whether another was asked for while it ran,
/// and the wall clock's day the last pass began in: [`NO_DAY`] for none or for a pass without the clock, and again
/// after one could not reach the database.
struct Upkeep {
    upkeeping: bool,
    again: bool,
    day: i64,
}

/// The upkeep's day before its first pass, for a pass without the wall clock, and after one could not reach the
/// database: with no clock, only a due beat passes.
const NO_DAY: i64 = i64::MIN;

fn upkeep_day(seconds: Option<i64>) -> i64 {
    seconds.map_or(NO_DAY, |s| s.div_euclid(DAY))
}

/// The heartbeat's own: its connection, its count of beats, and when its last beat went through and before when it
/// reaps nobody, on the monotonic clock.
struct Beat {
    line: Arc<Line>,
    beats: u64,
    last_beat: Instant,
}

/// What the live beats have asked of their follow-up thread: the count of the last beat that reached the database.
struct Follow {
    due: u64,
}

struct State {
    log: Mutex<Log>,
    beat: Mutex<Beat>,
    /// Wakes the follow-up thread at a beat that reached the database, at a fence and at a close.
    follow: (Mutex<Follow>, Condvar),
    following: Mutex<Option<std::thread::JoinHandle<()>>>,
    fenced: AtomicBool,
    closed: AtomicBool,
    /// Wakes the heartbeat's sleep at a close.
    wake: (Mutex<()>, Condvar),
    beating: Mutex<Option<std::thread::JoinHandle<()>>>,
    outage: Outage,
    /// The live heartbeat's interval; none while the world beats only when its host asks.
    every: Mutex<Option<Duration>>,
    /// Before this a live heartbeat reaps nobody.
    reap_from: Mutex<Instant>,
    reaching: AtomicBool,
    last_beat_seen: Mutex<Instant>,
    reaped_total: AtomicU64,
    after_beats: Mutex<Vec<(u64, AfterBeat)>>,
    after_beat_numbers: AtomicU64,
    bus_lag_messages: AtomicI64,
    bus_lag_seconds: Mutex<f64>,
    /// The world's wall clock (ms), once its store has booted: the days `game_log`'s partitions are of.
    wall_clock: Mutex<Option<Arc<dyn Fn() -> i64 + Send + Sync>>>,
    game_log_retention: Mutex<Option<i32>>,
    login_history_retention: Mutex<Option<i32>>,
    upkeep: Mutex<Upkeep>,
    /// The world's fail-fast, once its host gives it; the alert alone until then.
    bug: Mutex<Option<Bug>>,
    /// The node on the metrics endpoint while its heartbeat beats live.
    source: Mutex<Option<Arc<dyn Source>>>,
}

/// One booted world's place in its deployment. Each copy is the same node.
#[derive(Clone)]
pub struct Node {
    pub deployment: Deployment,
    pub number: i32,
    pub name: String,
    pub realm: String,
    /// The realm's id in the schema (`realms.id`).
    pub realm_id: i16,
    pub instance: i64,
    pub endpoint: Arc<dyn Endpoint>,
    state: Arc<State>,
}

impl Node {
    pub(crate) fn new(
        deployment: Deployment,
        number: i32,
        name: &str,
        realm: &str,
        realm_id: i16,
        instance: i64,
        endpoint: Arc<dyn Endpoint>,
    ) -> Node {
        let line = deployment.db().line("heartbeat", None);
        let now = Instant::now();
        let state = Arc::new(State {
            log: Mutex::new(Arc::new(|line| eprintln!("{line}"))),
            beat: Mutex::new(Beat { line, beats: 0, last_beat: now }),
            follow: (Mutex::new(Follow { due: 0 }), Condvar::new()),
            following: Mutex::new(None),
            fenced: AtomicBool::new(false),
            closed: AtomicBool::new(false),
            wake: (Mutex::new(()), Condvar::new()),
            beating: Mutex::new(None),
            outage: Outage::stderr(&format!("heartbeat of world {number}")),
            every: Mutex::new(None),
            reap_from: Mutex::new(now),
            reaching: AtomicBool::new(true),
            last_beat_seen: Mutex::new(now),
            reaped_total: AtomicU64::new(0),
            after_beats: Mutex::new(Vec::new()),
            after_beat_numbers: AtomicU64::new(0),
            bus_lag_messages: AtomicI64::new(0),
            bus_lag_seconds: Mutex::new(0.0),
            wall_clock: Mutex::new(None),
            game_log_retention: Mutex::new(None),
            login_history_retention: Mutex::new(None),
            upkeep: Mutex::new(Upkeep { upkeeping: false, again: false, day: NO_DAY }),
            bug: Mutex::new(None),
            source: Mutex::new(None),
        });
        Node {
            deployment,
            number,
            name: name.to_string(),
            realm: realm.to_string(),
            realm_id,
            instance,
            endpoint,
            state,
        }
    }

    pub fn db(&self) -> &Database {
        self.deployment.db()
    }

    /// A line for the world's log.
    pub fn log_line(&self, line: &str) {
        let log = lock(&self.state.log).clone();
        log(line);
    }

    /// Where the world's backbone logs: standard error until the world has booted, then the world's log.
    pub fn set_log(&self, log: Log) {
        *lock(&self.state.log) = log.clone();
        self.state.outage.log(log);
    }

    /// The world's wall clock in ms, which the partitions' upkeep keeps `game_log`'s days by; given as its store
    /// boots, when a live world's upkeep makes today's partition at once, before any line can be written.
    pub fn wall_clock(&self, ms: Arc<dyn Fn() -> i64 + Send + Sync>) {
        *lock(&self.state.wall_clock) = Some(ms);
        if lock(&self.state.every).is_some() {
            self.upkeep(true);
        }
    }

    /// `game_log_retention_days`: how many days before today the partitions' upkeep keeps; none keeps every day.
    pub fn game_log_retention(&self, days: Option<i32>) {
        *lock(&self.state.game_log_retention) = days;
    }

    /// `login_history_retention_days`: how many days the login history keeps; none keeps every month.
    pub fn login_history_retention(&self, days: Option<i32>) {
        *lock(&self.state.login_history_retention) = days;
    }

    /// Whether this instance has been declared down: nothing it writes is accepted any more.
    pub fn fenced(&self) -> bool {
        self.state.fenced.load(Ordering::SeqCst) || self.endpoint.fenced()
    }

    /// The world's fail-fast, for a programming bug its store's lanes or its bus writer find: a panic there.
    pub fn fails_fast_by(&self, bug: Bug) {
        *lock(&self.state.bug) = Some(bug.clone());
        self.endpoint.fails_fast_by(bug);
    }

    /// A programming bug off the game thread: the world fails fast, or before its host gave it a fail-fast, the alert
    /// is logged.
    pub fn bug(&self, why: String) {
        let bug = lock(&self.state.bug).clone();
        match bug {
            Some(bug) => bug(why),
            None => self.log_line(&format!("ALERT a programming bug off the game thread: {why}")),
        }
    }

    /// One heartbeat: this instance's, then a sweep that reaps every other instance whose heartbeat has gone stale,
    /// and every hundredth beat the bus's pruning. A live heartbeat sweeps only once its world has beaten on time for
    /// an expiry, and hands the rest to its follow-up thread ([`Node::follow_up`]), which waits on other connections
    /// and locks than the beat's. The worlds this beat reaped.
    pub fn heartbeat(&self) -> Result<Vec<i32>, StoreError> {
        let (number, instance) = (self.number, self.instance);
        let live = lock(&self.state.every).is_some();
        // Where this world's bus reader has read to, which holds back the prune's drops (`pg_bus::prune`).
        let read = match self.endpoint.read_through() {
            through if through >= 0 => P::Long(through),
            _ => P::NullLong,
        };
        let beat = lock(&self.state.beat);
        let up = beat.line.lock().tx(|c| {
            // A beat lost to a crash of the database is a second older, against an expiry of many (docs/schema.md
            // §5, decision 5): it commits without waiting for the flush.
            c.update("SET LOCAL synchronous_commit = off", &[])?;
            Ok(c.update(
                "UPDATE worlds SET heartbeat = now(), bus_read = ? WHERE number = ? AND instance = ? AND up",
                &[read.clone(), P::Int(number), P::Long(instance)],
            )? == 1)
        })?;
        if !up {
            self.state.fenced.store(true, Ordering::SeqCst);
            return Ok(Vec::new());
        }
        drop(beat);
        if !live {
            self.after_beat();
        }
        let mut beat = lock(&self.state.beat);
        let interval = *lock(&self.state.every);
        let now = Instant::now();
        let since = now.duration_since(beat.last_beat);
        if let Some(i) = interval
            && since > i * 3 / 2
        {
            *lock(&self.state.reap_from) = now + self.deployment.expiry();
            self.state.outage.line(&format!(
                "beat again after {} s: reaping no world for the next {} s, so that every world back from the same outage beats first",
                since.as_secs(),
                self.deployment.expiry().as_secs()
            ));
        }
        beat.last_beat = now;
        let reaped =
            if interval.is_none() || now >= *lock(&self.state.reap_from) { self.reap(&mut beat)? } else { Vec::new() };
        self.state.reaped_total.fetch_add(reaped.len() as u64, Ordering::SeqCst);
        beat.beats += 1;
        let beats = beat.beats;
        if live {
            drop(beat);
            let (m, wake) = &self.state.follow;
            lock(m).due = beats;
            wake.notify_all();
            return Ok(reaped);
        }
        if beats.is_multiple_of(100) && self.deployment.bus().in_database() {
            self.prune(&beat.line)?;
        }
        Ok(reaped)
    }

    /// What runs after each beat that reached the database ([`Node::after_each_beat`]).
    fn after_beat(&self) {
        let after: Vec<_> = lock(&self.state.after_beats).iter().map(|(_, f)| f.clone()).collect();
        for f in after {
            f();
        }
    }

    fn prune(&self, line: &Line) -> Result<(), StoreError> {
        let keep = self.deployment.bus_retention();
        line.lock().tx(|c| Ok(crate::bus::pg_bus::prune(c, keep)?)).map(|_| ())
    }

    /// Live: what the beats after `done` up to `beats` start, on the follow-up thread's own connection: what runs
    /// after each beat, the bus's pruning if one of them was a hundredth, a pass of the partitions' upkeep if one was
    /// the first of a hundred or the wall clock's day has changed, and the bus's lag. A beat while this runs is
    /// followed up after it, with every other beat since.
    fn follow_up(&self, line: &Line, done: u64, beats: u64) -> Result<(), StoreError> {
        let any = |rem: u64| (done + 1..=beats).any(|b| b % 100 == rem);
        self.after_beat();
        let pg = self.deployment.bus().in_database();
        if pg && any(0) {
            self.prune(line)?;
        }
        self.upkeep(any(1));
        if pg {
            self.bus_lag(line)?;
        }
        Ok(())
    }

    /// Live: follows the beats up until the node closes or the world is fenced, an outage left to the beats to log.
    fn follow_live(&self, line: &Line) {
        let stopped = || self.state.closed.load(Ordering::SeqCst) || self.state.fenced.load(Ordering::SeqCst);
        let mut done = 0;
        loop {
            let beats = {
                let (m, wake) = &self.state.follow;
                let mut f = lock(m);
                while f.due == done && !stopped() {
                    f = wake.wait(f).unwrap_or_else(std::sync::PoisonError::into_inner);
                }
                if stopped() {
                    return;
                }
                f.due
            };
            if let Err(e) = self.follow_up(line, done, beats)
                && !Outage::out_of_reach(&e)
            {
                self.state.outage.line(&format!("a beat's follow-up failed: {e}"));
            }
            done = beats;
        }
    }

    /// A pass of the partitions' upkeep on a thread of its own, so a closed day's index, which reads the whole day,
    /// never holds up a beat: when `due`, or when the wall clock's day has changed since the last pass began. One
    /// asked for while one runs follows it.
    fn upkeep(&self, due: bool) {
        let day = upkeep_day(self.wall_seconds());
        {
            let mut u = lock(&self.state.upkeep);
            if !due && u.day == day {
                return;
            }
            if u.upkeeping {
                u.again = true;
                return;
            }
            u.upkeeping = true;
        }
        let node = self.clone();
        std::thread::Builder::new()
            .name(format!("partitions {}", self.number))
            .spawn(move || node.upkeep_passes())
            .expect("the partitions' thread");
    }

    fn upkeep_passes(&self) {
        loop {
            let (seconds, retention, login_retention) = {
                let mut u = lock(&self.state.upkeep);
                let seconds = self.wall_seconds();
                u.day = upkeep_day(seconds);
                u.again = false;
                (seconds, *lock(&self.state.game_log_retention), *lock(&self.state.login_history_retention))
            };
            let log = lock(&self.state.log).clone();
            match partitions::upkeep(self.db(), seconds, retention, login_retention, &*log) {
                Ok(p) => {
                    if !p.made.is_empty() || !p.indexed.is_empty() || !p.dropped.is_empty() || p.closed > 0 {
                        log(&format!(
                            "partitions: made {}, indexed {}, dropped {}{}",
                            java_list(&p.made),
                            java_list(&p.indexed),
                            java_list(&p.dropped),
                            if p.closed > 0 {
                                format!(", closed {} login sessions of instances down", p.closed)
                            } else {
                                String::new()
                            }
                        ));
                    }
                }
                Err(e) => {
                    let e = StoreError::from(e);
                    if Outage::out_of_reach(&e) {
                        // The heartbeat logs the outage; the first beat that reaches the database again passes again.
                        lock(&self.state.upkeep).day = NO_DAY;
                    } else {
                        log(&format!("partitions: a pass failed, trying again at a later beat: {e}"));
                    }
                }
            }
            let mut u = lock(&self.state.upkeep);
            if !u.again {
                u.upkeeping = false;
                return;
            }
        }
    }

    /// The world's wall clock in seconds, none before its store has booted.
    fn wall_seconds(&self) -> Option<i64> {
        lock(&self.state.wall_clock).as_ref().map(|clock| clock().div_euclid(1000))
    }

    /// The messages for this world past what its bus reader has read: how many, and how long the oldest has waited.
    fn bus_lag(&self, line: &Line) -> Result<(), StoreError> {
        let through = self.endpoint.read_through();
        if through < 0 {
            return Ok(());
        }
        let number = self.number;
        let (messages, lag) = line.lock().tx(|c| {
            let rows = c.query(
                "SELECT count(*), coalesce(extract(epoch FROM now() - min(posted_at)), 0) FROM bus_messages WHERE id > ? AND (to_world = -1 OR (to_world = 0 OR to_world = ?) AND from_world <> ?)",
                &[P::Long(through), P::Int(number), P::Int(number)],
            )?;
            Ok((get::long(&rows[0], 1)?, get::double(&rows[0], 2)?))
        })?;
        self.state.bus_lag_messages.store(messages, Ordering::SeqCst);
        *lock(&self.state.bus_lag_seconds) = lag;
        Ok(())
    }

    /// What the metrics endpoint shows of this world.
    pub fn metrics(&self) -> Metrics {
        metrics(&self.state, &*self.endpoint)
    }

    /// Whether this world may reap another now: stepped, always; live, once it has beaten on time for an expiry
    /// since it booted or came back from an outage, so a world back from the same outage beats before it is reaped.
    pub fn reaps(&self) -> bool {
        lock(&self.state.every).is_none() || Instant::now() >= *lock(&self.state.reap_from)
    }

    /// Marks down every instance whose heartbeat is older than the deployment's expiry.
    fn reap(&self, beat: &mut Beat) -> Result<Vec<i32>, StoreError> {
        let expiry = self.deployment.expiry();
        let deployment = self.deployment.clone();
        let dead = beat.line.lock().tx(|c| {
            let mut out = Vec::new();
            for r in c.query(
                "SELECT number, instance FROM worlds WHERE up AND heartbeat < now() - make_interval(secs => ?) ORDER BY number FOR UPDATE SKIP LOCKED",
                &[P::Double(seconds(expiry))],
            )? {
                out.push((get::int(&r, 1)?, get::long(&r, 2)?));
            }
            for &(world, instance) in &out {
                deployment.down(c, world, instance)?;
            }
            Ok(out)
        })?;
        let mut numbers = Vec::with_capacity(dead.len());
        for (world, instance) in dead {
            self.deployment.down_after_commit(world, instance);
            numbers.push(world);
        }
        Ok(numbers)
    }

    /// `then` after each beat that reached the database, until the returned stop runs: for work that waits for the
    /// database to answer again. A live heartbeat runs it on its follow-up thread, so it never holds up a beat.
    pub fn after_each_beat(&self, then: Arc<dyn Fn() + Send + Sync>) -> impl Fn() + Send + Sync + 'static {
        let number = self.state.after_beat_numbers.fetch_add(1, Ordering::SeqCst);
        lock(&self.state.after_beats).push((number, then));
        let state = self.state.clone();
        move || lock(&state.after_beats).retain(|(n, _)| *n != number)
    }

    /// Live: a heartbeat every `every` on a thread of its own, until close; no world reaped for an expiry first.
    pub fn start_heartbeat(&self, every: Duration) {
        let now = Instant::now();
        lock(&self.state.beat).last_beat = now;
        *lock(&self.state.reap_from) = now + self.deployment.expiry();
        *lock(&self.state.every) = Some(every);
        let source: Arc<dyn Source> = Arc::new(NodeSource {
            number: self.number,
            realm: self.realm.clone(),
            state: Arc::downgrade(&self.state),
            endpoint: Arc::downgrade(&self.endpoint),
        });
        fastrsc_server::ops::metrics::add(source.clone());
        *lock(&self.state.source) = Some(source);
        let node = self.clone();
        let thread = std::thread::Builder::new()
            .name(format!("heartbeat {}", self.number))
            .spawn(move || {
                node.beat_live(every);
                let (m, wake) = &node.state.follow;
                let _guard = lock(m);
                wake.notify_all();
            })
            .expect("the heartbeat's thread");
        *lock(&self.state.beating) = Some(thread);
        let node = self.clone();
        let line = self.db().line("heartbeat follow-up", None);
        let thread = std::thread::Builder::new()
            .name(format!("beat follow-up {}", self.number))
            .spawn(move || {
                node.follow_live(&line);
            })
            .expect("the heartbeat's follow-up thread");
        *lock(&self.state.following) = Some(thread);
    }

    /// Beats every `every` until the node closes or the world is fenced, each beat due an interval after the one
    /// before began, however long that one's sweep and upkeep took.
    fn beat_live(&self, every: Duration) {
        while !self.state.closed.load(Ordering::SeqCst) && !self.state.fenced.load(Ordering::SeqCst) {
            let began = Instant::now();
            match self.heartbeat() {
                Ok(_) => {
                    self.state.outage.reached();
                    self.state.reaching.store(true, Ordering::SeqCst);
                    *lock(&self.state.last_beat_seen) = Instant::now();
                }
                Err(e) => {
                    // Out of reach, the instance stays up until its heartbeat expires; a beat that fails otherwise
                    // is beaten again, each failure logged.
                    if !self.state.outage.wait_out(&e) {
                        self.state.outage.line(&format!("a beat failed: {e}"));
                    } else {
                        self.state.reaching.store(false, Ordering::SeqCst);
                    }
                }
            }
            let (m, wake) = &self.state.wake;
            let guard = lock(m);
            if self.state.closed.load(Ordering::SeqCst) {
                return;
            }
            let left = every.saturating_sub(began.elapsed());
            if !left.is_zero() {
                let _ = wake.wait_timeout(guard, left);
            }
        }
    }

    /// A clean stop, after the world's final saves: the instance marked down, so its sessions are free and every
    /// world sees its players go.
    pub fn close(&self) {
        if self.state.closed.swap(true, Ordering::SeqCst) {
            return;
        }
        if let Some(source) = lock(&self.state.source).take() {
            fastrsc_server::ops::metrics::remove(&source);
        }
        {
            let _guard = lock(&self.state.wake.0);
            self.state.wake.1.notify_all();
        }
        {
            let _guard = lock(&self.state.follow.0);
            self.state.follow.1.notify_all();
        }
        if let Some(t) = lock(&self.state.beating).take() {
            let _ = t.join();
        }
        if let Some(t) = lock(&self.state.following).take() {
            let _ = t.join();
        }
        if !self.fenced() {
            let (number, instance) = (self.number, self.instance);
            let deployment = self.deployment.clone();
            let marked = self.db().tx(|c| {
                let rows = c.query(
                    "SELECT 1 FROM worlds WHERE number = ? AND instance = ? AND up FOR UPDATE",
                    &[P::Int(number), P::Long(instance)],
                )?;
                if rows.is_empty() {
                    return Ok(false);
                }
                deployment.down(c, number, instance)?;
                Ok(true)
            });
            match marked {
                Ok(_) => self.deployment.down_after_commit(number, instance),
                // The heartbeat expires and another world reaps the instance.
                Err(e) => self.state.outage.line(&format!("could not mark the instance down at its stop: {e}")),
            }
        }
        self.endpoint.close();
    }
}

fn metrics(state: &State, endpoint: &dyn Endpoint) -> Metrics {
    Metrics {
        database_up: state.reaching.load(Ordering::SeqCst),
        heartbeat_age_seconds: lock(&state.last_beat_seen).elapsed().as_secs_f64(),
        fenced: state.fenced.load(Ordering::SeqCst) || endpoint.fenced(),
        worlds_reaped_total: state.reaped_total.load(Ordering::SeqCst),
        bus_lag_messages: state.bus_lag_messages.load(Ordering::SeqCst),
        bus_lag_seconds: *lock(&state.bus_lag_seconds),
        bus_backlog_bytes: endpoint.backlog(),
    }
}

/// A node on the metrics endpoint (`WorldNode.writeMetrics`, WorldNode.java:297-306), labelled with its world and
/// realm; it holds the node weakly, so the endpoint keeps nothing of a node closed.
struct NodeSource {
    number: i32,
    realm: String,
    state: Weak<State>,
    endpoint: Weak<dyn Endpoint>,
}

impl Source for NodeSource {
    fn write(&self, out: &mut Exposition) {
        let (Some(state), Some(endpoint)) = (self.state.upgrade(), self.endpoint.upgrade()) else { return };
        let m = metrics(&state, &*endpoint);
        let number = self.number.to_string();
        let l: &[&str] = &["world", &number, "realm", &self.realm];
        let flag = |b: bool| if b { 1.0 } else { 0.0 };
        out.gauge(
            "fastrsc_database_up",
            "Whether the world's last heartbeat reached the database.",
            l,
            flag(m.database_up),
        );
        out.gauge(
            "fastrsc_heartbeat_age_seconds",
            "Seconds since the world's last heartbeat went through.",
            l,
            m.heartbeat_age_seconds,
        );
        out.gauge(
            "fastrsc_fenced",
            "Whether the world was declared down and may write nothing more.",
            l,
            flag(m.fenced),
        );
        out.counter(
            "fastrsc_worlds_reaped_total",
            "Other worlds' instances this world's heartbeat declared down.",
            l,
            m.worlds_reaped_total as f64,
        );
        out.gauge(
            "fastrsc_bus_lag_messages",
            "Messages for the world on the bus past what its reader has read, at its last heartbeat.",
            l,
            m.bus_lag_messages as f64,
        );
        out.gauge(
            "fastrsc_bus_lag_seconds",
            "How long the oldest of them had waited, at its last heartbeat.",
            l,
            m.bus_lag_seconds,
        );
        out.gauge(
            "fastrsc_bus_backlog_bytes",
            "Bytes the world has posted to the bus that its writer has not written yet.",
            l,
            m.bus_backlog_bytes as f64,
        );
    }
}

/// `List.toString`: `[a, b]`.
fn java_list(v: &[String]) -> String {
    format!("[{}]", v.join(", "))
}
