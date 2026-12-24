//! The engine against the Java server, with no harness: for each realm conf a world booted in lockstep from the
//! golden's seed and clock origin, no connection ever made, and `digest()`'s bytes at boot and after each tick
//! compared with the Java server's (tests/golden/Golden.java wrote their SHA-256, one a line).
//!
//! With `FASTRSC_GOLDEN_FULL` naming a directory of the Java digests' own bytes (`Golden.java -Dgolden.full=`), a
//! digest that differs is told by category.

#[path = "../../world/tests/common/mod.rs"]
mod common;

use fastrsc_server::GameServer;
use fastrsc_server::digest;
use fastrsc_server::game_server::Host;
use fastrsc_server::model::game_world::NoLog;
use fastrsc_server::net::packet_filter::MemoryLists;
use fastrsc_server::tick::WallClock;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const SEED: i64 = 20260112;
const CLOCK_ORIGIN: i64 = 1_750_000_000_000;

struct NoClock;

impl WallClock for NoClock {
    fn millis(&self) -> i64 {
        panic!("a world with a clock origin reads no host clock")
    }
}

fn boot(data_root: &Path, conf: &str) -> GameServer {
    let mut overrides = BTreeMap::new();
    for (k, v) in
        [("lockstep", "true".to_string()), ("boot_seed", SEED.to_string()), ("clock_origin", CLOCK_ORIGIN.to_string())]
    {
        overrides.insert(k.to_string(), v);
    }
    let overrides = fastrsc_server::boot::embedded_overrides(1, &overrides);
    let loaded = fastrsc_server::boot::load(data_root, conf, &overrides).unwrap_or_else(|e| panic!("{conf}: {e}"));
    let host = Host {
        secret: [0; 16],
        wall: Box::new(NoClock),
        log: Box::new(NoLog),
        sanction_lists: Box::new(MemoryLists::default()),
        keys: loaded.keys,
        june: fastrsc_server::host::local_time::june(Some("UTC")).expect("UTC"),
        zone: fastrsc_server::host::local_time::zone(Some("UTC")).expect("UTC"),
        stamp: fastrsc_server::host::local_time::stamp(Some("UTC")).expect("UTC"),
        session_id_timers: None,
        store: None,
        jag_words: fastrsc_server::protocol::JagWords::of(None, None),
    };
    GameServer::boot(loaded.config, loaded.settings, loaded.image, loaded.census, host)
        .unwrap_or_else(|e| panic!("{conf}: {e}"))
}

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len() / 2).map(|i| u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).expect("hex")).collect()
}

struct Parsed {
    tick: u64,
    now: i64,
    hashes: Vec<u64>,
    /// Each purpose's rows, as (owner, counter).
    rows: Vec<(String, Vec<(i64, u64)>)>,
}

fn parse(d: &[u8]) -> Parsed {
    let mut at = 1;
    let uvarint = |at: &mut usize| {
        let (mut v, mut shift) = (0u64, 0);
        loop {
            let b = d[*at];
            *at += 1;
            v |= u64::from(b & 0x7F) << shift;
            if b & 0x80 == 0 {
                return v;
            }
            shift += 7;
        }
    };
    let svarint = |v: u64| ((v >> 1) as i64) ^ -((v & 1) as i64);
    let tick = uvarint(&mut at);
    let now = svarint(uvarint(&mut at));
    let n = d[at] as usize;
    at += 1;
    let hashes = (0..n).map(|i| u64::from_be_bytes(d[at + i * 8..at + i * 8 + 8].try_into().expect("eight"))).collect();
    at += n * 8;
    let groups = uvarint(&mut at);
    let mut rows = Vec::new();
    for _ in 0..groups {
        let len = uvarint(&mut at) as usize;
        let purpose = String::from_utf8_lossy(&d[at..at + len]).into_owned();
        at += len;
        let count = uvarint(&mut at);
        let mut owner = 0i64;
        let mut group = Vec::new();
        for _ in 0..count {
            owner += svarint(uvarint(&mut at));
            group.push((owner, uvarint(&mut at)));
        }
        rows.push((purpose, group));
    }
    Parsed { tick, now, hashes, rows }
}

fn explain(ours: &[u8], theirs: &[u8]) -> String {
    let (a, b) = (parse(ours), parse(theirs));
    let mut out = String::new();
    if a.tick != b.tick || a.now != b.now {
        out.push_str(&format!(" tick {} at {} against {} at {};", a.tick, a.now, b.tick, b.now));
    }
    for (i, name) in digest::NAMES.iter().enumerate() {
        if a.hashes.get(i) != b.hashes.get(i) {
            out.push_str(&format!(" {name}"));
        }
    }
    let ours: BTreeMap<_, _> = a.rows.iter().cloned().collect();
    let theirs: BTreeMap<_, _> = b.rows.iter().cloned().collect();
    for purpose in ours.keys().chain(theirs.keys()).collect::<std::collections::BTreeSet<_>>() {
        let (o, t) = (ours.get(purpose), theirs.get(purpose));
        if o != t {
            let first = |x: Option<&Vec<(i64, u64)>>, y: Option<&Vec<(i64, u64)>>| {
                x.into_iter().flatten().find(|r| !y.is_some_and(|y| y.contains(r))).copied()
            };
            out.push_str(&format!(
                "; rng {purpose}: {} rows against {}, first of ours alone {:?}, of theirs alone {:?}",
                o.map_or(0, Vec::len),
                t.map_or(0, Vec::len),
                first(o, t),
                first(t, o)
            ));
        }
    }
    out
}

fn run(conf: &str) {
    let Some(data_root) = common::data_root() else { return };
    let golden = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/golden").join(format!("{conf}.sha256"));
    let golden = std::fs::read_to_string(&golden).unwrap_or_else(|e| panic!("{}: {e}", golden.display()));
    let full = std::env::var("FASTRSC_GOLDEN_FULL").ok().map(|dir| {
        let path = Path::new(&dir).join(format!("{conf}.hex"));
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
    });
    let full: Option<Vec<&str>> = full.as_deref().map(|f| f.lines().collect());
    let mut server = boot(&data_root, &format!("{conf}.conf"));
    let lines: Vec<&str> = golden.lines().collect();
    assert!(lines.len() > 1, "{conf}: the golden holds no tick");
    for (t, expected) in lines.iter().enumerate() {
        if t > 0 {
            server.tick().unwrap_or_else(|e| panic!("{conf}: tick {t}: {e}"));
        }
        let ours = server.digest().expect("a world with the test capability keeps its digest");
        if common::sha256(&ours) != *expected {
            let why = match full.as_ref().and_then(|f| f.get(t)) {
                Some(theirs) => explain(&ours, &unhex(theirs)),
                None => " (FASTRSC_GOLDEN_FULL tells the categories)".to_string(),
            };
            panic!("{conf}: the digest after {t} tick(s) differs from the Java server's:{why}");
        }
    }
}

#[test]
fn default() {
    run("default");
}

#[test]
fn uranium() {
    run("uranium");
}

#[test]
fn rsccabbage() {
    run("rsccabbage");
}

#[test]
fn rsccoleslaw() {
    run("rsccoleslaw");
}

#[test]
fn authentic_live() {
    run("authentic-live");
}
