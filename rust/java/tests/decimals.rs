//! `Double.toString`, `Float.toString` and the parsers against the JDK's.

mod common;
use common::*;
use fastrsc_java::decimal::*;

#[test]
fn doubles_print_as_java_prints_them() {
    let cases = of_kind("decimals.txt", "d");
    for l in &cases {
        assert_eq!(double_to_string(double(&l[0])), l[1], "bits {}", l[0]);
    }
    assert!(cases.len() > 13000);
}

#[test]
fn floats_print_as_java_prints_them() {
    let cases = of_kind("decimals.txt", "f");
    for l in &cases {
        assert_eq!(float_to_string(float(&l[0])), l[1], "bits {}", l[0]);
    }
    assert!(cases.len() > 6000);
}

/// Rust's `to_string` of an integer is `Integer.toString` and `Long.toString`.
#[test]
fn integers_print_as_java_prints_them() {
    for l in of_kind("decimals.txt", "i") {
        assert_eq!(int::<i32>(&l[0]).to_string(), l[1]);
        assert_eq!(int::<i64>(&l[2]).to_string(), l[3]);
    }
}

#[test]
fn decimal_text_parses_as_java_parses_it() {
    let cases = of_kind("decimals.txt", "p");
    for l in &cases {
        let s = text(&l[0]);
        let d =
            parse_double(&s).map(|v| format!("{:x}", v.to_bits())).unwrap_or_else(|_| "E:NumberFormatException".into());
        assert_eq!(d, l[1], "Double.parseDouble({})", l[0]);
        let f =
            parse_float(&s).map(|v| format!("{:x}", v.to_bits())).unwrap_or_else(|_| "E:NumberFormatException".into());
        assert_eq!(f, l[2], "Float.parseFloat({})", l[0]);
    }
    assert!(cases.len() > 3000);
}
