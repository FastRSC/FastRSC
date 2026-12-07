//! Each fuzz target (fuzz/README.md) run over its seeds, `fuzz/seeds/<target>/`, on the pinned Rust: the targets keep
//! building, and no seed crashes them.

#[path = "../fuzz/src/targets.rs"]
mod targets;

fn seeds(target: &str, run: fn(&[u8])) {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("fuzz/seeds").join(target);
    let mut n = 0;
    for e in std::fs::read_dir(&dir).unwrap_or_else(|e| panic!("{}: {}", dir.display(), e)) {
        let p = e.unwrap().path();
        run(&std::fs::read(&p).unwrap());
        n += 1;
    }
    assert!(n > 0, "no seeds in {}", dir.display());
}

#[test]
fn every_target_takes_its_seeds() {
    seeds("frame_reader", targets::frame_reader);
    seeds("channel_frames", targets::channel_frames);
    seeds("login", targets::login);
    seeds("client_command", targets::client_command);
    seeds("botlink", targets::botlink);
    seeds("http_api", targets::http_api);
    seeds("json", targets::json);
    seeds("release", targets::release);
    let _ = std::fs::remove_dir_all(targets::folder());
}
