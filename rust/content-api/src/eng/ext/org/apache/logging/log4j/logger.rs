//! `Logger`: a plugin's logger, whose lines go to the server's own log files alone.

use crate::cx::Cx;
use crate::eng::handles::{self, Tag};
use crate::ext::org::apache::logging::log4j::logger::Logger;
use crate::fault::{Fault, Result};
use crate::handle::Obj;

fn logger(this: Logger) -> Result<()> {
    if handles::is(this.0, Tag::Logger) { Ok(()) } else { Err(Fault::null()) }
}

pub fn logger_catching(_cx: &Cx, this: Logger, _thrown: Fault) -> Result<()> {
    logger(this)
}

pub fn logger_error(_cx: &Cx, this: Logger, _message: Obj) -> Result<()> {
    logger(this)
}

pub fn logger_error_str(_cx: &Cx, this: Logger, _message: &str) -> Result<()> {
    logger(this)
}

pub fn logger_info(_cx: &Cx, this: Logger, _message: &str) -> Result<()> {
    logger(this)
}

pub fn logger_warn(_cx: &Cx, this: Logger, _message: &str) -> Result<()> {
    logger(this)
}
