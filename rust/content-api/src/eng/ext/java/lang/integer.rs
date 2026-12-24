//! `java.lang.Integer`'s static members content reaches.

use crate::cx::Cx;
use crate::fault::Result;

pub fn max_value(_cx: &Cx) -> Result<i32> {
    Ok(i32::MAX)
}

pub fn min_value(_cx: &Cx) -> Result<i32> {
    Ok(i32::MIN)
}

/// `Integer.toUnsignedString(int)`: the value as an unsigned 32-bit number, in decimal.
pub fn to_unsigned_string(_cx: &Cx, i: i32) -> Result<String> {
    Ok((i as u32).to_string())
}
