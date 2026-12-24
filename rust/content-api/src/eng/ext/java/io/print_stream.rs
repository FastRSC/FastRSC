//! `java.io.PrintStream`: `System.out` and `System.err`, whose lines go to the world's log.

use crate::cx::Cx;
use crate::eng::handles::{self, Tag};
use crate::eng::world;
use crate::ext::java::io::print_stream::PrintStream;
use crate::fault::{Fault, Result};
use crate::handle::HandleType;

/// `println(String)`.
pub fn print_stream_println(cx: &Cx, this: PrintStream, line: &str) -> Result<()> {
    if !handles::is(this.handle(), Tag::PrintStream) {
        return Err(Fault::null());
    }
    world(cx, |w| w.log_line(line));
    Ok(())
}
