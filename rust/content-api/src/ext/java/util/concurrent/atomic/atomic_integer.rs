#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `java.util.concurrent.atomic.AtomicInteger`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct AtomicInteger(pub Handle);
handle!(AtomicInteger);
impl AtomicInteger {
    pub fn get(self, cx: &Cx) -> Result<i32> {
        crate::eng::ext::java::util::concurrent::atomic::atomic_integer::atomic_integer_get(cx, self)
    }
    pub fn new(cx: &Cx, _arg0: i32) -> Result<AtomicInteger> {
        crate::eng::ext::java::util::concurrent::atomic::atomic_integer::atomic_integer_new(cx, _arg0)
    }
}
