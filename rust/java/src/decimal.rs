//! `Double.toString`, `Float.toString`, `Double.parseDouble` and `Float.parseFloat`.

use crate::number::NumberFormatError;

/// A positive finite value as the JDK renders it: `digits` × 10^`exponent`, `digits` without trailing
/// zeros unless it is the second of two.
pub(crate) struct Decimal {
    pub digits: Vec<u8>,
    pub exponent: i32,
}

/// Splits Rust's `{:e}` output, digits with one point and an exponent.
fn split(text: &str) -> Decimal {
    let (mantissa, exponent) = text.split_once('e').expect("an exponent");
    let digits: Vec<u8> = mantissa.bytes().filter(|b| b.is_ascii_digit()).map(|b| b - b'0').collect();
    let exponent: i32 = exponent.parse().expect("a decimal exponent");
    Decimal { exponent: exponent - (digits.len() as i32 - 1), digits }
}

/// The decimal `Double.toString` and `Float.toString` render (`DoubleToDecimal`): the shortest that
/// rounds to the value, and of those the closest to it, the one with an even last digit when two are
/// as close; but where one digit would do, the closest of the two-digit decimals that round to the
/// value, which need not end in zero (`4.9E-324`).
///
/// `exp` is the value in Rust's `{:e}` (the shortest, a tie rounded up) or, with a precision, in
/// `{:.*e}` (exact digits); `rounds_back` is whether a decimal parses to the value.
fn java_decimal(exp: impl Fn(Option<usize>) -> String, rounds_back: impl Fn(&str) -> bool) -> Decimal {
    let short = split(&exp(None));
    let n = short.digits.len();
    if n > 1 {
        // A tie: the value is exactly the n digits below it and a 5.
        let probe = split(&exp(Some(n + 3)));
        if probe.digits[n] == 5 && probe.digits[n + 1..].iter().all(|&d| d == 0) {
            let exact = split(&exp(Some(n + 800)));
            if exact.digits[n + 1..].iter().all(|&d| d == 0) {
                let mut even = Decimal { digits: probe.digits[..n].to_vec(), exponent: probe.exponent + 4 };
                if even.digits[n - 1] % 2 == 1 {
                    let mut i = n;
                    loop {
                        if i == 0 {
                            even.digits.insert(0, 1);
                            even.digits.pop();
                            even.exponent += 1;
                            break;
                        }
                        i -= 1;
                        if even.digits[i] == 9 {
                            even.digits[i] = 0;
                        } else {
                            even.digits[i] += 1;
                            break;
                        }
                    }
                }
                let text: String = even.digits.iter().map(|d| (b'0' + d) as char).collect();
                if rounds_back(&format!("{text}e{}", even.exponent)) {
                    return even;
                }
            }
        }
        return short;
    }
    // Both as two digits m and the power of ten of the first: m × 10^(e - 1).
    let one = (short.digits[0] as i32 * 10, short.exponent);
    let close = split(&exp(Some(1)));
    let mut near = (close.digits[0] as i32 * 10 + close.digits[1] as i32, close.exponent + 1);
    if !rounds_back(&format!("{}e{}", near.0, near.1 - 1)) {
        // The closest lies outside the value's rounding interval, on the far side from the one-digit
        // decimal: the next toward that one is the closest inside.
        if (near.1, near.0) < (one.1, one.0) {
            near.0 += 1;
            if near.0 == 100 {
                near = (10, near.1 + 1);
            }
        } else {
            near.0 -= 1;
            if near.0 == 9 {
                near = (99, near.1 - 1);
            }
        }
    }
    Decimal { digits: vec![(near.0 / 10) as u8, (near.0 % 10) as u8], exponent: near.1 - 1 }
}

fn exp_form<T: std::fmt::LowerExp>(v: T, precision: Option<usize>) -> String {
    match precision {
        Some(p) => format!("{v:.p$e}"),
        None => format!("{v:e}"),
    }
}

pub(crate) fn double_decimal(v: f64) -> Decimal {
    java_decimal(|p| exp_form(v, p), |s| s.parse::<f64>() == Ok(v))
}

fn float_decimal(v: f32) -> Decimal {
    java_decimal(|p| exp_form(v, p), |s| s.parse::<f32>() == Ok(v))
}

/// The JDK's layout: plain from 10^-3 up to 10^7, else `d.dddE±n`, always with a digit after the point.
fn render(negative: bool, d: Decimal) -> String {
    let mut digits = d.digits;
    let mut exponent = d.exponent;
    while digits.len() > 1 && digits[digits.len() - 1] == 0 {
        digits.pop();
        exponent += 1;
    }
    let n = digits.len() as i32;
    // The power of ten of the first digit.
    let e = exponent + n - 1;
    let mut out = String::new();
    if negative {
        out.push('-');
    }
    let digit = |i: i32| (b'0' + digits.get(i as usize).copied().unwrap_or(0)) as char;
    if (-3..7).contains(&e) {
        if e < 0 {
            out.push_str("0.");
            out.extend(std::iter::repeat_n('0', (-e - 1) as usize));
            out.extend((0..n).map(digit));
        } else {
            out.extend((0..=e).map(digit));
            out.push('.');
            out.extend((e + 1..n.max(e + 2)).map(digit));
        }
    } else {
        out.push(digit(0));
        out.push('.');
        out.extend((1..n.max(2)).map(digit));
        out.push('E');
        out.push_str(&e.to_string());
    }
    out
}

/// `Double.toString` and `String.valueOf(double)`.
pub fn double_to_string(v: f64) -> String {
    if v.is_nan() {
        "NaN".to_string()
    } else if v.is_infinite() {
        if v > 0.0 { "Infinity" } else { "-Infinity" }.to_string()
    } else if v == 0.0 {
        if v.is_sign_negative() { "-0.0" } else { "0.0" }.to_string()
    } else {
        render(v < 0.0, double_decimal(v.abs()))
    }
}

/// `Float.toString` and `String.valueOf(float)`.
pub fn float_to_string(v: f32) -> String {
    if v.is_nan() {
        "NaN".to_string()
    } else if v.is_infinite() {
        if v > 0.0 { "Infinity" } else { "-Infinity" }.to_string()
    } else if v == 0.0 {
        if v.is_sign_negative() { "-0.0" } else { "0.0" }.to_string()
    } else {
        render(v < 0.0, float_decimal(v.abs()))
    }
}

/// What `FloatingDecimal.readJavaFormatString` accepts, reduced to what Rust's parser reads.
enum Literal<'a> {
    Nan,
    Infinity {
        negative: bool,
    },
    Decimal(&'a str),
    /// A hexadecimal significand and its binary exponent: value = significand × 2^exponent, `sticky` set
    /// when digits beyond the significand's 64 bits were not zero.
    Hex {
        negative: bool,
        significand: u64,
        exponent: i64,
        sticky: bool,
    },
}

fn literal(s: &str) -> Result<Literal<'_>, NumberFormatError> {
    let s = crate::string::trim(s);
    let (negative, body) = match s.as_bytes().first() {
        Some(b'-') => (true, &s[1..]),
        Some(b'+') => (false, &s[1..]),
        Some(_) => (false, s),
        None => return Err(NumberFormatError),
    };
    if body == "NaN" {
        return Ok(Literal::Nan);
    }
    if body == "Infinity" {
        return Ok(Literal::Infinity { negative });
    }
    let b = body.as_bytes();
    if b.len() > 1 && b[0] == b'0' && (b[1] == b'x' || b[1] == b'X') {
        return hex_literal(negative, &b[2..]);
    }
    let digits = |from: usize| b[from..].iter().take_while(|c| c.is_ascii_digit()).count();
    let mut at = digits(0);
    let mut mantissa = at;
    if b.get(at) == Some(&b'.') {
        let fraction = digits(at + 1);
        mantissa += fraction;
        at += 1 + fraction;
    }
    if mantissa == 0 {
        return Err(NumberFormatError);
    }
    if matches!(b.get(at), Some(b'e' | b'E')) {
        let mut exp = at + 1;
        if matches!(b.get(exp), Some(b'+' | b'-')) {
            exp += 1;
        }
        let n = digits(exp);
        if n == 0 {
            return Err(NumberFormatError);
        }
        at = exp + n;
    }
    let end = at;
    if matches!(b.get(at), Some(b'f' | b'F' | b'd' | b'D')) {
        at += 1;
    }
    if at != b.len() {
        return Err(NumberFormatError);
    }
    Ok(Literal::Decimal(&s[..s.len() - (b.len() - end)]))
}

fn hex_literal(negative: bool, b: &[u8]) -> Result<Literal<'static>, NumberFormatError> {
    let (mut significand, mut sticky, mut any) = (0u64, false, false);
    // The binary exponent the digits read so far leave: four down for each fraction digit kept, four
    // up for each integer digit dropped.
    let mut scale = 0i64;
    let mut at = 0;
    let mut fraction = false;
    loop {
        match b.get(at) {
            Some(b'.') if !fraction => fraction = true,
            Some(c) if c.is_ascii_hexdigit() => {
                any = true;
                let d = (*c as char).to_digit(16).expect("a hex digit") as u64;
                if significand >> 60 == 0 {
                    significand = significand << 4 | d;
                    if fraction {
                        scale -= 4;
                    }
                } else {
                    sticky |= d != 0;
                    if !fraction {
                        scale += 4;
                    }
                }
            }
            _ => break,
        }
        at += 1;
    }
    if !any || !matches!(b.get(at), Some(b'p' | b'P')) {
        return Err(NumberFormatError);
    }
    at += 1;
    let exp_negative = match b.get(at) {
        Some(b'-') => {
            at += 1;
            true
        }
        Some(b'+') => {
            at += 1;
            false
        }
        _ => false,
    };
    let digits = b[at..].iter().take_while(|c| c.is_ascii_digit()).count();
    if digits == 0 {
        return Err(NumberFormatError);
    }
    let mut exponent = 0i64;
    for c in &b[at..at + digits] {
        exponent = (exponent * 10 + (c - b'0') as i64).min(1 << 40);
    }
    at += digits;
    if matches!(b.get(at), Some(b'f' | b'F' | b'd' | b'D')) {
        at += 1;
    }
    if at != b.len() {
        return Err(NumberFormatError);
    }
    let exponent = if exp_negative { -exponent } else { exponent } + scale;
    Ok(Literal::Hex { negative, significand, exponent, sticky })
}

/// significand × 2^exponent rounded to nearest, ties to even, in a format of `precision` significand
/// bits and least exponent `min_exponent` (of the unit in the last place of a subnormal): the value
/// as a multiple `m` of 2^`e`, or `None` on overflow.
fn round_binary(
    significand: u64,
    exponent: i64,
    sticky: bool,
    precision: u32,
    min_exponent: i64,
    max_exponent: i64,
) -> Option<(u64, i64)> {
    if significand == 0 {
        return Some((0, min_exponent));
    }
    let bits = 64 - significand.leading_zeros();
    // Drop bits down to the precision, or further where the result is subnormal.
    let mut drop = (bits as i64 - precision as i64).max(min_exponent - exponent).max(0);
    if drop > 64 {
        return Some((0, min_exponent));
    }
    let mut m;
    let (half, rest);
    if drop == 0 {
        m = significand;
        half = false;
        rest = sticky;
    } else {
        m = if drop == 64 { 0 } else { significand >> drop };
        half = significand >> (drop - 1) & 1 == 1;
        rest = sticky || significand & ((1u64 << (drop - 1)) - 1) != 0;
    }
    if half && (rest || m & 1 == 1) {
        m += 1;
        if m >> precision != 0 {
            m >>= 1;
            drop += 1;
        }
    }
    let e = exponent + drop;
    // The exponent of the top bit of a full significand.
    if m != 0 && e + (64 - m.leading_zeros()) as i64 - 1 > max_exponent {
        return None;
    }
    Some((m, e))
}

/// `m` × 2^`e` for a product that is a double.
fn scaled(m: u64, mut e: i64) -> f64 {
    let power = |k: i64| f64::from_bits(((1023 + k) as u64) << 52);
    let mut v = m as f64;
    while e != 0 {
        let step = e.clamp(-1000, 1000);
        v *= power(step);
        e -= step;
    }
    v
}

/// `Double.parseDouble`: surrounding whitespace, a sign, `NaN`, `Infinity`, a decimal or hexadecimal
/// literal and an `f` or `d` suffix; correctly rounded.
pub fn parse_double(s: &str) -> Result<f64, NumberFormatError> {
    Ok(match literal(s)? {
        Literal::Nan => f64::NAN,
        Literal::Infinity { negative } => {
            if negative {
                f64::NEG_INFINITY
            } else {
                f64::INFINITY
            }
        }
        Literal::Decimal(text) => text.parse().map_err(|_| NumberFormatError)?,
        Literal::Hex { negative, significand, exponent, sticky } => {
            let v = match round_binary(significand, exponent, sticky, 53, -1074, 1023) {
                Some((m, e)) => scaled(m, e),
                None => f64::INFINITY,
            };
            if negative { -v } else { v }
        }
    })
}

/// `Float.parseFloat`: rounded once, from the text to a float.
pub fn parse_float(s: &str) -> Result<f32, NumberFormatError> {
    Ok(match literal(s)? {
        Literal::Nan => f32::NAN,
        Literal::Infinity { negative } => {
            if negative {
                f32::NEG_INFINITY
            } else {
                f32::INFINITY
            }
        }
        Literal::Decimal(text) => text.parse().map_err(|_| NumberFormatError)?,
        Literal::Hex { negative, significand, exponent, sticky } => {
            let v = match round_binary(significand, exponent, sticky, 24, -149, 127) {
                Some((m, e)) => scaled(m, e) as f32,
                None => f32::INFINITY,
            };
            if negative { -v } else { v }
        }
    })
}

/// The message of the `NumberFormatException` that `Double.parseDouble(s)` and `Float.parseFloat(s)`
/// throw for a string they refuse.
pub fn parse_message(s: &str) -> String {
    if crate::string::trim(s).is_empty() { "empty String".to_string() } else { format!("For input string: \"{s}\"") }
}
