//! What a skipped tick costs: the last run's reads asked again (`Watch::changed`, every answer as it was) and its
//! packets sent again; and what watching a full run costs over not watching it. On the corpus's long runs.
//!
//!   cargo bench --bench skip [-- <scenario substring>...]

#[path = "../tests/replay/mod.rs"]
mod replay;

use bot_lang::{Machine, Watch, Watched};
use replay::{Answer, Quick, decode, program};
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

const SCENARIOS: &[&str] = &["woodcutter every tick", "miner every tick", "clicker every tick", "edge facts seed 2"];

/// A tick as a skip would meet it: the run's reads, their answers unchanged, and the packets it sent.
struct Skip {
    watch: Watch,
    again: Vec<Answer>,
    last: Vec<u32>,
}

fn spread(mut runs: Vec<f64>) -> String {
    runs.sort_by(|a, b| a.total_cmp(b));
    format!("{:>6.0} {:>6.0} {:>6.0}", runs[0], runs[runs.len() / 2], runs[runs.len() - 1])
}

fn main() {
    let filter: Vec<String> = std::env::args().skip(1).filter(|a| !a.starts_with("--")).collect();
    let corpus = replay::corpus();
    println!(
        "{:<24} {:>6} {:>6} | {:>20} | {:>11} | {:>20} | {:>20}",
        "scenario", "ticks", "reads", "skip ns (min med max)", "allocs/skip", "run ns (min med max)", "watched run ns"
    );
    for rec in corpus["recordings"].as_array().expect("recordings") {
        let name = rec["name"].as_str().expect("a name");
        let wanted = if filter.is_empty() {
            SCENARIOS.contains(&name)
        } else {
            filter.iter().any(|f| name.contains(f.as_str()))
        };
        if !wanted {
            continue;
        }
        let p = program(&corpus, rec["program"].as_str().expect("a program"));
        let d = decode(rec);
        let ticks = d.ticks.len() - 1;
        let mut m = Machine::new();
        let fresh = |m: &mut Machine<u32>| {
            let mut host = Quick { kinds: &d.kinds, answers: &d.start, pos: 0 };
            m.start(&p, &mut host).expect("a start")
        };

        let mut bot = fresh(&mut m);
        let mut skips: Vec<Skip> = Vec::with_capacity(ticks);
        for t in 0..ticks {
            let answers = &d.answers[d.ticks[t]..d.ticks[t + 1]];
            let mut host = Quick { kinds: &d.kinds, answers, pos: 0 };
            let mut watch = Watch::new();
            let o = m.tick(&p, &mut bot, &mut Watched { host: &mut host, watch: &mut watch }, false);
            let last = o.sent().iter().map(|s| s.packet).collect();
            watch.settle();
            let again = watch.calls().map(|i| answers[i as usize].clone()).collect();
            skips.push(Skip { watch, again, last });
        }
        let reads: usize = skips.iter().map(|s| s.again.len()).sum();

        let skip_all = |m: &mut Machine<u32>, skips: &mut [Skip]| {
            for s in skips.iter_mut() {
                let mut host = Quick { kinds: &d.kinds, answers: &s.again, pos: 0 };
                assert!(!s.watch.changed(m, &p, &mut host));
                for packet in &s.last {
                    black_box(packet);
                }
            }
        };
        skip_all(&mut m, &mut skips);
        let before = ALLOCS.load(Relaxed);
        skip_all(&mut m, &mut skips);
        let allocs = (ALLOCS.load(Relaxed) - before) as f64 / ticks as f64;
        let reps = (1_000_000 / ticks).max(1);
        let skip = spread(
            (0..9)
                .map(|_| {
                    let t = Instant::now();
                    for _ in 0..reps {
                        skip_all(&mut m, &mut skips);
                    }
                    t.elapsed().as_nanos() as f64 / (reps * ticks) as f64
                })
                .collect(),
        );

        let mut watch = Watch::new();
        let mut run = |m: &mut Machine<u32>, watched: bool| {
            let mut bot = fresh(m);
            for t in 0..ticks {
                let mut host = Quick { kinds: &d.kinds, answers: &d.answers, pos: d.ticks[t] };
                if watched {
                    watch.clear();
                    let o = m.tick(&p, &mut bot, &mut Watched { host: &mut host, watch: &mut watch }, false);
                    black_box(o.sent());
                    watch.settle();
                } else {
                    black_box(m.tick(&p, &mut bot, &mut host, false).sent());
                }
            }
        };
        let mut time = |m: &mut Machine<u32>, watched: bool| {
            run(m, watched);
            spread(
                (0..9)
                    .map(|_| {
                        let t = Instant::now();
                        for _ in 0..reps {
                            run(m, watched);
                        }
                        t.elapsed().as_nanos() as f64 / (reps * ticks) as f64
                    })
                    .collect(),
            )
        };
        let plain = time(&mut m, false);
        let watched = time(&mut m, true);
        println!(
            "{:<24} {:>6} {:>6.1} | {:>20} | {:>11.3} | {:>20} | {:>20}",
            name,
            ticks,
            reads as f64 / ticks as f64,
            skip,
            allocs,
            plain,
            watched
        );
    }
    println!("reads: the distinct host calls a run made, asked again on a skip. Runs without the trace.");
}
