#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `java.lang.Integer`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Integer(pub Handle);
handle!(Integer);
pub fn max_value(cx: &Cx) -> Result<i32> {
    crate::eng::ext::java::lang::integer::max_value(cx)
}
pub fn min_value(cx: &Cx) -> Result<i32> {
    crate::eng::ext::java::lang::integer::min_value(cx)
}
pub fn to_unsigned_string(cx: &Cx, _arg0: i32) -> Result<String> {
    crate::eng::ext::java::lang::integer::to_unsigned_string(cx, _arg0)
}
