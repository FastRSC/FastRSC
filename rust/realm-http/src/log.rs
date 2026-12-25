//! Where the routes' lines go: the process's log, by level.

use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Info,
    Warn,
}

pub type Log = Arc<dyn Fn(Level, &str) + Send + Sync>;

/// Lines to standard error, `WARN` or `INFO` and `name` before each.
pub fn console(name: &'static str) -> Log {
    Arc::new(move |level, line| {
        let l = match level {
            Level::Info => "INFO",
            Level::Warn => "WARN",
        };
        eprintln!("{l} {name} - {line}");
    })
}

/// No lines.
pub fn none() -> Log {
    Arc::new(|_, _| {})
}
