//! `StringUtil` (util/rsc/StringUtil.java): text helpers, the facade's own.

use crate::cx::Cx;
use crate::fault::{Fault, Result, Throwable};
use fastrsc_java::character;

fn digits(s: &str) -> bool {
    s.bytes().all(|b| b.is_ascii_digit())
}

/// `[01]?\\d\\d?|2[0-4]\\d|25[0-5]`.
fn octet(s: &str) -> bool {
    let b = s.as_bytes();
    match b.len() {
        1 | 2 => digits(s),
        3 => digits(s) && (b[0] <= b'1' || (b[0] == b'2' && (b[1] <= b'4' || (b[1] == b'5' && b[2] <= b'5')))),
        _ => false,
    }
}

/// `[0-9a-fA-F]{1,4}`.
fn group(s: &str) -> bool {
    (1..=4).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_hexdigit())
}

/// `(?:H(?::H)*)?`.
fn groups(s: &str) -> bool {
    s.is_empty() || s.split(':').all(group)
}

/// `isIPv4Address` (StringUtil.java:19-21): four octets, each at most 255.
pub fn is_i_pv4_address(_cx: &Cx, input: Option<&str>) -> Result<bool> {
    let input = input.ok_or_else(Fault::null)?;
    Ok(input.split('.').count() == 4 && input.split('.').all(octet))
}

/// `isIPv6Address` (StringUtil.java:23-25): eight groups, or groups about one `::`.
pub fn is_i_pv6_address(_cx: &Cx, input: Option<&str>) -> Result<bool> {
    let input = input.ok_or_else(Fault::null)?;
    if input.split(':').count() == 8 && input.split(':').all(group) {
        return Ok(true);
    }
    Ok(input.split_once("::").is_some_and(|(left, right)| groups(left) && groups(right)))
}

/// `Character.toTitleCase(char)`.
fn title(c: char) -> char {
    char::from_u32(character::to_title_case(u32::from(c))).unwrap_or(c)
}

/// `convertToTitleCase` (StringUtil.java:27-44), a `char` at a time: one outside the basic plane is two surrogates
/// to Java, neither of which changes.
pub fn convert_to_title_case(_cx: &Cx, text: Option<&str>) -> Result<Option<String>> {
    let Some(text) = text else { return Ok(None) };
    let mut converted = String::with_capacity(text.len());
    let mut convert_next = true;
    for c in text.chars() {
        let basic = (c as u32) < 0x10000;
        if character::is_space_char(u32::from(c)) {
            convert_next = true;
            converted.push(c);
        } else if convert_next {
            convert_next = false;
            converted.push(if basic { title(c) } else { c });
        } else {
            let lower = char::from_u32(character::to_lower_case(u32::from(c))).unwrap_or(c);
            converted.push(if basic { lower } else { c });
        }
    }
    Ok(Some(converted))
}

/// `convertLongToShortDuration` (StringUtil.java:46-66).
pub fn convert_long_to_short_duration(_cx: &Cx, time: i64, use_seconds: bool) -> Result<String> {
    if time < 0 {
        return Err(Fault::with(Throwable::IllegalArgumentException, "Duration must be greater than zero!"));
    }
    let (days, rest) = (time / 86_400_000, time % 86_400_000);
    let (hours, rest) = (rest / 3_600_000, rest % 3_600_000);
    let (minutes, rest) = (rest / 60_000, rest % 60_000);
    let mut s = format!("{days}d {hours}h {minutes}m ");
    if use_seconds {
        s.push_str(&format!("{}s ", rest / 1000));
    }
    Ok(s)
}
