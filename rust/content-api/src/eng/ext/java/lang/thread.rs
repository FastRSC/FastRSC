//! `java.lang.Thread`, as content reaches it: `::droptest`'s simulation thread (Development.java:803-806), a command
//! this server refuses before its plugin runs (UnsupportedCommands).

use crate::cx::Cx;
use crate::ext::java::lang::thread::Thread;
use crate::fault::{Fault, Result};
use fastrsc_server::not_built::unreachable;

/// `new Thread(target)`.
pub fn thread_new(_cx: &Cx, _target: impl Sized + 'static) -> Result<Thread> {
    Err(Fault::from(unreachable(
        "::droptest, the only caller, is refused before its plugin runs (UnsupportedCommands)",
    )))
}

/// `Thread.start`.
pub fn thread_start(_cx: &Cx, _this: Thread) -> Result<()> {
    Err(Fault::from(unreachable("no Thread is ever made (::droptest is refused)")))
}
