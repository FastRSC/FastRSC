//! Rewrites files written against version `from` of the bot API for the current one, in place, as the lab rewrites a
//! person's (src/migrate.rs): `cargo run --example migrate -- <from> <file>...`. A file a migration cannot rewrite is
//! left as it is, and named; the run then fails.

use std::process::ExitCode;

use bot_lang_compile::migrate::{MIGRATIONS, migrate};

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let from: u32 = args.next().and_then(|v| v.parse().ok()).expect("usage: migrate <from> <file>...");
    let mut failed = false;
    for path in args {
        let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
        match migrate(&text, from) {
            Ok(m) => {
                for (v, n) in &m.changes {
                    println!("{path}: {} ({n})", MIGRATIONS[*v as usize].note);
                }
                if m.text != text {
                    std::fs::write(&path, m.text).unwrap_or_else(|e| panic!("{path}: {e}"));
                }
            }
            Err(e) => {
                eprintln!("{path}: stuck at version {}, at {}: {}", e.version, e.at, e.message);
                failed = true;
            }
        }
    }
    if failed { ExitCode::FAILURE } else { ExitCode::SUCCESS }
}
