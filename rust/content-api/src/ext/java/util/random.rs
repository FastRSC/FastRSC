#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `java.util.Random`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Random(pub Handle);
handle!(Random);
impl Random {
    pub fn next_boolean(self, cx: &Cx) -> Result<bool> {
        crate::eng::ext::java::util::random::random_next_boolean(cx, self)
    }
    pub fn next_int_i32(self, cx: &Cx, _arg0: i32) -> Result<i32> {
        crate::eng::ext::java::util::random::random_next_int_i32(cx, self, _arg0)
    }
}
