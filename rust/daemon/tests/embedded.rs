//! The Rust contract (src/embedded.rs) against the Java server's `Embedded`: `encodeSaved` on the vectors
//! tests/vectors/EmbeddedVectors.java wrote from it, and scripted sessions, run on the jar and here, line for line.

#[path = "../../world/tests/common/mod.rs"]
mod inputs;
#[path = "../../backbone/tests/common/mod.rs"]
mod store;

use fastrsc_bot_transport::BotTransport;
use fastrsc_bot_transport::wire::{self, Out};
use fastrsc_daemon::embedded::{Embedded, Environment, Store, encode_saved};
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpStream};
use std::path::Path;
use std::process::Command;
use std::time::Duration;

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

/// The script `script` on the jar with `overrides`: `EmbeddedVectors <script>`, its lines.
fn java(
    jar: &Path,
    store: &str,
    data_root: &Path,
    logs: &Path,
    script: &str,
    overrides: &[(&str, &str)],
) -> Vec<String> {
    let source = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/vectors/EmbeddedVectors.java");
    let ran = Command::new(store::java())
        .arg("-Duser.timezone=UTC")
        .arg(format!("-Dfastrsc.store.host={store}"))
        .arg("-Dfastrsc.store.user=postgres")
        .arg("-cp")
        .arg(jar)
        .arg(source)
        .arg(script)
        .arg(data_root)
        .arg(logs)
        .arg(CONF)
        .args(overrides.iter().map(|(k, v)| format!("{k}={v}")))
        .output()
        .expect("java starts");
    assert!(
        ran.status.success(),
        "EmbeddedVectors {script} failed:\n{}\n{}",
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
    let theirs = java(&jar, &postgres.host(), &data_root, &logs.join("java"), "session", &OVERRIDES);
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

/// The link script's world: an account made by its first login, and the fastrsc link served; its own name, which the
/// login's and WELCOME's bytes carry, whatever other embedded worlds this process started.
const LINK_OVERRIDES: [(&str, &str); 8] = [
    ("server_name", "linked"),
    ("boot_seed", "11"),
    ("clock_origin", "1794618000000"),
    ("lockstep", "true"),
    ("session_id_sender_timer", "0"),
    ("auto_create_accounts", "true"),
    ("auto_create_group_id", "10"),
    ("fastrsc_websocket", "true"),
];

/// EmbeddedVectors.java's `PASSWORD`: long enough that the login's first frame is placed as a custom client's (38 bytes
/// or more after its opcode).
const PASSWORD: &str = "passwordpassword1234";
/// EmbeddedVectors.java's `SESSION`.
const SESSION: &str = "Launcheralicealicexx";
/// EmbeddedVectors.java's `LOGOUT_TICKS`: as many ticks whenever the close is seen.
const LOGOUT_TICKS: usize = 30;
const HEARTBEAT: u8 = 1;
const LOGOUT: u8 = 3;

/// What the server sent on `s` since the last read, once nothing more comes for a while, as hex, and " end" once
/// it has closed.
fn sent(s: &mut TcpStream) -> String {
    s.set_read_timeout(Some(Duration::from_millis(300))).expect("a timeout");
    let mut out = Vec::new();
    let mut buf = [0u8; 4096];
    loop {
        match s.read(&mut buf) {
            Ok(0) => return format!("{} end", hex(&out)),
            Ok(n) => out.extend_from_slice(&buf[..n]),
            Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {
                return hex(&out);
            }
            Err(e) => panic!("the socket: {e}"),
        }
    }
}

fn control(kind: u64, body: Out) -> Vec<u8> {
    let mut o = Out::with_capacity(64);
    o.frame(wire::control(kind), &body);
    o.array().to_vec()
}

/// A hosted-family COMMAND of `kind` on `channel`.
fn command(channel: i32, kind: u8) -> Vec<u8> {
    let mut o = Out::with_capacity(32);
    o.data(channel, &[0, 0, 0, 2, 1, kind]);
    o.array().to_vec()
}

fn read(e: &Embedded, link: i32) -> String {
    e.link_read(link).expect("link_read").map_or_else(|| "null".to_string(), |b| hex(&b))
}

/// EmbeddedVectors.java's `link` here.
fn ours_link(store: &str, data_root: &Path, logs: &Path) -> Vec<String> {
    let mut environment = Environment::init(data_root, logs).expect("init");
    environment.zone = Some("UTC".to_string());
    environment.store = Some(Store::at(store, Some("postgres")));
    let overrides: BTreeMap<String, String> =
        LINK_OVERRIDES.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
    let mut e = Embedded::start(&environment, CONF, &overrides).expect("the world starts");
    let mut out = Vec::new();
    {
        let mut s = TcpStream::connect((Ipv4Addr::LOCALHOST, e.port())).expect("a connection");
        let port = s.local_addr().expect("its port").port();
        out.push(format!("accepted {}", e.await_accepted(port, 10_000).expect("accepted")));
        out.push(format!("tick {}", e.tick_once(60_000).expect("a tick")));
        let login = BotTransport::login_frame(10010, "alice", PASSWORD, 0, &[]);
        s.write_all(&login).expect("the login written");
        let mut written = login.len() as i64;
        e.wrote_on(port, written).expect("wrote_on");
        for _ in 0..3 {
            e.tick_once(60_000).expect("a tick");
        }
        out.push(format!("login {}", sent(&mut s)));
        s.write_all(&[0, 1, 102]).expect("the logout written");
        written += 3;
        e.wrote_on(port, written).expect("wrote_on");
        for _ in 0..LOGOUT_TICKS {
            e.tick_once(60_000).expect("a tick");
        }
        out.push(format!("socket_closed {}", sent(&mut s).ends_with(" end")));
        e.closed_on(port).expect("closed_on");
    }
    std::thread::sleep(Duration::from_secs(2));
    out.push(format!("tick {}", e.tick_once(60_000).expect("a tick")));
    out.push(format!("link_token {}", e.link_token("alice", SESSION).expect("link_token")));
    out.push(format!("link_token {}", e.link_token("nobody", "Launchernobodynobody").expect("link_token")));
    let link = e.link_open().expect("link_open");
    out.push(format!("link_open {link}"));
    let mut hello = Out::with_capacity(64).raw(&wire::PREAMBLE);
    hello.frame(wire::control(wire::HELLO), &Out::with_capacity(48).str("vectors/1").str(SESSION).uv(0));
    e.link_write(link, hello.array()).expect("link_write");
    out.push(format!("welcome {}", read(&e, link)));
    let open = Out::with_capacity(64).uv(0).uv(1).uv(20001).str("alice").i64(0).bytes(&[0xFF, 0xFF]);
    e.link_write(link, &control(wire::OPEN, open)).expect("link_write");
    out.push(format!("open {}", read(&e, link)));
    let ticks = |e: &mut Embedded, out: &mut Vec<String>, n: usize| {
        for _ in 0..n {
            let ran = e.tick_once(60_000).expect("a tick");
            out.push(format!("tick {ran} {}", read(e, link)));
        }
    };
    ticks(&mut e, &mut out, 6);
    e.link_write(link, &command(0, HEARTBEAT)).expect("link_write");
    out.push(format!("heartbeat {}", read(&e, link)));
    e.link_write(link, &control(wire::PING, Out::with_capacity(8).uv(77))).expect("link_write");
    out.push(format!("ping {}", read(&e, link)));
    ticks(&mut e, &mut out, 2);
    e.link_write(link, &command(0, LOGOUT)).expect("link_write");
    out.push(format!("logout {}", read(&e, link)));
    ticks(&mut e, &mut out, 6);
    e.link_close(link).expect("link_close");
    out.push(format!("closed {}", read(&e, link)));
    out.push(format!("tick {}", e.tick_once(60_000).expect("a tick")));
    out.push(format!("digest {}", hex(&e.digest().expect("the digest"))));
    e.stop();
    out
}

/// A hosted-family channel on a launcher link in memory, the same inbound bytes given to the jar and here: the same
/// bytes out, line for line. A deliberate deviation (design §2, D-hosted-family).
#[test]
fn a_hosted_family_channel_on_a_link_in_memory_answers_as_the_jar_does() {
    let (Some(data_root), Some(jar), Some(bin)) = (inputs::data_root(), store::server_jar(), store::pg_bin()) else {
        return;
    };
    let postgres = store::Postgres::start(&bin);
    let logs = std::env::temp_dir().join(format!("fastrsc-embedded-link-test-{}", std::process::id()));
    let theirs = java(&jar, &postgres.host(), &data_root, &logs.join("java"), "link", &LINK_OVERRIDES);
    let ours = ours_link(&postgres.host(), &data_root, &logs.join("rust"));
    assert_eq!(theirs.len(), ours.len(), "the script's lines:\n java {theirs:?}\n rust {ours:?}");
    for (j, r) in theirs.iter().zip(&ours) {
        let key = j.split(' ').next().unwrap_or("");
        assert!(j == r, "{key}: {}", first_difference(j, r));
    }
    assert_eq!(ours[5], "link_token true", "the account's user found: {ours:?}");
    assert!(ours.iter().any(|l| l.starts_with("tick true") && l.contains("07040000")), "channel 0 opened OK: {ours:?}");
    let _ = std::fs::remove_dir_all(&logs);
}
