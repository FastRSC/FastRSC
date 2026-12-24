//! `MathUtil` (util/rsc/MathUtil.java).

use crate::cx::Cx;
use crate::fault::Result;

pub fn max_unsigned(_cx: &Cx, a: i32, b: i32) -> Result<i32> {
    Ok(if (a as u32) >= (b as u32) { a } else { b })
}

/// A shift takes its count's low five bits, as Java's does.
pub fn is_kth_bit_set(_cx: &Cx, number: i32, k_bit: i32) -> Result<bool> {
    Ok((number.wrapping_shr(k_bit.wrapping_sub(1) as u32) & 1) > 0)
}

pub fn toggle_kth_bit(_cx: &Cx, number: i32, k_bit: i32) -> Result<i32> {
    Ok(number ^ 1i32.wrapping_shl(k_bit.wrapping_sub(1) as u32))
}
