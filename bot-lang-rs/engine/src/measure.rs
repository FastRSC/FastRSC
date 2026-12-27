//! Where a bot-tick's time goes against what it is charged (feature `measure`, off by default): each of the host's
//! answers timed at the runtime's boundary with the host (`Measured`), by its kind, beside what the run charged for
//! it; each bot-tick's run, its skip gate and its host time; and with feature `nodes`, a sampler that reads which node
//! of the runtime's runs (bot_lang's `measure`), for each kind's own time. A measurement changes no charge and no
//! decision: `Measured` hands every call on as it came and its answer back as it went.
//!
//! The ruler's knobs:
//!   RULER_SAMPLE_US (default 100): the sampler's period, in microseconds.
//!   RULER_MEASURE_TSV=<path>: the same, as rows appended to the file, for the price bench (probes/suite.sh): each
//!   answer's kind by its group, its first call in a bot-tick (cold) apart from the rest, each call's ns a charged CPU,
//!   and its calls by what they were charged (a formula's fit across its inputs).

use bot_lang::api::{ANSWER_ITEM, ARG_ITEM, Command, CompareOp, FACT, Name, TEST, ask_cost, command_cost};
use bot_lang::{Cx, Made, Test, Value};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::time::Instant;

#[inline(always)]
pub fn now() -> u64 {
    // SAFETY: rdtsc reads the time-stamp counter, which every x86_64 has.
    unsafe { std::arch::x86_64::_rdtsc() }
}

/// The time-stamp counter's rate and a pair of reads' own cost, both measured.
#[derive(Clone, Copy)]
pub struct Tsc {
    pub per_ns: f64,
    pub pair: u64,
}

impl Tsc {
    pub fn calibrate() -> Tsc {
        let (t0, c0) = (Instant::now(), now());
        while t0.elapsed().as_millis() < 300 {
            std::hint::spin_loop();
        }
        let (c1, ns) = (now(), t0.elapsed().as_nanos() as f64);
        let mut pair = u64::MAX;
        for _ in 0..100_000 {
            let a = now();
            let b = now();
            pair = pair.min(b - a);
        }
        Tsc { per_ns: (c1 - c0) as f64 / ns, pair }
    }

    pub fn ns(&self, cycles: u64) -> f64 {
        cycles as f64 / self.per_ns
    }

    /// A span's time, a pair of reads' cost taken off.
    pub fn span(&self, a: u64, b: u64) -> u64 {
        (b - a).saturating_sub(self.pair)
    }
}

/// The host's answers of one kind.
#[derive(Default)]
pub struct Kind {
    pub cycles: Vec<u32>,
    pub units: Vec<u32>,
    /// Each call's place in its bot-tick: `COLD_TICK` the tick's first answer, `COLD_KIND` its kind's first, else 0.
    pub cold: Vec<u8>,
}

pub const COLD_TICK: u8 = 2;
pub const COLD_KIND: u8 = 1;

/// A run's host answers by kind (bot_lang's `measure` kinds, `MEMBER` and `COMPARE` beside them for a thing's fact and
/// a fact compared), and a route call that bought a plan apart.
#[derive(Default)]
pub struct Calls {
    pub kinds: BTreeMap<u16, Kind>,
    /// The bot-tick's host time so far, in cycles, and the plans' prices it bought.
    pub tick: u64,
    pub tick_aside: u32,
    /// The bot-tick's time so far in the measurement's own bookkeeping round the answers, in cycles: the script's
    /// side is its run less the host's time and this.
    pub tick_own: u64,
    /// The kinds the bot-tick has answered so far.
    tick_kinds: Vec<u16>,
    /// The bot-tick's first answers of each kind together so far (cycles, units), the tick's first with them: one call
    /// of `FIRSTS` once the tick is done.
    tick_firsts: (u64, u64),
    last: Option<u16>,
}

/// `bot.route` that planned: what it took beside its plan's flat price.
pub const ROUTE_PLANNED: u16 = 1500;
/// A bot-tick's first answers of each kind together (`Calls::tick_firsts`): what its caches found cold, against what
/// they were charged, the tick's fee (`TICK_FEE`) with them.
pub const FIRSTS: u16 = 1501;
/// A thing's or a slot's fact (`Host::member`), beside the host kind of its name.
pub const MEMBER: u16 = 4096;
/// A fact compared with a number (`Host::compare`), beside the host kind of its name.
pub const COMPARE: u16 = 8192;

impl Calls {
    /// A bot-tick begins: its host time, plans and kinds answered start at none.
    pub fn begin_tick(&mut self) {
        let (cycles, units) = std::mem::take(&mut self.tick_firsts);
        if units > 0 {
            let k = self.kinds.entry(FIRSTS).or_default();
            k.cycles.push(cycles.min(u32::MAX as u64) as u32);
            k.units.push(units.min(u32::MAX as u64) as u32);
            k.cold.push(COLD_TICK);
        }
        self.tick = 0;
        self.tick_aside = 0;
        self.tick_own = 0;
        self.tick_kinds.clear();
    }

    fn add(&mut self, kind: u16, cycles: u64, units: u32) {
        let cold = if self.tick_kinds.is_empty() {
            COLD_TICK
        } else if !self.tick_kinds.contains(&kind) {
            COLD_KIND
        } else {
            0
        };
        if cold != 0 {
            self.tick_kinds.push(kind);
            self.tick_firsts.0 += cycles;
            self.tick_firsts.1 += units as u64;
        }
        let k = self.kinds.entry(kind).or_default();
        k.cycles.push(cycles.min(u32::MAX as u64) as u32);
        k.units.push(units);
        k.cold.push(cold);
        self.tick += cycles;
        self.last = Some(kind);
    }

    /// What the host took beside the work after the last answer: a route's plan.
    fn aside(&mut self, units: u32) {
        if units == 0 {
            return;
        }
        self.tick_aside = self.tick_aside.saturating_add(units);
        let Some(last) = self.last else { return };
        let k = self.kinds.get_mut(&last).expect("the last kind");
        let (c, u) = (k.cycles.pop().expect("its call"), k.units.pop().expect("its call"));
        let cold = k.cold.pop().expect("its call");
        if cold != 0 {
            self.tick_firsts.1 += units as u64;
        }
        let kind = if last == bot_lang::measure::host(Name::Route) { ROUTE_PLANNED } else { last };
        let k = self.kinds.entry(kind).or_default();
        k.cycles.push(c);
        k.units.push(u.saturating_add(units));
        k.cold.push(cold);
    }
}

/// A kind as the reports name it.
pub fn label(k: u16) -> String {
    match k {
        ROUTE_PLANNED => "host route (planned)".to_owned(),
        FIRSTS => "tick: first answers of each kind".to_owned(),
        _ if k >= COMPARE => format!("compare {}", bot_lang::measure::name(k - COMPARE).trim_start_matches("host ")),
        _ if k >= MEMBER => format!("member {}", bot_lang::measure::name(k - MEMBER).trim_start_matches("host ")),
        _ => bot_lang::measure::name(k),
    }
}

/// What a kind's time scales with, for setting its price on another machine against this one's (probes/compare.py):
/// the host's reads of a bot's own state, of defs, of the view's tables, its commands, the walker's searches and plans,
/// the sight walks, and the runtime's bookkeeping round its answers.
pub fn group(label: &str) -> &'static str {
    let name = label.rsplit(' ').next().unwrap_or(label);
    if label.starts_with("host command") {
        return "host-command";
    }
    if label == "host route (planned)" {
        return "walker-plan";
    }
    if label.starts_with("member ") && !matches!(name, "sees" | "shopPrice") {
        return "host-view";
    }
    match name {
        "nearestScenery" | "nearestWall" | "nearestNpc" | "nearestGroundItem" | "nearestPlayer" | "reachable"
        | "route" => "walker-search",
        "seenBy" | "sees" | "blocked" => "host-sight",
        "scenery" | "walls" | "npcs" | "players" | "groundItems" | "sceneryAt" | "wallsAt" | "npcsAt" | "playersAt"
        | "groundItemsAt" | "npc" | "player" => "host-view",
        "(data)" | "lookup" | "def" | "id" | "name" | "commands" | "stackable" | "members" | "wearable" | "value"
        | "heals" | "wieldLevel" | "wieldSkill" | "gives" | "gives2" | "level2" | "maxHit" | "attack" | "strength"
        | "defense" | "hits" | "width" | "height" => "host-def",
        "lacks" | "testing" | "tested" | "other" => "host-runtime",
        _ => "host-fact",
    }
}

/// A host whose answers are timed and their charges kept, at the runtime's boundary.
pub struct Measured<'a, H> {
    pub host: &'a mut H,
    pub calls: &'a mut Calls,
    pub tsc: Tsc,
}

macro_rules! timed {
    ($self:ident, $kind:expr, $slot:expr, $cx:ident, $cost:expr, $call:expr, $items:expr) => {{
        let kind: u16 = $kind;
        #[cfg(feature = "nodes")]
        let _k = bot_lang::measure::enter(kind);
        let a0 = now();
        let left = $cx.left();
        let a = now();
        let v = $call;
        let b = now();
        let charged = left.saturating_sub($cx.left());
        let items: u32 = $items(&*$cx, &v);
        $self.calls.add(kind + $slot, $self.tsc.span(a, b), $cost + charged + items * ANSWER_ITEM);
        $self.calls.tick_own += now().saturating_sub(a0).saturating_sub(b - a);
        v
    }};
}

fn none<P: Clone, T>(_: &Cx<P>, _: &T) -> u32 {
    0
}

/// What the run charged for a call's arguments' lists before it asked (run.rs `usable`): `ARG_ITEM` an item, nested
/// ones too, for the host's reading of them, which the call's time holds.
fn arg_units<P: Clone>(cx: &Cx<P>, args: &[Value<P>]) -> u32 {
    fn items<P: Clone>(cx: &Cx<P>, v: &Value<P>) -> u32 {
        let n = cx.len(v).unwrap_or(0);
        (0..n).map(|i| 1 + items(cx, &cx.item(v, i))).sum()
    }
    args.iter().map(|a| items(cx, a)).sum::<u32>() * ARG_ITEM
}

fn items<P: Clone>(cx: &Cx<P>, v: &Value<P>) -> u32 {
    cx.len(v).unwrap_or(0) as u32
}

impl<H: bot_lang::Host> bot_lang::Host for Measured<'_, H>
where
    H::Packet: Clone,
{
    type Packet = H::Packet;

    fn kind_name(&self, kind: u8) -> &str {
        self.host.kind_name(kind)
    }

    fn thing_kind(&self, kind: u8) -> Option<u16> {
        self.host.thing_kind(kind)
    }

    fn bot(
        &mut self,
        cx: &mut Cx<Self::Packet>,
        name: Name,
        args: Option<&[Value<Self::Packet>]>,
    ) -> Value<Self::Packet> {
        let cost = ask_cost(name, false) + args.map_or(0, |a| arg_units(cx, a));
        timed!(self, bot_lang::measure::host(name), 0, cx, cost, self.host.bot(cx, name, args), items)
    }

    fn member(
        &mut self,
        cx: &mut Cx<Self::Packet>,
        kind: u8,
        id: u64,
        name: Name,
        args: Option<&[Value<Self::Packet>]>,
    ) -> Value<Self::Packet> {
        timed!(
            self,
            bot_lang::measure::host(name),
            MEMBER,
            cx,
            ask_cost(name, true) + args.map_or(0, |a| arg_units(cx, a)),
            self.host.member(cx, kind, id, name, args),
            items
        )
    }

    fn command(&mut self, cx: &mut Cx<Self::Packet>, cmd: Command, args: &[Value<Self::Packet>]) -> Made<Self::Packet> {
        let cost = command_cost(cmd) + arg_units(cx, args);
        timed!(self, bot_lang::measure::command(cmd), 0, cx, cost, self.host.command(cx, cmd, args), none)
    }

    fn compare(
        &mut self,
        cx: &mut Cx<Self::Packet>,
        on: Option<(u8, u64)>,
        name: Name,
        args: &[Value<Self::Packet>],
        op: CompareOp,
        rhs: f64,
    ) -> Option<bool> {
        timed!(
            self,
            bot_lang::measure::host(name),
            COMPARE,
            cx,
            ask_cost(name, on.is_some()),
            self.host.compare(cx, on, name, args, op, rhs),
            none
        )
    }

    fn def(&mut self, cx: &mut Cx<Self::Packet>, kind: u8, id: i32, name: Name) -> Value<Self::Packet> {
        timed!(self, bot_lang::measure::DEF, 0, cx, FACT, self.host.def(cx, kind, id, name), items)
    }

    fn lookup(
        &mut self,
        cx: &mut Cx<Self::Packet>,
        kind: u8,
        by_name: bool,
        key: &Value<Self::Packet>,
    ) -> Result<Value<Self::Packet>, Value<Self::Packet>> {
        timed!(self, bot_lang::measure::LOOKUP, 0, cx, FACT, self.host.lookup(cx, kind, by_name, key), none)
    }

    fn lacks(&mut self, cx: &mut Cx<Self::Packet>, v: &Value<Self::Packet>) -> Option<Value<Self::Packet>> {
        timed!(self, bot_lang::measure::LACKS, 0, cx, ARG_ITEM, self.host.lacks(cx, v), none)
    }

    fn aside(&mut self) -> u32 {
        let units = self.other(|h| h.aside());
        self.calls.aside(units);
        units
    }

    fn said(&mut self) -> Option<String> {
        self.other(|h| h.said())
    }

    fn testing(&mut self, cx: &mut Cx<Self::Packet>) {
        timed!(self, bot_lang::measure::TESTING, 0, cx, 0, self.host.testing(cx), none)
    }

    fn tested(&mut self, cx: &mut Cx<Self::Packet>, test: Option<&Test<'_, Self::Packet>>, holds: bool) -> bool {
        timed!(self, bot_lang::measure::TESTED, 0, cx, TEST, self.host.tested(cx, test, holds), none)
    }

    fn ticks_compared(&mut self) {
        self.other(|h| h.ticks_compared())
    }

    fn read_shared(&mut self) {
        self.other(|h| h.read_shared())
    }

    fn remaining(&mut self, n: f64, used: u32, answer: bool) {
        self.other(|h| h.remaining(n, used, answer))
    }

    fn asked(&mut self, at: bot_lang::Site) {
        self.host.asked(at)
    }

    fn took(&mut self, kept: bool, out: &mut Vec<(u64, u64)>) {
        self.other(|h| h.took(kept, out))
    }

    fn again(&mut self, cx: &mut Cx<Self::Packet>, again: bot_lang::Again<'_, Self::Packet>, inputs: &[(u64, u64)]) {
        self.other(|h| h.again(cx, again, inputs))
    }
}

impl<H: bot_lang::Host> Measured<'_, H> {
    /// An answer charged nothing, timed as the host's other work: its time is the tick's host time.
    fn other<T>(&mut self, f: impl FnOnce(&mut H) -> T) -> T {
        #[cfg(feature = "nodes")]
        let _k = bot_lang::measure::enter(bot_lang::measure::HOST_OTHER);
        let a = now();
        let v = f(self.host);
        let b = now();
        self.calls.tick += self.tsc.span(a, b);
        v
    }
}

/// A bot-tick as measured.
#[derive(Clone, Copy, Default)]
pub struct Tick {
    /// Whether the script ran: the gate found something read changed, or there is no gate, or the gate is checked and
    /// runs every tick.
    pub ran: bool,
    /// The gate found nothing read changed (a checked gate runs the tick all the same).
    pub would_skip: bool,
    /// The gate's check, in cycles; 0 for none.
    pub gate: u64,
    /// `Machine::tick_within`, in cycles: the run.
    pub run: u64,
    /// Within the run, the host's answers, in cycles, and the measurement's bookkeeping round them.
    pub host: u64,
    pub own: u64,
    /// What the run charged: all its work, the host's part of it, and the price of a plan beside it.
    pub work: u32,
    pub host_units: u32,
    pub aside: u32,
    /// After the run, uncharged: the tick undone where it passed its limit, its requests of `bot.userMemory` sent and
    /// `bot.memory` saved, in cycles.
    pub after: u64,
}

/// Each script's bot-ticks and host answers.
#[derive(Default)]
pub struct Script {
    pub ticks: Vec<Tick>,
    pub calls: Calls,
}

fn pct(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    sorted[((sorted.len() - 1) as f64 * p).round() as usize]
}

fn stats(mut xs: Vec<f64>) -> (f64, f64, f64, f64) {
    xs.sort_by(f64::total_cmp);
    let mean = xs.iter().sum::<f64>() / xs.len().max(1) as f64;
    (mean, pct(&xs, 0.5), pct(&xs, 0.99), xs.last().copied().unwrap_or(0.0))
}

/// Each script's tables: its bot-ticks' time against their charge, and its host answers by kind.
pub fn report(name: &str, s: &Script, tsc: Tsc) {
    let ran: Vec<&Tick> = s.ticks.iter().filter(|t| t.ran).collect();
    let skipped: Vec<&Tick> = s.ticks.iter().filter(|t| !t.ran).collect();
    println!(
        "measure {name}: {} bot-ticks, {} ran, {} skipped, {} the gate would skip; tsc {:.4} GHz, a pair of reads {} cycles",
        s.ticks.len(),
        ran.len(),
        skipped.len(),
        s.ticks.iter().filter(|t| t.would_skip).count(),
        tsc.per_ns,
        tsc.pair
    );
    let ns = |c: u64| tsc.ns(c);
    let script_ns: Vec<f64> = ran.iter().map(|t| ns(t.run.saturating_sub(t.host + t.own))).collect();
    let own_ns: Vec<f64> = ran.iter().map(|t| ns(t.own)).collect();
    let host_ns: Vec<f64> = ran.iter().map(|t| ns(t.host)).collect();
    let script_u: Vec<f64> = ran.iter().map(|t| (t.work - t.host_units) as f64).collect();
    let host_u: Vec<f64> = ran.iter().map(|t| t.host_units as f64).collect();
    let (sn, hn) = (script_ns.iter().sum::<f64>(), host_ns.iter().sum::<f64>());
    let (su, hu) = (script_u.iter().sum::<f64>(), host_u.iter().sum::<f64>());
    for (what, xs) in [
        ("script ns", script_ns),
        ("measuring's own ns", own_ns),
        ("script CPU", script_u),
        ("game calls ns", host_ns),
        ("game calls CPU", host_u),
        ("plans' price CPU", ran.iter().map(|t| t.aside as f64).collect()),
    ] {
        let (mean, p50, p99, max) = stats(xs);
        println!("measure {name}: a run tick's {what}: mean {mean:.1}, p50 {p50:.1}, p99 {p99:.1}, max {max:.1}");
    }
    let plans: f64 = ran.iter().map(|t| t.aside as f64).sum();
    println!(
        "measure {name}: ns a charged CPU: script {:.2}, game calls {:.2} with route plans' prices, {:.2} without",
        sn / su.max(1.0),
        hn / (hu + plans).max(1.0),
        hn / hu.max(1.0)
    );
    // The costliest run ticks by what they were charged: their split.
    let mut by: Vec<&&Tick> = ran.iter().collect();
    by.sort_by_key(|t| std::cmp::Reverse(t.work));
    for t in by.iter().take(3) {
        println!(
            "measure {name}: costly tick: script {} CPU in {:.0} ns, game calls {} CPU in {:.0} ns, plan {}; \
             measuring's own {:.0} ns",
            t.work - t.host_units,
            ns(t.run.saturating_sub(t.host + t.own)),
            t.host_units,
            ns(t.host),
            t.aside,
            ns(t.own)
        );
    }
    // The run ticks charged 3,000 CPU or more costliest a charged CPU, the measurement's own time aside: their split,
    // and the 99th percentile's.
    let mut dear: Vec<(f64, &&Tick)> = ran
        .iter()
        .filter(|t| t.work + t.aside >= 3_000)
        .map(|t| (ns(t.run.saturating_sub(t.own)) / (t.work + t.aside) as f64, t))
        .collect();
    dear.sort_by(|a, b| b.0.total_cmp(&a.0));
    let p99 = dear.len() / 100;
    for &(r, t) in dear.iter().take(3).chain(dear.get(p99)) {
        println!(
            "measure {name}: dear tick, {r:.2} ns a CPU: script {} CPU in {:.0} ns, game calls {} CPU in {:.0} ns, plan {}",
            t.work - t.host_units,
            ns(t.run.saturating_sub(t.host + t.own)),
            t.host_units,
            ns(t.host),
            t.aside
        );
    }
    let would: Vec<&Tick> = s.ticks.iter().filter(|t| t.would_skip).collect();
    let changed: Vec<&Tick> = s.ticks.iter().filter(|t| t.ran && !t.would_skip).collect();
    for (what, ts) in
        [("skipped", &skipped), ("ran", &ran), ("the gate would skip", &would), ("the gate would run", &changed)]
    {
        let g: Vec<f64> = ts.iter().filter(|t| t.gate > 0).map(|t| ns(t.gate)).collect();
        if !g.is_empty() {
            let n = g.len();
            let (mean, p50, p99, max) = stats(g);
            println!(
                "measure {name}: gate check, tick {what}: {n}, ns mean {mean:.1}, p50 {p50:.1}, p99 {p99:.1}, max {max:.1}"
            );
        }
    }
    println!(
        "measure {name}: {:<34} {:>9} {:>9} {:>9} {:>9} {:>9} {:>9} {:>9} {:>8}",
        "host answer", "count", "ns mean", "ns p50", "ns p99", "ns max", "CPU mean", "CPU max", "ns/CPU"
    );
    for (k, kind) in &s.calls.kinds {
        let label = label(*k);
        let n = kind.cycles.len();
        let total_ns: f64 = kind.cycles.iter().map(|&c| ns(c as u64)).sum();
        let total_u: f64 = kind.units.iter().map(|&u| u as f64).sum();
        let (mean, p50, p99, max) = stats(kind.cycles.iter().map(|&c| ns(c as u64)).collect());
        let umax = kind.units.iter().copied().max().unwrap_or(0);
        let per = if total_u > 0.0 { format!("{:.1}", total_ns / total_u) } else { "free".into() };
        println!(
            "measure {name}: {label:<34} {n:>9} {mean:>9.1} {p50:>9.1} {p99:>9.1} {max:>9.1} {:>9.1} {umax:>9} {per:>8}",
            total_u / n.max(1) as f64
        );
    }
}

#[cfg(feature = "nodes")]
pub mod sampler {
    //! A timer that interrupts the thread at a fixed rate and counts the runtime's kind running
    //! (bot_lang::measure::CUR): each kind's samples are its own time.

    use bot_lang::measure::{COUNT, CUR, KINDS};
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

    pub static SAMPLES: [AtomicU64; KINDS] = [const { AtomicU64::new(0) }; KINDS];

    #[repr(C)]
    struct Timespec {
        sec: i64,
        nsec: i64,
    }

    #[repr(C)]
    struct Itimerspec {
        interval: Timespec,
        value: Timespec,
    }

    #[repr(C)]
    struct Sigevent {
        value: u64,
        signo: i32,
        notify: i32,
        tid: i32,
        pad: [i32; 11],
    }

    unsafe extern "C" {
        fn signal(sig: i32, handler: extern "C" fn(i32)) -> usize;
        fn timer_create(clock: i32, ev: *mut Sigevent, id: *mut usize) -> i32;
        fn timer_settime(id: usize, flags: i32, new: *const Itimerspec, old: *mut Itimerspec) -> i32;
        fn gettid() -> i32;
    }

    const SIGPROF: i32 = 27;
    const CLOCK_MONOTONIC: i32 = 1;
    const SIGEV_THREAD_ID: i32 = 4;

    extern "C" fn on_signal(_: i32) {
        let k = CUR.load(Relaxed) as usize;
        let s = &SAMPLES[k];
        s.store(s.load(Relaxed) + 1, Relaxed);
    }

    pub struct Sampler {
        id: usize,
        pub period_ns: u64,
    }

    impl Sampler {
        /// Every count and sample so far dropped, and the timer started on this thread.
        pub fn start(period_ns: u64) -> Sampler {
            for c in COUNT.iter().chain(SAMPLES.iter()) {
                c.store(0, Relaxed);
            }
            let mut id = 0usize;
            // SAFETY: plain C calls with valid pointers; the handler touches atomics alone.
            unsafe {
                signal(SIGPROF, on_signal);
                let mut ev =
                    Sigevent { value: 0, signo: SIGPROF, notify: SIGEV_THREAD_ID, tid: gettid(), pad: [0; 11] };
                assert_eq!(timer_create(CLOCK_MONOTONIC, &mut ev, &mut id), 0, "timer_create");
                let p = Timespec { sec: 0, nsec: period_ns as i64 };
                let spec = Itimerspec { interval: Timespec { sec: 0, nsec: period_ns as i64 }, value: p };
                assert_eq!(timer_settime(id, 0, &spec, std::ptr::null_mut()), 0, "timer_settime");
            }
            Sampler { id, period_ns }
        }

        pub fn stop(&self) {
            let zero = Itimerspec { interval: Timespec { sec: 0, nsec: 0 }, value: Timespec { sec: 0, nsec: 0 } };
            // SAFETY: as in `start`.
            unsafe {
                timer_settime(self.id, 0, &zero, std::ptr::null_mut());
            }
        }
    }

    /// Each kind's share of the samples and its count, and its time a count at `ns_a_sample`; the runtime's kinds
    /// (nodes) apart from the host's and the ruler's.
    pub fn report(label: &str, wall_ns: f64, period_ns: u64) {
        let total: u64 = SAMPLES.iter().map(|s| s.load(Relaxed)).sum();
        let ns_a_sample = wall_ns / total.max(1) as f64;
        let node = |k: usize| (16..1024).contains(&k);
        let node_samples: u64 = (0..KINDS).filter(|&k| node(k)).map(|k| SAMPLES[k].load(Relaxed)).sum();
        let node_count: u64 = (0..KINDS).filter(|&k| node(k)).map(|k| COUNT[k].load(Relaxed)).sum();
        println!(
            "nodes {label}: {total} samples, {:.0} ns a sample ({period_ns} set); nodes: {node_count} begun, {node_samples} samples ({:.1}%), {:.2} ns a node",
            ns_a_sample,
            100.0 * node_samples as f64 / total.max(1) as f64,
            node_samples as f64 * ns_a_sample / node_count.max(1) as f64
        );
        println!(
            "nodes {label}: {:<34} {:>12} {:>8} {:>10} {:>8} {:>9}",
            "kind", "count", "count %", "samples", "time %", "ns each"
        );
        let mut rows: Vec<usize> =
            (0..KINDS).filter(|&k| SAMPLES[k].load(Relaxed) > 0 || COUNT[k].load(Relaxed) > 0).collect();
        rows.sort_by_key(|&k| std::cmp::Reverse(SAMPLES[k].load(Relaxed)));
        for k in rows {
            let (s, c) = (SAMPLES[k].load(Relaxed), COUNT[k].load(Relaxed));
            let each = if c > 0 { format!("{:.2}", s as f64 * ns_a_sample / c as f64) } else { "-".into() };
            let cpct = if node(k) { format!("{:.2}", 100.0 * c as f64 / node_count.max(1) as f64) } else { "-".into() };
            println!(
                "nodes {label}: {:<34} {c:>12} {cpct:>8} {s:>10} {:>8.2} {each:>9}",
                bot_lang::measure::name(k as u16),
                100.0 * s as f64 / total.max(1) as f64
            );
        }
    }
}

/// The walker's and the host's `nearest*` phases (walk::prof), each kind's phases: mean, p50, p99, max ns a call.
pub fn print_prof(tsc: &Tsc) {
    let calls = walk::prof::take();
    let names: [(u8, &str, &[&str]); 5] = [
        (0, "walker nearest_engaged", &["locs", "sorts", "targets' goals", "lines", "search", "ties", "walk back"]),
        (1, "host nearest", &["memo", "shown", "prefer", "walker", "version"]),
        (2, "host nearest_version", &["shown+version"]),
        (
            3,
            "host route stepped",
            &["kept, follows", "step_toward less nav", "nav.step", "stretch, memo", "reads, handed"],
        ),
        (
            4,
            "navigator step",
            &[
                "read view, bodies",
                "regoal, recall",
                "plan",
                "local switch",
                "order",
                "doors ahead",
                "body ahead, out",
                "hold stretch",
            ],
        ),
    ];
    for (kind, name, phases) in names {
        let of: Vec<&walk::prof::Call> = calls.iter().filter(|c| c.kind == kind).collect();
        if of.is_empty() {
            continue;
        }
        let mut total: Vec<u64> = of.iter().map(|c| c.phases.iter().map(|&p| p as u64).sum()).collect();
        total.sort_unstable();
        let q = |v: &[u64], f: f64| tsc.ns(v[((v.len() - 1) as f64 * f) as usize]);
        let mean = |v: &[u64]| tsc.ns(v.iter().sum::<u64>()) / v.len() as f64;
        println!(
            "prof {name}: {} calls, ns a call mean {:.0} p50 {:.0} p99 {:.0} max {:.0}",
            of.len(),
            mean(&total),
            q(&total, 0.5),
            q(&total, 0.99),
            q(&total, 1.0)
        );
        let mut slow: Vec<(u64, usize)> =
            of.iter().enumerate().map(|(i, c)| (c.phases.iter().map(|&p| p as u64).sum(), i)).collect();
        slow.sort_unstable_by(|a, b| b.cmp(a));
        for &(t, i) in slow.iter().take(4) {
            let ph: Vec<String> =
                of[i].phases[..phases.len()].iter().map(|&p| format!("{:.0}", tsc.ns(p as u64))).collect();
            println!("prof {name}:   slow call {i}: {:.0} ns, phases {}", tsc.ns(t), ph.join(" "));
        }
        for (i, p) in phases.iter().enumerate() {
            let mut v: Vec<u64> = of.iter().map(|c| c.phases[i] as u64).collect();
            v.sort_unstable();
            println!(
                "prof {name}:   {p:<16} mean {:>8.0} p50 {:>8.0} p99 {:>8.0} max {:>9.0}",
                mean(&v),
                q(&v, 0.5),
                q(&v, 0.99),
                q(&v, 1.0)
            );
        }
    }
}

/// What a run's tables say, as rows of the price bench's results (probes/suite.sh, `RESULT_COLUMNS`), appended to
/// `path`: each answer's kind, all its calls, the first of the bot-tick (`cold`), the first of its kind in it
/// (`cold-kind`) and the rest (`warm`), and its calls by what they were charged, a power of two apart (`units<=N`);
/// and the bot-ticks' own rows: the run by what it was charged, the script's side alone, the gate's check and the
/// work after the run.
pub fn tsv(path: &str, realm: &str, name: &str, s: &Script, tsc: Tsc) {
    let mut out = String::new();
    let mut row = |group: &str, method: &str, phase: &str, ns: &[f64], units: &[f64]| {
        if ns.is_empty() {
            return;
        }
        let mut sorted = ns.to_vec();
        sorted.sort_by(f64::total_cmp);
        let mut u = units.to_vec();
        u.sort_by(f64::total_cmp);
        // Each call's ns a charged CPU; a call charged nothing is left out of the ratios.
        let mut r: Vec<f64> = ns.iter().zip(units).filter(|(_, u)| **u > 0.0).map(|(n, u)| n / u).collect();
        r.sort_by(f64::total_cmp);
        let (sn, su): (f64, f64) = (ns.iter().sum(), units.iter().sum());
        let _ = writeln!(
            out,
            "ruler\t{realm}\t{name}\t{group}\t{method}\t{phase}\t{}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}",
            ns.len(),
            sn / ns.len() as f64,
            pct(&sorted, 0.5),
            pct(&sorted, 0.99),
            pct(&sorted, 0.999),
            sorted[sorted.len() - 1],
            pct(&u, 0.5),
            u[u.len() - 1],
            pct(&r, 0.5),
            pct(&r, 0.99),
            pct(&r, 0.999),
            r.last().copied().unwrap_or(0.0),
            if su > 0.0 { sn / su } else { 0.0 }
        );
    };
    let ns = |c: u64| tsc.ns(c);
    for (k, kind) in &s.calls.kinds {
        let label = label(*k);
        let group = group(&label);
        let all_ns: Vec<f64> = kind.cycles.iter().map(|&c| ns(c as u64)).collect();
        let all_u: Vec<f64> = kind.units.iter().map(|&u| u as f64).collect();
        row(group, &label, "all", &all_ns, &all_u);
        for (phase, keep) in [("cold", COLD_TICK), ("cold-kind", COLD_KIND), ("warm", 0)] {
            let at: Vec<usize> = (0..kind.cold.len()).filter(|&i| kind.cold[i] == keep).collect();
            let n: Vec<f64> = at.iter().map(|&i| all_ns[i]).collect();
            let u: Vec<f64> = at.iter().map(|&i| all_u[i]).collect();
            row(group, &label, phase, &n, &u);
        }
        // By what each call was charged: a formula's fit across its inputs.
        let mut bins: BTreeMap<u32, (Vec<f64>, Vec<f64>)> = BTreeMap::new();
        for (n, &u) in all_ns.iter().zip(&kind.units) {
            let b = bins.entry(u.max(1).next_power_of_two()).or_default();
            b.0.push(*n);
            b.1.push(u as f64);
        }
        if bins.len() > 1 {
            for (top, (n, u)) in &bins {
                row(group, &label, &format!("units<={top}"), n, u);
            }
        }
    }
    let ran: Vec<&Tick> = s.ticks.iter().filter(|t| t.ran).collect();
    // The run's time, the measurement's own aside, against all it was charged, its plans' prices too; by charge.
    let charged = |t: &Tick| (t.work + t.aside) as f64;
    let whole = |t: &Tick| ns(t.run.saturating_sub(t.own));
    for (phase, lo, hi) in [
        ("all", 0.0, f64::INFINITY),
        ("charged<3000CPU", 0.0, 3_000.0),
        ("charged<9000CPU", 3_000.0, 9_000.0),
        ("charged<30000CPU", 9_000.0, 30_000.0),
        ("charged<300000CPU", 30_000.0, 300_000.0),
        ("charged>=300000CPU", 300_000.0, f64::INFINITY),
    ] {
        let ts: Vec<&&Tick> = ran.iter().filter(|t| (lo..hi).contains(&charged(t))).collect();
        let n: Vec<f64> = ts.iter().map(|t| whole(t)).collect();
        let u: Vec<f64> = ts.iter().map(|t| charged(t)).collect();
        row("tick", "tick: run", phase, &n, &u);
    }
    let n: Vec<f64> = ran.iter().map(|t| ns(t.run.saturating_sub(t.host + t.own))).collect();
    let u: Vec<f64> = ran.iter().map(|t| (t.work - t.host_units) as f64).collect();
    row("tick", "tick: script side", "all", &n, &u);
    let n: Vec<f64> = ran.iter().map(|t| ns(t.after)).collect();
    row("tick", "tick: after the run (uncharged)", "all", &n, &vec![0.0; n.len()]);
    for (phase, skipped) in [("skipped", true), ("ran", false)] {
        let n: Vec<f64> = s.ticks.iter().filter(|t| t.gate > 0 && t.ran != skipped).map(|t| ns(t.gate)).collect();
        row("tick", "tick: gate check (uncharged)", phase, &n, &vec![0.0; n.len()]);
    }
    use std::io::Write as _;
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(path).expect("RULER_MEASURE_TSV");
    f.write_all(out.as_bytes()).expect("RULER_MEASURE_TSV written");
}
