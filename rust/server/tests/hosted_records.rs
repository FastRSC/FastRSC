//! A hosted seat's records (docs/hosted-engine.md §3) against the Java server's: `hosted_generator` and `hosted_facts`
//! held to the vectors the Java's own classes wrote. A deliberate deviation (design §2, D-hosted-engine).
//!
//! - `hosted-record-vectors.txt` (the Java test resource `HostedGeneratorTest` writes): a record's name, its bytes and
//!   its fact as `HostedFacts.hosted` renders it; each rendered here, and each record found among those this crate's
//!   generator writes for the corpus below, which holds every sample the Java test draws them from.
//! - `tests/vectors/hosted/records.tsv.gz` (`HostedRecordVectors.java`): the custom family's outbound corpus, a record
//!   a line, with its interest, the bytes a hosted outbox of each interests value takes after it, the facts of its
//!   records, and the facts of the custom client's packets for it.
//!
//! Where the Java threw an exception that is not the protocol layer's own, a panic here is taken as the same failure.

use fastrsc_server::Fault;
use fastrsc_server::protocol::codecs::Framing;
use fastrsc_server::protocol::hosted_facts::{self, Reading};
use fastrsc_server::protocol::hosted_generator::{self as hg, HostedGenerator};
use fastrsc_server::protocol::outbound::Outbound;
use fastrsc_server::protocol::outbox::{Kept, Outbox};
use fastrsc_server::protocol::text::{FromValue, ToValue, Value};
use std::collections::HashSet;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::rc::Rc;

/// The interests values of the vectors' columns, in order.
const INTERESTS: [i32; 10] = [hg::ALL, 0, 1, 2, 4, 8, 16, 32, 64, 128];

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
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

/// `run`'s text, a fault's as a vector holds a throw, a panic's as `!panic`.
fn outcome(run: impl FnOnce() -> Result<String, Fault>) -> String {
    match catch_unwind(AssertUnwindSafe(run)) {
        Ok(Ok(text)) => text,
        Ok(Err(f)) => format!("!{}", f.exception),
        Err(_) => "!panic".to_string(),
    }
}

fn same(ours: &str, theirs: &str) -> bool {
    ours == theirs || (ours == "!panic" && theirs.starts_with('!'))
}

fn facts_text(facts: Vec<String>) -> String {
    Value::List(facts.into_iter().map(Value::Str).collect()).text()
}

fn hosted_outbox(interests: i32) -> Outbox {
    let mut o = Outbox::new();
    o.plain(Framing::Custom, HostedGenerator::of(interests));
    o
}

/// The items that stack in the vectors: an id 1 more than a multiple of 3.
fn reading(p: &Outbound) -> Reading {
    let notes = match p {
        Outbound::TradeItems(t) => t.notes,
        Outbound::TradeConfirm(t) => t.their_notes,
        Outbound::DuelOpponentItems(d) => d.notes,
        Outbound::DuelConfirm(d) => d.notes,
        _ => false,
    };
    Reading { stackable: Rc::new(|id| id % 3 == 1), notes }
}

struct Differences {
    what: String,
    lines: usize,
    shown: Vec<String>,
    count: usize,
}

impl Differences {
    fn new(what: &str) -> Differences {
        Differences { what: what.to_string(), lines: 0, shown: Vec::new(), count: 0 }
    }

    fn hold(&mut self, at: usize, input: &str, ours: &str, theirs: &str) {
        self.lines += 1;
        if same(ours, theirs) {
            return;
        }
        self.count += 1;
        if self.shown.len() < 20 {
            let cut = |s: &str| s.chars().take(400).collect::<String>();
            self.shown.push(format!("line {}: {}\n  rust {}\n  java {}", at + 1, cut(input), cut(ours), cut(theirs)));
        }
    }

    fn end(self) {
        assert!(self.lines > 0, "{}: no vector", self.what);
        assert!(
            self.count == 0,
            "{}: {} of {} differ from the Java server's:\n{}",
            self.what,
            self.count,
            self.lines,
            self.shown.join("\n")
        );
    }
}

fn records() -> Vec<String> {
    use std::io::Read;
    let path = root().join("tests/vectors/hosted/records.tsv.gz");
    let file = std::fs::File::open(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut text = String::new();
    flate2::read::GzDecoder::new(file).read_to_string(&mut text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    text.lines().map(str::to_string).collect()
}

fn record(text: &str) -> Outbound {
    let v = Value::parse(text).unwrap_or_else(|e| panic!("{text}: {e}"));
    let p = Outbound::from_value(&v).unwrap_or_else(|e| panic!("{text}: {e}"));
    assert_eq!(p.to_value().text(), text, "a record's text is not its own");
    p
}

/// What a hosted outbox of `interests` takes after `p`.
fn sent(p: &Outbound, interests: i32) -> String {
    outcome(|| {
        let mut o = hosted_outbox(interests);
        o.send(p)?;
        Ok(hex(&o.take()))
    })
}

#[test]
fn records_and_facts_are_the_java_servers() {
    let lines = records();
    let mut frames = Differences::new("hosted records");
    let mut interests = Differences::new("interests");
    let mut hosted = Differences::new("hosted facts");
    let mut custom = Differences::new("custom facts");
    let mut kept = Differences::new("kept messages");
    for (at, line) in lines.iter().enumerate() {
        let c: Vec<&str> = line.split('\t').collect();
        assert_eq!(c.len(), 14, "line {}: {line}", at + 1);
        let p = record(c[0]);
        interests.hold(at, c[0], &hg::interest_of(&p).to_string(), c[1]);
        for (i, v) in INTERESTS.iter().enumerate() {
            frames.hold(at, &format!("{} at {v}", c[0]), &sent(&p, *v), c[2 + i]);
        }
        let ours = if c[2].starts_with('!') {
            c[2].to_string()
        } else {
            outcome(|| {
                let all = hosted_facts::frames(&unhex(c[2]))?;
                Ok(facts_text(all.iter().map(hosted_facts::hosted).collect::<Result<_, _>>()?))
            })
        };
        hosted.hold(at, c[0], &ours, c[12]);
        let ours = outcome(|| {
            let mut o = Outbox::new();
            o.send(&p)?;
            let r = reading(&p);
            let mut facts = Vec::new();
            for f in hosted_facts::frames(&o.take())? {
                facts.extend(hosted_facts::custom(&f, &r)?);
            }
            Ok(facts_text(facts))
        });
        custom.hold(at, c[0], &ours, c[13]);
        if matches!(p, Outbound::ServerMessage(_)) {
            // A message kept from a custom client's outbox is not a seat's record.
            let ours = outcome(|| {
                let mut k = Kept::new();
                Outbox::new().send_message(&p, &mut k)?;
                let mut o = hosted_outbox(hg::ALL);
                o.send_message(&p, &mut k)?;
                o.send_message(&p, &mut k)?;
                Ok(hex(&o.take()))
            });
            let theirs = if c[2].starts_with('!') { c[2].to_string() } else { format!("{}{}", c[2], c[2]) };
            kept.hold(at, c[0], &ours, &theirs);
        }
    }
    println!("{} records, each at {} interests values", lines.len(), INTERESTS.len());
    frames.end();
    interests.end();
    hosted.end();
    custom.end();
    kept.end();
}

#[test]
fn the_java_tests_vectors_render_and_are_written() {
    let path = root().join("../../server/src/test/resources/fastrsc/server/protocol/hosted-record-vectors.txt");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut written = HashSet::new();
    for line in records() {
        let c: Vec<&str> = line.split('\t').collect();
        if c[2].starts_with('!') {
            continue;
        }
        for f in hosted_facts::frames(&unhex(c[2])).expect("frames") {
            let mut r = vec![0u8; 3];
            let size = f.body.len() + 3;
            r[0] = (size >> 8) as u8;
            r[1] = size as u8;
            r[2] = f.op as u8;
            r.extend_from_slice(&f.body);
            written.insert(hex(&r));
        }
    }
    let mut rendered = Differences::new("hosted-record-vectors.txt");
    let (mut lines, mut found) = (0, 0);
    let mut missing = Vec::new();
    for (at, line) in text.lines().enumerate() {
        if line.starts_with('#') {
            continue;
        }
        let c: Vec<&str> = line.split('\t').collect();
        assert_eq!(c.len(), 3, "line {}: {line}", at + 1);
        let ours = outcome(|| {
            let frames = hosted_facts::frames(&unhex(c[1]))?;
            assert_eq!(frames.len(), 1, "one record a line");
            let name = hosted_facts::name(frames[0].op)?.to_lowercase();
            assert!(c[0].starts_with(&format!("{name}-")), "{} is a {name}", c[0]);
            hosted_facts::hosted(&frames[0])
        });
        rendered.hold(at, c[0], &ours, c[2]);
        lines += 1;
        if written.contains(c[1]) {
            found += 1;
        } else {
            missing.push(c[0]);
        }
    }
    println!("{lines} vectors rendered, {found} of them written by the generator over the corpus");
    rendered.end();
    assert!(missing.is_empty(), "{found} of {lines} written; not written: {missing:?}");
}
