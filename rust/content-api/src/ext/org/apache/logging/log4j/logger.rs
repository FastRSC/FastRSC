#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `org.apache.logging.log4j.Logger`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Logger(pub Handle);
handle!(Logger);
impl Logger {
    pub fn catching(self, cx: &Cx, _a0: Fault) -> Result<()> {
        crate::eng::ext::org::apache::logging::log4j::logger::logger_catching(cx, self, _a0)
    }
    pub fn error(self, cx: &Cx, _a0: Obj) -> Result<()> {
        crate::eng::ext::org::apache::logging::log4j::logger::logger_error(cx, self, _a0)
    }
    pub fn error_str(self, cx: &Cx, _a0: &str) -> Result<()> {
        crate::eng::ext::org::apache::logging::log4j::logger::logger_error_str(cx, self, _a0)
    }
    pub fn info(self, cx: &Cx, _a0: &str) -> Result<()> {
        crate::eng::ext::org::apache::logging::log4j::logger::logger_info(cx, self, _a0)
    }
    pub fn warn(self, cx: &Cx, _a0: &str) -> Result<()> {
        crate::eng::ext::org::apache::logging::log4j::logger::logger_warn(cx, self, _a0)
    }
}
