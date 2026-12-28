//! The third-party notices each released program carries (fastrsc-cli's, the window's, fastrsc-bots'), as Cargo.lock
//! gives them: `tools/launcher/notices --check` regenerates them and fails on a file that differs. After a change to
//! Cargo.lock, a manifest or a bundled file, run `tools/launcher/notices` and commit what it writes (BUILDING.md).
//! On Linux alone: the files are the same on every system.

#![cfg(target_os = "linux")]

use std::process::Command;

#[test]
fn every_program_s_notices_are_cargo_lock_s() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/..");
    let out = Command::new("python3")
        .current_dir(root)
        .env("CARGO", env!("CARGO"))
        .args(["-I", "tools/launcher/notices", "--check"])
        .output()
        .expect("python3");
    assert!(
        out.status.success(),
        "tools/launcher/notices --check:\n{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}
