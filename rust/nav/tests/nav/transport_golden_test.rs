//! `TransportGoldenTest`: every transport of each world, frozen as one line per entry tile: constant, entry, landing,
//! cost, gate, spend and engagement, plus a line for each constant that declares nothing there. The golden files are
//! the Java test's; `TRANSPORTS_GOLDEN_UPDATE=true` rewrites them, as Java's `-Dtransports.golden.update=true` does.

use std::collections::{BTreeSet, HashSet};
use std::path::{Path, PathBuf};

use fastrsc_game_data::geometry::Point;
use fastrsc_game_data::server_data::ServerData;
use fastrsc_nav::transport::Transport;
use fastrsc_nav::transports::all_transports;

use crate::real_defs;

fn golden(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../rsc-map-renderer/nav/src/test/resources/openrsc/nav/transports")
        .join(name)
}

// Each clause of the fare, with its condition unless it is spent on every use.
fn spends(t: &dyn Transport) -> String {
    let parts: Vec<String> = t
        .fares()
        .iter()
        .map(|f| {
            if f.when.is_always() { f.spent.to_string() } else { format!("{} when {}", f.spent, f.when.description()) }
        })
        .collect();
    format!("[{}]", parts.join(", "))
}

fn engage(t: &dyn Transport) -> String {
    match t.engage_spec() {
        Some(d) => d.describe(),
        None => "(not declarative)".to_string(),
    }
}

pub fn snapshot(env: &ServerData) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut resolved = HashSet::new();
    for t in all_transports::default_registry(env).iter() {
        let t = t.as_ref();
        resolved.insert(t.cost_override_key());
        let tail = format!(
            " | cost={}{} | gate={} | spends={} | engage={}",
            t.cost(),
            if t.price() > 0 { format!(" | price={}", t.price()) } else { String::new() },
            t.prereq().description(),
            spends(t),
            engage(t)
        );
        let entries = t.entries();
        if entries.is_empty() {
            let region = t.region().expect("an entry-free transport has a region");
            out.insert(format!(
                "{} | (region: wilderness depth < {}, no blocked zone) -> {}{tail}",
                t.cost_override_key(),
                region.wilderness_limit(),
                t.destination_from(Point::of(0, 0))
            ));
        }
        for e in entries {
            out.insert(format!("{} | {e} -> {}{tail}", t.cost_override_key(), t.destination_from(e)));
        }
    }
    // Frozen too, so a constant whose placement the world lacks cannot go unnoticed.
    for d in all_transports::all_defs() {
        if !resolved.contains(d.name()) {
            out.insert(format!("{} | (declares nothing)", d.name()));
        }
    }
    out
}

/// the loaded transport set is exactly the frozen one
#[test]
fn the_transport_set_is_unchanged() {
    assert_frozen(real_defs::server_data(), &golden("transports.golden"));
}

/// Coleslaw's loaded transport set is exactly its frozen one
#[test]
fn the_coleslaw_transport_set_is_unchanged() {
    assert_frozen(real_defs::server_data_of(real_defs::COLESLAW), &golden("transports.rsccoleslaw.golden"));
}

fn assert_frozen(env: &ServerData, golden: &Path) {
    let now = snapshot(env);
    if std::env::var("TRANSPORTS_GOLDEN_UPDATE").as_deref() == Ok("true") {
        let mut text = now.iter().cloned().collect::<Vec<_>>().join("\n");
        text.push('\n');
        std::fs::write(golden, text).expect("the golden file written");
        println!("GOLDEN written: {}, {} lines", golden.display(), now.len());
        return;
    }
    assert!(golden.exists(), "no golden file \u{2014} generate it with -Dtransports.golden.update=true");
    let frozen: BTreeSet<String> =
        std::fs::read_to_string(golden).expect("the golden file").lines().map(str::to_string).collect();
    let gained: BTreeSet<String> = now.difference(&frozen).cloned().collect();
    let lost: BTreeSet<String> = frozen.difference(&now).cloned().collect();
    assert!(
        gained.is_empty() && lost.is_empty(),
        "the transport set of {} changed ({} lost, {} gained).\n  lost:   {}\n  gained: {}",
        env.world().name(),
        lost.len(),
        gained.len(),
        first(&lost),
        first(&gained)
    );
}

fn first(lines: &BTreeSet<String>) -> String {
    let mut out = Vec::new();
    for l in lines {
        if out.len() == 12 {
            out.push(format!("\u{2026} {} more", lines.len() - 12));
            break;
        }
        out.push(l.clone());
    }
    out.join("\n          ")
}
