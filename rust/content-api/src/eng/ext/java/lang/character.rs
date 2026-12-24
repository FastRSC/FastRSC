//! `java.lang.Character`'s static members content reaches, of a `char`: a UTF-16 unit, which a Rust `char` past
//! the Basic Multilingual Plane is not; such a one is answered as Java answers either of its surrogates.

use crate::cx::Cx;
use crate::fault::Result;
use fastrsc_java::character;

fn unit(c: char) -> Option<u32> {
    let cp = c as u32;
    (cp <= 0xFFFF).then_some(cp)
}

/// `Character.isLetter(char)`: a surrogate is no letter.
pub fn is_letter(_cx: &Cx, c: char) -> Result<bool> {
    Ok(unit(c).is_some_and(character::is_letter))
}

/// `Character.toLowerCase(char)`: a surrogate is its own lower case.
pub fn to_lower_case(_cx: &Cx, c: char) -> Result<char> {
    Ok(unit(c).and_then(|cp| char::from_u32(character::to_lower_case(cp))).unwrap_or(c))
}
