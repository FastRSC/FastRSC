//! A bot's tick: its script run within its limit (`Shard::run`), then what it sent made into what its client sends
//! (`Shard::send`). A run that reads nothing changed since the last is skipped (bot_lang's watch, as the lab skips), and
//! that run's commands are sent again; one stopped at its limit is undone, and the bot sits out until its bucket holds a
//! whole tick's (budget.rs). A click on a thing goes through the walker's `Walk::engage`: the walk toward it and the
//! click where it fires. A script's walk is sent as every host sends one (bot_lang::walks): on from where the bot stands
//! on its route's stretch, and not again while it walks the walk in flight.

use crate::clock::now_ns;
use crate::host::{self, Answered, Clock, Door, Host, K_NPC, K_WALL, Nearest, Reads, RouteStep, Routes, SLOT, WORN};
use crate::host::{Walker, Walking};
#[cfg(feature = "measure")]
use crate::measure;
use crate::packet::{On, Packet};
use crate::realm::Realm;
use crate::tables::Tables;
use crate::{Profiles, Seat, World};
use bot_lang::api::BUDGET;
use bot_lang::asks::Asks;
use bot_lang::mem::MemStore;
use bot_lang::notes::Notes;
use bot_lang::walks;
use bot_lang::{Bot, Machine, Note, Program, Recheck, Recorded, Watch, Watched};
use bot_view::View;
use std::cell::RefCell;
use crate::walker::act::GroundAct;
use crate::walker::engage::Rule;
use crate::walker::step::{Act, Click, Commands, Engage, Out, Target};
use crate::walker::{Nav, Scratch, Walk};

/// What a bot's client keeps of its own beside its view.
#[derive(Default)]
pub struct Client {
    /// Its script's walk in flight (bot_lang::walks::Flight): its tiles, and where on the walk they began; no tiles
    /// for none.
    pub flight: Vec<i32>,
    pub flight_from: usize,
    /// What the bot last acted on (its handle's kind and id), which a `nearest*` asked for the first time prefers among
    /// the equally near, as the lab's facts do; and the last tile the walker walked to.
    pub last_target: Option<(u8, u64)>,
    pub last_walk: Option<(u16, u16)>,
    /// The last answers of the `nearest*` questions asked (host.rs `Answered`), the most recent last.
    pub nearest: Vec<Answered>,
    /// A transport the bot's route goes through that no host takes yet (`Out::Take`: a bespoke one's hand-written
    /// script): its script stops, as the lab's does (route.ts `RouteError`).
    pub untaken: Option<u32>,
    /// A route's crossing acts on a thing the bot's world does not hold (`host::unheld`): a fault of its script's.
    pub unheld: Option<String>,
}

/// A bot as the engine runs it: its script's state, its navigators, what its last run read and sent, its client's own.
pub struct Runner {
    pub bot: Option<Bot<Packet>>,
    /// `bot.route`'s navigators, and the one that takes the script's clicks on things to them (`Walk::engage`).
    pub nav: Routes,
    pub act: Option<Nav>,
    /// Its names of its profiles, as its navigators know them.
    pub profile_ids: crate::account::ProfileIds,
    /// Stopped: by its script, a fault, or a route no host takes.
    pub stopped: bool,
    /// Sitting out since a tick stopped at its limit, until its bucket holds a whole tick's again (lab.ts `out`).
    pub out: bool,
    /// What its last run read from: a tick none of it changed in is skipped, and sends that run's packets again
    /// (lab.ts `stepped`), their walk over `walk`, the route's tiles the run was answered.
    watch: Watch,
    /// With `Shard::trace`, where its last run read each of the watch's reads, and what it read (`Recorded`).
    notes: Vec<Note>,
    reads: Reads,
    sending: Vec<Packet>,
    walk: Vec<i32>,
    /// Its next tick runs whatever it read: its first, one after a variable changed, a fault, or a tick undone.
    again: bool,
    pub client: Client,
    /// The program its bot's state is of, where its script was edited since (the lab's): its next run restarts it on
    /// the new one, the variables it still declares kept (`Machine::restart`).
    pub edited: Option<std::sync::Arc<Program>>,
    /// Its character logged in again since its last run (`relogged`).
    logged_in: bool,
    /// Its bot's notes once let go of (`close`): its last status stays told until it starts again.
    left: Notes,
}

impl Default for Runner {
    fn default() -> Runner {
        Runner {
            bot: None,
            nav: Routes::default(),
            act: None,
            profile_ids: Default::default(),
            stopped: false,
            out: false,
            watch: Watch::new(),
            notes: Vec::new(),
            reads: Reads::default(),
            sending: Vec::new(),
            walk: Vec::new(),
            again: true,
            client: Client::default(),
            edited: None,
            logged_in: false,
            left: Notes::default(),
        }
    }
}

impl Runner {
    /// Its bot, stopped, let go of, and its memory, `name`'s, closed: what other bots hold of it theirs.
    pub fn close(&mut self, memory: &RefCell<MemStore<Packet>>, name: &str) {
        if let Some(mut bot) = self.bot.take() {
            self.left = std::mem::take(bot.notes_mut());
            memory.borrow_mut().close(name);
        }
    }

    /// What its script told its owner: its bot's notes, or those it left with.
    pub fn notes(&self) -> &Notes {
        self.bot.as_ref().map_or(&self.left, |b| b.notes())
    }

    /// Its bot's log entries of this tick stamped with it.
    pub fn stamp(&mut self, tick: u32) {
        if let Some(b) = &mut self.bot {
            b.notes_mut().stamp(tick);
        }
    }

    /// Its script stopped runs on, from its next tick: whatever it read, its variables kept.
    pub fn resume(&mut self) {
        self.stopped = false;
        self.again = true;
    }

    /// Its character logged in again after the world logged it out (fleet's `Life::Parked`), on a client new to the
    /// world: its next tick runs whatever it read, its variables kept, and nothing of the last login's walks, clicks and
    /// routes is kept.
    pub fn relogged(&mut self) {
        self.nav = Routes::default();
        self.act = None;
        self.client = Client::default();
        self.sending.clear();
        self.walk.clear();
        self.again = true;
        self.logged_in = true;
    }

    /// Whether it skips its tick, its script not run and nothing sent, with `limit` the most its tick may take: with
    /// nothing in its bucket, or sitting out until its bucket holds `whole`, a whole tick's.
    #[inline]
    pub fn sits_out(&self, limit: Option<u64>, whole: u64) -> bool {
        limit.is_some_and(|limit| limit == 0 || (self.out && limit < whole))
    }
}

/// Whether a tick runs a bot's script only when something its last run read from changed.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Gate {
    /// Every tick runs.
    Off,
    /// A tick nothing read changed in is skipped.
    On,
    /// Every tick runs, and one the watch would have skipped must decide as the last run did (`Ran::wrong`).
    Checked,
}

/// What the measured host counts of its calls (`measure::Calls`); nothing unmeasured.
#[cfg(feature = "measure")]
pub type Calls = measure::Calls;
#[cfg(not(feature = "measure"))]
pub type Calls = ();

/// A script whose top level faulted as it started: stopped, the fault its tick's, nothing sent.
fn top_faulted(r: &mut Runner, mut ran: Ran, e: bot_lang::Error) -> Ran {
    r.stopped = true;
    r.sending.clear();
    ran.fault = Some(format!("its top level: {}", e.message));
    ran
}

/// What a bot's tick did, for its sending and its bucket.
#[derive(Default)]
pub struct Ran {
    /// The watch found nothing its last run read from changed: that run's commands are sent again.
    pub skips: bool,
    /// The script ran: not skipped, or skipped and run all the same (`Gate::Checked`).
    pub ran: bool,
    /// The script's run's work, and what the tick has taken of its limit: that, the plans it bought, and its clicks'
    /// navigator's.
    pub work: u64,
    pub taken: u64,
    /// The run stopped at its limit: undone, its commands none, and the bot sits out.
    pub over: bool,
    /// The script's fault, which stops it.
    pub fault: Option<String>,
    /// The script's run alone (`tick_within`, its host calls and plans in it), in ns.
    pub run_ns: u64,
    /// A checked gate's tick the watch would have skipped that decided otherwise than the last run.
    pub wrong: Option<String>,
    /// What the tick has left of its limit; none for no limit.
    pub left: Option<u64>,
    /// The work its navigators' calls spent and their time; whether `bot.route`'s navigators and the clicks' were
    /// called.
    pub spent: (u64, u64),
    pub called: [bool; 2],
    /// The script's walks sent, and kept back for the walk in flight.
    pub walks_sent: u64,
    pub walks_kept: u64,
    /// It sent `Stop`; its route went through a transport no host takes (`Client::untaken`), which stops it as a fault.
    pub stop: bool,
    pub untaken: Option<u32>,
    /// With `Shard::trace`: what made the script run, in words ("start", "edited", "logged in", "variables", a fact
    /// read), none for a tick the gate skipped; and the run's result and nodes as the lab's pages read them
    /// (bot_lang::trace).
    pub why: Option<String>,
    /// With `Shard::trace`, what the tick's gate read of the last run's reads, as the last `wake` wrote them
    /// (bot_lang::trace `put_changes`); then 1 and the run's own reads (`put_reads`) where the script ran watched,
    /// else 0.
    pub wake: Option<Vec<u8>>,
    pub trace: Option<Vec<u8>>,
    pub profile: Option<Vec<u8>>,
    #[cfg(feature = "measure")]
    pub measured: measure::Tick,
}

/// What the bots a thread runs share: the runtime's machine, the walker's scratch, the accounts' profiles, and the
/// counts of what the walker did.
pub struct Shard {
    pub machine: Machine<Packet>,
    pub commands: Commands,
    pub scratch_walk: Scratch,
    pub profiles: Profiles,
    pub walking: Walking,
    pub clock: Clock,
    /// The commands the bot's tick sends: its run's, or its last run's again.
    pub packets: Vec<Packet>,
    routes: Vec<RouteStep>,
    route_tiles: Vec<i32>,
    walk_ids: Vec<u32>,
    scratch: String,
    ids: Vec<i32>,
    near: Vec<(u32, u64)>,
    goals: Vec<u32>,
    watchers: Vec<(i32, i32, f64)>,
    /// What the bots it runs share of the host's answers this tick (shared.rs).
    pub shared: crate::shared::Shared,
    seen_tiles: Vec<Option<(i32, i32)>>,
    nearest: Nearest,
    /// The inputs of a bot's last run the gate found changed, each its key and its version now.
    gate_inputs: Vec<(u64, u64)>,
    /// Each run's result kept in its `Ran`, its nodes too (the lab's).
    pub trace: bool,
    #[cfg(feature = "measure")]
    pub tsc: measure::Tsc,
}

impl Shard {
    pub fn new(walk: &dyn Walk) -> Shard {
        Shard {
            machine: Machine::new(),
            commands: Commands::default(),
            scratch_walk: walk.scratch(),
            profiles: Profiles::new(walk),
            walking: Walking::default(),
            clock: Clock::default(),
            packets: Vec::new(),
            routes: Vec::new(),
            route_tiles: Vec::new(),
            walk_ids: Vec::new(),
            scratch: String::new(),
            ids: Vec::new(),
            near: Vec::new(),
            goals: Vec::new(),
            watchers: Vec::new(),
            shared: crate::shared::Shared::default(),
            seen_tiles: Vec::new(),
            nearest: Nearest::default(),
            gate_inputs: Vec::new(),
            trace: false,
            #[cfg(feature = "measure")]
            tsc: measure::Tsc::calibrate(),
        }
    }

    /// Runs bot `r`'s script for the world's tick, from `view`, what its client shows, within `limit` (none for no
    /// bound); its first tick starts it from its memory's save of `name`. Its commands are then `packets`, for `send`.
    #[allow(clippy::too_many_arguments)]
    pub fn run<W: World, S: Seat>(
        &mut self,
        r: &mut Runner,
        program: &Program,
        world: &W,
        seat: &mut S,
        view: &View,
        limit: Option<u64>,
        gate: Gate,
        memory: &RefCell<MemStore<Packet>>,
        name: &str,
        calls: &mut Calls,
    ) -> Ran {
        #[cfg(not(feature = "measure"))]
        let () = *calls;
        let (realm, tick) = (world.realm(), world.tick());
        let ceiling = self.machine.ceiling();
        let mut ran = Ran::default();
        let (mut spent, mut called) = ((0u64, 0u64), false);
        let last = r.out;
        self.routes.clear();
        self.route_tiles.clear();
        r.nav.missed.clear();
        let (profile, made, key) = self.profiles.named(&mut r.profile_ids, realm, &seat.account());
        let mem = if r.bot.is_none() { Some(memory.borrow_mut().open(name).0) } else { None };
        let me = seat.index();
        let mut host = Host {
            fee_due: true,
            realm,
            tables: world.tables(),
            seat,
            me,
            client: &mut r.client,
            view,
            nav: &mut r.nav,
            walker: Walker {
                walk: &*realm.walk,
                commands: &mut self.commands,
                scratch: &mut self.scratch_walk,
                profile,
                key,
                made,
                doors: &realm.doors,
                npcs: &realm.npcs,
                // With no limit the run is still held to the machine's ceiling, and a plan bought in it with it.
                left: Some(limit.unwrap_or(u64::from(ceiling))),
                aside: 0,
                spent: &mut spent,
                called: &mut called,
            },
            walking: &mut self.walking,
            clock: &mut self.clock,
            tick,
            routes: &mut self.routes,
            route_tiles: &mut self.route_tiles,
            reads: &mut r.reads,
            versions: [None; host::PARTS],
            check: gate == Gate::Checked,
            scratch: &mut self.scratch,
            ids: &mut self.ids,
            near: &mut self.near,
            goals: &mut self.goals,
            watchers: &mut self.watchers,
            shared: &mut self.shared,
            seen_tiles: &mut self.seen_tiles,
            nearest: &mut self.nearest,
            memory,
        };
        let mut why = std::mem::take(&mut r.logged_in).then_some("logged in");
        if let Some(from) = r.edited.take()
            && let Some(was) = r.bot.take()
        {
            why = Some("edited");
            match self.machine.restart(program, &mut host, &from, &was) {
                Ok(bot) => r.bot = Some(bot),
                Err(e) => return top_faulted(r, ran, e),
            }
            r.again = true;
        }
        if r.bot.is_none() {
            why = Some("start");
            let prev = std::mem::take(&mut r.left);
            match self.machine.start_from(program, &mut host, &mem.expect("opened")) {
                Ok(mut bot) => {
                    bot.notes_mut().follow(&prev);
                    r.bot = Some(bot)
                }
                Err(e) => return top_faulted(r, ran, e),
            }
        }
        let bot = r.bot.as_mut().expect("started");
        let within = limit.map_or(ceiling, |l| l.min(u64::from(ceiling)) as u32);
        let gated = gate != Gate::Off;
        #[cfg(feature = "measure")]
        let g0 = measure::now();
        #[cfg(feature = "nodes")]
        let in_gate = bot_lang::measure::enter(bot_lang::measure::GATE);
        // The gate: where an input of the last run changed, the questions read from it are asked again, charged,
        // and the script runs only where one answers otherwise (`Machine::recheck`), or where a read changed that no
        // question was (a command's, a test's, `bot.cpu.remaining`).
        let watching = gated && !r.again && !bot.reads_shared();
        let mut recheck = None;
        self.gate_inputs.clear();
        let changed = if !watching {
            None
        } else {
            match r.watch.changed_inputs(&mut host, within, &mut self.gate_inputs) {
                Err(c) => Some(c),
                Ok(()) if self.gate_inputs.is_empty() => None,
                Ok(()) => {
                    let rc = self.machine.recheck(program, bot, &mut host, &self.gate_inputs, within);
                    recheck = Some(rc);
                    if let Some(k) = rc.unasked {
                        Some(r.watch.changed_of(k))
                    } else if rc.over {
                        Some(bot_lang::Changed::Blind)
                    } else if let Some(i) = rc.answered {
                        let (call, name) = bot.asks().call(i);
                        Some(bot_lang::Changed::Fact { on: call.on().map(|o| o.0), name })
                    } else {
                        // Then at the versions the questions asked again left them, which their asking may have
                        // moved.
                        r.watch.set_versions(&self.gate_inputs);
                        for (k, v) in self.machine.primed_versions() {
                            r.watch.set_version(k, v);
                        }
                        None
                    }
                }
            }
        };
        let skips = watching && changed.is_none();
        let rework = recheck.map_or(0, |rc| rc.work);
        let reover = recheck.is_some_and(|rc| rc.over);
        if skips || reover {
            self.machine.unprime();
        }
        let mut wake = None;
        if self.trace && gated {
            let mut flags = Vec::new();
            match recheck {
                Some(rc) if !rc.over => gate_flags(&r.watch, bot.asks(), &self.gate_inputs, rc, &mut flags),
                _ => {
                    let mut changes = Vec::new();
                    r.watch.changes(&mut host, within, &mut changes);
                    flags.extend(changes.iter().map(|&c| if c { WAKE_CHANGED } else { WAKE_SAME }));
                }
            }
            let mut w = Vec::new();
            bot_lang::trace::put_changes(&mut w, &r.watch, &mut host, &flags, |k| host::KINDS[k as usize]);
            wake = Some(w);
        }
        if self.trace && !skips {
            ran.why = Some(match (why, &changed) {
                (Some(w), _) => w.to_owned(),
                (None, _) if !gated => "every tick".to_owned(),
                (None, _) if r.again => "variables".to_owned(),
                (None, _) if reover => "out of CPU asking again".to_owned(),
                (None, None) => "shared memory".to_owned(),
                (None, Some(bot_lang::Changed::Blind)) => "too many reads".to_owned(),
                (None, Some(bot_lang::Changed::Command(c))) => c.as_str().to_owned(),
                (None, Some(c)) => c.label(&host).unwrap_or_default(),
            });
        }
        #[cfg(feature = "nodes")]
        drop(in_gate);
        #[cfg(feature = "measure")]
        let mut mtick = measure::Tick {
            gate: if gated && !r.again { self.tsc.span(g0, measure::now()) } else { 0 },
            ..Default::default()
        };
        let (mut work, mut taken, mut stopped_here) = (rework as u64, rework as u64, false);
        if reover {
            // Asking again took the tick past its limit, as its run would have, which asks the same first: so the
            // tick is stopped there, and stopped again the script stops.
            let most = within as u64;
            (work, taken) = (work.min(most), taken.min(most));
            stopped_here = limit.is_some() && !last;
            if !stopped_here {
                let why = if ceiling > BUDGET { bot_lang::api::RUNAWAY_UNBUDGETED } else { bot_lang::api::RUNAWAY };
                ran.fault = Some(why.to_owned());
            }
            r.again = true;
            r.sending.clear();
        } else if !skips || gate == Gate::Checked {
            ran.ran = true;
            if skips {
                self.packets.clear();
                self.packets.extend(r.sending.iter().cloned());
            }
            r.watch.clear();
            r.notes.clear();
            if recheck.is_some() {
                host.reads.keep(self.machine.primed_inputs());
            } else {
                host.reads.clear();
            }
            #[cfg(feature = "measure")]
            calls.begin_tick();
            #[cfg(feature = "nodes")]
            let in_tick = bot_lang::measure::enter(bot_lang::measure::TICK);
            #[cfg(feature = "measure")]
            let r0 = measure::now();
            let run0 = now_ns();
            let o = if gated && self.trace {
                let w = Watched { host: &mut host, watch: &mut r.watch };
                let mut w = Recorded::new(w, &mut r.notes);
                #[cfg(feature = "measure")]
                let mut w = measure::Measured { host: &mut w, calls: &mut *calls, tsc: self.tsc };
                self.machine.tick_within(program, bot, &mut w, self.trace, within - rework)
            } else if gated {
                let mut w = Watched { host: &mut host, watch: &mut r.watch };
                #[cfg(feature = "measure")]
                let mut w = measure::Measured { host: &mut w, calls: &mut *calls, tsc: self.tsc };
                self.machine.tick_within(program, bot, &mut w, self.trace, within - rework)
            } else {
                #[cfg(feature = "measure")]
                let mut host = measure::Measured { host: &mut host, calls: &mut *calls, tsc: self.tsc };
                self.machine.tick_within(program, bot, &mut host, self.trace, within - rework)
            };
            ran.run_ns = now_ns() - run0;
            if let Some(w) = &mut wake {
                w.push(1);
                bot_lang::trace::put_reads(w, &r.watch, &r.notes, |k| host::KINDS[k as usize]);
            }
            if self.trace {
                let mut t = Vec::new();
                bot_lang::trace::put_outcome(&mut t, &o, |p, out| bot_lang::trace::put_text(out, p.kind()));
                ran.trace = Some(t);
                let mut n = Vec::new();
                bot_lang::trace::put_profile(&mut n, o.profile(), program);
                ran.profile = Some(n);
            }
            #[cfg(feature = "measure")]
            {
                mtick.run = self.tsc.span(r0, measure::now());
                mtick.ran = true;
                mtick.would_skip = skips;
                mtick.host = calls.tick;
                mtick.own = calls.tick_own;
                mtick.work = o.work;
                mtick.host_units = o.host;
                mtick.aside = calls.tick_aside;
            }
            #[cfg(feature = "nodes")]
            drop(in_tick);
            r.sending.clear();
            r.sending.extend(o.sent().iter().map(|s| s.packet.clone()));
            work += o.work as u64;
            // What the tick has taken of its limit, the gate's asking again, the script's run and the plans it
            // bought; the rest is its clicks' navigator's.
            taken = work + o.aside() as u64;
            // Stopped at its limit, the tick is undone and the bot sits out; stopped again in the tick it runs again
            // with a whole tick's, the script's fault stands.
            stopped_here = o.over && limit.is_some() && !last;
            let faulted = o.error().is_some();
            if let Some(e) = o.error()
                && !stopped_here
            {
                ran.fault = Some(e.message.clone());
            }
            r.again = o.changed || stopped_here;
            // A run stopped at its limit is undone, no decision: the every-tick bot spends what a gated one would not,
            // and runs out where it would not.
            if skips && !stopped_here && (self.packets != r.sending || o.changed || self.route_tiles != r.walk) {
                ran.wrong = Some(format!(
                    "tick {tick}: skipped {:?} over {:?}, run {:?} over {:?}, changed {}",
                    self.packets, r.walk, r.sending, self.route_tiles, o.changed
                ));
            }
            #[cfg(feature = "measure")]
            let a0 = measure::now();
            // A tick that faulted is undone too: none of its changes to memory stands, nor is saved.
            if faulted {
                self.machine.undo(r.bot.as_mut().expect("started"));
            }
            if stopped_here {
                r.sending.clear();
            }
            let mut s = memory.borrow_mut();
            s.send(self.machine.take_requests());
            s.save();
            #[cfg(feature = "measure")]
            {
                mtick.after = self.tsc.span(a0, measure::now());
            }
            r.walk.clear();
            r.walk.extend_from_slice(&self.route_tiles);
        }
        ran.skips = skips;
        if let Some(mut w) = wake {
            if !ran.ran {
                w.push(0);
            }
            ran.wake = Some(w);
        }
        #[cfg(feature = "measure")]
        {
            ran.measured = mtick;
        }
        self.packets.clear();
        self.packets.extend(r.sending.iter().cloned());
        ran.stop = self.packets.iter().any(|p| matches!(p, Packet::Stop));
        ran.left = limit.map(|l| l.saturating_sub(taken));
        r.out = stopped_here;
        ran.work = work;
        ran.taken = taken;
        ran.over = stopped_here;
        ran.spent = spent;
        ran.called[0] = called;
        ran
    }

    /// Sends what bot `r`'s tick `run` made its commands (`packets`) to its seat: a click on a thing through the
    /// walker's engage, but one behind a walk sent this tick rides it; a walk over its route's tiles, as its walk in
    /// flight leaves it. Then a bot whose script stopped, faulted, or took a route no host takes, is stopped.
    pub fn send<W: World, S: Seat>(
        &mut self,
        r: &mut Runner,
        world: &W,
        seat: &mut S,
        view: &View,
        tick: u32,
        ran: &mut Ran,
    ) {
        let (realm, tables) = (world.realm(), world.tables());
        let (walk, map) = (&*realm.walk, &realm.map);
        let mut left = ran.left;
        let mut walked = false;
        for p in &self.packets {
            let rides = walked && matches!(p, Packet::Scenery { .. } | Packet::Wall { .. } | Packet::Take { .. });
            match engagement(tables, realm, view, p) {
                Some(e) if !rides => {
                    let nav = r.act.get_or_insert_with(|| {
                        let mut nav = walk.navigator();
                        nav.take_crossings(realm.place.rules.tick_ms.max(1));
                        nav
                    });
                    let (profile, _, key) = self.profiles.named(&mut r.profile_ids, realm, &seat.account());
                    if let Some(left) = left {
                        nav.allow(left);
                    }
                    let te = now_ns();
                    ran.called[1] = true;
                    walk.engage(nav, &mut self.scratch_walk, profile, key, view, &e, &mut self.commands);
                    let ns = now_ns() - te;
                    ran.taken += host::charge(&mut left, &mut ran.spent, walk, nav, &self.scratch_walk, ns);
                    send_engaged(realm, seat, &mut r.client, p, &self.commands, nav, &mut self.walking);
                    r.client.flight.clear();
                }
                // The script's walk: over the route's tiles where it goes to their end, on from where the bot stands
                // on them, and not again while it walks the walk in flight (bot_lang::walks::cut).
                _ => match *p {
                    Packet::Walk { x, y } => {
                        let to = [x as i32, y as i32];
                        let over: &[i32] = if r.walk.ends_with(&to) { &r.walk } else { &to };
                        let (bx, by) = seat.at();
                        let (flight, stepped) = host::flight(&r.client, seat.stepped_at(), tick);
                        let cut = walks::cut(over, (bx as i32, by as i32), flight, stepped);
                        if cut.send {
                            let part = &over[2 * cut.tiles.start..2 * cut.tiles.end];
                            let c = &mut r.client;
                            c.flight.clear();
                            c.flight.extend_from_slice(part);
                            c.flight_from = cut.tiles.start;
                            self.walk_ids.clear();
                            self.walk_ids
                                .extend(part.as_chunks::<2>().0.iter().map(|t| map.tile(t[0] as u32, t[1] as u32)));
                            let end = Packet::Walk { x: part[part.len() - 2] as u16, y: part[part.len() - 1] as u16 };
                            seat.send(&end, &self.walk_ids);
                            ran.walks_sent += 1;
                        } else {
                            ran.walks_kept += 1;
                        }
                    }
                    Packet::Idle | Packet::Stop => seat.send(p, &[]),
                    _ => {
                        r.client.flight.clear();
                        seat.send(p, &[]);
                    }
                },
            }
            walked |= matches!(p, Packet::Walk { .. });
        }
        ran.left = left;
        if let Some(why) = seat.refused() {
            ran.fault.get_or_insert(why);
        }
        // A route through a transport no host takes stops the script as its own fault does (lab.ts RouteError).
        ran.untaken = r.client.untaken.take();
        if let Some(why) = r.client.unheld.take() {
            ran.fault.get_or_insert(why);
        }
        if ran.fault.is_some() || ran.untaken.is_some() || ran.stop {
            r.stopped = true;
        }
    }
}

/// What the gate found of a read of the last run (`Ran::wake`), a byte each: the same; changed, and what woke the
/// script (its question answered otherwise, or it is no question the gate asks again); changed, its questions asked
/// again and answered the same; changed, its questions not asked once the script woke.
pub const WAKE_SAME: u8 = 0;
pub const WAKE_CHANGED: u8 = 1;
pub const WAKE_ASKED_SAME: u8 = 2;
pub const WAKE_UNASKED: u8 = 3;

/// The gate's finding of each read of `watch`, in its order, where it asked again (`rc`) the questions of `asks` read
/// from the inputs `changed`.
fn gate_flags(watch: &Watch, asks: &Asks, changed: &[(u64, u64)], rc: Recheck, out: &mut Vec<u8>) {
    let of = |key: u64| asks.order().enumerate().filter(move |&(_, i)| asks.inputs(i).iter().any(|&(k, _)| k == key));
    for key in watch.keys() {
        let flag = match key {
            Some(k) if changed.iter().any(|c| c.0 == k) => {
                if rc.unasked == Some(k) || rc.answered.is_some_and(|i| asks.inputs(i).iter().any(|&(x, _)| x == k)) {
                    WAKE_CHANGED
                } else if of(k).all(|(at, _)| at < rc.upto) {
                    WAKE_ASKED_SAME
                } else {
                    WAKE_UNASKED
                }
            }
            _ => WAKE_SAME,
        };
        out.push(flag);
    }
}

/// The tinderbox, used on a ground item from the item's own tile (`GroundAct::Tinderbox`).
const TINDERBOX: u16 = 166;

/// The action a script's click on a thing takes (lab.ts `commands`): its target and the reach its handler tests, a fight
/// broken off for it; none for any other packet, or a thing the realm lacks. Scenery and a boundary out of view are the
/// map's, as the script was answered them (tables.rs `scenery_target`): the walk toward one brings it into view.
#[inline]
fn engagement(tables: &Tables, realm: &Realm, view: &View, p: &Packet) -> Option<Engage> {
    let (bx, by) = (view.x, view.y);
    let (target, act) = match *p {
        Packet::Scenery { x, y, .. } => {
            let t = tables.scenery_target(realm, bx, by, x, y)?;
            (Target::Scenery { x, y, id: t.id, dir: t.dir }, Act::Object)
        }
        Packet::Wall { x, y, dir, .. } => {
            let t = tables.wall_target(realm, bx, by, x, y, dir)?;
            (Target::Wall { x, y, id: t.id, dir }, Act::Object)
        }
        Packet::Talk { npc } | Packet::NpcCommand { npc, .. } | Packet::Attack { npc } => {
            (Target::Npc(npc), Act::Mob(Rule::Melee))
        }
        Packet::Take { x, y, id } => (Target::Ground { x, y, id }, Act::Ground(GroundAct::Take { widened: false })),
        Packet::Use { slot, on, .. } => match on {
            On::Wall { x, y, dir } => {
                let t = tables.wall_target(realm, bx, by, x, y, dir)?;
                (Target::Wall { x, y, id: t.id, dir }, Act::Object)
            }
            On::Scenery { x, y } => {
                let t = tables.scenery_target(realm, bx, by, x, y)?;
                (Target::Scenery { x, y, id: t.id, dir: t.dir }, Act::Object)
            }
            On::Npc(npc) => (Target::Npc(npc), Act::Mob(Rule::Melee)),
            // EngageOps.useOn(item, player) breaks no fight off.
            On::Player(player) => {
                return Some(Engage { target: Target::Player(player), act: Act::Mob(Rule::Melee), breaks_off: false });
            }
            On::Ground { x, y, id } => {
                let tinderbox = view.inventory.get(slot as usize).is_some_and(|i| i.id == TINDERBOX);
                (
                    Target::Ground { x, y, id },
                    Act::Ground(if tinderbox { GroundAct::Tinderbox } else { GroundAct::Use }),
                )
            }
            On::Slot(_) => return None,
        },
        Packet::Cast { on: Some((x, y)), .. } => {
            let t = tables.scenery_target(realm, bx, by, x, y)?;
            (Target::Scenery { x, y, id: t.id, dir: t.dir }, Act::CastOnScenery)
        }
        _ => return None,
    };
    Some(Engage { target, act, breaks_off: true })
}

/// Sends what `Walk::engage` answered for the script's click `p`: the walk toward its target, a door or a
/// transport on the way, and `p` itself where it fires (lab.ts `engaged`).
fn send_engaged<S: Seat>(
    realm: &Realm,
    seat: &mut S,
    client: &mut Client,
    p: &Packet,
    c: &Commands,
    nav: &mut Nav,
    walking: &mut Walking,
) {
    let world = &realm.map;
    walking.engages += 1;
    for o in &c.outs {
        match *o {
            Out::Walk => {
                let (x, y) = world.xy(*c.tiles.last().expect("a walk's tiles"));
                seat.send(&Packet::Walk { x: x as u16, y: y as u16 }, &c.tiles);
            }
            // A door in the walk's way opens by its first command, as the lab's walk clicks it.
            Out::Click(Click::Wall { x, y, dir }) => seat.send(&Packet::Wall { x, y, dir, op: 1 }, &[]),
            Out::Click(Click::Scenery { x, y }) => seat.send(&Packet::Scenery { x, y, op: 1 }, &[]),
            Out::Fire => {
                walking.fired += 1;
                seat.send(p, &[]);
            }
            Out::Take { transport, .. } => client.untaken = Some(transport),
            // The crossing's act as its packet: a walk the step sent before it goes first, which the act then waits on.
            Out::Cross(act) => {
                walking.takes += 1;
                walking.acts += !matches!(act, crate::walker::cross::Act::Wall { .. } | crate::walker::cross::Act::Scenery { .. })
                    as u64;
                *walking.took.entry(nav.crossing().map_or(u32::MAX, |c| c.0)).or_default() += 1;
                match host::crossing_step(seat, nav, act) {
                    Some(s) => {
                        if let Some(p) = crossing_packet(seat, s) {
                            seat.send(&p, &[]);
                        }
                    }
                    None => client.unheld = Some(host::unheld(act)),
                }
            }
            Out::Bank { .. } => nav.banked(),
            // As `bot.route`'s: nothing is sent while an NPC blocks the walk.
            Out::NpcBlocking { .. } => walking.blocked += 1,
            Out::Wait | Out::Arrived => {}
            Out::NoRoute => walking.engage_no_route += 1,
            Out::Stuck { transport, why, .. } => {
                walking.stuck += 1;
                *walking.stuck_by.entry((transport, format!("{why:?} (engage)"))).or_default() += 1;
            }
        }
    }
}

/// The packet a crossing's step sends from the bot's client: a slot's item read off the pack, a worn one's off the
/// equipment tab.
fn crossing_packet<S: Seat>(seat: &S, step: RouteStep) -> Option<Packet> {
    let on = |d: Door| match d.kind {
        K_WALL => On::Wall { x: d.x, y: d.y, dir: d.dir },
        K_NPC => On::Npc(d.x),
        _ => On::Scenery { x: d.x, y: d.y },
    };
    let pack = seat.account().inv.len();
    let slot = |(kind, k): (u8, u8)| (kind == WORN || (kind == SLOT && (k as usize) < pack)).then_some(k);
    Some(match step {
        RouteStep::Interact { kind: K_WALL, x, y, dir, command } => Packet::Wall { x, y, dir, op: command },
        RouteStep::Interact { kind: K_NPC, x, command, .. } => Packet::NpcCommand { npc: x, op: command },
        RouteStep::Talk(x) => Packet::Talk { npc: x },
        RouteStep::Interact { x, y, command, .. } => Packet::Scenery { x, y, op: command },
        RouteStep::Use { item, on: o } => Packet::Use { slot: item.1, worn: item.0 == WORN, on: on(o) },
        RouteStep::Answer(option) => Packet::Answer { option },
        RouteStep::Equip(slot) => Packet::Equip { slot },
        RouteStep::Unequip(item) => Packet::Unequip { slot: slot(item)?, worn: item.0 == WORN },
        RouteStep::Cast { spell, on: o } => Packet::Cast { spell, on: o.map(|d| (d.x, d.y)) },
        RouteStep::ItemCommand(item) => Packet::ItemCommand { slot: slot(item)?, worn: item.0 == WORN, command: 0 },
        RouteStep::UseOnItem { item, on } => {
            Packet::Use { slot: slot(item)?, worn: item.0 == WORN, on: On::Slot(slot(on)?) }
        }
        RouteStep::Buy { item, amount } => Packet::Buy { item, amount: amount as u32 },
        RouteStep::Walk(..) | RouteStep::NpcBlocking { .. } | RouteStep::Wait => return None,
    })
}
