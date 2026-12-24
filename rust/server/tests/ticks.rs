//! The live tick driver and the tick times against the Java server's: `TickVectorsTest` made `vectors/ticks.txt`
//! from `LiveTicks` and `TickTimes` over scripted readings of the clock, and each script here is run again and
//! compared. Then the driver's own rules, as Java's `LiveTicksTest` holds them.

use fastrsc_java::random::{Lcg, Random};
use fastrsc_server::tick::{LiveTicks, TickTimes, Ticks};
use std::cell::RefCell;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};

const MS: i64 = 1_000_000;

/// What a script and its driver share: the clock, and what the driver did.
#[derive(Default)]
struct Shared {
    clock: AtomicI64,
    did: Mutex<Vec<String>>,
}

impl Shared {
    fn did(&self, what: String) {
        self.did.lock().unwrap().push(what);
    }

    fn take(&self) -> String {
        let did: Vec<String> = self.did.lock().unwrap().drain(..).collect();
        if did.is_empty() { "-".to_string() } else { did.join(",") }
    }

    fn clock(&self) -> i64 {
        self.clock.load(Ordering::SeqCst)
    }

    fn advance(&self, by: i64) {
        self.clock.store(self.clock().wrapping_add(by), Ordering::SeqCst);
    }
}

struct Script {
    shared: Arc<Shared>,
    tick: i64,
    cost: Arc<AtomicI64>,
    run: i32,
    stop_at: i32,
    stopper: Option<Arc<std::sync::atomic::AtomicBool>>,
    costs: Option<Lcg>,
}

impl Ticks for Script {
    fn tick(&mut self, due_nanos: i64) {
        self.shared.did(format!("t{due_nanos}"));
        self.run += 1;
        self.tick += 1;
        if let Some(costs) = &mut self.costs {
            let cost = if costs.next_int_bound(10) == 0 {
                i64::from(600 + costs.next_int_bound(900)) * MS
            } else {
                i64::from(costs.next_int_bound(40)) * MS + i64::from(costs.next_int_bound(1000))
            };
            self.cost.store(cost, Ordering::SeqCst);
        }
        self.shared.advance(self.cost.load(Ordering::SeqCst));
        if self.run == self.stop_at
            && let Some(stopper) = &self.stopper
        {
            stopper.store(true, Ordering::SeqCst);
        }
    }

    fn skip(&mut self, ticks: i64) {
        self.shared.did(format!("s{ticks}"));
        self.tick += ticks;
    }

    fn current_tick(&mut self) -> i64 {
        self.tick
    }

    fn late(&mut self, tick: i64, slip_nanos: i64, duration_nanos: i64) {
        self.shared.did(format!("l{tick}:{slip_nanos}:{duration_nanos}"));
    }
}

fn hex(s: &str) -> String {
    s.bytes().map(|b| format!("{b:02x}")).collect()
}

fn driver(
    shared: &Arc<Shared>,
    game_tick: i32,
    slot: Option<(i32, i32)>,
    costs: Option<Lcg>,
) -> Result<(LiveTicks<Script>, Arc<AtomicI64>), String> {
    let cost = Arc::new(AtomicI64::new(0));
    let script =
        Script { shared: shared.clone(), tick: 0, cost: cost.clone(), run: 0, stop_at: -1, stopper: None, costs };
    let (clock, logged) = (shared.clone(), shared.clone());
    let clock = Box::new(move || clock.clock());
    let log = Box::new(move |line: &str| logged.did(format!("g{}", hex(line))));
    let d = match slot {
        None => LiveTicks::new(script, clock, game_tick, log),
        Some((slot, slots)) => {
            LiveTicks::in_slot(script, clock, game_tick, slot, slots, log).map_err(|e| e.message.unwrap_or_default())?
        }
    };
    Ok((d, cost))
}

fn int(s: &str) -> i64 {
    s.parse().expect("a number")
}

#[test]
fn the_driver_and_the_times_do_as_javas() {
    let path = format!("{}/tests/vectors/ticks.txt", env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let mut counts = [0; 4];
    for (at, line) in text.lines().enumerate() {
        let f: Vec<&str> = line.split('\t').collect();
        match f[0] {
            "poll" => {
                counts[0] += 1;
                let shared = Arc::new(Shared::default());
                shared.clock.store(int(f[5]), Ordering::SeqCst);
                let slot = (int(f[4]) != 0).then(|| (int(f[3]) as i32, int(f[4]) as i32));
                let (mut d, cost) = driver(&shared, int(f[2]) as i32, slot, None).unwrap();
                for (step, entry) in f[6..].iter().enumerate() {
                    let e: Vec<&str> = entry.split(' ').collect();
                    shared.clock.store(int(e[0]), Ordering::SeqCst);
                    cost.store(int(e[1]), Ordering::SeqCst);
                    d.run();
                    assert_eq!(e[2], shared.take(), "line {}, step {step}", at + 1);
                }
            }
            "drive" => {
                counts[1] += 1;
                let seed = int(f[1]);
                let shared = Arc::new(Shared::default());
                shared.clock.store(int(f[5]), Ordering::SeqCst);
                let costs = Some(Lcg::new(200 + seed));
                let slot = Some((int(f[3]) as i32, int(f[4]) as i32));
                let (mut d, _) = driver(&shared, int(f[2]) as i32, slot, costs).unwrap();
                let stopper = d.stopper();
                d.ticks().stopper = Some(stopper);
                d.ticks().stop_at = 150;
                let mut r = Lcg::new(100 + seed);
                let steps: RefCell<Vec<String>> = RefCell::new(Vec::new());
                d.drive(|nanos| {
                    let moved = if r.next_int_bound(4) == 0 {
                        nanos / 2
                    } else {
                        nanos + i64::from(r.next_int_bound(2_000_000))
                    };
                    steps.borrow_mut().push(format!("{} p{nanos}:{moved}", shared.take()));
                    shared.advance(moved);
                });
                steps.borrow_mut().push(shared.take());
                assert_eq!(f[6..].to_vec(), *steps.borrow(), "line {}", at + 1);
                assert_eq!(150, d.ticks().run);
            }
            "slot" => {
                counts[2] += 1;
                let shared = Arc::new(Shared::default());
                shared.clock.store(7_777 * MS + 3, Ordering::SeqCst);
                let got = match driver(&shared, 430, Some((int(f[1]) as i32, int(f[2]) as i32)), None) {
                    Err(message) => format!("refused {}", hex(&message)),
                    Ok((mut d, _)) => {
                        shared.advance(2 * 430 * MS);
                        d.run();
                        format!("ok {}", shared.take())
                    }
                };
                assert_eq!(f[3], got, "line {}", at + 1);
            }
            "times" => {
                counts[3] += 1;
                let times = TickTimes::new(int(f[1]) as usize);
                for (round, entry) in f[2..].iter().enumerate() {
                    let e: Vec<&str> = entry.split(' ').collect();
                    if e[0] != "-" {
                        for nanos in e[0].split(',') {
                            times.add(int(nanos));
                        }
                    }
                    let summary = if e[1] == "true" { times.drain() } else { times.summary() };
                    assert_eq!(e[2], hex(&summary.to_string()), "line {}, round {round}", at + 1);
                }
            }
            other => panic!("no line {other}"),
        }
    }
    assert_eq!([24, 8, 7, 12], counts);
}

// ---- LiveTicksTest: the live driver on a fake monotonic clock: a tick per tick's length, whole ticks behind
// skipped, each tick started as soon as the clock reaches its due instant.

/// What a fake and its test share.
#[derive(Default)]
struct Bench {
    clock: AtomicI64,
    tick_cost: AtomicI64,
    log: Mutex<Vec<String>>,
}

impl Bench {
    fn clock(&self) -> i64 {
        self.clock.load(Ordering::SeqCst)
    }

    fn set(&self, clock: i64) {
        self.clock.store(clock, Ordering::SeqCst);
    }

    fn cost(&self, cost: i64) {
        self.tick_cost.store(cost, Ordering::SeqCst);
    }

    fn log(&self) -> Vec<String> {
        self.log.lock().unwrap().clone()
    }
}

struct Fake {
    bench: Arc<Bench>,
    tick: i64,
    run: i32,
    skips: Vec<i64>,
    due: Vec<i64>,
    late: Vec<String>,
    started_at: Vec<i64>,
    ended_at: Vec<i64>,
    costs: Option<Lcg>,
    stop: Option<(Arc<std::sync::atomic::AtomicBool>, i32)>,
}

impl Ticks for Fake {
    fn tick(&mut self, due_nanos: i64) {
        self.due.push(due_nanos);
        self.started_at.push(self.bench.clock());
        self.run += 1;
        self.tick += 1;
        if let Some(r) = &mut self.costs {
            self.bench.cost(if r.next_int_bound(10) == 0 { 650 * MS } else { i64::from(r.next_int_bound(30)) * MS });
        }
        self.bench.set(self.bench.clock() + self.bench.tick_cost.load(Ordering::SeqCst));
        self.ended_at.push(self.bench.clock());
        if let Some((stopper, at)) = &self.stop
            && self.run == *at
        {
            stopper.store(true, Ordering::SeqCst);
        }
    }

    fn skip(&mut self, ticks: i64) {
        self.skips.push(ticks);
        self.tick += ticks;
    }

    fn current_tick(&mut self) -> i64 {
        self.tick
    }

    fn late(&mut self, tick: i64, slip_nanos: i64, duration_nanos: i64) {
        self.late.push(format!("{tick} {} {}", slip_nanos / MS, duration_nanos / MS));
    }
}

fn fake(start: i64, game_tick: i32, slot: Option<(i32, i32)>) -> (LiveTicks<Fake>, Arc<Bench>) {
    let bench = Arc::new(Bench::default());
    bench.set(start);
    let f = Fake {
        bench: bench.clone(),
        tick: 0,
        run: 0,
        skips: Vec::new(),
        due: Vec::new(),
        late: Vec::new(),
        started_at: Vec::new(),
        ended_at: Vec::new(),
        costs: None,
        stop: None,
    };
    let (reading, logged) = (bench.clone(), bench.clone());
    let clock = Box::new(move || reading.clock());
    let log = Box::new(move |line: &str| logged.log.lock().unwrap().push(line.to_string()));
    let d = match slot {
        None => LiveTicks::new(f, clock, game_tick, log),
        Some((slot, slots)) => LiveTicks::in_slot(f, clock, game_tick, slot, slots, log).unwrap(),
    };
    (d, bench)
}

#[test]
fn a_poll_ticks_only_once_a_ticks_length_has_passed_since_the_anchor() {
    let (mut d, b) = fake(0, 640, None);
    for _ in 0..64 {
        d.run();
        b.set(b.clock() + 10 * MS);
    }
    assert_eq!(0, d.ticks().run, "640 ms reached at the 65th poll, not before");
    d.run();
    assert_eq!(1, d.ticks().run);
    d.run();
    assert_eq!(1, d.ticks().run, "the anchor moved on by one tick");
    assert!(b.log().is_empty());
    assert_eq!(vec![640 * MS], d.ticks().due, "due a tick's length after the anchor; the poll found it at 640 ms");
}

#[test]
fn worlds_in_slots_tick_evenly_apart_whenever_each_started_and_none_sooner_than_a_tick_after_its_start() {
    let starts = [7_777 * MS + 3, 7_781 * MS, 9_999_013 * MS + 1];
    for slot in 0..3 {
        let start = starts[slot as usize];
        let (mut d, b) = fake(start, 430, Some((slot, 3)));
        while d.ticks().run < 2 {
            d.run();
            b.set(b.clock() + MS);
        }
        let due = d.ticks().due.clone();
        assert!(due[0] >= start + 430 * MS, "no sooner than a tick after the start");
        assert!(due[0] < start + 2 * 430 * MS);
        assert_eq!(430 * MS, due[1] - due[0], "a tick's length apart, as without a slot");
        assert_eq!(430 * MS * i64::from(slot) / 3, due[0].rem_euclid(430 * MS), "slot {slot}");
    }
}

#[test]
fn a_tick_is_late_only_when_the_next_starts_more_than_a_tenth_of_a_tick_after_it_was_due() {
    let (mut d, b) = fake(0, 640, None);
    b.set(640 * MS);
    b.cost(700 * MS);
    d.run();
    assert_eq!(1, d.ticks().run);
    b.cost(0);
    d.run();
    assert_eq!(2, d.ticks().run, "the tick after a long one runs at once");
    assert!(b.log().is_empty(), "60 ms past its due instant, under a tenth of a tick: not late {:?}", b.log());
    assert!(d.ticks().late.is_empty());
    b.set(640 * MS * 3 + 65 * MS);
    d.run();
    assert_eq!(3, d.ticks().run);
    assert_eq!(
        vec!["Tick 1 is late: slip 65ms, took 0ms"],
        b.log(),
        "the tick before a start 65 ms past its due instant"
    );
    assert_eq!(vec!["1 65 0"], d.ticks().late);
    assert!(d.ticks().skips.is_empty());
}

#[test]
fn a_poll_late_by_whole_ticks_skips_them_and_a_long_tick_is_logged() {
    let (mut d, b) = fake(0, 640, None);
    b.set(640 * MS * 3 + 5 * MS);
    d.run();
    assert_eq!(1, d.ticks().run);
    assert_eq!(640 * MS, d.ticks().due[0], "due at 640 ms, run 1,285 ms late");
    assert_eq!(vec![2], d.ticks().skips, "two whole ticks behind once this one ran");
    assert_eq!(3, d.ticks().tick);
    d.run();
    assert_eq!(1, d.ticks().run, "the anchor is past the skipped ticks");
    b.cost(720 * MS);
    b.set(640 * MS * 4);
    d.run();
    assert_eq!(2, d.ticks().run);
    b.cost(0);
    d.run();
    assert_eq!(3, d.ticks().run, "the long tick left the next one due at once");
    assert_eq!("Tick 3 is late: slip 80ms, took 720ms", b.log().last().unwrap(), "logged at the next start");
    assert_eq!("3 80 720", d.ticks().late.last().unwrap());
    assert_eq!(vec![2], d.ticks().skips, "80 ms behind is no whole tick");
}

#[test]
fn the_driver_sleeps_until_a_tick_is_due_and_runs_it_at_the_first_clock_reading_at_or_past_that() {
    let (mut d, b) = fake(3_000 * MS + 17, 640, Some((1, 4)));
    let stopper = d.stopper();
    d.ticks().stop = Some((stopper, 200));
    d.ticks().costs = Some(Lcg::new(1));
    let mut r = Lcg::new(2);
    let mut parks: Vec<i64> = Vec::new();
    d.drive(|nanos| {
        assert!(nanos > 0 && nanos < 2 * 640 * MS, "parks only for the time left to the due instant: {nanos}");
        parks.push(nanos);
        let moved = if r.next_int_bound(4) == 0 { nanos / 2 } else { nanos + i64::from(r.next_int_bound(2_000_000)) };
        b.set(b.clock() + moved);
    });
    assert_eq!(200, d.ticks().run, "the stop ends the driver after the tick it was set in");
    let f = d.ticks();
    let mut held_up = 0;
    for i in 0..f.run as usize {
        let (due, started) = (f.due[i], f.started_at[i]);
        if i > 0 {
            assert_eq!(640 * MS, due - f.due[i - 1], "anchored on the last due instant, not its finish");
        }
        if i > 0 && f.ended_at[i - 1] >= due {
            assert_eq!(f.ended_at[i - 1], started, "tick {i}, already due, runs at once");
            held_up += 1;
        } else {
            assert!(started >= due, "tick {i} started {} ns before it was due", due - started);
            assert!(started - due < 2 * MS, "tick {i} started {} ns late", started - due);
        }
    }
    assert!(held_up > 0);
    assert!(f.skips.is_empty());
    assert!(parks.len() > f.run as usize, "an early wake parks again: {}", parks.len());
}

#[test]
fn a_tick_already_due_runs_without_a_park_and_whole_ticks_behind_are_still_skipped() {
    let (mut d, b) = fake(0, 640, None);
    let stopper = d.stopper();
    d.ticks().stop = Some((stopper, 3));
    b.set(640 * MS * 3 + 5 * MS);
    b.cost(700 * MS);
    let mut parks: Vec<i64> = Vec::new();
    d.drive(|nanos| {
        parks.push(nanos);
        b.set(b.clock() + nanos);
    });
    assert_eq!(vec![2], d.ticks().skips, "two whole ticks behind before the first one ran");
    assert_eq!(vec![640 * MS, 640 * MS * 4, 640 * MS * 5], d.ticks().due);
    assert!(parks.is_empty(), "each tick ran past the next one's due instant");
}
