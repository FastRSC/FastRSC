//! `String.format` in the root locale, for the conversions the server uses: `d o x X` of the integer
//! types, `f` of `float` and `double`, `s S b B c C h H` of any argument, `n` and `%`, with flags,
//! width, precision and argument indices. `e`, `g`, `a` and the date conversions are not here.

use std::fmt;

use crate::decimal;
use crate::hash;
use crate::string;

/// An argument, by the Java type it would be boxed as.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Arg<'a> {
    Null,
    Byte(i8),
    Short(i16),
    Int(i32),
    Long(i64),
    Float(f32),
    Double(f64),
    /// A `char`: one UTF-16 unit.
    Char(u16),
    Boolean(bool),
    Str(&'a str),
}

/// The exceptions `Formatter` throws, by name, and the conversions this module leaves out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormatError {
    UnknownFormatConversion,
    DuplicateFormatFlags,
    IllegalFormatFlags,
    IllegalFormatWidth,
    IllegalFormatPrecision,
    IllegalFormatArgumentIndex,
    IllegalFormatConversion,
    IllegalFormatCodePoint,
    FormatFlagsConversionMismatch,
    MissingFormatWidth,
    MissingFormatArgument,
    /// A conversion the JDK has and this module does not.
    Unsupported(char),
}

impl FormatError {
    /// The JDK exception's simple name; `None` for a conversion left out here.
    pub fn exception(self) -> Option<&'static str> {
        Some(match self {
            FormatError::UnknownFormatConversion => "UnknownFormatConversionException",
            FormatError::DuplicateFormatFlags => "DuplicateFormatFlagsException",
            FormatError::IllegalFormatFlags => "IllegalFormatFlagsException",
            FormatError::IllegalFormatWidth => "IllegalFormatWidthException",
            FormatError::IllegalFormatPrecision => "IllegalFormatPrecisionException",
            FormatError::IllegalFormatArgumentIndex => "IllegalFormatArgumentIndexException",
            FormatError::IllegalFormatConversion => "IllegalFormatConversionException",
            FormatError::IllegalFormatCodePoint => "IllegalFormatCodePointException",
            FormatError::FormatFlagsConversionMismatch => "FormatFlagsConversionMismatchException",
            FormatError::MissingFormatWidth => "MissingFormatWidthException",
            FormatError::MissingFormatArgument => "MissingFormatArgumentException",
            FormatError::Unsupported(_) => return None,
        })
    }
}

impl fmt::Display for FormatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FormatError::Unsupported(c) => write!(f, "the conversion '{c}' is not implemented"),
            other => f.write_str(other.exception().unwrap_or("format error")),
        }
    }
}

impl std::error::Error for FormatError {}

const LEFT_JUSTIFY: u32 = 1;
const UPPERCASE: u32 = 1 << 1;
const ALTERNATE: u32 = 1 << 2;
const PLUS: u32 = 1 << 3;
const LEADING_SPACE: u32 = 1 << 4;
const ZERO_PAD: u32 = 1 << 5;
const GROUP: u32 = 1 << 6;
const PARENTHESES: u32 = 1 << 7;
const PREVIOUS: u32 = 1 << 8;

struct Spec {
    /// 0 for the next ordinary argument, -1 for the previous one (`<`), else the 1-based index.
    index: i32,
    flags: u32,
    width: Option<usize>,
    precision: Option<usize>,
    conversion: u8,
}

enum Piece<'a> {
    Text(&'a str),
    Spec(Spec),
}

fn flag(c: u8) -> Option<u32> {
    Some(match c {
        b'-' => LEFT_JUSTIFY,
        b'#' => ALTERNATE,
        b'+' => PLUS,
        b' ' => LEADING_SPACE,
        b'0' => ZERO_PAD,
        b',' => GROUP,
        b'(' => PARENTHESES,
        b'<' => PREVIOUS,
        _ => return None,
    })
}

/// A run of digits from `at`: its value, saturated, and its end.
fn number(b: &[u8], at: usize) -> (Option<i64>, usize) {
    let mut end = at;
    let mut value = 0i64;
    while let Some(c) = b.get(end).filter(|c| c.is_ascii_digit()) {
        value = (value * 10 + (c - b'0') as i64).min(i64::from(i32::MAX) + 1);
        end += 1;
    }
    (if end > at { Some(value) } else { None }, end)
}

/// `%[index$][flags][width][.precision]conversion` from the unit after the `%`.
fn parse_spec(b: &[u8], mut at: usize) -> Result<(Spec, usize), FormatError> {
    let mut spec = Spec { index: 0, flags: 0, width: None, precision: None, conversion: 0 };
    let (n, end) = number(b, at);
    if let Some(n) = n.filter(|_| b.get(end) == Some(&b'$')) {
        if n == 0 || n > i32::MAX as i64 {
            return Err(FormatError::IllegalFormatArgumentIndex);
        }
        spec.index = n as i32;
        at = end + 1;
    }
    while let Some(f) = b.get(at).copied().and_then(flag) {
        if spec.flags & f != 0 {
            return Err(FormatError::DuplicateFormatFlags);
        }
        spec.flags |= f;
        at += 1;
    }
    if spec.flags & PREVIOUS != 0 {
        spec.index = -1;
        spec.flags &= !PREVIOUS;
    }
    let (width, end) = number(b, at);
    if let Some(w) = width {
        if w > i32::MAX as i64 {
            return Err(FormatError::IllegalFormatWidth);
        }
        spec.width = Some(w as usize);
        at = end;
    }
    if b.get(at) == Some(&b'.') {
        let (precision, end) = number(b, at + 1);
        match precision {
            Some(p) if p <= i32::MAX as i64 => spec.precision = Some(p as usize),
            Some(_) => return Err(FormatError::IllegalFormatPrecision),
            None => return Err(FormatError::UnknownFormatConversion),
        }
        at = end;
    }
    let Some(&c) = b.get(at) else { return Err(FormatError::UnknownFormatConversion) };
    if c == b't' || c == b'T' {
        return Err(if b.get(at + 1).is_some() {
            FormatError::Unsupported('t')
        } else {
            FormatError::UnknownFormatConversion
        });
    }
    spec.conversion = c;
    check(&mut spec)?;
    Ok((spec, at + 1))
}

fn bad_flags(spec: &Spec, flags: u32) -> Result<(), FormatError> {
    if spec.flags & flags != 0 { Err(FormatError::FormatFlagsConversionMismatch) } else { Ok(()) }
}

fn check_numeric(spec: &Spec) -> Result<(), FormatError> {
    let has = |f: u32| spec.flags & f != 0;
    if spec.width.is_none() && (has(LEFT_JUSTIFY) || has(ZERO_PAD)) {
        return Err(FormatError::MissingFormatWidth);
    }
    if (has(PLUS) && has(LEADING_SPACE)) || (has(LEFT_JUSTIFY) && has(ZERO_PAD)) {
        return Err(FormatError::IllegalFormatFlags);
    }
    Ok(())
}

/// The checks `FormatSpecifier`'s constructor makes, before any argument is looked at.
fn check(spec: &mut Spec) -> Result<(), FormatError> {
    let c = spec.conversion;
    if c.is_ascii_uppercase() {
        if !matches!(c, b'B' | b'H' | b'S' | b'C' | b'X' | b'E' | b'G' | b'A') {
            return Err(FormatError::UnknownFormatConversion);
        }
        spec.flags |= UPPERCASE;
        spec.conversion = c.to_ascii_lowercase();
    }
    let has = |f: u32| spec.flags & f != 0;
    match spec.conversion {
        b'b' | b'h' | b's' => {
            if spec.conversion != b's' && has(ALTERNATE) {
                return Err(FormatError::FormatFlagsConversionMismatch);
            }
            if spec.width.is_none() && has(LEFT_JUSTIFY) {
                return Err(FormatError::MissingFormatWidth);
            }
            bad_flags(spec, PLUS | LEADING_SPACE | ZERO_PAD | GROUP | PARENTHESES)
        }
        b'c' => {
            if spec.precision.is_some() {
                return Err(FormatError::IllegalFormatPrecision);
            }
            bad_flags(spec, ALTERNATE | PLUS | LEADING_SPACE | ZERO_PAD | GROUP | PARENTHESES)?;
            if spec.width.is_none() && has(LEFT_JUSTIFY) {
                return Err(FormatError::MissingFormatWidth);
            }
            Ok(())
        }
        b'd' | b'o' | b'x' => {
            if spec.precision.is_some() {
                return Err(FormatError::IllegalFormatPrecision);
            }
            check_numeric(spec)?;
            bad_flags(spec, if spec.conversion == b'd' { ALTERNATE } else { GROUP })
        }
        b'e' | b'f' | b'g' | b'a' => {
            check_numeric(spec)?;
            match spec.conversion {
                b'e' => bad_flags(spec, GROUP),
                b'a' => bad_flags(spec, PARENTHESES | GROUP),
                b'g' => bad_flags(spec, ALTERNATE),
                _ => Ok(()),
            }
        }
        b'%' | b'n' => {
            if spec.precision.is_some() {
                return Err(FormatError::IllegalFormatPrecision);
            }
            if spec.conversion == b'%' {
                if spec.flags != LEFT_JUSTIFY && spec.flags != 0 {
                    return Err(FormatError::IllegalFormatFlags);
                }
                if spec.width.is_none() && has(LEFT_JUSTIFY) {
                    return Err(FormatError::MissingFormatWidth);
                }
            } else {
                if spec.width.is_some() {
                    return Err(FormatError::IllegalFormatWidth);
                }
                if spec.flags != 0 {
                    return Err(FormatError::IllegalFormatFlags);
                }
            }
            Ok(())
        }
        _ => Err(FormatError::UnknownFormatConversion),
    }
}

fn parse(format: &str) -> Result<Vec<Piece<'_>>, FormatError> {
    let b = format.as_bytes();
    let mut pieces = Vec::new();
    let mut at = 0;
    while at < b.len() {
        match b[at..].iter().position(|&c| c == b'%') {
            None => {
                pieces.push(Piece::Text(&format[at..]));
                break;
            }
            Some(n) => {
                if n > 0 {
                    pieces.push(Piece::Text(&format[at..at + n]));
                }
                let (spec, end) = parse_spec(b, at + n + 1)?;
                pieces.push(Piece::Spec(spec));
                at = end;
            }
        }
    }
    Ok(pieces)
}

/// `String.format(format, args)` with `Locale.ROOT`'s symbols: `,` groups by three, `.` is the decimal
/// separator, `%n` is a line feed. The whole format is parsed before the first argument is read, as
/// the JDK does, so a malformed specifier fails a format whose earlier arguments are missing.
pub fn format(format: &str, args: &[Arg<'_>]) -> Result<String, FormatError> {
    let pieces = parse(format)?;
    let mut out = String::with_capacity(format.len() + 16);
    let mut last: Option<usize> = None;
    let mut ordinary = 0;
    for piece in pieces {
        let spec = match piece {
            Piece::Text(t) => {
                out.push_str(t);
                continue;
            }
            Piece::Spec(spec) => spec,
        };
        if spec.conversion == b'%' {
            justify(&mut out, "%", &spec);
            continue;
        }
        if spec.conversion == b'n' {
            out.push('\n');
            continue;
        }
        let index = match spec.index {
            -1 => last.ok_or(FormatError::MissingFormatArgument)?,
            0 => {
                ordinary += 1;
                ordinary - 1
            }
            n => n as usize - 1,
        };
        last = Some(index);
        let arg = *args.get(index).ok_or(FormatError::MissingFormatArgument)?;
        print(&mut out, &spec, arg)?;
    }
    Ok(out)
}

/// `appendJustified`: spaces to the width, counted in UTF-16 units.
fn justify(out: &mut String, text: &str, spec: &Spec) {
    let pad = spec.width.map_or(0, |w| w.saturating_sub(string::length(text)));
    if spec.flags & LEFT_JUSTIFY != 0 {
        out.push_str(text);
        out.extend(std::iter::repeat_n(' ', pad));
    } else {
        out.extend(std::iter::repeat_n(' ', pad));
        out.push_str(text);
    }
}

/// `print(String)`: cut to the precision in UTF-16 units, then upper-cased, then justified. A cut
/// through a surrogate pair leaves U+FFFD for the half Java would keep, as a `char` argument that is
/// a surrogate prints as U+FFFD.
fn print_text(out: &mut String, spec: &Spec, text: &str) {
    let mut cut = std::borrow::Cow::Borrowed(text);
    if let Some(p) = spec.precision {
        let mut units = 0;
        for (i, c) in text.char_indices() {
            if units + c.len_utf16() > p {
                cut = std::borrow::Cow::Borrowed(&text[..i]);
                if units < p {
                    cut.to_mut().push(char::REPLACEMENT_CHARACTER);
                }
                break;
            }
            units += c.len_utf16();
        }
    }
    if spec.flags & UPPERCASE != 0 {
        justify(out, &string::to_upper_case(&cut), spec);
    } else {
        justify(out, &cut, spec);
    }
}

fn to_string(arg: Arg<'_>) -> String {
    match arg {
        Arg::Null => "null".to_string(),
        Arg::Byte(v) => v.to_string(),
        Arg::Short(v) => v.to_string(),
        Arg::Int(v) => v.to_string(),
        Arg::Long(v) => v.to_string(),
        Arg::Float(v) => decimal::float_to_string(v),
        Arg::Double(v) => decimal::double_to_string(v),
        Arg::Char(v) => String::from_utf16_lossy(&[v]),
        Arg::Boolean(v) => v.to_string(),
        Arg::Str(v) => v.to_string(),
    }
}

fn hash_code(arg: Arg<'_>) -> i32 {
    match arg {
        Arg::Null => 0,
        Arg::Byte(v) => v as i32,
        Arg::Short(v) => v as i32,
        Arg::Int(v) => v,
        Arg::Long(v) => hash::long_hash(v),
        Arg::Float(v) => hash::float_hash(v),
        Arg::Double(v) => hash::double_hash(v),
        Arg::Char(v) => v as i32,
        Arg::Boolean(v) => hash::boolean_hash(v),
        Arg::Str(v) => hash::string_hash(v),
    }
}

fn print(out: &mut String, spec: &Spec, arg: Arg<'_>) -> Result<(), FormatError> {
    if arg == Arg::Null && matches!(spec.conversion, b'h' | b'c' | b'd' | b'o' | b'x' | b'f') {
        print_text(out, spec, "null");
        return Ok(());
    }
    match spec.conversion {
        b's' => {
            // `#` is for a Formattable, which no argument here is.
            bad_flags(spec, ALTERNATE)?;
            match arg {
                Arg::Str(s) => print_text(out, spec, s),
                _ => print_text(out, spec, &to_string(arg)),
            }
        }
        b'b' => {
            let v = match arg {
                Arg::Null => false,
                Arg::Boolean(v) => v,
                _ => true,
            };
            print_text(out, spec, if v { "true" } else { "false" });
        }
        b'h' => print_text(out, spec, &format!("{:x}", hash_code(arg))),
        b'c' => {
            let cp = match arg {
                Arg::Char(v) => v as i32,
                Arg::Byte(v) => v as i32,
                Arg::Short(v) => v as i32,
                Arg::Int(v) => v,
                _ => return Err(FormatError::IllegalFormatConversion),
            };
            let cp = u32::try_from(cp).ok().filter(|&c| c <= 0x10FFFF).ok_or(FormatError::IllegalFormatCodePoint)?;
            // A surrogate is a code point to Java and prints alone; a str gives U+FFFD.
            let c = char::from_u32(cp).unwrap_or(char::REPLACEMENT_CHARACTER);
            print_text(out, spec, c.encode_utf8(&mut [0; 4]));
        }
        b'd' | b'o' | b'x' => {
            let (value, bits) = match arg {
                Arg::Byte(v) => (v as i64, 8),
                Arg::Short(v) => (v as i64, 16),
                Arg::Int(v) => (v as i64, 32),
                Arg::Long(v) => (v, 64),
                _ => return Err(FormatError::IllegalFormatConversion),
            };
            print_integer(out, spec, value, bits)?;
        }
        b'f' => {
            let value = match arg {
                Arg::Float(v) => v as f64,
                Arg::Double(v) => v,
                _ => return Err(FormatError::IllegalFormatConversion),
            };
            print_fixed(out, spec, value);
        }
        other => {
            return match arg {
                Arg::Null | Arg::Float(_) | Arg::Double(_) => Err(FormatError::Unsupported(other as char)),
                _ => Err(FormatError::IllegalFormatConversion),
            };
        }
    }
    Ok(())
}

fn leading_sign(text: &mut String, spec: &Spec, negative: bool) {
    if negative {
        text.push(if spec.flags & PARENTHESES != 0 { '(' } else { '-' });
    } else if spec.flags & PLUS != 0 {
        text.push('+');
    } else if spec.flags & LEADING_SPACE != 0 {
        text.push(' ');
    }
}

/// `localizedMagnitude`: the digits with a `,` before every third from the point, then zeros in front
/// up to the width, which counts the sign already in `text`.
fn magnitude(text: &mut String, digits: &str, spec: &Spec, negative: bool) {
    let begin = text.len();
    let b = digits.as_bytes();
    let dot = b.iter().position(|&c| c == b'.').unwrap_or(b.len());
    let group = spec.flags & GROUP != 0;
    for (j, &c) in b.iter().enumerate() {
        text.push(c as char);
        if group && j < dot && j != dot - 1 && (dot - j) % 3 == 1 {
            text.push(',');
        }
    }
    if spec.flags & ZERO_PAD != 0 {
        // adjustWidth: a closing parenthesis still to come takes one place.
        let width = spec.width.unwrap_or(0).saturating_sub((negative && spec.flags & PARENTHESES != 0) as usize);
        if width > text.len() {
            text.insert_str(begin, &"0".repeat(width - text.len()));
        }
    }
}

fn print_integer(out: &mut String, spec: &Spec, value: i64, bits: u32) -> Result<(), FormatError> {
    let mut text = String::new();
    if spec.conversion == b'd' {
        let negative = value < 0;
        leading_sign(&mut text, spec, negative);
        magnitude(&mut text, &value.unsigned_abs().to_string(), spec, negative);
        if negative && spec.flags & PARENTHESES != 0 {
            text.push(')');
        }
    } else {
        bad_flags(spec, PARENTHESES | LEADING_SPACE | PLUS)?;
        // A negative value prints as its type's two's complement.
        let unsigned = if bits == 64 { value as u64 } else { value as u64 & ((1u64 << bits) - 1) };
        let hex = spec.conversion == b'x';
        let upper = spec.flags & UPPERCASE != 0;
        let s = match (hex, upper) {
            (true, false) => format!("{unsigned:x}"),
            (true, true) => format!("{unsigned:X}"),
            (false, _) => format!("{unsigned:o}"),
        };
        let mut len = s.len();
        if spec.flags & ALTERNATE != 0 {
            text.push_str(if !hex {
                "0"
            } else if upper {
                "0X"
            } else {
                "0x"
            });
            len += text.len();
        }
        if spec.flags & ZERO_PAD != 0 {
            text.extend(std::iter::repeat_n('0', spec.width.unwrap_or(0).saturating_sub(len)));
        }
        text.push_str(&s);
    }
    justify(out, &text, spec);
    Ok(())
}

/// `%f`: the digits `Double.toString` would show, rounded half up at the precision. `0.125` is
/// `0.13` at two places and `0.15` is `0.2` at one, though the double under it is below that.
fn fixed(value: f64, precision: usize) -> String {
    let (digits, exponent) = if value == 0.0 {
        (vec![0], 0)
    } else {
        let d = decimal::double_decimal(value);
        (d.digits, d.exponent)
    };
    // The digits as an integer part and a fraction.
    let point = digits.len() as i64 + exponent as i64;
    let mut int: Vec<u8> = Vec::new();
    let mut frac: Vec<u8> = Vec::new();
    if point <= 0 {
        frac.resize((-point) as usize, 0);
        frac.extend(&digits);
    } else if point as usize >= digits.len() {
        int.extend(&digits);
        int.resize(point as usize, 0);
    } else {
        int.extend(&digits[..point as usize]);
        frac.extend(&digits[point as usize..]);
    }
    if frac.len() > precision {
        let up = frac[precision] >= 5;
        frac.truncate(precision);
        if up {
            let mut carry = true;
            for d in frac.iter_mut().rev().chain(int.iter_mut().rev()) {
                if *d == 9 {
                    *d = 0;
                } else {
                    *d += 1;
                    carry = false;
                    break;
                }
            }
            if carry {
                int.insert(0, 1);
            }
        }
    }
    frac.resize(precision, 0);
    if int.is_empty() {
        int.push(0);
    }
    let mut s: String = int.iter().map(|d| (b'0' + d) as char).collect();
    if precision > 0 {
        s.push('.');
        s.extend(frac.iter().map(|d| (b'0' + d) as char));
    }
    s
}

fn print_fixed(out: &mut String, spec: &Spec, value: f64) {
    let mut text = String::new();
    if value.is_nan() {
        text.push_str(if spec.flags & UPPERCASE != 0 { "NAN" } else { "NaN" });
    } else {
        // Double.compare(value, 0.0) == -1: a negative zero has a sign.
        let negative = value.is_sign_negative();
        leading_sign(&mut text, spec, negative);
        if value.is_infinite() {
            text.push_str(if spec.flags & UPPERCASE != 0 { "INFINITY" } else { "Infinity" });
        } else {
            let precision = spec.precision.unwrap_or(6);
            let mut digits = fixed(value.abs(), precision);
            if spec.flags & ALTERNATE != 0 && precision == 0 {
                digits.push('.');
            }
            magnitude(&mut text, &digits, spec, negative);
        }
        if negative && spec.flags & PARENTHESES != 0 {
            text.push(')');
        }
    }
    justify(out, &text, spec);
}
