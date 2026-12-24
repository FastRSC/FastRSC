//! `org.apache.commons.lang.StringUtils` (commons-lang 2.6) as content calls it, never with null.

use crate::cx::Cx;
use crate::fault::Result;
use fastrsc_java::character;

/// `Character.toTitleCase(char)` of one UTF-16 unit: a character past the Basic Multilingual Plane, two surrogates
/// to Java, is left as it is.
pub(crate) fn title_case(c: char) -> char {
    let cp = c as u32;
    if cp > 0xFFFF {
        return c;
    }
    char::from_u32(character::to_title_case(cp)).unwrap_or(c)
}

/// `capitalize(String)`: the first character in title case, the rest as they are.
pub fn capitalize(_cx: &Cx, s: &str) -> Result<String> {
    let mut chars = s.chars();
    Ok(match chars.next() {
        Some(first) => {
            let mut out = String::with_capacity(s.len());
            out.push(title_case(first));
            out.push_str(chars.as_str());
            out
        }
        None => String::new(),
    })
}

/// `replaceChars(String, char, char)`: `String.replace(char, char)`.
pub fn replace_chars(_cx: &Cx, s: &str, search_char: char, replace_char: char) -> Result<String> {
    Ok(s.chars().map(|c| if c == search_char { replace_char } else { c }).collect())
}
