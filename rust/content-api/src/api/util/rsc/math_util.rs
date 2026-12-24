#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.util.rsc.MathUtil`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct MathUtil(pub Handle);
handle!(MathUtil);
pub fn is_kth_bit_set(cx: &Cx, _number: i32, _k_bit: i32) -> Result<bool> {
    crate::eng::api::util::rsc::math_util::is_kth_bit_set(cx, _number, _k_bit)
}
pub fn max_unsigned(cx: &Cx, _a: i32, _b: i32) -> Result<i32> {
    crate::eng::api::util::rsc::math_util::max_unsigned(cx, _a, _b)
}
pub fn toggle_kth_bit(cx: &Cx, _number: i32, _k_bit: i32) -> Result<i32> {
    crate::eng::api::util::rsc::math_util::toggle_kth_bit(cx, _number, _k_bit)
}
