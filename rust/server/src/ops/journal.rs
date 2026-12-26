//! How bad a log line is, and how journald is told.

/// A line's level. A line on standard error that starts with `<3>`, `<4>` or `<6>` is filed by journald at that
/// syslog priority (error, warning, info; sd-daemon(3), journald's `SyslogLevelPrefix`). The engine's lines carry no
/// level of their own, so a line is judged by how it starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Error,
    Warn,
    Info,
}

impl Level {
    /// journald's priority prefix.
    pub fn prefix(self) -> &'static str {
        match self {
            Level::Error => "<3>",
            Level::Warn => "<4>",
            Level::Info => "<6>",
        }
    }

    /// The level as the server log names it.
    pub fn name(self) -> &'static str {
        match self {
            Level::Error => "ERROR",
            Level::Warn => "WARN",
            Level::Info => "INFO",
        }
    }
}

const ERRORS_FIRST: [&str; 8] =
    ["ERROR", "game thread died", "exception in server tick", "Exception", "Error ", "could not ", "let ", "fenced"];
const ERRORS_ANYWHERE: [&str; 3] = [": could not ", " refused ", ": a beat failed"];
const WARNINGS_FIRST: [&str; 5] = ["NOT BUILT", "UNREACHABLE", "Tick ", "Packet ", "content: "];
const WARNINGS_ANYWHERE: [&str; 4] = ["out of reach", "beat again after", "reached again", "answers again"];

pub fn level(line: &str) -> Level {
    if ERRORS_FIRST.iter().any(|e| line.starts_with(e)) || ERRORS_ANYWHERE.iter().any(|e| line.contains(e)) {
        return Level::Error;
    }
    if WARNINGS_FIRST.iter().any(|w| line.starts_with(w)) || WARNINGS_ANYWHERE.iter().any(|w| line.contains(w)) {
        return Level::Warn;
    }
    Level::Info
}

/// `line` on standard error at `level`, for a line of the process's own rather than a world's.
pub fn eprint(level: Level, line: &str) {
    eprintln!("{}{line}", level.prefix());
}

/// `line` as the journal takes it at its level, named for `who`.
pub fn line(who: &str, line: &str) -> String {
    format!("{}[{}] {}", level(line).prefix(), who, line)
}
