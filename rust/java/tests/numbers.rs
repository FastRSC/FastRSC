//! Arithmetic, casts and number parsing against the JDK's.

mod common;
use common::*;
use fastrsc_java::character;
use fastrsc_java::number::*;

fn outcome<T: ToString, E>(r: Result<T, E>, exception: &str) -> String {
    r.map(|v| v.to_string()).unwrap_or_else(|_| format!("E:{exception}"))
}

#[test]
fn doubles_round_and_cast_as_java_does() {
    for l in of_kind("numbers.txt", "d") {
        let d = double(&l[0]);
        assert_eq!(round(d).to_string(), l[1], "Math.round({d:e})");
        assert_eq!((d as i32).to_string(), l[2], "(int) {d:e}");
        assert_eq!((d as i64).to_string(), l[3], "(long) {d:e}");
        let narrowed = d as f32;
        if narrowed.is_nan() {
            assert!(float(&l[4]).is_nan(), "(float) {d:e}");
        } else {
            assert_eq!(format!("{:x}", narrowed.to_bits()), l[4], "(float) {d:e}");
        }
        // (char) and (short) of a double go through int.
        assert_eq!((d as i32 as u16).to_string(), l[5], "(char) {d:e}");
        assert_eq!((d as i32 as i16).to_string(), l[6], "(short) {d:e}");
        for (got, want, name) in [(d.floor(), &l[7], "floor"), (d.ceil(), &l[8], "ceil"), (rint(d), &l[9], "rint")] {
            if got.is_nan() {
                assert!(double(want).is_nan(), "Math.{name}({d:e})");
            } else {
                assert_eq!(format!("{:x}", got.to_bits()), **want, "Math.{name}({d:e})");
            }
        }
    }
}

#[test]
fn floats_round_and_cast_as_java_does() {
    for l in of_kind("numbers.txt", "f") {
        let f = float(&l[0]);
        assert_eq!(round_float(f).to_string(), l[1], "Math.round({f:e}f)");
        assert_eq!((f as i32).to_string(), l[2], "(int) {f:e}f");
        assert_eq!((f as i64).to_string(), l[3], "(long) {f:e}f");
        if !f.is_nan() {
            assert_eq!(format!("{:x}", (f as f64).to_bits()), l[4], "(double) {f:e}f");
        }
    }
}

#[test]
fn int_arithmetic_is_javas() {
    for l in of_kind("numbers.txt", "i") {
        let (a, b): (i32, i32) = (int(&l[0]), int(&l[1]));
        let name = format!("{a} and {b}");
        assert_eq!(outcome(idiv(a, b), "ArithmeticException"), l[2], "/ of {name}");
        assert_eq!(outcome(irem(a, b), "ArithmeticException"), l[3], "% of {name}");
        assert_eq!(outcome(floor_div(a, b), "ArithmeticException"), l[4], "floorDiv of {name}");
        assert_eq!(outcome(floor_mod(a, b), "ArithmeticException"), l[5], "floorMod of {name}");
        assert_eq!(ishl(a, b as i64).to_string(), l[6], "<< of {name}");
        assert_eq!(ishr(a, b as i64).to_string(), l[7], ">> of {name}");
        assert_eq!(iushr(a, b as i64).to_string(), l[8], ">>> of {name}");
        assert_eq!(a.wrapping_mul(b).to_string(), l[9], "* of {name}");
        assert_eq!(a.wrapping_add(b).to_string(), l[10], "+ of {name}");
        assert_eq!(a.wrapping_sub(b).to_string(), l[11], "- of {name}");
        assert_eq!(a.wrapping_abs().to_string(), l[12], "abs of {a}");
        assert_eq!(a.wrapping_neg().to_string(), l[13], "- of {a}");
        assert_eq!(format!("{:x}", (a as f32).to_bits()), l[14], "(float) {a}");
    }
}

#[test]
fn long_arithmetic_is_javas() {
    for l in of_kind("numbers.txt", "l") {
        let (a, b): (i64, i64) = (int(&l[0]), int(&l[1]));
        let name = format!("{a} and {b}");
        assert_eq!(outcome(ldiv(a, b), "ArithmeticException"), l[2], "/ of {name}");
        assert_eq!(outcome(lrem(a, b), "ArithmeticException"), l[3], "% of {name}");
        assert_eq!(outcome(floor_div_long(a, b), "ArithmeticException"), l[4], "floorDiv of {name}");
        assert_eq!(outcome(floor_mod_long(a, b), "ArithmeticException"), l[5], "floorMod of {name}");
        assert_eq!(lshl(a, b).to_string(), l[6], "<< of {name}");
        assert_eq!(lshr(a, b).to_string(), l[7], ">> of {name}");
        assert_eq!(lushr(a, b).to_string(), l[8], ">>> of {name}");
        assert_eq!(a.wrapping_mul(b).to_string(), l[9], "* of {name}");
        assert_eq!((a as i32).to_string(), l[10], "(int) {a}");
        assert_eq!(format!("{:x}", (a as f64).to_bits()), l[11], "(double) {a}");
        assert_eq!(format!("{:x}", (a as f32).to_bits()), l[12], "(float) {a}");
    }
}

#[test]
fn numbers_parse_as_java_parses_them() {
    let cases = of_kind("numbers.txt", "parse");
    for l in &cases {
        let Some(s) = try_text(&l[0]) else { continue };
        let e = "NumberFormatException";
        assert_eq!(outcome(parse_int(&s, 10), e), l[1], "Integer.parseInt({})", l[0]);
        assert_eq!(outcome(parse_long(&s, 10), e), l[2], "Long.parseLong({})", l[0]);
        assert_eq!(outcome(decode_int(&s), e), l[3], "Integer.decode({})", l[0]);
        assert_eq!(outcome(decode_long(&s), e), l[4], "Long.decode({})", l[0]);
        assert_eq!(outcome(parse_int(&s, 16), e), l[5], "Integer.parseInt({}, 16)", l[0]);
        assert_eq!(outcome(parse_long(&s, 16), e), l[6], "Long.parseLong({}, 16)", l[0]);
        assert_eq!(outcome(parse_int(&s, 36), e), l[7], "Integer.parseInt({}, 36)", l[0]);
    }
    assert!(cases.len() > 600);
}

#[test]
fn every_unit_has_javas_digit_value() {
    let l = &of_kind("numbers.txt", "digits")[0];
    let mut want = vec![-1i32; 65536];
    for pair in l[0].split(',') {
        let (unit, value) = pair.split_once(':').expect("unit:value");
        want[int::<usize>(unit)] = int(value);
    }
    for (unit, &value) in want.iter().enumerate() {
        for radix in [2, 8, 10, 16, 36] {
            let expected = if value < radix { value } else { -1 };
            assert_eq!(character::digit(unit as u32, radix as u32), expected, "Character.digit(U+{unit:04X}, {radix})");
        }
    }
    assert_eq!(character::digit('7' as u32, 37), -1);
    assert_eq!(character::digit('1' as u32, 1), -1);
}

/// Rust's integer formatting is `Integer.toHexString`, `toBinaryString` and `toOctalString`.
#[test]
fn integers_print_in_other_radixes_as_java_prints_them() {
    for l in of_kind("numbers.txt", "text") {
        let (a, b): (i32, i64) = (int(&l[0]), int(&l[1]));
        assert_eq!(format!("{a:x}"), l[2]);
        assert_eq!(format!("{b:x}"), l[3]);
        assert_eq!(format!("{a:b}"), l[6]);
        assert_eq!(format!("{a:o}"), l[7]);
    }
}
