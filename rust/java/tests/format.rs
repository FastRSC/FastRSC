//! `String.format` against the JDK's.

mod common;
use common::*;
use fastrsc_java::format::{Arg, FormatError, format};

enum Owned {
    Plain(Arg<'static>),
    Text(String),
}

fn arg(field: &str) -> Owned {
    if field == "n" {
        return Owned::Plain(Arg::Null);
    }
    let (kind, value) = field.split_once(':').expect("type:value");
    Owned::Plain(match kind {
        "i" => Arg::Int(int(value)),
        "l" => Arg::Long(int(value)),
        "y" => Arg::Byte(int(value)),
        "h" => Arg::Short(int(value)),
        "d" => Arg::Double(double(value)),
        "f" => Arg::Float(float(value)),
        "c" => Arg::Char(int(value)),
        "b" => Arg::Boolean(value == "1"),
        "s" => return Owned::Text(text(value)),
        other => panic!("argument type {other}"),
    })
}

/// The conversions the module leaves out: a case that reaches one is not this module's to match.
fn left_out(e: FormatError) -> bool {
    matches!(e, FormatError::Unsupported('e' | 'g' | 'a' | 't'))
}

#[test]
fn formats_are_javas() {
    let (mut cases, mut skipped, mut lone) = (0, 0, 0);
    for l in lines("format.txt") {
        let fmt = text(&l[0]);
        let owned: Vec<Owned> = if l[1].is_empty() { Vec::new() } else { l[1].split('|').map(arg).collect() };
        let args: Vec<Arg<'_>> = owned
            .iter()
            .map(|a| match a {
                Owned::Plain(a) => *a,
                Owned::Text(s) => Arg::Str(s),
            })
            .collect();
        let got = match format(&fmt, &args) {
            Ok(s) => format!("={}", s.encode_utf16().map(escape).collect::<String>()),
            Err(e) if left_out(e) => {
                skipped += 1;
                continue;
            }
            Err(e) => format!("E:{}", e.exception().expect("a JDK exception")),
        };
        match l[2].strip_prefix('=').filter(|want| try_text(want).is_none()) {
            // Java's result holds a lone surrogate, which a str gives as U+FFFD.
            Some(want) => {
                let lossy = String::from_utf16_lossy(&units(want));
                assert_eq!(
                    got,
                    format!("={}", lossy.encode_utf16().map(escape).collect::<String>()),
                    "format {} of {}",
                    l[0],
                    l[1]
                );
                lone += 1;
            }
            None => assert_eq!(got, l[2], "format {} of {}", l[0], l[1]),
        }
        cases += 1;
    }
    assert!(cases > 17000, "{cases} cases");
    assert!(skipped < 100, "{skipped} cases of conversions left out");
    assert!(lone < 30, "{lone} results with a lone surrogate");
}

fn escape(u: u16) -> String {
    if u > 0x20 && u < 0x7F && u != b'\\' as u16 && u != b'|' as u16 {
        (u as u8 as char).to_string()
    } else {
        format!("\\u{u:04x}")
    }
}
