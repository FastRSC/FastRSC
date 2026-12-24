//! Java's arithmetic where Rust's differs, and the JDK's number parsing.
//!
//! Rust's `as` is Java's narrowing cast for every pair of primitive types: an integer to a narrower one
//! keeps the low bits, a float to an integer goes toward zero, saturates, and takes NaN to 0, and a
//! `char` is a `u16`. `wrapping_add`, `wrapping_sub`, `wrapping_mul` and `wrapping_neg` are `+`, `-`,
//! `*` and unary `-`; `wrapping_abs` is `Math.abs`.

use std::fmt;

use crate::character;

/// `ArithmeticException`: an integer division by zero.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DivisionByZero;

impl fmt::Display for DivisionByZero {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("/ by zero")
    }
}

impl std::error::Error for DivisionByZero {}

/// `NumberFormatException`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NumberFormatError;

impl fmt::Display for NumberFormatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("not a number in Java's format")
    }
}

impl std::error::Error for NumberFormatError {}

macro_rules! integer_ops {
    ($t:ty, $u:ty, $div:ident, $rem:ident, $floor_div:ident, $floor_mod:ident, $shl:ident, $shr:ident, $ushr:ident) => {
        /// `a / b`: toward zero, and `MIN / -1` is `MIN`.
        pub fn $div(a: $t, b: $t) -> Result<$t, DivisionByZero> {
            if b == 0 { Err(DivisionByZero) } else { Ok(a.wrapping_div(b)) }
        }

        /// `a % b`: the sign of `a`, and `MIN % -1` is 0.
        pub fn $rem(a: $t, b: $t) -> Result<$t, DivisionByZero> {
            if b == 0 { Err(DivisionByZero) } else { Ok(a.wrapping_rem(b)) }
        }

        /// `Math.floorDiv`.
        pub fn $floor_div(a: $t, b: $t) -> Result<$t, DivisionByZero> {
            let q = $div(a, b)?;
            Ok(if (a ^ b) < 0 && q.wrapping_mul(b) != a { q - 1 } else { q })
        }

        /// `Math.floorMod`: the sign of `b`.
        pub fn $floor_mod(a: $t, b: $t) -> Result<$t, DivisionByZero> {
            let r = $rem(a, b)?;
            Ok(if (r ^ b) < 0 && r != 0 { r + b } else { r })
        }

        /// `a << n`: the distance is `n`'s low bits.
        pub fn $shl(a: $t, n: i64) -> $t {
            a.wrapping_shl(n as u32)
        }

        /// `a >> n`.
        pub fn $shr(a: $t, n: i64) -> $t {
            a.wrapping_shr(n as u32)
        }

        /// `a >>> n`.
        pub fn $ushr(a: $t, n: i64) -> $t {
            (a as $u).wrapping_shr(n as u32) as $t
        }
    };
}

integer_ops!(i32, u32, idiv, irem, floor_div, floor_mod, ishl, ishr, iushr);
integer_ops!(i64, u64, ldiv, lrem, floor_div_long, floor_mod_long, lshl, lshr, lushr);

/// `Math.round(double)`: the floor of `a + 1/2` taken exactly, so a tie goes up and the value just
/// under one half goes to 0; NaN is 0, and the result saturates.
pub fn round(a: f64) -> i64 {
    let floor = a.floor();
    (if a - floor >= 0.5 { floor + 1.0 } else { floor }) as i64
}

/// `Math.round(float)`.
pub fn round_float(a: f32) -> i32 {
    let floor = a.floor();
    (if a - floor >= 0.5 { floor + 1.0 } else { floor }) as i32
}

/// `Math.rint`: the nearest integer, a tie to the even one.
pub fn rint(a: f64) -> f64 {
    a.round_ties_even()
}

fn parse_magnitude(s: &str, radix: u32, limit: u128) -> Result<u128, NumberFormatError> {
    if s.is_empty() || !(2..=36).contains(&radix) {
        return Err(NumberFormatError);
    }
    let mut value: u128 = 0;
    for c in s.chars() {
        // parseInt reads UTF-16 units: a digit outside the BMP is two surrogates, neither a digit.
        if c as u32 > 0xFFFF {
            return Err(NumberFormatError);
        }
        let d = character::digit(c as u32, radix);
        if d < 0 {
            return Err(NumberFormatError);
        }
        value = value * radix as u128 + d as u128;
        if value > limit {
            return Err(NumberFormatError);
        }
    }
    Ok(value)
}

fn parse_signed(s: &str, radix: u32, min: i64, max: i64) -> Result<i64, NumberFormatError> {
    let (negative, digits) = match s.as_bytes().first() {
        Some(b'-') => (true, &s[1..]),
        Some(b'+') => (false, &s[1..]),
        _ => (false, s),
    };
    let limit = if negative { min.unsigned_abs() } else { max as u64 };
    let magnitude = parse_magnitude(digits, radix, limit as u128)? as u64;
    Ok(if negative { (magnitude as i64).wrapping_neg() } else { magnitude as i64 })
}

/// `Integer.parseInt(s, radix)`: one optional sign, then digits as `Character.digit` reads them, so
/// another script's digits count and whitespace does not.
pub fn parse_int(s: &str, radix: u32) -> Result<i32, NumberFormatError> {
    parse_signed(s, radix, i32::MIN as i64, i32::MAX as i64).map(|v| v as i32)
}

/// `Long.parseLong(s, radix)`.
pub fn parse_long(s: &str, radix: u32) -> Result<i64, NumberFormatError> {
    parse_signed(s, radix, i64::MIN, i64::MAX)
}

fn decode(s: &str, min: i64, max: i64) -> Result<i64, NumberFormatError> {
    let (negative, mut rest) = match s.as_bytes().first() {
        Some(b'-') => (true, &s[1..]),
        Some(b'+') => (false, &s[1..]),
        Some(_) => (false, s),
        None => return Err(NumberFormatError),
    };
    let mut radix = 10;
    if rest.starts_with("0x") || rest.starts_with("0X") {
        rest = &rest[2..];
        radix = 16;
    } else if rest.starts_with('#') {
        rest = &rest[1..];
        radix = 16;
    } else if rest.starts_with('0') && rest.len() > 1 {
        rest = &rest[1..];
        radix = 8;
    }
    if rest.starts_with('-') || rest.starts_with('+') {
        return Err(NumberFormatError);
    }
    let limit = if negative { min.unsigned_abs() } else { max as u64 };
    let magnitude = parse_magnitude(rest, radix, limit as u128)? as u64;
    Ok(if negative { (magnitude as i64).wrapping_neg() } else { magnitude as i64 })
}

/// `Integer.decode`: a sign, then `0x`, `0X` or `#` for hexadecimal, a leading `0` for octal.
pub fn decode_int(s: &str) -> Result<i32, NumberFormatError> {
    decode(s, i32::MIN as i64, i32::MAX as i64).map(|v| v as i32)
}

/// `Long.decode`.
pub fn decode_long(s: &str) -> Result<i64, NumberFormatError> {
    decode(s, i64::MIN, i64::MAX)
}

/// The message of the `NumberFormatException` that `Integer.parseInt(s, radix)` and
/// `Long.parseLong(s, radix)` throw for a string they refuse.
pub fn parse_message(s: &str, radix: u32) -> String {
    if radix == 10 {
        format!("For input string: \"{s}\"")
    } else {
        format!("For input string: \"{s}\" under radix {radix}")
    }
}

/// The message of the `NumberFormatException` that `Integer.decode(s)` and `Long.decode(s)` throw for
/// a string they refuse: the digits it names are those after the radix prefix, behind a minus sign.
pub fn decode_message(s: &str) -> String {
    let (negative, mut rest) = match s.as_bytes().first() {
        Some(b'-') => (true, &s[1..]),
        Some(b'+') => (false, &s[1..]),
        Some(_) => (false, s),
        None => return "Zero length string".to_string(),
    };
    let mut radix = 10;
    if rest.starts_with("0x") || rest.starts_with("0X") {
        rest = &rest[2..];
        radix = 16;
    } else if rest.starts_with('#') {
        rest = &rest[1..];
        radix = 16;
    } else if rest.starts_with('0') && rest.len() > 1 {
        rest = &rest[1..];
        radix = 8;
    }
    if rest.starts_with('-') || rest.starts_with('+') {
        return "Sign character in wrong position".to_string();
    }
    parse_message(&format!("{}{rest}", if negative { "-" } else { "" }), radix)
}
