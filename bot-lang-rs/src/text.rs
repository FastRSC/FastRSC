//! Text as JavaScript makes it, where the lab's runtime relies on it: numbers as `String(n)` writes them, strings as
//! `JSON.stringify` quotes them, lengths and positions in UTF-16 units, and the words the trace says code in
//! (lang/view.ts's `words`, `String.prototype.replace` with a `$` pattern).

use std::cmp::Ordering;
use std::fmt::Write;

/// A number as JavaScript's `String(n)` writes it (ECMAScript Number::toString): the shortest digits that read back
/// as `n`, in plain notation from 1e-6 up to 1e21 and in exponent notation beyond.
pub fn js_num(out: &mut String, x: f64) {
    if x.is_nan() {
        out.push_str("NaN");
        return;
    }
    if x == 0.0 {
        out.push('0');
        return;
    }
    if x.is_infinite() {
        out.push_str(if x > 0.0 { "Infinity" } else { "-Infinity" });
        return;
    }
    // Every integer below 2^53 is exact, so its own digits are the shortest.
    if x.fract() == 0.0 && x.abs() < 9_007_199_254_740_992.0 {
        let _ = write!(out, "{}", x as i64);
        return;
    }
    if x < 0.0 {
        out.push('-');
    }
    let mut buf = Buf { b: [0; 40], n: 0 };
    let _ = write!(buf, "{:e}", x.abs());
    // The shortest digits that read back, as many as that; of two as near, JavaScript takes the even one, as exact
    // rounding to that many digits does, where Rust's shortest form may take the other.
    let k = buf.b[..buf.n].iter().take_while(|&&c| c != b'e').filter(|c| c.is_ascii_digit()).count();
    buf.n = 0;
    let _ = write!(buf, "{:.*e}", k.saturating_sub(1), x.abs());
    let s = &buf.b[..buf.n];
    let e_at = s.iter().position(|&c| c == b'e').unwrap_or(s.len());
    let mut digits = [0u8; 24];
    let mut k = 0;
    for &c in &s[..e_at] {
        if c.is_ascii_digit() {
            digits[k] = c;
            k += 1;
        }
    }
    let exp: i32 = std::str::from_utf8(&s[e_at + 1..]).ok().and_then(|t| t.parse().ok()).unwrap_or(0);
    let d = &digits[..k];
    let n = exp + 1;
    let k = k as i32;
    let push = |out: &mut String, d: &[u8]| out.push_str(std::str::from_utf8(d).unwrap_or(""));
    if k <= n && n <= 21 {
        push(out, d);
        for _ in 0..n - k {
            out.push('0');
        }
    } else if 0 < n && n <= 21 {
        push(out, &d[..n as usize]);
        out.push('.');
        push(out, &d[n as usize..]);
    } else if -6 < n && n <= 0 {
        out.push_str("0.");
        for _ in 0..-n {
            out.push('0');
        }
        push(out, d);
    } else {
        push(out, &d[..1]);
        if k > 1 {
            out.push('.');
            push(out, &d[1..]);
        }
        out.push('e');
        out.push(if n > 0 { '+' } else { '-' });
        let _ = write!(out, "{}", (n - 1).abs());
    }
}

struct Buf {
    b: [u8; 40],
    n: usize,
}

impl Write for Buf {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        let end = self.n + s.len();
        if end > self.b.len() {
            return Err(std::fmt::Error);
        }
        self.b[self.n..end].copy_from_slice(s.as_bytes());
        self.n = end;
        Ok(())
    }
}

/// A string as `JSON.stringify` quotes it.
pub fn json_str(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

/// A string's `length`: its UTF-16 units.
pub fn utf16_len(s: &str) -> usize {
    if s.is_ascii() { s.len() } else { s.chars().map(char::len_utf16).sum() }
}

/// `hay.indexOf(needle)`: where it first is, in UTF-16 units; -1 when it is not.
pub fn utf16_index_of(hay: &str, needle: &str) -> f64 {
    match hay.find(needle) {
        Some(at) => utf16_len(&hay[..at]) as f64,
        None => -1.0,
    }
}

/// Strings ordered as JavaScript orders them: by UTF-16 unit.
pub fn utf16_cmp(a: &str, b: &str) -> Ordering {
    if a.is_ascii() && b.is_ascii() {
        return a.as_bytes().cmp(b.as_bytes());
    }
    a.encode_utf16().cmp(b.encode_utf16())
}

/// `s.charAt(0).toUpperCase() + s.slice(1)`: the first UTF-16 unit upper-cased, so a character beyond the BMP stays.
pub fn cap(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    cap_into(&mut out, s);
    out
}

pub fn cap_into(out: &mut String, s: &str) {
    let mut cs = s.chars();
    match cs.next() {
        Some(c) if c.len_utf16() == 1 => {
            out.extend(c.to_uppercase());
            out.push_str(cs.as_str());
        }
        _ => out.push_str(s),
    }
}

/// A camelCase name in words, as view.ts's `words`: `bankDeposit` is "Bank deposit", `lowHP` "Low HP".
pub fn words(name: &str) -> String {
    let b = name.as_bytes();
    // /([a-z\d])([A-Z])/g: a space where a lower-case letter or digit meets a capital.
    let mut a = String::with_capacity(name.len() + 4);
    for (i, c) in name.char_indices() {
        if i > 0 && c.is_ascii_uppercase() && (b[i - 1].is_ascii_lowercase() || b[i - 1].is_ascii_digit()) {
            a.push(' ');
        }
        a.push(c);
    }
    // /([A-Z]+)([A-Z][a-z])/g: a run of two or more capitals before a lower-case letter splits before its last.
    let ab = a.as_bytes();
    let mut splits = Vec::new();
    let mut i = 0;
    while i < ab.len() {
        if ab[i].is_ascii_uppercase() {
            let start = i;
            while i < ab.len() && ab[i].is_ascii_uppercase() {
                i += 1;
            }
            if i - start >= 2 && i < ab.len() && ab[i].is_ascii_lowercase() {
                splits.push(i - 1);
                i += 1;
            }
        } else {
            i += 1;
        }
    }
    let mut c = String::with_capacity(a.len() + splits.len());
    let mut from = 0;
    for at in splits {
        c.push_str(&a[from..at]);
        c.push(' ');
        from = at;
    }
    c.push_str(&a[from..]);
    let mut out = String::with_capacity(c.len());
    for (i, w) in c.split(' ').enumerate() {
        if i > 0 {
            out.push(' ');
        }
        let acronym = w.len() >= 2 && w.bytes().all(|b| b.is_ascii_uppercase());
        if i > 0 && !acronym {
            out.push_str(&w.to_lowercase());
        } else {
            out.push_str(w);
        }
    }
    cap(&out)
}

/// `template.replace("$", a)`: the first `$` of `template` replaced by `a`, whose own `$$`, `$&`, `` $` `` and `$'`
/// are read as `String.prototype.replace` reads them.
pub fn replace_dollar(template: &str, a: &str) -> String {
    let Some(at) = template.find('$') else { return template.to_owned() };
    let (before, after) = (&template[..at], &template[at + 1..]);
    let mut out = String::with_capacity(template.len() + a.len());
    out.push_str(before);
    let ab = a.as_bytes();
    let mut i = 0;
    let mut from = 0;
    while i < ab.len() {
        if ab[i] == b'$' && i + 1 < ab.len() {
            let sub = match ab[i + 1] {
                b'$' => Some("$"),
                b'&' => Some("$"),
                b'`' => Some(before),
                b'\'' => Some(after),
                _ => None,
            };
            if let Some(sub) = sub {
                out.push_str(&a[from..i]);
                out.push_str(sub);
                i += 2;
                from = i;
                continue;
            }
        }
        i += 1;
    }
    out.push_str(&a[from..]);
    out.push_str(after);
    out
}

/// `s.replace(/\bword\b/, with)`: its first occurrence as a whole word, in JavaScript's ASCII sense of one.
pub fn replace_word(s: &str, word: &str, with: &str) -> String {
    let b = s.as_bytes();
    let is_word = |c: u8| c.is_ascii_alphanumeric() || c == b'_';
    let mut from = 0;
    while let Some(i) = s[from..].find(word) {
        let at = from + i;
        let end = at + word.len();
        if (at == 0 || !is_word(b[at - 1])) && (end == b.len() || !is_word(b[end])) {
            return format!("{}{}{}", &s[..at], with, &s[end..]);
        }
        from = at + 1;
        while !s.is_char_boundary(from) {
            from += 1;
        }
    }
    s.to_owned()
}

/// `s.trim()`: JavaScript's white space and line ends off both ends.
pub fn js_trim(s: &str) -> &str {
    let ws = |c: char| {
        matches!(
            c,
            '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'
                ..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}' | '\u{feff}'
        )
    };
    s.trim_matches(ws)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn n(x: f64) -> String {
        let mut s = String::new();
        js_num(&mut s, x);
        s
    }

    #[test]
    fn numbers_read_as_javascript_writes_them() {
        assert_eq!(n(0.1 + 0.2), "0.30000000000000004");
        assert_eq!(n(-0.0), "0");
        assert_eq!(n(1e21), "1e+21");
        assert_eq!(n(1e20), "100000000000000000000");
        assert_eq!(n(123456789012345680000.0), "123456789012345680000");
        assert_eq!(n(1e-7), "1e-7");
        assert_eq!(n(0.000001), "0.000001");
        assert_eq!(n(123e-20), "1.23e-18");
        assert_eq!(n(5e-324), "5e-324");
        assert_eq!(n(f64::MAX), "1.7976931348623157e+308");
        assert_eq!(n(-2.0 / 3.0), "-0.6666666666666666");
        assert_eq!(n(4.35), "4.35");
        assert_eq!(n(f64::NEG_INFINITY), "-Infinity");
        assert_eq!(n(26571512501686.0 + 0.8125), "26571512501686.812");
    }

    #[test]
    fn words_split_as_view_ts_does() {
        assert_eq!(words("bankDeposit"), "Bank deposit");
        assert_eq!(words("lowHP"), "Low HP");
        assert_eq!(words("httpServerUp"), "Http server up");
        assert_eq!(words("HTTPServer"), "HTTP server");
        assert_eq!(words("isHP"), "Is HP");
        assert_eq!(words("a1B2C"), "A1 b2 c");
        assert_eq!(words("ABCdEFGhI"), "AB cd EF gh i");
        assert_eq!(words("aBCDe"), "A BC de");
    }

    #[test]
    fn a_dollar_replaced_as_replace_does() {
        assert_eq!(replace_dollar("no $ carried", "$&x$$, $'y, $`z or $1"), "no $x$,  carriedy, no z or $1 carried");
    }
}
