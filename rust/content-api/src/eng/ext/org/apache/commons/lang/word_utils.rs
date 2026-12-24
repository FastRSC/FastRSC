//! `org.apache.commons.lang.WordUtils` (commons-lang 2.6) as content calls it, never with null.

use super::string_utils::title_case;
use crate::cx::Cx;
use crate::fault::Result;
use fastrsc_java::character;

/// `capitalize(String)`: each character after whitespace, and the first, in
/// title case.
pub fn capitalize(_cx: &Cx, s: &str) -> Result<String> {
    let mut capitalize_next = true;
    Ok(s.chars()
        .map(|c| {
            let cp = c as u32;
            if cp <= 0xFFFF && character::is_whitespace(cp) {
                capitalize_next = true;
                c
            } else if capitalize_next {
                capitalize_next = false;
                title_case(c)
            } else {
                c
            }
        })
        .collect())
}
