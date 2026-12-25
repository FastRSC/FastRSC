//! The `org.slf4j.Logger` lines of game-data and of the crates over it (nav's, as `fastrsc_nav::log`): each with its
//! level and the logging class's fully qualified Java name. Where they go is the program's: [`set_sink`] names it once,
//! and with none they go nowhere, as slf4j's do with no binding.

use std::sync::OnceLock;

/// The levels logged at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Info,
    Warn,
    Error,
}

/// Where a line goes: its level, its logger's name and its message.
pub type Sink = Box<dyn Fn(Level, &str, &str) + Send + Sync>;

static SINK: OnceLock<Sink> = OnceLock::new();

/// Sends the lines to `sink` from now on; false when a sink was named already, which keeps it.
pub fn set_sink(sink: Sink) -> bool {
    SINK.set(sink).is_ok()
}

/// Logs `msg` at `level` for the class `logger`. The message is made only when a sink takes it.
pub fn log(level: Level, logger: &str, msg: impl FnOnce() -> String) {
    if let Some(sink) = SINK.get() {
        sink(level, logger, &msg());
    }
}

pub fn info(logger: &str, msg: impl FnOnce() -> String) {
    log(Level::Info, logger, msg);
}

pub fn warn(logger: &str, msg: impl FnOnce() -> String) {
    log(Level::Warn, logger, msg);
}

pub fn error(logger: &str, msg: impl FnOnce() -> String) {
    log(Level::Error, logger, msg);
}
