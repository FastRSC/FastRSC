//! The realms' characters' folders watched: files changed by anything else (`fastrsc-cli world`, the HTTP API, an
//! editor) show in the window once the changes settle. Each folder's listing, every file's size and time, is looked at
//! each second; a change is told once the folders have been quiet for 100 ms, or 500 ms after it was seen.

use fastrsc_cli::characters::Characters;
use fastrsc_cli::sync::Locked;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

pub const EVERY: Duration = Duration::from_secs(1);
const QUIET: Duration = Duration::from_millis(100);
const LONGEST: Duration = Duration::from_millis(500);

type Look = Vec<(PathBuf, u64, Option<SystemTime>)>;

fn look(characters: &Characters, realms: &[String]) -> Look {
    let mut out = Vec::new();
    for r in realms {
        let Ok(dir) = std::fs::read_dir(characters.folder(r)) else { continue };
        for e in dir.flatten() {
            if let Ok(m) = e.metadata() {
                out.push((e.path(), m.len(), m.modified().ok()));
            }
        }
    }
    out.sort();
    out
}

/// `realms` (asked again each time) watched on a thread of its own, `changed` called there for each burst of changes.
pub fn watch(
    characters: Characters,
    realms: Arc<Mutex<Vec<String>>>,
    changed: impl Fn() + Send + 'static,
) -> std::thread::JoinHandle<()> {
    std::thread::Builder::new()
        .name("watch characters".into())
        .spawn(move || {
            let current = || realms.locked().clone();
            let mut was = look(&characters, &current());
            loop {
                std::thread::sleep(EVERY);
                let now = look(&characters, &current());
                if now == was {
                    continue;
                }
                let began = Instant::now();
                let mut last = now;
                while began.elapsed() < LONGEST {
                    std::thread::sleep(QUIET);
                    let again = look(&characters, &current());
                    if again == last {
                        break;
                    }
                    last = again;
                }
                was = last;
                changed();
            }
        })
        .expect("a thread")
}
