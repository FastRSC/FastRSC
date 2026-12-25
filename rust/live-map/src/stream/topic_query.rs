//! `TopicQuery`: one subscription to a topic, its arguments and whether its viewer is logged in; and
//! `TopicException`, a topic read that failed.

use std::collections::BTreeMap;

use fastrsc_java::hash::{boolean_hash, entry_hash, record_hash, set_hash, string_hash};
use fastrsc_java::number;

/// The windows [`TopicQuery::history_window`] takes: an hour, six hours, a day and a week (ms).
const HISTORY_WINDOWS: [i64; 4] = [3_600_000, 21_600_000, 86_400_000, 604_800_000];

const LONGEST_HISTORY_WINDOW: i64 = HISTORY_WINDOWS[HISTORY_WINDOWS.len() - 1];

/// A topic read that failed: an HTTP status and the error text a viewer shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TopicException {
    pub status: i32,
    pub reason: Option<String>,
}

impl TopicException {
    pub fn new(status: i32, reason: Option<&str>) -> TopicException {
        TopicException { status, reason: reason.map(str::to_string) }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct TopicQuery {
    pub args: BTreeMap<String, String>,
    pub authed: bool,
}

impl TopicQuery {
    pub fn new(args: impl IntoIterator<Item = (String, String)>, authed: bool) -> TopicQuery {
        TopicQuery { args: args.into_iter().collect(), authed }
    }

    /// The argument; none when it is missing or blank.
    pub fn arg(&self, name: &str) -> Option<&str> {
        self.args.get(name).map(String::as_str).filter(|v| !fastrsc_java::string::is_blank(v))
    }

    /// Fails with a 400 when the argument is missing.
    pub fn require(&self, name: &str) -> Result<&str, TopicException> {
        self.arg(name).ok_or_else(|| TopicException::new(400, Some(&format!("missing {name}"))))
    }

    /// Fails with a 400 when the argument is missing or not a number.
    pub fn int_arg(&self, name: &str) -> Result<i32, TopicException> {
        number::parse_int(self.require(name)?, 10)
            .map_err(|_| TopicException::new(400, Some(&format!("{name} is not a number"))))
    }

    /// A window length that must be one of `allowed` (ms); none when the argument is missing.
    pub fn window(&self, name: &str, allowed: &[i64]) -> Result<Option<i64>, TopicException> {
        let Some(v) = self.long_arg(name)? else { return Ok(None) };
        if allowed.contains(&v) {
            return Ok(Some(v));
        }
        Err(TopicException::new(400, Some(&format!("{name} is not a window this topic serves"))))
    }

    /// `lastMs`: an hour, six hours, a day or a week (ms), ending now; a week when missing.
    pub fn history_window(&self) -> Result<i64, TopicException> {
        Ok(self.window("lastMs", &HISTORY_WINDOWS)?.unwrap_or(LONGEST_HISTORY_WINDOW))
    }

    /// None when the argument is missing; a 400 when it is not a number.
    pub fn long_arg(&self, name: &str) -> Result<Option<i64>, TopicException> {
        let Some(v) = self.arg(name) else { return Ok(None) };
        number::parse_long(v, 10)
            .map(Some)
            .map_err(|_| TopicException::new(400, Some(&format!("{name} is not a number"))))
    }

    /// The record's `hashCode`.
    pub fn java_hash(&self) -> i32 {
        let args = set_hash(self.args.iter().map(|(k, v)| entry_hash(string_hash(k), string_hash(v))));
        record_hash([args, boolean_hash(self.authed)])
    }
}
