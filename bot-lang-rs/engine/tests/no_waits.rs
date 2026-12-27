//! The host's actions hold no timed wait: each tick a call derives its command from what the bot sees and sends it
//! (host/trip.rs). A count of ticks to wait on an answer, held between calls, would leave the bot idle while what it
//! sent before goes on; this fails on one in the host's code: a constant of ticks to wait, or a tick a call compares
//! against one it kept.

use std::path::Path;

/// Words that name a timed wait in the host's code.
const WAITS: [&str; 5] = ["_WAIT:", "_WAIT_TICKS", "_DELAY:", "wait: u32", "self.tick.wrapping_sub("];

#[test]
fn no_action_of_the_host_holds_a_timed_wait() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = vec![src.join("host.rs")];
    let mut dir: Vec<_> = std::fs::read_dir(src.join("host")).unwrap().map(|e| e.unwrap().path()).collect();
    dir.sort();
    files.extend(dir.into_iter().filter(|p| p.extension().is_some_and(|e| e == "rs")));
    let mut found = Vec::new();
    for f in &files {
        let text = std::fs::read_to_string(f).unwrap();
        for (n, line) in text.lines().enumerate() {
            if let Some(w) = WAITS.iter().find(|w| line.contains(*w)) {
                found.push(format!("{}:{}: {w}: {}", f.display(), n + 1, line.trim()));
            }
        }
    }
    assert!(found.is_empty(), "a timed wait in the host's actions:\n{}", found.join("\n"));
}
