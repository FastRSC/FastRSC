//! `org.slf4j.Logger` as live-map's classes log through it: each class's logger by its Java name, from a factory the
//! application installs (slf4j's binding). With none installed nothing is logged, as slf4j without a binding.

use std::sync::{Arc, OnceLock};

/// The levels live-map logs at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Debug,
    Info,
    Warn,
    Error,
}

/// A class's logger: a line at a level, and the exception logged with it (its `toString`), if any.
pub type Logger = Arc<dyn Fn(Level, &str, Option<&str>) + Send + Sync>;

static FACTORY: OnceLock<fn(&str) -> Logger> = OnceLock::new();

/// Installs `factory`, which gives the logger of a class by its fully qualified Java name; the first one stays.
pub fn install(factory: fn(&str) -> Logger) {
    let _ = FACTORY.set(factory);
}

/// `LoggerFactory.getLogger`: the logger of class `name` (`openrsc.livemap.stream.TopicHub`).
pub fn logger(name: &str) -> Logger {
    match FACTORY.get() {
        Some(f) => f(name),
        None => Arc::new(|_, _, _| {}),
    }
}
