//! The game server's fuzz targets (`rust/server/fuzz`, its README) run over their seeds, `seeds/<umbrella>/` there, on
//! the pinned Rust: the targets keep building, no seed crashes them, and each seed that is one of the Java vectors'
//! is held to the Java server's outcome. Each seed of an umbrella names its target, and every target has seeds.

#[path = "../../server/fuzz/src/targets/mod.rs"]
#[allow(dead_code)]
mod targets;

use std::collections::BTreeMap;
use std::path::Path;

fn umbrella(name: &str, list: &[targets::Target]) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../server/fuzz/seeds").join(name);
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    let mut entries: Vec<_> = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .map(|e| e.expect("an entry").path())
        .collect();
    entries.sort();
    for p in entries {
        let data = std::fs::read(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
        let (target, run) = list[usize::from(data[0]) % list.len()];
        let file = p.file_name().and_then(|n| n.to_str()).unwrap_or_default();
        assert!(file.starts_with(&format!("{target}-")), "{file} is a seed of {target}");
        run(&data[1..]);
        *counts.entry(target).or_default() += 1;
    }
    for (target, _) in list {
        assert!(counts.get(target).is_some_and(|&n| n > 0), "no seeds of {target} in {}", dir.display());
    }
}

#[test]
fn every_public_target_takes_its_seeds() {
    umbrella("server_public", &targets::PUBLIC);
}

#[test]
fn every_internal_target_takes_its_seeds() {
    umbrella("server_internal", &targets::INTERNAL);
}
