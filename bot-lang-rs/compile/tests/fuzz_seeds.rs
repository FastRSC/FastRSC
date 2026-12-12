//! The fuzz target (fuzz/README.md) run over its seeds, `fuzz/seeds/bot_compile/`, on the pinned Rust: it keeps
//! building, and no seed crashes it.

#[path = "../../fuzz/src/targets.rs"]
mod targets;

#[test]
fn the_target_takes_its_seeds() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../fuzz/seeds/bot_compile");
    let mut n = 0;
    for e in std::fs::read_dir(&dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display())) {
        targets::bot_compile(&std::fs::read(e.expect("a seed").path()).expect("a seed"));
        n += 1;
    }
    assert!(n > 0, "no seeds in {}", dir.display());
}
