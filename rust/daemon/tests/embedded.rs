//! The Rust contract (src/embedded.rs) against the Java server's `Embedded`: `encodeSaved` on the vectors
//! tests/vectors/EmbeddedVectors.java wrote from it, and a scripted session, run on the jar and here, line for line.

#[path = "../../world/tests/common/mod.rs"]
mod inputs;
#[path = "../../backbone/tests/common/mod.rs"]
mod store;

use fastrsc_daemon::embedded::{Embedded, Environment, Store, encode_saved};
use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

const SAVED: &str = include_str!("vectors/embedded-saved.txt");

fn hex(b: &[u8]) -> String {
    b.iter().map(|b| format!("{b:02x}")).collect()
}

#[test]
fn encode_saved_is_the_java_contracts() {
    let mut n = 0;
    for line in SAVED.lines() {
        let (json, want) = line.split_once('\t').expect("a JSON, a tab and its answer");
        let got = match encode_saved(json) {
            Ok(b) => format!("ok {}", hex(&b)),
            Err(e) => format!("err {e}"),
        };
        assert_eq!(got, want, "encode_saved({json})");
        n += 1;
    }
    assert_eq!(n, 45, "every vector read");
}

/// The script's world: a conf of the data root, with the overrides the contract lays its own over.
const CONF: &str = "uranium.conf";
const OVERRIDES: [(&str, &str); 6] = [
    ("boot_seed", "7"),
    ("clock_origin", "1750000000000"),
    ("lockstep", "true"),
    ("want_feature_websockets", "true"),
    ("db_type", "mysql"),
    ("store_password_file", "/nonexistent/password"),
];

/// The script on the jar: `EmbeddedVectors session`, its lines.
fn java(jar: &Path, store: &str, data_root: &Path, logs: &Path) -> Vec<String> {
    let source = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/vectors/EmbeddedVectors.java");
    let ran = Command::new(store::java())
        .arg("-Duser.timezone=UTC")
        .arg(format!("-Dfastrsc.store.host={store}"))
        .arg("-Dfastrsc.store.user=postgres")
        .arg("-cp")
        .arg(jar)
        .arg(source)
        .arg("session")
        .arg(data_root)
        .arg(logs)
        .arg(CONF)
        .args(OVERRIDES.iter().map(|(k, v)| format!("{k}={v}")))
        .output()
        .expect("java starts");
    assert!(
        ran.status.success(),
        "EmbeddedVectors session failed:\n{}\n{}",
        String::from_utf8_lossy(&ran.stdout),
        String::from_utf8_lossy(&ran.stderr)
    );
    String::from_utf8(ran.stdout).expect("UTF-8").lines().map(str::to_string).collect()
}

/// The script here, as EmbeddedVectors.java's `session` runs it.
fn ours(store: &str, data_root: &Path, logs: &Path) -> Vec<String> {
    let mut environment = Environment::init(data_root, logs).expect("init");
    environment.zone = Some("UTC".to_string());
    environment.store = Some(Store::at(store, Some("postgres")));
    let overrides: BTreeMap<String, String> = OVERRIDES.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
    let mut e = Embedded::start(&environment, CONF, &overrides).expect("the world starts");
    let mut out = Vec::new();
    let name = e.server().call(|s| Ok(s.config.game.server_name.clone())).expect("the name");
    out.push(format!("server_name {name}"));
    out.push(format!("port {}", e.port() > 0));
    out.push(format!("websocket_port {}", e.server().web_socket_port().map_or(-1, i32::from)));
    out.push(format!("log_file {}", Path::new(&e.log_file()).file_name().expect("a file").to_string_lossy()));
    out.push(format!("digest {}", hex(&e.digest().expect("the digest"))));
    e.seed(7).expect("seeded");
    for _ in 0..3 {
        out.push(format!("tick {}", e.tick_once(60_000).expect("a tick")));
    }
    out.push(format!("digest {}", hex(&e.digest().expect("the digest"))));
    out.push(format!("dump {}", e.dump().expect("the dump")));
    let saved = e.saved().expect("saved");
    assert_eq!(saved, e.server().call(|s| s.saved_bytes()).expect("saved_bytes"), "SAVED as GameServer encodes it");
    out.push(format!("saved {}", hex(&saved)));
    let character = e.lab_character("nobody").expect("lab_character");
    out.push(format!("lab_character {}", character.as_deref().unwrap_or("null")));
    out.push(format!("lab_edit {}", e.lab_edit("nobody", "{}").expect("lab_edit")));
    out.push(format!("lab_kill {}", e.lab_kill("nobody").expect("lab_kill")));
    out.push(format!("hosted_token {}", e.hosted_token("nobody", "a token").expect("hosted_token")));
    out.push(format!("relabel_misses [{}]", e.engine_relabel_misses().expect("misses").join(", ")));
    out.push(format!("engine_facts [{}]", e.engine_facts(Vec::new(), true).expect("facts").join(", ")));
    out.push(format!("lab_respawns {}", e.lab_respawns().expect("lab_respawns")));
    out.push(format!("lab_kill_npc {}", e.lab_kill_npc(0).expect("lab_kill_npc")));
    out.push(format!("lab_respawns {}", e.lab_respawns().expect("lab_respawns")));
    out.push(format!("lab_respawn_npc {}", e.lab_respawn_npc(0).expect("lab_respawn_npc")));
    out.push(format!("lab_spawn_npc {}", e.lab_spawn_npc(3, 120, 648, 2, 5).expect("lab_spawn_npc")));
    out.push(format!("lab_looks {}", e.lab_looks().expect("lab_looks")));
    e.lab_show().expect("lab_show");
    out.push("lab_show".to_string());
    out.push(format!("tick {}", e.tick_once(60_000).expect("a tick")));
    out.push(format!("digest {}", hex(&e.digest().expect("the digest"))));
    out.push(format!("dump {}", e.dump().expect("the dump")));
    e.stop();
    out
}

/// Where two lines first differ, with a little of each around it.
fn first_difference(a: &str, b: &str) -> String {
    let at = a.bytes().zip(b.bytes()).position(|(x, y)| x != y).unwrap_or(a.len().min(b.len()));
    let around = |s: &str| s.get(at.saturating_sub(80)..(at + 80).min(s.len())).unwrap_or("").to_string();
    format!("at byte {at}:\n java {}\n rust {}", around(a), around(b))
}

#[test]
fn a_scripted_session_answers_as_the_jar_does() {
    let (Some(data_root), Some(jar), Some(bin)) = (inputs::data_root(), store::server_jar(), store::pg_bin()) else {
        return;
    };
    let postgres = store::Postgres::start(&bin);
    let logs = std::env::temp_dir().join(format!("fastrsc-embedded-test-{}", std::process::id()));
    let theirs = java(&jar, &postgres.host(), &data_root, &logs.join("java"));
    let ours = ours(&postgres.host(), &data_root, &logs.join("rust"));
    let _ = std::fs::remove_dir_all(&logs);
    assert_eq!(theirs.len(), ours.len(), "the script's lines:\n java {theirs:?}\n rust {ours:?}");
    for (j, r) in theirs.iter().zip(&ours) {
        let key = j.split(' ').next().unwrap_or("");
        assert!(j == r, "{key}: {}", first_difference(j, r));
    }
    assert_eq!(ours[0], "server_name embedded1");
    assert_eq!(ours[2], "websocket_port -1");
}
