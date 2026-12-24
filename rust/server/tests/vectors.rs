//! The random streams and the digest's encodings against the Java server's own classes: tests/vectors/Vectors.java
//! wrote vectors.txt from them, and each line here is made again and compared.

use fastrsc_server::digest::{self, Canon, DumpJson, Fields, xxh64};
use fastrsc_server::rng::{Row, Streams};

const VECTORS: &str = include_str!("vectors/vectors.txt");

const SEEDS: [i64; 6] = [0, 1, -1, 20260112, i64::MIN, 0x0123456789abcdef];
const PURPOSES: [&str; 5] = ["npc-roam", "npc-roam-start", "pid-shuffle", "session-id", "plugin-order"];
const OWNERS: [i64; 6] = [0, 1, -1, 3999, 1 << 40, i64::MAX];

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn rows(rows: &[Row]) -> String {
    let mut out = String::from("[");
    for r in rows {
        out.push_str(&format!("{}:{}:{},", r.purpose, r.owner, r.counter));
    }
    out.push(']');
    out
}

/// One entity with every kind of field.
fn entity(o: &mut dyn Fields) {
    o.num(Some("key"), 4000);
    o.num(Some("negative"), -7);
    o.bool("yes", true);
    o.bool("no", false);
    o.str("name", "a \"quoted\" \\ name\n\t\u{1}\u{7f}\u{85}\u{2028}\u{2029} h\u{e9}llo \u{20ac} \u{1f600}");
    o.str("empty", "");
    o.opt_str(Some("some"), Some("x"));
    o.opt_str(Some("none"), None);
    o.list("items", 2);
    o.item();
    o.num(Some("id"), 10);
    o.num(Some("amount"), 1 << 33);
    o.close();
    o.item();
    o.num(Some("id"), 11);
    o.num(Some("amount"), 0);
    o.close();
    o.close();
    o.list("order", 3);
    o.num(None, 3);
    o.num(None, 1);
    o.num(None, 2);
    o.close();
    o.list("nothing", 0);
    o.close();
}

fn ours() -> Vec<String> {
    let mut out = Vec::new();
    for seed in SEEDS {
        let mut streams = Streams::seeded(seed);
        for purpose in PURPOSES {
            for owner in OWNERS {
                let s = streams.stream(purpose, owner);
                let mut line = format!("rng {seed} {purpose} {owner}");
                line.push_str(&format!(" {}", streams.next_int(s)));
                for bound in [8, 1000, i32::MAX, 3 << 29] {
                    line.push_str(&format!(" {}", streams.next_int_below(s, bound).expect("a positive bound")));
                }
                line.push_str(&format!(" {}", streams.next(s, 31)));
                line.push_str(&format!(" {}", streams.next(s, 1)));
                line.push_str(&format!(" {:x}", streams.next_double(s).to_bits()));
                line.push_str(&format!(" {}", streams.next_boolean(s)));
                line.push_str(&format!(" {}", streams.next_int(s)));
                line.push_str(&format!(" {}", streams.counter(s)));
                out.push(line);
            }
        }
        let mut once = streams.once("session-id", 7);
        let a = once.next_int_below(&mut streams, i32::MAX).expect("a positive bound");
        let b = once.next_int_below(&mut streams, i32::MAX).expect("a positive bound");
        out.push(format!("once {seed} {a} {b}"));
        out.push(format!("drawn {seed} {}", rows(&streams.drawn(true))));
        let s = streams.stream("pid-shuffle", 1);
        streams.next_int(s);
        out.push(format!("drawn {seed} {} draws {}", rows(&streams.drawn(false)), streams.draws()));
        streams.seed(seed ^ 0x5555);
        let after = streams.stream("npc-roam", 0);
        let a = streams.next_int(after);
        let b = streams.next_int_below(after, 640).expect("a positive bound");
        out.push(format!("reseeded {seed} {a} {b} generation {} {}", streams.generation(), rows(&streams.drawn(true))));
    }
    for seed in [0u64, 9, 11, u64::MAX, 0x9E3779B97F4A7C15] {
        for len in 0..=100usize {
            let pattern: Vec<u8> = (0..len).map(|i| (i * 31 + 7) as u8).collect();
            out.push(format!("xxh64 {} {len} {:x}", seed as i64, xxh64::hash(&pattern, seed)));
        }
    }
    let mut canon = Canon::new();
    for v in [0, 1, -1, 63, 64, 127, 128, 300, -300, 1 << 31, -(1i64 << 31), i64::MAX, i64::MIN] {
        canon.reset().write_varint(v);
        out.push(format!("varint {v} {}", hex(&canon.bytes())));
    }
    canon.reset();
    entity(&mut canon);
    out.push(format!("canon {} {:x}", hex(&canon.bytes()), canon.hash(9)));
    let mut json = DumpJson::new();
    json.item();
    json.object("o");
    json.array("entities");
    json.item();
    entity(&mut json);
    json.close();
    json.close();
    json.hex("sum", 0xabc);
    json.hex("top", u64::MAX);
    json.close();
    json.close();
    out.push(format!("json {}", json.into_string()));
    let mut hashes = [0u64; digest::CATEGORIES];
    out.push(format!("encode {}", hex(&digest::encode(0, 0, &hashes, &[]))));
    for (i, h) in hashes.iter_mut().enumerate() {
        *h = (0x0102030405060708i64.wrapping_mul(i as i64 + 1) ^ -(i as i64)) as u64;
    }
    let some = [
        Row { purpose: "npc-roam", owner: 0, counter: 1 },
        Row { purpose: "npc-roam", owner: 5, counter: 300 },
        Row { purpose: "npc-roam", owner: 3999, counter: 2 },
        Row { purpose: "npc-roam-start", owner: -4, counter: 1 << 40 },
        Row { purpose: "pid-shuffle", owner: 0, counter: 1249 },
        Row { purpose: "session-id", owner: 7, counter: 1 },
        Row { purpose: "session-id", owner: 3, counter: 1 },
    ];
    out.push(format!("encode {}", hex(&digest::encode(123456, 1_750_000_000_000, &hashes, &some))));
    out.push(format!("encode {}", hex(&digest::encode(1 << 40, -5, &hashes, &some[3..4]))));
    out
}

#[test]
fn the_java_servers_vectors() {
    let theirs: Vec<&str> = VECTORS.lines().collect();
    let ours = ours();
    for (i, (o, t)) in ours.iter().zip(&theirs).enumerate() {
        assert_eq!(o, t, "line {} of vectors.txt", i + 1);
    }
    assert_eq!(ours.len(), theirs.len(), "the vectors' count");
}
