//! The process's workers (docs/hosted-engine.md §9): every realm's worlds' bots run on them. A world's bots are its
//! fleets, a user's bots on the world all in one, each fleet made on one worker and living there (a bot's heap is its
//! thread's), at most one of a world on a worker. A worker takes its fleets' ticks the earliest deadline first, whatever
//! realm each is of; whatever else a world hands a fleet (a bot to run or stop, a memory ask) it takes as it comes, the
//! world handing nothing more to a fleet whose tick is waiting.

use super::{Listed, TERM, lower_priority, now_ns};
use crate::fleet::{Fleet, Life, Report, Slices, Spec};
use crate::hosted::HostedWorld;
use crate::link::{MemoryAsk, Tick, ToServer};
use crate::sleepword::SleepWords;
use crate::users::{UserMemory, Users};
use crate::{Gate, Realm, Seat};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::sync::{Arc, RwLock};

/// How a world's bots run.
#[derive(Clone)]
pub struct Opts {
    /// The realm's name, which its lines begin with.
    pub realm: &'static str,
    /// The bots are the world's own (BOTS): it runs until SIGTERM, each bot until stopped.
    pub from_link: bool,
    pub tick_ms: u32,
    pub ticks: u32,
    pub stepped: bool,
    pub check_views: bool,
    pub stats: Option<std::path::PathBuf>,
    pub users: Arc<Users>,
    pub sleep_words: Option<Arc<SleepWords>>,
    pub burst: Option<u64>,
}

/// A world's tick for its fleets: the frame, the deadline.
pub struct Job {
    pub tick: Arc<Tick>,
    pub deadline: u64,
}

/// What a fleet's tick did: its report, the frames it held back (stepped), whether its bots are all gone, and the users
/// whose last bot on it went. `failed` where the engine's own code panicked outside any bot's turn, then or before: the
/// fleet is gone.
pub struct Did {
    pub report: Report,
    pub frames: Vec<ToServer>,
    /// The MEMORY answers it held back (stepped), to go after the frames.
    pub answers: Vec<ToServer>,
    pub done: bool,
    pub gone: Vec<String>,
    pub failed: bool,
}

/// A fleet's bots at its end: a line for each bot whose life went wrong, its views checked and differing, and the bots
/// not gone, to open again on a link connected again.
#[derive(Default)]
pub struct Over {
    pub lines: Vec<String>,
    pub wrong: bool,
    pub checked: u64,
    pub differing: u64,
    pub left: Vec<Listed>,
}

/// A fleet of a world to make on a worker: its world, its bots to begin with, and where its ticks' outcomes go.
pub struct Make {
    pub realm: &'static Realm<'static>,
    pub world: u16,
    pub join: u32,
    pub opts: Opts,
    pub bots: Vec<Listed>,
    pub mirror: Arc<RwLock<HostedWorld<'static, 'static>>>,
    /// Each tick's outcome, with the worker's number.
    pub did: Sender<(usize, Did)>,
    pub ended: Sender<Over>,
    pub frames: Sender<ToServer>,
}

/// A fleet's number: one a world's join a process, the same on each worker that holds a fleet of it.
pub type FleetId = u64;

pub enum ToWorker {
    Make(FleetId, Box<Make>),
    Run(FleetId, u32, Spec),
    Stop(FleetId, u64),
    Memory(FleetId, Box<MemoryAsk>),
    Tick(FleetId, Job),
    /// The world is done: the fleet's `Over` sent, and it is dropped.
    End(FleetId),
}

/// The workers, and how many bots each carries, all its fleets' together.
pub struct Pool {
    workers: Vec<Sender<ToWorker>>,
    loads: Arc<[AtomicUsize]>,
    next: AtomicUsize,
}

impl Pool {
    /// `n` workers, at least one, each at nice `nice`.
    pub fn new(n: usize, nice: i32) -> Pool {
        let n = n.max(1);
        let loads: Arc<[AtomicUsize]> = (0..n).map(|_| AtomicUsize::new(0)).collect();
        let workers = (0..n)
            .map(|t| {
                let (tx, rx) = channel();
                let loads = loads.clone();
                std::thread::Builder::new()
                    .name(format!("worker {t}"))
                    .stack_size(bot_lang::api::TICK_STACK)
                    .spawn(move || {
                        lower_priority(nice);
                        worker(t, rx, &loads)
                    })
                    .expect("a worker's thread");
                tx
            })
            .collect();
        Pool { workers, loads, next: AtomicUsize::new(1) }
    }

    pub fn len(&self) -> usize {
        self.workers.len()
    }

    /// A number for a world's join's fleets.
    pub fn fleet_id(&self) -> FleetId {
        self.next.fetch_add(1, Ordering::Relaxed) as FleetId
    }

    /// The worker carrying the fewest bots, `n` more counted on it at once, its next tick counting them exactly.
    pub fn least(&self, n: usize) -> usize {
        let t = (0..self.loads.len()).min_by_key(|&t| self.loads[t].load(Ordering::Relaxed)).expect("a worker");
        self.loads[t].fetch_add(n, Ordering::Relaxed);
        t
    }

    pub fn send(&self, t: usize, m: ToWorker) -> Result<(), String> {
        self.workers[t].send(m).map_err(|_| format!("worker {t} ended"))
    }
}

/// A fleet on its worker, and what its ticks need; none once the engine's own code panicked on it, its world told at
/// its next tick and its end.
struct Held {
    fleet: Option<Fleet<'static>>,
    world: u16,
    opts: Opts,
    mirror: Arc<RwLock<HostedWorld<'static, 'static>>>,
    did: Sender<(usize, Did)>,
    ended: Sender<Over>,
    frames: Sender<ToServer>,
}

/// Worker `t`: its fleets made, run, ticked and ended as the worlds ask, every message waiting taken before a tick;
/// the ticks waiting, the earliest deadline first.
fn worker(t: usize, rx: Receiver<ToWorker>, loads: &[AtomicUsize]) {
    let mut fleets: HashMap<FleetId, Held> = HashMap::new();
    let mut due = Due::default();
    loop {
        let m = match if due.is_empty() { rx.recv().map_err(|_| TryRecvError::Disconnected) } else { rx.try_recv() } {
            Ok(m) => m,
            Err(TryRecvError::Empty) => {
                let (id, job) = due.pop().expect("a tick waiting");
                if let Some(h) = fleets.get_mut(&id) {
                    let d = h.take(t, |f, h| tick(f, &h.opts, &h.mirror, &h.frames, &job)).unwrap_or_else(Did::failed);
                    let _ = h.did.send((t, d));
                }
                loads[t]
                    .store(fleets.values().filter_map(|h| h.fleet.as_ref()).map(Fleet::size).sum(), Ordering::Relaxed);
                continue;
            }
            Err(TryRecvError::Disconnected) => return,
        };
        match m {
            ToWorker::Make(id, m) => {
                fleets.insert(id, make(*m));
            }
            ToWorker::Tick(id, job) => due.push(id, job),
            ToWorker::End(id) => {
                if let Some(Held { fleet, world, ended, .. }) = fleets.remove(&id) {
                    let o = fleet.as_ref().map_or_else(Over::default, |f| over(f, world));
                    // Its users let go of before its world hears of its end.
                    drop(fleet);
                    let _ = ended.send(o);
                }
            }
            ToWorker::Run(id, seat, spec) => {
                if let Some(h) = fleets.get_mut(&id) {
                    h.take(t, |f, h| {
                        f.run(seat, spec);
                        open_now(f, h);
                    });
                }
            }
            ToWorker::Stop(id, bot) => {
                if let Some(h) = fleets.get_mut(&id) {
                    h.take(t, |f, _| f.stop(bot));
                }
            }
            ToWorker::Memory(id, a) => {
                if let Some(h) = fleets.get_mut(&id) {
                    h.take(t, |f, _| f.ask(*a));
                }
            }
        }
    }
}

impl Held {
    /// `f` done to the fleet: none where it is gone, or the engine's own code panicked in `f` (outside any bot's turn),
    /// the fleet then dropped, its world told at its next tick.
    fn take<R>(&mut self, t: usize, f: impl FnOnce(&mut Fleet<'static>, &Held) -> R) -> Option<R> {
        let mut fleet = self.fleet.take()?;
        match catch_unwind(AssertUnwindSafe(|| f(&mut fleet, self))) {
            Ok(r) => {
                self.fleet = Some(fleet);
                Some(r)
            }
            Err(_) => {
                say!("{} world {}: a panic in its fleet on worker {t}: the fleet dropped", self.opts.realm, self.world);
                None
            }
        }
    }
}

/// The ticks waiting on a worker, by their deadlines, then as they came.
#[derive(Default)]
struct Due {
    heap: BinaryHeap<Reverse<(u64, u64, FleetId)>>,
    jobs: HashMap<FleetId, Job>,
    seq: u64,
}

impl Due {
    fn push(&mut self, id: FleetId, job: Job) {
        self.seq += 1;
        self.heap.push(Reverse((job.deadline, self.seq, id)));
        self.jobs.insert(id, job);
    }

    fn pop(&mut self) -> Option<(FleetId, Job)> {
        let Reverse((_, _, id)) = self.heap.pop()?;
        Some((id, self.jobs.remove(&id).expect("a job for each waiting")))
    }

    fn is_empty(&self) -> bool {
        self.heap.is_empty()
    }
}

impl Did {
    fn failed() -> Did {
        Did {
            report: Report::default(),
            frames: Vec::new(),
            answers: Vec::new(),
            done: true,
            gone: Vec::new(),
            failed: true,
        }
    }
}

fn make(m: Make) -> Held {
    let o = m.opts;
    let mut fleet = Fleet::new(m.realm, m.world, m.join);
    fleet.users = o.users.clone() as Arc<dyn UserMemory>;
    fleet.sleep_words = o.sleep_words.clone();
    fleet.gate = Gate::On;
    fleet.ticks = if o.from_link { None } else { Some(o.ticks) };
    fleet.reports = o.from_link;
    fleet.wait = o.from_link;
    fleet.check_views = o.check_views;
    fleet.slices = if o.stepped { None } else { Some(Slices::USUAL) };
    fleet.persist = true;
    fleet.burst = o.burst;
    for b in m.bots {
        fleet.add(b.seat, b.spec);
    }
    Held { fleet: Some(fleet), world: m.world, opts: o, mirror: m.mirror, did: m.did, ended: m.ended, frames: m.frames }
}

/// A tick of the fleet; on SIGTERM its bots let go of instead.
fn tick(
    fleet: &mut Fleet<'static>,
    o: &Opts,
    mirror: &RwLock<HostedWorld<'static, 'static>>,
    frames: &Sender<ToServer>,
    job: &Job,
) -> Did {
    if TERM.load(Ordering::SeqCst) {
        let mut held: Vec<ToServer> = fleet.detach_all().into_iter().collect();
        if !o.stepped {
            for f in held.drain(..) {
                let _ = frames.send(f);
            }
        }
        return Did {
            report: Report::default(),
            frames: held,
            answers: Vec::new(),
            done: true,
            gone: Vec::new(),
            failed: false,
        };
    }
    let world = mirror.read().unwrap_or_else(|e| e.into_inner());
    let mut held = Vec::new();
    let mut clock = now_ns;
    let report = fleet.tick(&job.tick, &*world, Some(job.deadline), &mut clock, o.stepped, &mut |f| {
        if o.stepped {
            held.push(f);
        } else {
            let _ = frames.send(f);
        }
    });
    drop(world);
    let mut answers = fleet.take_answers();
    if !o.stepped {
        for f in answers.drain(..) {
            let _ = frames.send(f);
        }
    }
    let gone = if o.from_link { fleet.prune() } else { Vec::new() };
    if !o.stepped
        && let Some(f) = fleet.open_now()
    {
        let _ = frames.send(f);
    }
    let done = !o.from_link && fleet.done();
    Did { report, frames: held, answers, done, gone, failed: false }
}

/// On the socket, the seats of the bots the fleet just took opened at once, not at its world's next tick: their logins
/// join the world's next login batch, as a client's connecting then. Stepped, the host takes one frame a tick, and they
/// open at the fleet's next tick.
fn open_now(fleet: &mut Fleet<'static>, h: &Held) {
    if !h.opts.stepped
        && let Some(f) = fleet.open_now()
    {
        let _ = h.frames.send(f);
    }
}

fn over(fleet: &Fleet<'static>, world: u16) -> Over {
    let mut e = Over::default();
    for b in &fleet.bots {
        if matches!(b.life, Life::New | Life::Running) {
            e.left.push(Listed { world, seat: b.seat.id, spec: b.spec.clone() });
        }
        let c = &b.seat.checks;
        e.checked += c.checked;
        e.differing += c.wrong;
        for l in c.first.iter().take(3) {
            e.lines.push(format!("{}: view: {l}", b.spec.name));
        }
        let (x, y) = b.seat.at();
        let life = match &b.life {
            Life::Gone(g) => g.to_string(),
            l => format!("{l:?}"),
        };
        e.lines.push(format!("{}: ran {} ticks, at ({x}, {y}), {life}", b.spec.name, b.ran));
        if let Some(f) = &b.fault {
            e.lines.push(format!("{}: fault: {f}", b.spec.name));
            e.wrong = true;
        } else if !matches!(b.life, Life::Gone(g) if g.left()) {
            e.lines.push(format!("{}: {life} after {} ticks run", b.spec.name, b.ran));
            e.wrong = true;
        }
    }
    e
}

#[cfg(test)]
mod tests {
    use super::*;

    fn job(deadline: u64) -> Job {
        let tick = Tick { world: 1, tick: 1, seats: Vec::new(), controls: Vec::new(), section: None };
        Job { tick: Arc::new(tick), deadline }
    }

    /// A worker's ticks waiting go the earliest deadline first, whichever world's came first.
    #[test]
    fn a_workers_waiting_ticks_go_by_their_deadlines() {
        let mut due = Due::default();
        // A 640 ms world's tick came first, two 430 ms worlds' after it with the sooner deadline.
        due.push(1, job(640));
        due.push(2, job(430));
        due.push(3, job(430));
        let order: Vec<(FleetId, u64)> = std::iter::from_fn(|| due.pop().map(|(id, j)| (id, j.deadline))).collect();
        assert_eq!(order, [(2, 430), (3, 430), (1, 640)], "the sooner deadline first, then as they came");
        assert!(due.is_empty());
    }

    #[test]
    fn the_least_loaded_worker_takes_the_next_user() {
        let p = Pool::new(3, 0);
        let a = p.least(5);
        let b = p.least(1);
        assert_ne!(a, b);
        let c = p.least(1);
        assert!(c != a && c != b, "the third worker, the others carrying bots");
        assert_ne!(p.least(1), a, "the worker with five carries the most");
    }
}
