//! `fastrsc.backbone.admin.HostedRefused`: a change of a user's script files or hosted bots refused
//! (docs/hosted-engine.md §12): the API answers it with `status` and `{"error", "message"}` and what `details` holds
//! beside them.
//! A deliberate deviation (design §2, D-hosted-engine).

use std::fmt;

use crate::accounts::Error;
use crate::json::Value;

/// A write naming a version the file no longer has: `version` the one it has, 0 for none.
pub const STALE: &str = "stale";
/// A file, or the user's files together, past their caps.
pub const TOO_BIG: &str = "too_big";
/// A script that does not compile: `errors`, each `{"file", "at", "end", "message"}`.
pub const COMPILE: &str = "compile";
/// As many other characters online in the realm as the user's online limit, counted as a login counts them, the bots
/// wanted running with them: `onlineLimit` and `online`.
pub const ONLINE_LIMIT: &str = "online_limit";
/// No such file, character or bot of the user's.
pub const NOT_FOUND: &str = "not_found";
/// Against the rules: a path, a world, an argument.
pub const RULES: &str = "rules";
/// The compiler cannot be run now: none set, or as many compiles as it takes at once.
pub const COMPILER: &str = "compiler_unavailable";

/// `HostedRefused`: the status, the error's name, the message and the details. The details are `Map.copyOf`'s, whose
/// order no reader relies on: they are kept in the order given.
#[derive(Clone, Debug, PartialEq)]
pub struct HostedRefused {
    status: i32,
    error: String,
    message: String,
    details: Vec<(String, Value)>,
}

impl HostedRefused {
    pub fn new(
        status: i32,
        error: impl Into<String>,
        message: impl Into<String>,
        details: Vec<(String, Value)>,
    ) -> HostedRefused {
        HostedRefused { status, error: error.into(), message: message.into(), details }
    }

    /// `HostedRefused(status, error, message)`: no details.
    pub fn of(status: i32, error: impl Into<String>, message: impl Into<String>) -> HostedRefused {
        HostedRefused::new(status, error, message, Vec::new())
    }

    pub fn status(&self) -> i32 {
        self.status
    }

    pub fn error(&self) -> &str {
        &self.error
    }

    /// `getMessage()`.
    pub fn message(&self) -> &str {
        &self.message
    }

    pub fn details(&self) -> &[(String, Value)] {
        &self.details
    }

    pub(crate) fn not_found(message: impl Into<String>) -> HostedRefused {
        HostedRefused::of(404, NOT_FOUND, message)
    }

    pub(crate) fn rules(message: impl Into<String>) -> HostedRefused {
        HostedRefused::of(400, RULES, message)
    }
}

impl fmt::Display for HostedRefused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for HostedRefused {}

impl From<HostedRefused> for Error {
    fn from(h: HostedRefused) -> Error {
        Error::Hosted(h)
    }
}
