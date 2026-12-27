//! Every frame of `engine-link-vectors.txt` (the Java server's EngineLinkTest's, read in place) read as a value and
//! written back to its bytes; and values of every kind written and read back.

use super::*;

fn vectors() -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../server/src/test/resources/fastrsc/server/net/engine-link-vectors.txt");
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn vector(all: &str, name: &str) -> Vec<u8> {
    let line = all
        .lines()
        .find_map(|l| l.strip_prefix(name).and_then(|r| r.strip_prefix('\t')))
        .unwrap_or_else(|| panic!("no vector {name}"));
    (0..line.len()).step_by(2).map(|k| u8::from_str_radix(&line[k..k + 2], 16).expect("hex")).collect()
}

fn split(frame: &[u8]) -> (u8, &[u8]) {
    let n = u32::from_be_bytes(frame[..4].try_into().expect("a length")) as usize;
    assert_eq!(n + 4, frame.len(), "one whole frame");
    (frame[4], &frame[5..])
}

const TO_SERVER: [&str; 10] =
    ["hello", "open", "interests", "commands", "take", "every-command", "close", "memory", "status", "memory-answer"];
const FROM_SERVER: [&str; 7] = ["welcome", "joined", "left", "tick", "error", "bots", "memory-ask"];

#[test]
fn every_vector_reads_and_writes_back_to_its_bytes() {
    let all = vectors();
    for name in TO_SERVER {
        let bytes = vector(&all, name);
        let (kind, body) = split(&bytes);
        let v = ToServer::decode(kind, body).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(v.size(), bytes.len(), "{name}'s size");
        assert_eq!(v.encode(), bytes, "{name} written back");
    }
    for name in FROM_SERVER {
        let bytes = vector(&all, name);
        let (kind, body) = split(&bytes);
        let v = FromServer::decode(kind, body).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(v.size(), bytes.len(), "{name}'s size");
        assert_eq!(v.encode(), bytes, "{name} written back");
    }
}

/// The world's sections as a TICK carries them: its bytes, the kind byte first, shared.
#[test]
fn a_tick_carries_its_section_as_the_world_wrote_it() {
    let all = vectors();
    for name in ["world-snapshot", "world-delta-11", "world-snapshot-13"] {
        let section = vector(&all, name);
        let t = FromServer::Tick(Box::new(Tick {
            world: 3,
            tick: 12,
            seats: vec![SeatTick { seat: 5, flags: IN_WORLD, index: 1, x: 2, y: 3, records: vec![0, 3, 10] }],
            controls: vec![Control { kind: OPENED, seat: 5, code: 0x40 }],
            section: Some(Section::from(&section[..])),
        }));
        let bytes = t.encode();
        assert_eq!(bytes.len(), t.size());
        assert!(bytes.ends_with(&section), "{name}: the section at the frame's end");
        let (kind, body) = split(&bytes);
        assert_eq!(FromServer::decode(kind, body), Ok(t), "{name}");
    }
}

fn entries() -> Vec<(u32, Entry)> {
    vec![
        (1, Entry::Open { username: "alice".into(), token: "T".into(), address: "10.0.0.1".into(), interests: 0xFF }),
        (1, Entry::Close),
        (2, Entry::Command { command: 69, body: b"\x00\x02hi".to_vec() }),
        (0, Entry::Snapshot),
        (3, Entry::CheckViews),
        (3, Entry::Interest(9)),
        (4, Entry::Detach),
        (5, Entry::Memory { store: STORE_WORLD, part: PART_LOG, last: true, kept: 0x1234, bytes: vec![1, 2, 3] }),
        (
            5,
            Entry::Status {
                bot: 0x99,
                state: STATE_STOPPED,
                end: END_CLOSED,
                code: 9,
                why: "é".into(),
                notes: vec![1, 2],
            },
        ),
        (5, Entry::Notes { status: Some(vec![3]), whole: true, log: vec![vec![4, 5], vec![]] }),
        (5, Entry::Notes { status: None, whole: false, log: Vec::new() }),
        (5, Entry::Cpu { turn: TURN_LATE, taken: 7, bucket: 1_000_000 }),
        (5, Entry::Vars("{}".into())),
        (5, Entry::Heard(vec![("Bob".into(), "hi".into()), ("Ann".into(), String::new())])),
    ]
}

#[test]
fn values_of_every_kind_write_and_read_back() {
    let to = [
        ToServer::Hello(PROTOCOL),
        ToServer::Commands { world: 3, join: 2, entries: entries() },
        ToServer::Commands { world: 3, join: 1, entries: Vec::new() },
        ToServer::MemoryAnswer(Box::new(MemoryAnswer {
            ask: 7,
            outcome: MEMORY_REFUSED,
            version: u64::MAX,
            kept: 1,
            cap: 2,
            why: "no".into(),
            tree: b"{}".to_vec(),
            part: MEMORY_LIVE,
            bytes: vec![9; 70_000],
        })),
    ];
    for v in to {
        let b = v.encode();
        assert_eq!(b.len(), v.size());
        let (kind, body) = split(&b);
        assert_eq!(ToServer::decode(kind, body), Ok(v));
    }
    let from = [
        FromServer::Welcome { protocol: PROTOCOL, worlds: vec![(1, 640, 1), (2, 430, 3)] },
        FromServer::Tick(Box::default()),
        FromServer::Error("why".into()),
        FromServer::Bots {
            world: 2,
            bots: vec![
                Wanted::Stop { bot: 1 },
                Wanted::Program { sha256: [7; 32], ir: Arc::from("{\"v\":1}") },
                Wanted::Run {
                    bot: 2,
                    user: "u1".into(),
                    character: "c".into(),
                    token: "t".into(),
                    program: [7; 32],
                    mine: vec![1, 2],
                },
                Wanted::Forget { sha256: [8; 32] },
            ],
        },
        FromServer::Joined { world: 4, tick_ms: 1000, join: 2 },
        FromServer::Left { world: 4 },
        FromServer::Memory(Box::new(MemoryAsk {
            ask: 1,
            op: MEMORY_EDIT,
            store: STORE_USER,
            world: 2,
            seat: 0,
            user: "u1".into(),
            character: String::new(),
            base: vec![1],
            log: vec![2, 3],
            edits: b"[]".to_vec(),
        })),
    ];
    for v in from {
        let b = v.encode();
        assert_eq!(b.len(), v.size());
        let (kind, body) = split(&b);
        assert_eq!(FromServer::decode(kind, body), Ok(v));
    }
}

/// A COMMANDS frame read entry by entry stops at the first entry it cannot read, the ones before it read.
#[test]
fn a_bad_entry_stops_the_reading_after_those_before_it() {
    let mut b = ToServer::Commands { world: 3, join: 1, entries: entries() }.encode();
    // The count one more than the entries: the read past the end is the last.
    b[11..15].copy_from_slice(&(entries().len() as u32 + 1).to_be_bytes());
    let (world, join, i) = Commands::head(&b[5..]).expect("a head");
    let mut c = Commands::count_read(world, join, i).expect("a count");
    for want in entries() {
        assert_eq!(c.next_entry(), Ok(Some(want)));
    }
    assert!(c.next_entry().is_err());
    assert_eq!(Entry::read(99, &[]), Err(Malformed("no entry of kind 99".into())));
    assert_eq!(Entry::read(CLOSE, &[1]), Err(Malformed("1 B past a body's fields".into())));
    assert_eq!(Entry::read(INTEREST, &[1]), Err(Malformed("a body of 1 B read past its end at 0".into())));
}
