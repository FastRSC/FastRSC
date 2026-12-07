//! A login's username as the login handler reads it (prelogin `Usernames`).

use crate::jstr;

/// `DataConversions.hashToUsername`.
pub fn hash_to_username(l: i64) -> String {
    if l < 0 {
        return "invalid_name".to_string();
    }
    let mut l = l;
    let mut out: Vec<char> = Vec::new();
    while l != 0 {
        let i = (l % 37) as i32;
        l /= 37;
        let c = if i == 0 {
            ' '
        } else if i < 27 {
            if l % 37 == 0 { (i + 65 - 1) as u8 as char } else { (i + 97 - 1) as u8 as char }
        } else {
            (i + 48 - 27) as u8 as char
        };
        out.insert(0, c);
    }
    out.into_iter().collect()
}

fn java_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\u{0B}' | '\u{0C}' | '\r')
}

/// `DataConversions.sanitizeUsername`: `[^=,\da-zA-Z\s]|(?<!,)\s` replaced by a space, then trimmed.
pub fn sanitize(username: &str) -> String {
    let mut out = String::with_capacity(username.len());
    let mut prev: Option<char> = None;
    for c in username.chars() {
        let kept = c == '=' || c == ',' || c.is_ascii_alphanumeric();
        if java_space(c) {
            out.push(if prev == Some(',') { c } else { ' ' });
        } else if kept {
            out.push(c);
        } else {
            out.push(' ');
        }
        prev = Some(c);
    }
    jstr::trim(&out).to_string()
}
