//! `java.lang.String`'s methods over `str`, in the root locale.

use crate::character::{self, Word};
use crate::{regex, tables};

/// `String.length`: UTF-16 units.
pub fn length(s: &str) -> usize {
    s.encode_utf16().count()
}

/// `String.compareTo`: the difference of the first UTF-16 units that differ, else of the lengths. A
/// code point outside the BMP sorts by its surrogates, under U+E000 to U+FFFF.
pub fn compare_to(a: &str, b: &str) -> i32 {
    // The bytes both share, back to a character boundary, are the same UTF-16 units: the comparison starts after them.
    let mut same = a.bytes().zip(b.bytes()).take_while(|(c, d)| c == d).count();
    while !a.is_char_boundary(same) {
        same -= 1;
    }
    let (mut x, mut y) = (a[same..].encode_utf16(), b[same..].encode_utf16());
    loop {
        match (x.next(), y.next()) {
            (Some(c), Some(d)) if c == d => {}
            (Some(c), Some(d)) => return c as i32 - d as i32,
            (None, None) => return 0,
            (Some(_), None) => return x.count() as i32 + 1,
            (None, Some(_)) => return -(y.count() as i32 + 1),
        }
    }
}

/// `String.compareTo` over the units themselves.
pub fn compare_utf16(a: &[u16], b: &[u16]) -> i32 {
    match a.iter().zip(b).find(|(c, d)| c != d) {
        Some((&c, &d)) => c as i32 - d as i32,
        None => a.len() as i32 - b.len() as i32,
    }
}

/// `String.trim`: without the leading and trailing units at or under U+0020.
pub fn trim(s: &str) -> &str {
    s.trim_matches(|c| c <= ' ')
}

/// `String.strip`: without the leading and trailing `Character.isWhitespace` code points.
pub fn strip(s: &str) -> &str {
    s.trim_matches(|c| character::is_whitespace(c as u32))
}

/// `String.isBlank`.
pub fn is_blank(s: &str) -> bool {
    s.chars().all(|c| character::is_whitespace(c as u32))
}

fn push(out: &mut String, cp: u32) {
    out.push(char::from_u32(cp).expect("a case mapping to a surrogate"));
}

/// `String.toUpperCase(Locale.ROOT)`: the one-to-many mappings included (U+00DF to `SS`).
pub fn to_upper_case(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match character::special(tables::UPPER_FULL, c as u32) {
            Some(full) => out.push_str(full),
            None => push(&mut out, character::to_upper_case(c as u32)),
        }
    }
    out
}

/// `String.toLowerCase(Locale.ROOT)`: U+0130 becomes `i` and a combining dot, and a capital sigma the
/// final form where the JDK finds it final.
pub fn to_lower_case(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    // The code points the word iterator does not skip, once a sigma asks, and how many of them came
    // before the current one.
    let mut read: Option<Vec<u32>> = None;
    let mut at = 0;
    for c in s.chars() {
        let ignored = character::is_word_ignored(c as u32);
        if c == '\u{03A3}' {
            let read = read.get_or_insert_with(|| {
                s.chars().map(|c| c as u32).filter(|&c| !character::is_word_ignored(c)).collect()
            });
            out.push(if is_final_cased(read, at) { '\u{03C2}' } else { '\u{03C3}' });
        } else if let Some(full) = character::special(tables::LOWER_FULL, c as u32) {
            out.push_str(full);
        } else {
            push(&mut out, character::to_lower_case(c as u32));
        }
        at += !ignored as usize;
    }
    out
}

/// `ConditionalSpecialCasing.isFinalCased`: a cased letter before the sigma in its word and none
/// after it in its word. The JDK takes the word from its word `BreakIterator`; `word_runs_through`
/// stands for that, over the code points the iterator does not skip.
fn is_final_cased(cps: &[u32], index: usize) -> bool {
    let mut i = index;
    while i > 0 && word_runs_through(cps, i) {
        if character::is_cased(cps[i - 1]) {
            let mut j = index + 1;
            while j < cps.len() && word_runs_through(cps, j) {
                if character::is_cased(cps[j]) {
                    return false;
                }
                j += 1;
            }
            return true;
        }
        i -= 1;
    }
    false
}

/// The class of the code point at `i`, a combining mark or a format character taking that of the one
/// it follows.
fn base_class(cps: &[u32], mut i: usize) -> Option<(usize, Word)> {
    loop {
        match character::word(cps[i]) {
            Word::Extend if i > 0 => i -= 1,
            Word::Extend => return None,
            class => return Some((i, class)),
        }
    }
}

fn class_at(cps: &[u32], i: usize) -> Word {
    cps.get(i).map_or(Word::Other, |&c| character::word(c))
}

/// Whether the word break iterator has no boundary before the code point at `i`, as far as letters,
/// digits, marks and one separator between two letters or two digits decide it: a mark stays with
/// what it follows, and a separator carrying a mark separates. The iterator's rules for other
/// scripts' words and for numbers with prefixes and suffixes are not modelled: no cased letter stands
/// in those.
fn word_runs_through(cps: &[u32], i: usize) -> bool {
    let class = character::word(cps[i]);
    if class == Word::Extend {
        return true;
    }
    let Some((at, before)) = base_class(cps, i - 1) else { return false };
    let alphanumeric = |w: Word| w == Word::Letter || w == Word::Digit;
    if alphanumeric(before) && alphanumeric(class) {
        return true;
    }
    let (c, p) = (cps[i], cps[at]);
    if before == Word::Letter && character::is_mid_letter(c) {
        return class_at(cps, i + 1) == Word::Letter;
    }
    if before == Word::Digit && character::is_mid_digit(c) {
        return class_at(cps, i + 1) == Word::Digit;
    }
    if at == i - 1 && at > 0 {
        let earlier = base_class(cps, at - 1).map(|(_, w)| w);
        return (class == Word::Letter && character::is_mid_letter(p) && earlier == Some(Word::Letter))
            || (class == Word::Digit && character::is_mid_digit(p) && earlier == Some(Word::Digit));
    }
    false
}

fn is_surrogate(u: u16) -> bool {
    (0xD800..=0xDFFF).contains(&u)
}

/// `StringUTF16.codePointIncluding`: the code point a surrogate at `index` is half of, negative when
/// it takes the unit after it.
fn code_point_including(s: &[u16], index: usize) -> i32 {
    let u = s[index];
    if !is_surrogate(u) {
        return u as i32;
    }
    let pair = |high: u16, low: u16| 0x10000 + (((high as i32) - 0xD800) << 10) + (low as i32 - 0xDC00);
    if u >= 0xDC00 {
        if index > 0 && (0xD800..0xDC00).contains(&s[index - 1]) {
            return pair(s[index - 1], u);
        }
    } else if index + 1 < s.len() && (0xDC00..=0xDFFF).contains(&s[index + 1]) {
        return -pair(u, s[index + 1]);
    }
    u as i32
}

fn compare_code_point_ci(a: i32, b: i32) -> i32 {
    let (a, b) = (character::to_upper_case(a as u32), character::to_upper_case(b as u32));
    if a != b {
        let (a, b) = (character::to_lower_case(a), character::to_lower_case(b));
        if a != b {
            return a as i32 - b as i32;
        }
    }
    0
}

/// `String.compareToIgnoreCase` over the units: each pair compared after `Character.toUpperCase` and
/// then `Character.toLowerCase`, with no one-to-many mapping.
pub fn compare_utf16_ignore_case(a: &[u16], b: &[u16]) -> i32 {
    let (mut k1, mut k2) = (0, 0);
    while k1 < a.len() && k2 < b.len() {
        let (u1, u2) = (a[k1] as i32, b[k2] as i32);
        if u1 != u2 && compare_code_point_ci(u1, u2) != 0 {
            let mut cp1 = code_point_including(a, k1);
            if cp1 < 0 {
                k1 += 1;
                cp1 = -cp1;
            }
            let mut cp2 = code_point_including(b, k2);
            if cp2 < 0 {
                k2 += 1;
                cp2 = -cp2;
            }
            let diff = compare_code_point_ci(cp1, cp2);
            if diff != 0 {
                return diff;
            }
        }
        k1 += 1;
        k2 += 1;
    }
    a.len() as i32 - b.len() as i32
}

/// `String.compareToIgnoreCase`.
pub fn compare_to_ignore_case(a: &str, b: &str) -> i32 {
    if a.is_ascii() && b.is_ascii() {
        for (c, d) in a.bytes().zip(b.bytes()) {
            let (c, d) = (c.to_ascii_lowercase(), d.to_ascii_lowercase());
            if c != d {
                return i32::from(c) - i32::from(d);
            }
        }
        return a.len() as i32 - b.len() as i32;
    }
    let (a, b): (Vec<u16>, Vec<u16>) = (a.encode_utf16().collect(), b.encode_utf16().collect());
    compare_utf16_ignore_case(&a, &b)
}

/// `String.equalsIgnoreCase`: equal lengths in UTF-16 units and no pair that differs after
/// `Character.toUpperCase` and then `Character.toLowerCase`. `ß` does not equal `SS`.
pub fn equals_ignore_case(a: &str, b: &str) -> bool {
    if a.is_ascii() && b.is_ascii() {
        return a.len() == b.len() && a.eq_ignore_ascii_case(b);
    }
    let (a, b): (Vec<u16>, Vec<u16>) = (a.encode_utf16().collect(), b.encode_utf16().collect());
    a.len() == b.len() && compare_utf16_ignore_case(&a, &b) == 0
}

/// `String.split(regex)` where the regex is one character that is no metacharacter (a comma, a
/// colon, `#`, a tab): the pieces between the delimiters, the trailing empty ones dropped, and the
/// whole string where it holds no delimiter. `str::split` is `String.split(regex, -1)`, which keeps them.
/// [`regex::split`] is the method whole.
pub fn split(s: &str, delimiter: char) -> Vec<&str> {
    regex::split_char(s, delimiter, 0)
}

/// `String.replace(target, replacement)`, which is `str::replace` for a target that is not empty. For
/// an empty one the JDK puts the replacement around every UTF-16 unit, between the two of a code point
/// outside the BMP too, which `str` cannot hold.
pub fn replace(s: &str, target: &str, replacement: &str) -> Result<String, regex::Error> {
    if !target.is_empty() || replacement.is_empty() || s.chars().all(|c| c.len_utf16() == 1) {
        return Ok(s.replace(target, replacement));
    }
    Err(regex::Error::LoneSurrogate)
}

/// `BufferedReader.readLine` until it answers null, and `Files.readAllLines`: a line ends at a line
/// feed, a carriage return or the two in that order, and text after the last of them is a line when
/// it is not empty.
pub fn lines(s: &str) -> Vec<&str> {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut from = 0;
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'\n' || b[i] == b'\r' {
            out.push(&s[from..i]);
            if b[i] == b'\r' && b.get(i + 1) == Some(&b'\n') {
                i += 1;
            }
            from = i + 1;
        }
        i += 1;
    }
    if from < b.len() {
        out.push(&s[from..]);
    }
    out
}

/// U+FFFD, which stands for a malformed sequence.
const REPL: u16 = 0xFFFD;

fn is_not_continuation(b: i32) -> bool {
    (b & 0xc0) != 0x80
}

fn is_malformed3(b1: i32, b2: i32, b3: i32) -> bool {
    (b1 == -32 && (b2 & 0xe0) == 0x80) || (b2 & 0xc0) != 0x80 || (b3 & 0xc0) != 0x80
}

fn is_malformed3_2(b1: i32, b2: i32) -> bool {
    (b1 == -32 && (b2 & 0xe0) == 0x80) || (b2 & 0xc0) != 0x80
}

fn is_malformed4(b2: i32, b3: i32, b4: i32) -> bool {
    (b2 & 0xc0) != 0x80 || (b3 & 0xc0) != 0x80 || (b4 & 0xc0) != 0x80
}

fn is_malformed4_2(b1: i32, b2: i32) -> bool {
    (b1 == 0xf0 && !(0x90..=0xbf).contains(&b2)) || (b1 == 0xf4 && (b2 & 0xf0) != 0x80) || (b2 & 0xc0) != 0x80
}

fn malformed3(src: &[u8], sp: usize) -> usize {
    let b1 = i32::from(src[sp] as i8);
    let b2 = i32::from(src[sp + 1] as i8);
    if (b1 == -32 && (b2 & 0xe0) == 0x80) || is_not_continuation(b2) { 1 } else { 2 }
}

fn malformed4(src: &[u8], sp: usize) -> usize {
    let b1 = i32::from(src[sp]);
    let b2 = i32::from(src[sp + 1]);
    if b1 > 0xf4
        || (b1 == 0xf0 && !(0x90..=0xbf).contains(&b2))
        || (b1 == 0xf4 && (b2 & 0xf0) != 0x80)
        || is_not_continuation(b2)
    {
        return 1;
    }
    if is_not_continuation(i32::from(src[sp + 2])) {
        return 2;
    }
    3
}

/// `new String(bytes, UTF_8)`, as `String.decodeUTF8_UTF16` reads it: U+FFFD for each malformed sequence, and one
/// for a surrogate's three bytes.
pub fn decode_utf8(src: &[u8]) -> String {
    let sl = src.len();
    let at = |i: usize| i32::from(src[i] as i8);
    let mut dst: Vec<u16> = Vec::with_capacity(sl);
    let mut sp = 0;
    while sp < sl {
        let mut b1 = at(sp);
        sp += 1;
        if b1 >= 0 {
            dst.push(b1 as u16);
        } else if (b1 >> 5) == -2 && (b1 & 0x1e) != 0 {
            if sp < sl {
                let b2 = at(sp);
                sp += 1;
                if is_not_continuation(b2) {
                    dst.push(REPL);
                    sp -= 1;
                } else {
                    dst.push((((b1 << 6) ^ b2) ^ ((-64 << 6) ^ -128)) as u16);
                }
                continue;
            }
            dst.push(REPL);
            break;
        } else if (b1 >> 4) == -2 {
            if sp + 1 < sl {
                let b2 = at(sp);
                let b3 = at(sp + 1);
                sp += 2;
                if is_malformed3(b1, b2, b3) {
                    dst.push(REPL);
                    sp -= 3;
                    sp += malformed3(src, sp);
                } else {
                    let c = ((b1 << 12) ^ (b2 << 6) ^ (b3 ^ ((-32 << 12) ^ (-128 << 6) ^ -128))) as u16;
                    if (0xD800..=0xDFFF).contains(&c) {
                        dst.push(REPL);
                    } else {
                        dst.push(c);
                    }
                }
                continue;
            }
            if sp < sl && is_malformed3_2(b1, at(sp)) {
                dst.push(REPL);
                continue;
            }
            dst.push(REPL);
            break;
        } else if (b1 >> 3) == -2 {
            if sp + 2 < sl {
                let b2 = at(sp);
                let b3 = at(sp + 1);
                let b4 = at(sp + 2);
                sp += 3;
                let uc = (b1 << 18) ^ (b2 << 12) ^ (b3 << 6) ^ (b4 ^ ((-16 << 18) ^ (-128 << 12) ^ (-128 << 6) ^ -128));
                if is_malformed4(b2, b3, b4) || !(0x10000..=0x10FFFF).contains(&uc) {
                    dst.push(REPL);
                    sp -= 4;
                    sp += malformed4(src, sp);
                } else {
                    dst.push(((uc >> 10) + (0xD800 - (0x10000 >> 10))) as u16);
                    dst.push(((uc & 0x3ff) + 0xDC00) as u16);
                }
                continue;
            }
            b1 &= 0xff;
            if b1 > 0xf4 || sp < sl && is_malformed4_2(b1, at(sp) & 0xff) {
                dst.push(REPL);
                continue;
            }
            sp += 1;
            dst.push(REPL);
            if sp < sl && is_not_continuation(at(sp)) {
                continue;
            }
            break;
        } else {
            dst.push(REPL);
        }
    }
    String::from_utf16(&dst).expect("the decoder writes no lone surrogate")
}
