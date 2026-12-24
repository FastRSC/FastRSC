//! Splitting text, and the messages of the number parsers' exceptions, against the JDK's.

mod common;
use common::*;
use fastrsc_java::{decimal, number, string};

fn pieces(count: &str, joined: &str) -> Vec<String> {
    let parts: Vec<String> = joined.split('|').map(text).collect();
    let count: usize = int(count);
    assert_eq!(parts.len(), count + 1, "a piece a bar in {joined}");
    parts[..count].to_vec()
}

#[test]
fn strings_split_as_java_splits_them() {
    let cases = of_kind("text.txt", "split");
    for l in &cases {
        let s = text(&l[0]);
        let delimiter = char::from_u32(int(&l[1])).expect("a delimiter");
        assert_eq!(string::split(&s, delimiter), pieces(&l[2], &l[3]), "{} split on {delimiter:?}", l[0]);
    }
    assert!(cases.len() > 2000);
}

#[test]
fn text_reads_in_javas_lines() {
    let cases = of_kind("text.txt", "lines");
    for l in &cases {
        assert_eq!(string::lines(&text(&l[0])), pieces(&l[1], &l[2]), "the lines of {}", l[0]);
    }
    assert!(cases.len() > 400);
}

#[test]
fn a_refused_number_has_javas_message() {
    let cases = of_kind("text.txt", "message");
    let check = |refused: bool, message: String, want: &str, what: &str, input: &str| {
        let got = if refused { format!("E:{}", escaped(&message)) } else { "ok".to_string() };
        assert_eq!(got, want, "{what}({input})");
    };
    for l in &cases {
        let s = text(&l[0]);
        check(number::parse_int(&s, 10).is_err(), number::parse_message(&s, 10), &l[1], "Integer.parseInt", &l[0]);
        check(number::parse_long(&s, 10).is_err(), number::parse_message(&s, 10), &l[2], "Long.parseLong", &l[0]);
        check(number::decode_int(&s).is_err(), number::decode_message(&s), &l[3], "Integer.decode", &l[0]);
        check(number::decode_long(&s).is_err(), number::decode_message(&s), &l[4], "Long.decode", &l[0]);
        check(decimal::parse_double(&s).is_err(), decimal::parse_message(&s), &l[5], "Double.parseDouble", &l[0]);
        check(number::parse_int(&s, 16).is_err(), number::parse_message(&s, 16), &l[6], "Integer.parseInt 16", &l[0]);
    }
    assert!(cases.len() > 400);
}

/// Text as the vectors write it: ASCII, and `\uXXXX` for every other unit.
fn escaped(s: &str) -> String {
    let mut out = String::new();
    for u in s.encode_utf16() {
        if u > 0x20 && u < 0x7f && u != b'\\' as u16 && u != b'|' as u16 {
            out.push(u as u8 as char);
        } else {
            out.push_str(&format!("\\u{u:04x}"));
        }
    }
    out
}
