//! A login's username as the login handler reads it (prelogin `Usernames`).

use fastrsc_java::string as jstr;

/// `DataConversions.hashToUsername`.
pub fn hash_to_username(l: i64) -> String {
    if l < 0 {
        return "invalid_name".to_string();
    }
    let mut l = l;
    let mut out = [0u8; 13];
    let mut at = out.len();
    while l != 0 {
        let i = (l % 37) as u8;
        l /= 37;
        at -= 1;
        out[at] = if i == 0 {
            b' '
        } else if i < 27 {
            if l % 37 == 0 { i + 65 - 1 } else { i + 97 - 1 }
        } else {
            i + 48 - 27
        };
    }
    String::from_utf8(out[at..].to_vec()).expect("base 37 digits are ASCII")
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

/// `DataConversions.usernameToHash`: base 37 over at most 12 characters (DataConversions.java:548-575).
pub fn username_to_hash(s: &str) -> i64 {
    let cleaned: String =
        s.to_lowercase().chars().map(|c| if c.is_ascii_lowercase() || c.is_ascii_digit() { c } else { ' ' }).collect();
    let mut l: i64 = 0;
    for c in cleaned.trim_matches(' ').bytes().take(12) {
        l = l.wrapping_mul(37);
        if c.is_ascii_lowercase() {
            l += 1 + i64::from(c - b'a');
        } else if c.is_ascii_digit() {
            l += 27 + i64::from(c - b'0');
        }
    }
    l
}

#[cfg(test)]
mod hash_tests {
    use super::{hash_to_username, username_to_hash};

    #[test]
    fn hashes_and_back() {
        assert_eq!(username_to_hash("a"), 1);
        assert_eq!(username_to_hash(" Ab_9 "), (37 + 2) * 37 * 37 + 36);
        assert_eq!(hash_to_username(username_to_hash("zezima 99")), "Zezima 99");
        assert_eq!(username_to_hash("abcdefghijklmnop"), username_to_hash("abcdefghijkl"));
    }
}
