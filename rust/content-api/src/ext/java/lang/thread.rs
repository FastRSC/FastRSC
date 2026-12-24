#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `java.lang.Thread`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Thread(pub Handle);
handle!(Thread);
impl Thread {
    pub fn new(cx: &Cx, _arg0: impl Sized + 'static) -> Result<Thread> {
        crate::eng::ext::java::lang::thread::thread_new(cx, _arg0)
    }
    pub fn start(self, cx: &Cx) -> Result<()> {
        crate::eng::ext::java::lang::thread::thread_start(cx, self)
    }
}
