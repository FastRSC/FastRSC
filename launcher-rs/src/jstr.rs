//! Java's `String` methods the launcher's behaviour rests on, so a name compares and trims as it did.

use std::cmp::Ordering;

/// `String.trim`: every char up to U+0020 off both ends.
pub fn trim(s: &str) -> &str {
    s.trim_matches(|c: char| c <= ' ')
}

/// `Character.isWhitespace`.
pub fn is_whitespace(c: char) -> bool {
    match c {
        '\t' | '\n' | '\u{0B}' | '\u{0C}' | '\r' | '\u{1C}' | '\u{1D}' | '\u{1E}' | '\u{1F}' => true,
        '\u{00A0}' | '\u{2007}' | '\u{202F}' => false,
        _ => c.is_whitespace() && c != '\u{85}',
    }
}

/// `String.strip`: `Character.isWhitespace` off both ends.
pub fn strip(s: &str) -> &str {
    s.trim_matches(is_whitespace)
}

/// `String.isBlank`.
pub fn is_blank(s: &str) -> bool {
    strip(s).is_empty()
}

fn upper(c: char) -> char {
    let mut u = c.to_uppercase();
    match (u.next(), u.next()) {
        (Some(x), None) => x,
        _ => c,
    }
}

fn lower(c: char) -> char {
    let mut u = c.to_lowercase();
    match (u.next(), u.next()) {
        (Some(x), None) => x,
        _ => c,
    }
}

/// `String.equalsIgnoreCase`.
pub fn eq_ignore_case(a: &str, b: &str) -> bool {
    let mut x = a.chars();
    let mut y = b.chars();
    loop {
        match (x.next(), y.next()) {
            (None, None) => return true,
            (Some(p), Some(q)) => {
                if p != q && upper(p) != upper(q) && lower(upper(p)) != lower(upper(q)) {
                    return false;
                }
            }
            _ => return false,
        }
    }
}

/// `String.CASE_INSENSITIVE_ORDER`.
pub fn compare_ignore_case(a: &str, b: &str) -> Ordering {
    let mut x = a.encode_utf16();
    let mut y = b.encode_utf16();
    loop {
        match (x.next(), y.next()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(p), Some(q)) => {
                if p != q {
                    let fold = |u: u16| -> u32 {
                        match char::from_u32(u as u32) {
                            Some(c) => lower(upper(c)) as u32,
                            None => u as u32,
                        }
                    };
                    let (fp, fq) = (fold(p), fold(q));
                    if fp != fq {
                        return fp.cmp(&fq);
                    }
                }
            }
        }
    }
}

/// `String.toLowerCase(Locale.ROOT)`.
pub fn lower_root(s: &str) -> String {
    s.to_lowercase()
}

/// The first letter capital as `substring(0, 1).toUpperCase(Locale.ROOT) + substring(1)` makes it.
pub fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        None => String::new(),
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
    }
}

/// Java's string order (`String.compareTo`): by UTF-16 code units.
pub fn compare_java(a: &str, b: &str) -> Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}
