//! The engine's load against the Java engine's over the same worlds: its log lines name the graph's and the
//! routing's shape, which a difference anywhere in the graph build changes.

use std::sync::{Mutex, OnceLock};

use fastrsc_nav::cache::NavCaches;
use fastrsc_nav::log;
use fastrsc_nav::pathfinder::Pathfinder;

use crate::real_defs;

fn lines() -> &'static Mutex<Vec<String>> {
    static LINES: OnceLock<Mutex<Vec<String>>> = OnceLock::new();
    LINES.get_or_init(|| {
        log::set_sink(Box::new(|_, logger, msg| {
            lines().lock().unwrap_or_else(|e| e.into_inner()).push(format!("{logger} - {msg}"));
        }));
        Mutex::new(Vec::new())
    })
}

/// The lines logged while `world` loads, with their timings taken out.
fn load_lines(world: &fastrsc_game_data::server_data::ServerData) -> Vec<String> {
    lines();
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    lines().lock().unwrap_or_else(|e| e.into_inner()).clear();
    Pathfinder::load(world, NavCaches::none()).expect("the engine");
    let ms = regex_lite_ms;
    lines().lock().unwrap_or_else(|e| e.into_inner()).iter().map(|l| ms(l)).collect()
}

/// `l` with every `<n>ms` read as `_ms`.
fn regex_lite_ms(l: &str) -> String {
    let mut out = String::new();
    let mut digits = String::new();
    let mut rest = l;
    while let Some(c) = rest.chars().next() {
        rest = &rest[c.len_utf8()..];
        if c.is_ascii_digit() {
            digits.push(c);
            continue;
        }
        if c == 'm' && !digits.is_empty() && rest.starts_with('s') {
            out.push('_');
        } else {
            out.push_str(&digits);
        }
        digits.clear();
        out.push(c);
    }
    out.push_str(&digits);
    out
}

#[test]
fn uranium_loads_the_graph_the_java_engine_builds() {
    // Its own load: the shared world's graph lives as long as the shared pathfinder, and a load over a live graph
    // reuses it without building, so logs no build.
    let world = real_defs::fresh_server_data();
    let got = load_lines(&world);
    assert!(
        got.contains(
            &"openrsc.nav.engine.ClusterGraph - nav: cluster graph built in _ms — 8764 nodes, 1586 boundary pairs, \
              5528 transport edges, 10 teleports from 2 cast sources (224 cast entries)"
                .to_owned()
        ),
        "{got:#?}"
    );
    assert!(
        got.contains(
            &"openrsc.nav.engine.Engine - nav: engine loaded — 2442 transports, 270 unique prereqs, 8764 nodes, 19 \
              banks; clusters: 333 populated of 960, nodes/cluster mean=26.3 p50=17 p75=36 p90=58 p99=148 max=222; \
              routing in _ms: plain: 8766 nodes, 512078 arcs (intra=502614 boundary=3702 transport=5528 teleport=10 \
              cast-entry=224)"
                .to_owned()
        ),
        "{got:#?}"
    );
}

#[test]
fn coleslaw_loads_the_graph_the_java_engine_builds() {
    let got = load_lines(real_defs::server_data_of(real_defs::COLESLAW));
    assert!(
        got.contains(
            &"openrsc.nav.engine.ClusterGraph - nav: cluster graph built in _ms — 10862 nodes, 2416 boundary pairs, \
              5958 transport edges, 13 teleports from 2 cast sources (332 cast entries)"
                .to_owned()
        ),
        "{got:#?}"
    );
    assert!(
        got.contains(
            &"openrsc.nav.engine.Engine - nav: engine loaded — 2526 transports, 302 unique prereqs, 10862 nodes, 21 \
              banks; clusters: 708 populated of 960, nodes/cluster mean=15.3 p50=4 p75=18 p90=42 p99=115 max=222; \
              routing in _ms: plain: 10864 nodes, 556392 arcs (intra=544720 boundary=5369 transport=5958 teleport=13 \
              cast-entry=332)"
                .to_owned()
        ),
        "{got:#?}"
    );
}
