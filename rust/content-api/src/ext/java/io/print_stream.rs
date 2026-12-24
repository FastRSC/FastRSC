#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `java.io.PrintStream`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct PrintStream(pub Handle);
handle!(PrintStream);
impl PrintStream {
    pub fn println(self, cx: &Cx, _arg0: &str) -> Result<()> {
        crate::eng::ext::java::io::print_stream::print_stream_println(cx, self, _arg0)
    }
}
