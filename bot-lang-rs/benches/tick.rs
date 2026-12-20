//! What a tick costs: ns per tick per bot without the trace, with it, and with it and the profile (the lab's), allocations per tick, and bytes per bot, on the
//! corpus's long runs, the host answering from answers decoded beforehand (replay::Quick).
//!
//!   cargo bench --bench tick [-- <scenario substring>...]

#[path = "../tests/replay/mod.rs"]
mod replay;

use bot_lang::{Machine, Program};
use replay::{Decoded, Quick, decode, program};
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Instant;

struct Counting;

static ALLOCS: AtomicU64 = AtomicU64::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        unsafe { System.realloc(p, l, n) }
    }
}

#[global_allocator]
static A: Counting = Counting;

const SCENARIOS: &[&str] =
    &["woodcutter every tick", "miner every tick", "clicker every tick", "woodcutter seed 1", "edge facts seed 2"];

struct Pass {
    work: u64,
    allocs: u64,
    bot_bytes: usize,
}

/// One run of the recording: started, then every tick.
fn pass(m: &mut Machine<u32>, p: &Program, d: &Decoded, trace: bool, count: bool) -> Pass {
    let mut host = Quick { kinds: &d.kinds, answers: &d.start, pos: 0 };
    let mut bot = m.start(p, &mut host).expect("a start");
    host.answers = &d.answers;
    let (mut work, mut allocs, mut bot_bytes) = (0, 0, 0);
    for t in 0..d.ticks.len() - 1 {
        host.pos = d.ticks[t];
        let before = if count { ALLOCS.load(Relaxed) } else { 0 };
        let o = m.tick(p, &mut bot, &mut host, trace);
        work += o.work as u64;
        black_box(o.sent());
        if count {
            allocs += ALLOCS.load(Relaxed) - before;
            bot_bytes = bot_bytes.max(bot.bytes());
        }
    }
    Pass { work, allocs, bot_bytes }
}

fn main() {
    let filter: Vec<String> = std::env::args().skip(1).filter(|a| !a.starts_with("--")).collect();
    // --allocs: allocations and sizes only, no timing.
    let untimed = std::env::args().any(|a| a == "--allocs");
    let corpus = replay::corpus();
    println!(
        "{:<24} {:>6} {:>6} {:>7} | {:>23} | {:>23} | {:>23} | {:>11} | {:>9} {:>8}",
        "scenario",
        "ticks",
        "work",
        "calls",
        "ns/tick off (min med max)",
        "ns/tick on (min med max)",
        "ns/tick prof (min med max)",
        "allocs/tick",
        "bot B",
        "prog B"
    );
    for rec in corpus.recordings() {
        let name = rec["name"].as_str().expect("a name");
        let wanted = if filter.is_empty() {
            SCENARIOS.contains(&name)
        } else {
            filter.iter().any(|f| name.contains(f.as_str()))
        };
        if !wanted {
            continue;
        }
        let p = program(corpus, rec["program"].as_str().expect("a program"));
        let d = decode(&rec);
        let ticks = (d.ticks.len() - 1) as u64;
        let mut m = Machine::new();
        // Warm: the machine's scratch grown to the run's largest tick.
        pass(&mut m, &p, &d, true, false);
        let quiet = pass(&mut m, &p, &d, false, true);
        let traced = pass(&mut m, &p, &d, true, true);
        // The three ways a round, each round's three run one after the other, so that the machine's load at the
        // time falls on each alike: without the trace, with it, with it and the profile.
        let [off, on, prof] = if untimed {
            [String::new(), String::new(), String::new()]
        } else {
            let reps = (1_000_000 / ticks).max(1);
            let mut runs: [Vec<f64>; 3] = Default::default();
            for _ in 0..9 {
                for (k, (trace, profile)) in [(false, false), (true, false), (true, true)].into_iter().enumerate() {
                    m.set_profile(profile);
                    let t = Instant::now();
                    for _ in 0..reps {
                        pass(&mut m, &p, &d, trace, false);
                    }
                    runs[k].push(t.elapsed().as_nanos() as f64 / (reps * ticks) as f64);
                }
            }
            m.set_profile(false);
            runs.map(|mut r| {
                r.sort_by(|a, b| a.total_cmp(b));
                format!("{:>7.0} {:>7.0} {:>7.0}", r[0], r[4], r[8])
            })
        };
        println!(
            "{:<24} {:>6} {:>6.0} {:>7.1} | {:>23} | {:>23} | {:>23} | {:>5.3} {:>5.2} | {:>9} {:>8}",
            name,
            ticks,
            quiet.work as f64 / ticks as f64,
            (d.answers.len() as f64) / ticks as f64,
            off,
            on,
            prof,
            quiet.allocs as f64 / ticks as f64,
            traced.allocs as f64 / ticks as f64,
            quiet.bot_bytes,
            p.bytes(),
        );
    }
    println!("allocs/tick: without the trace, with it. bot B: the most one bot's state took. work: nodes a tick.");
}
