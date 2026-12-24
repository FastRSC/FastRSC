use crate::ext::org::apache::logging::log4j::logger::Logger;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `org.apache.logging.log4j.LogManager`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct LogManager(pub Handle);
handle!(LogManager);
pub fn get_logger(cx: &Cx, _clazz: &str) -> Result<Logger> {
    crate::eng::ext::org::apache::logging::log4j::log_manager::get_logger(cx, _clazz)
}
pub fn get_logger_none(cx: &Cx) -> Result<Logger> {
    crate::eng::ext::org::apache::logging::log4j::log_manager::get_logger_none(cx)
}
