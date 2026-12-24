//! A hosted seat's commands against the Java server's (docs/hosted-engine.md §4): tests/vectors/HostedCommandVectors.java
//! wrote `vectors/hosted/commands.txt.gz` from `HostedDecoder` and `HostedEncoder`, and each line is made again here
//! and compared. A deliberate deviation (design §2, D-hosted-engine).
//!
//! - `decode`: a command's kind, the parse state's flags, its fields, the record it reads into, and that record made
//!   back into a command (`-` with no record).
//! - `link`: each command of the `every-command` frame of the Java server's `engine-link-vectors.txt`, read in place,
//!   and its record.
//! - `encode`: a custom client's packet, the record the custom parser makes of it, and the command that reads into it.
//! - `nopayload`: every op's record of no fields through the encoder.
//!
//! The flags are the protocol vectors': 1 bank notes, 2 drop amounts, 4 the equipment tab, 8 not logged in, 16 a duel
//! to decline.

use fastrsc_server::Fault;
use fastrsc_server::net::Frame;
use fastrsc_server::protocol::Family;
use fastrsc_server::protocol::codecs;
use fastrsc_server::protocol::decoder::Decoder;
use fastrsc_server::protocol::hosted_decoder::{self, INSTANCE};
use fastrsc_server::protocol::hosted_encoder;
use fastrsc_server::protocol::inbound::{self, Inbound, Op};
use fastrsc_server::protocol::malformed_packet::MALFORMED_PACKET;
use fastrsc_server::protocol::parse_context::ParseContext;
use fastrsc_server::protocol::text::ToValue;
use std::io::Read;
use std::path::PathBuf;

struct Context(i32);

impl ParseContext for Context {
    fn logged_in(&self) -> bool {
        self.0 & 8 == 0
    }

    fn duel_declinable(&self) -> bool {
        self.0 & 16 != 0
    }

    fn want_bank_notes(&self) -> bool {
        self.0 & 1 != 0
    }

    fn want_drop_x(&self) -> bool {
        self.0 & 2 != 0
    }

    fn want_equipment_tab(&self) -> bool {
        self.0 & 4 != 0
    }

    fn decrypt_rsa(&self, _block: &[u8]) -> Result<Vec<u8>, Fault> {
        Err(Fault::new(fastrsc_server::fault::Kind::Runtime, "java.lang.UnsupportedOperationException", None))
    }
}

fn manifest() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn vectors() -> String {
    let path = manifest().join("tests/vectors/hosted/commands.txt.gz");
    let file = std::fs::File::open(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut text = String::new();
    flate2::read::GzDecoder::new(file).read_to_string(&mut text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    text
}

fn unhex(s: &str) -> Vec<u8> {
    if s == "-" {
        return Vec::new();
    }
    (0..s.len() / 2).map(|i| u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).expect("hex")).collect()
}

fn hex(b: &[u8]) -> String {
    if b.is_empty() {
        return "-".to_string();
    }
    b.iter().map(|v| format!("{v:02x}")).collect()
}

/// What a throw is in a vector: `!` and the exception's class, its message too for a `MalformedPacket`.
fn thrown(f: &Fault) -> String {
    if f.exception == MALFORMED_PACKET {
        format!("!{}: {}", f.exception, f.message.as_deref().unwrap_or("null"))
    } else {
        format!("!{}", f.exception)
    }
}

fn hosted(kind: i32, fields: Vec<u8>) -> Frame {
    Frame {
        opcode: kind,
        length: fields.len() as i32,
        payload: fields,
        joined: true,
        hosted: true,
        relabel: false,
        map: false,
    }
}

fn record(r: &Result<Option<Inbound>, Fault>) -> String {
    match r {
        Ok(Some(r)) => r.to_value().text(),
        Ok(None) => "null".to_string(),
        Err(f) => thrown(f),
    }
}

fn command(r: &Inbound, c: &Context) -> String {
    match hosted_encoder::command(r, c) {
        Ok(Some(b)) => hex(&b),
        Ok(None) => "none".to_string(),
        Err(f) => thrown(&f),
    }
}

/// The `every-command` frame's COMMAND entries, kind and fields: u32 length, u8 type 2, u16 world, u32 join,
/// u32 count, then each entry's u8 kind 3, u32 seat, u16 length and body, the command's kind and its fields.
fn every_command() -> Vec<(i32, Vec<u8>)> {
    let path = manifest().join("../../server/src/test/resources/fastrsc/server/net/engine-link-vectors.txt");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let line = text.lines().find_map(|l| l.strip_prefix("every-command\t")).expect("an every-command line");
    let b = unhex(line);
    let u16_at = |at: usize| u16::from_be_bytes([b[at], b[at + 1]]) as usize;
    let u32_at = |at: usize| u32::from_be_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]]) as usize;
    assert_eq!(u32_at(0), b.len() - 4, "the frame's length");
    assert_eq!(b[4], 2, "COMMANDS");
    let count = u32_at(11);
    let mut at = 15;
    let mut out = Vec::new();
    for _ in 0..count {
        assert_eq!(b[at], 3, "a COMMAND");
        let n = u16_at(at + 5);
        let body = &b[at + 7..at + 7 + n];
        out.push((i32::from(body[0]), body[1..].to_vec()));
        at += 7 + n;
    }
    assert_eq!(at, b.len(), "the frame read whole");
    out
}

#[test]
fn the_commands_read_and_are_made_as_the_java_servers() {
    let custom = codecs::decoder(Family::Custom);
    let link = every_command();
    let mut lines = [0usize; 4];
    let mut differ = Vec::new();
    let mut differing = 0;
    for (at, line) in vectors().lines().enumerate() {
        let p: Vec<&str> = line.split('\t').collect();
        let (ours, theirs) = match p[0] {
            "decode" => {
                lines[0] += 1;
                let c = Context(p[2].parse().expect("flags"));
                let r = INSTANCE.decode(&hosted(p[1].parse().expect("kind"), unhex(p[3])), &c);
                let back = match &r {
                    Ok(Some(r)) => command(r, &c),
                    _ => "-".to_string(),
                };
                (format!("{}\t{back}", record(&r)), format!("{}\t{}", p[4], p[5]))
            }
            "link" => {
                lines[1] += 1;
                let (kind, fields) = &link[p[1].parse::<usize>().expect("index")];
                assert_eq!((kind.to_string(), hex(fields)), (p[2].to_string(), p[3].to_string()), "line {}", at + 1);
                let c = Context(1 | 2 | 4 | 16);
                (record(&INSTANCE.decode(&hosted(*kind, fields.clone()), &c)), p[4].to_string())
            }
            "encode" => {
                lines[2] += 1;
                let c = Context(p[2].parse().expect("flags"));
                let frame =
                    Frame::read(p[1].parse().expect("opcode"), unhex(p[4]), p[3].parse().expect("length"), true);
                let r = custom.decode(&frame, &c);
                let made = match &r {
                    Ok(Some(r)) => command(r, &c),
                    _ => "-".to_string(),
                };
                (format!("{}\t{made}", record(&r)), format!("{}\t{}", p[5], p[6]))
            }
            "nopayload" => {
                lines[3] += 1;
                let op = Op::VALUES.iter().copied().find(|o| o.name() == p[1]).expect("an op");
                let c = Context(p[2].parse().expect("flags"));
                (command(&Inbound::NoPayload(inbound::NoPayload { op }), &c), p[3].to_string())
            }
            other => panic!("line {}: no {other} line", at + 1),
        };
        if ours != theirs {
            differing += 1;
        }
        if ours != theirs && differ.len() < 20 {
            differ.push(format!("line {}: {line}\n  rust {ours}", at + 1));
        }
    }
    assert!(differing == 0, "{differing} differ from the Java server's:\n{}", differ.join("\n"));
    assert_eq!(lines[1], hosted_decoder::LAST as usize, "one of each command in the link's frame");
    assert!(lines.iter().all(|n| *n > 0), "every kind of line: {lines:?}");
}
