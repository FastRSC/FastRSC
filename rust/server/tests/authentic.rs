//! Real 235 clients' packets, from a sample of the rscplus recordings of Jagex's servers (docs/authentic-replays.md),
//! through this crate's 235 parser and its opcode check, held to the reference's `Payload235Parser` and
//! `isPossiblyValid` as `AuthenticRecordingsDifferentialTest.java` holds the Java server's: on a world with none and
//! with all of the flags the custom parser reads, each reading compared as `BothParsers.java` compares one.
//!
//! The reference's readings come from `AuthenticPackets.java` (`:server:authenticPackets`), which reads the same
//! sample (`server.replays`, default 200, spread evenly over the archives) with the reference jar and writes each
//! packet and the reference's reading of it to the file `FASTRSC_AUTHENTIC_PACKETS` names, in the terms the Java
//! records compare in. `:rust:authenticTest` makes the file and runs this; elsewhere it is ignored.
//!
//! The recordings hold real players' chat and names: the report is counts by opcode and the names of the fields that
//! differ, never a payload or a value, and a panic of the parser is counted without its message.

use fastrsc_prelogin::rsa::RsaKeys;
use fastrsc_server::Fault;
use fastrsc_server::fault::Kind;
use fastrsc_server::protocol::codecs::OpcodeCheck;
use fastrsc_server::protocol::inbound::Spell;
use fastrsc_server::protocol::parse_context::ParseContext;
use fastrsc_server::protocol::rev235::Parser;
use fastrsc_server::protocol::text::{ToValue, Value};
use num_bigint::BigUint;
use std::collections::{BTreeMap, HashMap};
use std::io::BufRead;
use std::panic::{AssertUnwindSafe, catch_unwind};

/// `BothParsers.Context`: logged in, no duel to decline, and the three world flags all off or all on.
struct Context {
    flags: bool,
    keys: RsaKeys,
}

impl ParseContext for Context {
    fn logged_in(&self) -> bool {
        true
    }

    fn duel_declinable(&self) -> bool {
        false
    }

    fn want_bank_notes(&self) -> bool {
        self.flags
    }

    fn want_drop_x(&self) -> bool {
        self.flags
    }

    fn want_equipment_tab(&self) -> bool {
        self.flags
    }

    fn decrypt_rsa(&self, block: &[u8]) -> Result<Vec<u8>, Fault> {
        self.keys.decrypt(block).map_err(|e| Fault::new(Kind::Runtime, "java.lang.NumberFormatException", Some(e)))
    }
}

/// What this crate made of a packet.
enum Ours {
    Threw(String),
    Null,
    Read(String, Vec<Value>),
}

impl Ours {
    /// `BothParsers.describe`: the record's simple name, or null.
    fn describe(&self) -> &str {
        match self {
            Ours::Read(name, _) => name,
            _ => "null",
        }
    }
}

fn parse(opcode: i32, payload: &[u8], c: &Context) -> Ours {
    let length = if payload.len() + 1 < 160 { payload.len() + 1 } else { payload.len() } as i32;
    match catch_unwind(AssertUnwindSafe(|| Parser::parse(opcode, payload, length, c))) {
        Ok(Ok(None)) => Ours::Null,
        Ok(Ok(Some(r))) => match r.to_value() {
            Value::Record(name, values) => Ours::Read(name, values),
            _ => unreachable!("a record's value is a record"),
        },
        Ok(Err(f)) => Ours::Threw(f.exception.rsplit('.').next().unwrap_or(f.exception).to_string()),
        Err(_) => Ours::Threw("panic".to_string()),
    }
}

/// A value as `AuthenticPackets.java` writes one of the reference's: a number as itself, a string quoted, a point
/// `P(x,y)`, an array's or a list's elements in brackets; `#` before what no struct's value equals.
fn canonical(v: &Value, out: &mut String) {
    match v {
        Value::Null => out.push_str("null"),
        Value::Int(n) => out.push_str(&n.to_string()),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Str(_) => out.push_str(&v.text()),
        Value::Bytes(b) => {
            out.push('[');
            out.push_str(&b.iter().map(|x| (*x as i8).to_string()).collect::<Vec<_>>().join(","));
            out.push(']');
        }
        Value::List(l) => {
            out.push('[');
            for (i, e) in l.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                canonical(e, out);
            }
            out.push(']');
        }
        Value::Record(name, xy) if name == "Point" => {
            out.push_str("P(");
            canonical(&xy[0], out);
            out.push(',');
            canonical(&xy[1], out);
            out.push(')');
        }
        Value::Record(name, _) | Value::Name(name) => {
            out.push('#');
            out.push_str(name);
        }
    }
}

/// A component's value as it compares (`BothParsers.same`): `spell` as the reference's constant of the id.
fn component(name: &str, v: &Value, spells: &HashMap<i64, String>) -> String {
    if name == "spell"
        && let Value::Int(id) = v
    {
        let retro = i64::from(Spell::RETRO);
        let spell = if (retro..retro + Spell::RETRO_SPELLS.len() as i64).contains(id) {
            Spell::RETRO_SPELLS[(id - retro) as usize]
        } else {
            spells.get(id).map_or("null", String::as_str)
        };
        return format!("S:{spell}");
    }
    let mut out = String::new();
    canonical(v, &mut out);
    out
}

#[derive(Default)]
struct Tally {
    packets: u64,
    equal: u64,
    threw: u64,
    different: u64,
    fields: BTreeMap<String, u64>,
}

/// The reference's reading against ours, as `BothParsers.compare` holds them: equal, both threw, or the names of
/// what differs.
fn compare(
    theirs: &[&str],
    ours: &Ours,
    records: &HashMap<String, Vec<String>>,
    spells: &HashMap<i64, String>,
) -> Outcome {
    match (theirs[0], ours) {
        ("threw", Ours::Threw(_)) => Outcome::BothThrew,
        ("threw", _) => {
            Outcome::Different(format!("the reference threw {}, fastrsc read {}", theirs[1], ours.describe()))
        }
        (read, Ours::Threw(class)) => Outcome::Different(format!(
            "fastrsc threw {class}, the reference read {}",
            if read == "null" { "null" } else { theirs[1] }
        )),
        ("null", Ours::Null) => Outcome::Equal,
        ("null", Ours::Read(name, _)) => Outcome::Different(format!("the reference read null, fastrsc {name}")),
        (_, Ours::Null) => Outcome::Different(format!("the reference read {}, fastrsc null", theirs[1])),
        (_, Ours::Read(name, values)) => {
            let mut d = Vec::new();
            let op = match &values[0] {
                Value::Name(op) => op.as_str(),
                other => unreachable!("a record's op is a name: {other:?}"),
            };
            if theirs[2] != op {
                d.push("op".to_string());
            }
            if theirs[1].replace("Struct", "") != *name {
                d.push("record".to_string());
            } else {
                for (i, c) in records.get(name.as_str()).into_iter().flatten().enumerate() {
                    let mine = values.get(1 + i).map(|v| component(c, v, spells));
                    if theirs.get(4 + i).copied() != mine.as_deref() {
                        d.push(c.clone());
                    }
                }
                if theirs[3] != "-" {
                    d.extend(theirs[3].split(',').map(String::from));
                }
            }
            if d.is_empty() { Outcome::Equal } else { Outcome::Different(d.join("; ")) }
        }
    }
}

enum Outcome {
    Equal,
    BothThrew,
    Different(String),
}

fn unhex(s: &str) -> Vec<u8> {
    if s == "-" {
        return Vec::new();
    }
    (0..s.len() / 2).map(|i| u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).expect("hex")).collect()
}

#[test]
#[ignore = "needs FASTRSC_AUTHENTIC_PACKETS: :rust:authenticTest"]
fn recorded_client_packets_read_as_the_reference_reads_them() {
    let path = std::env::var("FASTRSC_AUTHENTIC_PACKETS")
        .expect("FASTRSC_AUTHENTIC_PACKETS names the reference's readings (:server:authenticPackets makes them)");
    let file = std::fs::File::open(&path).unwrap_or_else(|e| panic!("the reference's readings: {e}"));
    let lines = std::io::BufReader::new(flate2::read::GzDecoder::new(file)).lines();
    // A panic's message may quote what it read: none is printed while the parser runs.
    let shown = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    let mut contexts: Vec<Context> = Vec::new();
    let mut spells: HashMap<i64, String> = HashMap::new();
    let mut records: HashMap<String, Vec<String>> = HashMap::new();
    let mut tallies: BTreeMap<i32, Tally> = BTreeMap::new();
    let mut names: BTreeMap<i32, String> = BTreeMap::new();
    let mut validity = [0u64; 2];
    let mut recordings: Option<Vec<u64>> = None;
    let mut packet: Option<(i32, Vec<u8>)> = None;
    for line in lines {
        let line = line.expect("the reference's readings");
        let f: Vec<&str> = line.split('\t').collect();
        match f[0] {
            "rsa" => {
                let big = |s: &str| s.parse::<BigUint>().expect("a number");
                for flags in [false, true] {
                    contexts.push(Context { flags, keys: RsaKeys::new(BigUint::from(65537u32), big(f[1]), big(f[2])) });
                }
            }
            "spell" => {
                spells.insert(f[1].parse().expect("an id"), f[2].to_string());
            }
            "record" => {
                records.insert(f[1].to_string(), f[2..].iter().map(|s| s.to_string()).collect());
            }
            "recordings" => recordings = Some(f[1..].iter().map(|n| n.parse().expect("a count")).collect()),
            "packet" => {
                let opcode: i32 = f[1].parse().expect("an opcode");
                let payload = unhex(f[3]);
                names.entry(opcode).or_insert_with(|| f[2].to_string());
                if f[4] != "-" {
                    let theirs = f[4] == "1";
                    let ours = OpcodeCheck::Rev235.possibly_valid(opcode, payload.len() as i32 + 1);
                    validity[usize::from(theirs != ours)] += 1;
                }
                packet = Some((opcode, payload));
            }
            context => {
                let (opcode, payload) = packet.as_ref().expect("a reading after its packet");
                let c = &contexts[context.parse::<usize>().expect("a flag set")];
                let ours = parse(*opcode, payload, c);
                let t = tallies.entry(*opcode).or_default();
                t.packets += 1;
                match compare(&f[1..], &ours, &records, &spells) {
                    Outcome::Equal => t.equal += 1,
                    Outcome::BothThrew => t.threw += 1,
                    Outcome::Different(named) => {
                        t.different += 1;
                        *t.fields.entry(named).or_default() += 1;
                    }
                }
            }
        }
    }
    std::panic::set_hook(shown);
    let r = recordings.expect("the readings end with their recordings' counts");
    println!(
        "{} recordings read of {} sampled ({} unreadable, {} not 235 or without a client stream)",
        r[0], r[1], r[2], r[3]
    );
    println!(
        "{:<6} {:<28} {:>10} {:>10} {:>10} {:>10}",
        "opcode", "name", "readings", "equal", "both threw", "different"
    );
    let mut different = 0;
    let mut readings = 0;
    for (opcode, t) in &tallies {
        readings += t.packets;
        different += t.different;
        println!(
            "{opcode:<6} {:<28} {:>10} {:>10} {:>10} {:>10}",
            names[opcode], t.packets, t.equal, t.threw, t.different
        );
        for (field, n) in &t.fields {
            println!("         {n}: {field}");
        }
    }
    println!(
        "{readings} readings (each packet under two flag sets), {different} different; validity agreed on {} frames, \
         differed on {}",
        validity[0], validity[1]
    );
    assert!(r[0] > 0, "no recordings read");
    assert!(different == 0 && validity[1] == 0, "differences, counted above");
}
