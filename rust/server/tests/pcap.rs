//! The session recording against the Java server's: `PcapVectorsTest` made `vectors/pcap.txt` from `Pcap` over
//! scripted sessions, and each is recorded again here on a clock that stands at zero, unpacked and compared. Then
//! `PcapTest`'s rules of the file: its path, and its `.part` name until the logout.
#![cfg(feature = "host")]

use fastrsc_server::host::{local_time, sha256};
use fastrsc_server::net::pcap::{self, LocalTime, Recorder, Session};
use flate2::read::GzDecoder;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;

fn bytes(hex: &str) -> Vec<u8> {
    if hex == "-" {
        return Vec::new();
    }
    (0..hex.len()).step_by(2).map(|i| u8::from_str_radix(&hex[i..i + 2], 16).expect("hex")).collect()
}

fn text(hex: &str) -> String {
    String::from_utf8(bytes(hex)).expect("UTF-8")
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|b| format!("{b:02x}")).collect()
}

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("pcap-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a scratch directory");
    dir
}

fn unpacked(file: &Path) -> Vec<u8> {
    let mut all = Vec::new();
    GzDecoder::new(std::fs::File::open(file).unwrap_or_else(|e| panic!("{}: {e}", file.display())))
        .read_to_end(&mut all)
        .expect("gzip");
    all
}

fn at_zero(logs: &Path, f: &[&str]) -> Recorder {
    let (server, user, ip) = (text(f[0]), text(f[1]), text(f[2]));
    let session = Session {
        log_dir: logs,
        server_name: &server,
        username: &user,
        login_response: f[3].parse().unwrap(),
        client_version: f[4].parse().unwrap(),
        custom_client: f[5] == "true",
        world_number: f[6].parse().unwrap(),
        ip: &ip,
    };
    let local = |_| LocalTime { year: 1970, month: 1, day: 1, hour: 0, minute: 0, second: 0 };
    pcap::start(&session, Arc::new(|| 0), &local, Arc::new(|line: &str| panic!("{line}")))
}

#[test]
fn a_recording_unpacks_to_javas_bytes() {
    let path = format!("{}/tests/vectors/pcap.txt", env!("CARGO_MANIFEST_DIR"));
    let all = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let logs = scratch("vectors");
    let mut sessions = 0;
    for (at, line) in all.lines().enumerate() {
        let f: Vec<&str> = line.split('\t').collect();
        let mut r = at_zero(&logs, &f);
        if let Some(n) = f[7].strip_prefix("chunks ") {
            for i in 0..n.parse::<usize>().unwrap() {
                r.sent(79, &[i as u8; 200]);
            }
        } else {
            for step in f[7].split(' ') {
                if step == "c" {
                    r.close();
                    continue;
                }
                let (opcode, payload) = step[1..].split_once(':').expect("an opcode and a payload");
                let (opcode, payload) = (opcode.parse().unwrap(), bytes(payload));
                if step.starts_with('s') { r.sent(opcode, &payload) } else { r.received(opcode, &payload) }
            }
        }
        r.close();
        pcap::drain(10_000);
        let made = unpacked(r.file());
        match f[8].strip_prefix("sha256:") {
            Some(sha) => assert_eq!(sha, hex(&sha256::digest(&made)), "line {}", at + 1),
            None => assert!(f[8] == hex(&made), "line {}: the file's bytes differ", at + 1),
        }
        sessions += 1;
    }
    assert_eq!(5, sessions);
    std::fs::remove_dir_all(&logs).unwrap();
}

#[test]
fn a_session_is_under_upstreams_path_and_part_until_the_logout() {
    let logs = scratch("path");
    let session = Session {
        log_dir: &logs,
        server_name: "Authentic 1",
        username: "bob",
        login_response: 64,
        client_version: 235,
        custom_client: false,
        world_number: 1,
        ip: "10.1.2.3",
    };
    let local = |_| LocalTime { year: 2026, month: 3, day: 9, hour: 7, minute: 5, second: 1 };
    let mut r = pcap::start(&session, Arc::new(|| 1_773_039_901_250), &local, Arc::new(|line: &str| panic!("{line}")));
    let file = logs.join("pcaps/Authentic 1/bob/2026-03/2026-03-09_07.05.01 bob.pcap.gz");
    assert_eq!(file, r.file());
    let frames = 4 * pcap::CHUNK / 220;
    for i in 0..frames {
        r.sent(79, &[i as u8; 200]);
    }
    pcap::drain(10_000);
    let part = logs.join("pcaps/Authentic 1/bob/2026-03/2026-03-09_07.05.01 bob.pcap.gz.part");
    assert!(std::fs::metadata(&part).unwrap().len() > 0, "written before the logout");
    assert!(!file.exists());
    r.close();
    r.sent(79, &[1]);
    pcap::drain(10_000);
    assert!(!part.exists());
    let all = unpacked(&file);
    // The first record's stamps: the clock's seconds, then its microseconds within the second.
    assert_eq!([1_773_039_901i32.to_be_bytes(), 250_000i32.to_be_bytes()].concat(), all[24..32]);
    let mut records = 0;
    let mut at = 24;
    while at < all.len() {
        at += 16 + i32::from_be_bytes(all[at + 8..at + 12].try_into().unwrap()) as usize;
        records += 1;
    }
    assert_eq!(frames + 1, records);
    std::fs::remove_dir_all(&logs).unwrap();
}

/// The host's zone reads an instant as the calendar does: a day after the epoch, whatever the zone, is in 1970.
#[test]
fn the_hosts_zone_reads_the_clock() {
    let zone = local_time::zone(None).expect("the host's zone");
    let at = local_time::local(&zone, 86_400_000 * 2);
    assert_eq!((1970, 1), (at.year, at.month));
    assert!((2..=4).contains(&at.day), "{at:?}");
}
