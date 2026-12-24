//! StaffView's masking and address keys, LoginHistoryReads.Range, StaffEdits.uuid and LogQuery against Java's own,
//! from the vectors Java wrote (tests/parity/StaffVectors.java over tests/vectors/staff.txt): each case answers the
//! same text, or is refused or thrown with the same class and message.

use fastrsc_admin::accounts::Error;
use fastrsc_admin::json::{self, Value};
use fastrsc_admin::log_query::LogQuery;
use fastrsc_admin::login_history_reads::Range;
use fastrsc_admin::staff_edits;
use fastrsc_admin::staff_view;
use std::collections::BTreeSet;

/// A line's text: `\\`, `\r`, `\n`, `\t` and `\uHHHH` (a UTF-16 unit) unescaped.
fn unescape(s: &str) -> String {
    let mut units: Vec<u16> = Vec::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            let mut b = [0u16; 2];
            units.extend_from_slice(c.encode_utf16(&mut b));
            continue;
        }
        match chars.next().expect("an escape") {
            '\\' => units.push(u16::from(b'\\')),
            'r' => units.push(u16::from(b'\r')),
            'n' => units.push(u16::from(b'\n')),
            't' => units.push(u16::from(b'\t')),
            'u' => {
                let hex: String = chars.by_ref().take(4).collect();
                units.push(u16::from_str_radix(&hex, 16).expect("hex"));
            }
            e => panic!("escape \\{e}"),
        }
    }
    String::from_utf16(&units).expect("the vectors hold no unpaired surrogate")
}

/// `s` on one line, as StaffVectors.java writes it.
fn escape(s: &str) -> String {
    let mut b = String::new();
    for u in s.encode_utf16() {
        match u {
            0x5c => b.push_str("\\\\"),
            0x0d => b.push_str("\\r"),
            0x0a => b.push_str("\\n"),
            0x09 => b.push_str("\\t"),
            u if !(0x20..0x7f).contains(&u) => b.push_str(&format!("\\u{u:04x}")),
            u => b.push(char::from(u as u8)),
        }
    }
    b
}

fn thrown(exception: &str, message: &str) -> String {
    let simple = exception.rsplit(['.', '$']).next().unwrap_or(exception);
    format!("! {simple}: {}", escape(message))
}

fn error(e: &Error) -> String {
    match e {
        Error::Refused(r) => thrown("Refused", r.message()),
        Error::Thrown(f) => thrown(f.exception, f.message.as_deref().unwrap_or("null")),
        other => panic!("an answer no case gives: {other}"),
    }
}

fn strings(v: Option<&Value>) -> BTreeSet<String> {
    match v {
        Some(Value::List(l)) => l.iter().map(|x| x.as_str().expect("a kind").to_string()).collect(),
        _ => BTreeSet::new(),
    }
}

fn ints(v: Option<&Value>) -> BTreeSet<i32> {
    match v {
        Some(Value::List(l)) => l
            .iter()
            .map(|x| match x {
                Value::Long(n) => *n as i32,
                other => panic!("a world: {other:?}"),
            })
            .collect(),
        _ => BTreeSet::new(),
    }
}

fn text(m: &Value, k: &str) -> Option<String> {
    m.get(k).and_then(Value::as_str).map(str::to_string)
}

fn long(m: &Value, k: &str) -> i64 {
    match m.get(k) {
        Some(Value::Long(n)) => *n,
        other => panic!("{k}: {other:?}"),
    }
}

fn answer(kind: &str, input: &str) -> String {
    match kind {
        "mask" => format!("= {}", escape(&staff_view::mask(input))),
        "address" => format!("= {}", staff_view::address(input)),
        "range" => match Range::of(input) {
            Ok(r) => format!("= {}", escape(&format!("{} {}", r.lo, r.hi))),
            Err(f) => thrown(f.exception, f.message.as_deref().unwrap_or("null")),
        },
        "uuid" => match staff_edits::uuid(if input == "null" { None } else { Some(input) }) {
            Ok(u) => format!("= {}", escape(&u)),
            Err(e) => error(&e),
        },
        "query" => {
            let m = json::read(input).expect("a case's JSON reads");
            let q = LogQuery::new(
                long(&m, "from"),
                long(&m, "to"),
                text(&m, "actor"),
                text(&m, "target"),
                text(&m, "party"),
                strings(m.get("kinds")),
                ints(m.get("worlds")),
                text(&m, "realm"),
                text(&m, "text"),
                text(&m, "cursor"),
                long(&m, "limit") as i32,
            );
            match q {
                Ok(q) => format!("= {}", escape(&json::write(&q.args()))),
                Err(r) => thrown("Refused", r.message()),
            }
        }
        other => panic!("no kind {other}"),
    }
}

#[test]
fn the_staff_pages_pure_logic_answers_as_javas() {
    let frozen = include_str!("vectors/staff.pairs");
    let mut out = String::new();
    let mut cases = 0;
    for line in frozen.lines() {
        if line.starts_with('#') {
            out.push_str(line);
            out.push('\n');
            continue;
        }
        let Some(rest) = line.strip_prefix("? ") else { continue };
        let (kind, input) = rest.split_once(' ').expect("a kind and an input");
        out.push_str(line);
        out.push('\n');
        out.push_str(&answer(kind, &unescape(input)));
        out.push('\n');
        cases += 1;
    }
    let differs: Vec<(&str, &str)> = frozen.lines().zip(out.lines()).filter(|(j, r)| j != r).collect();
    assert!(differs.is_empty(), "{} of {cases} lines differ from Java's, first {:?}", differs.len(), differs.first());
    assert_eq!(frozen, out);
    assert_eq!(cases, 217);
}
