#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `java.util.Arrays`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Arrays(pub Handle);
handle!(Arrays);
pub fn binary_search(cx: &Cx, _arg0: Arr<i32>, _arg1: i32) -> Result<i32> {
    crate::eng::ext::java::util::arrays::binary_search(cx, _arg0, _arg1)
}
pub fn sort(cx: &Cx, _arg0: Arr<i32>) -> Result<()> {
    crate::eng::ext::java::util::arrays::sort(cx, _arg0)
}
