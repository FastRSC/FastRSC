//! `org.slf4j.Logger` as the website's classes log through it: a level and a line, the logger's sink the daemon's.
//!
//! [`console`] is the website's console config (`fastrsc/web/logback.xml`): each line on standard output as
//! `%d{HH:mm:ss.SSS} %-5level %logger{24} - %msg%n` in the host's zone, the root logger at `INFO`.

use std::io::Write;
use std::sync::{Arc, LazyLock};

use fastrsc_server::calendar::{self, Zone};
use fastrsc_server::host::local_time;

/// The levels the website logs at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Debug,
    Info,
    Warn,
    Error,
}

/// A class's logger: each line with its level.
pub type Logger = Arc<dyn Fn(Level, &str) + Send + Sync>;

/// The host's zone, as the JVM reads its default one; UTC where the JDK has no rules for it.
static ZONE: LazyLock<Option<Zone>> = LazyLock::new(|| local_time::zone(None).ok());

/// The logger of class `name` (its fully qualified Java name), writing as the console config does.
pub fn console(name: &str) -> Logger {
    let name = abbreviate(name, 24);
    Arc::new(move |level, msg| {
        let level = match level {
            Level::Debug => return,
            Level::Info => "INFO ",
            Level::Warn => "WARN ",
            Level::Error => "ERROR",
        };
        let now = crate::http::date::now_ms();
        let offset = ZONE.as_ref().map_or(0, |z| (z.rules)(now));
        let t = calendar::iso_fields(now, offset);
        let line = format!(
            "{:02}:{:02}:{:02}.{:03} {level} {name} - {msg}\n",
            t.hour,
            t.minute,
            t.second,
            now.rem_euclid(1000)
        );
        let _ = std::io::stdout().lock().write_all(line.as_bytes());
    })
}

/// `%logger{n}` (logback's `TargetLengthBasedClassNameAbbreviator`): the name as it is when it fits in `n`; else
/// its packages, left to right, each cut to its first letter until the rest fits; the class's own name whole.
pub fn abbreviate(name: &str, n: usize) -> String {
    if name.len() <= n {
        return name.to_string();
    }
    let parts: Vec<&str> = name.split('.').collect();
    let mut len = name.len();
    let mut out = Vec::new();
    for (i, p) in parts.iter().enumerate() {
        if i + 1 < parts.len() && len > n {
            let first = &p[..p.chars().next().map_or(0, char::len_utf8)];
            len -= p.len() - first.len();
            out.push(first);
        } else {
            out.push(p);
        }
    }
    out.join(".")
}
