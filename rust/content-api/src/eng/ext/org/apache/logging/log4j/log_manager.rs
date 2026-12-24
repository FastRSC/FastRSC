//! `LogManager`: the plugins' loggers. A logger's lines go to the server's own log files, which no player and no
//! log of the world's sees, so a logger here keeps nothing.

use crate::cx::Cx;
use crate::eng::handles::{self, Tag};
use crate::ext::org::apache::logging::log4j::logger::Logger;
use crate::fault::Result;

pub fn get_logger(_cx: &Cx, _clazz: &str) -> Result<Logger> {
    Ok(Logger(handles::make(Tag::Logger, 0)))
}

pub fn get_logger_none(_cx: &Cx) -> Result<Logger> {
    Ok(Logger(handles::make(Tag::Logger, 0)))
}
