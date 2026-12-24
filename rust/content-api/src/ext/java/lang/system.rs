use crate::ext::java::io::print_stream::PrintStream;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `java.lang.System`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct System(pub Handle);
handle!(System);
pub fn err(cx: &Cx) -> Result<PrintStream> {
    crate::eng::ext::java::lang::system::err(cx)
}
pub fn out(cx: &Cx) -> Result<PrintStream> {
    crate::eng::ext::java::lang::system::out(cx)
}
pub fn arraycopy(cx: &Cx, _arg0: Obj, _arg1: i32, _arg2: Obj, _arg3: i32, _arg4: i32) -> Result<()> {
    crate::eng::ext::java::lang::system::arraycopy(cx, _arg0, _arg1, _arg2, _arg3, _arg4)
}
pub fn nano_time(cx: &Cx) -> Result<i64> {
    crate::eng::ext::java::lang::system::nano_time(cx)
}
