#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `java.lang.Character`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Character(pub Handle);
handle!(Character);
pub fn is_letter(cx: &Cx, _arg0: char) -> Result<bool> {
    crate::eng::ext::java::lang::character::is_letter(cx, _arg0)
}
pub fn to_lower_case(cx: &Cx, _arg0: char) -> Result<char> {
    crate::eng::ext::java::lang::character::to_lower_case(cx, _arg0)
}
