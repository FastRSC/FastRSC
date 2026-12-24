//! `fastrsc.backbone.admin.LogQuery`: a search of the game log (`StaffReads::logs`): the wall seconds from `from_ws`
//! up to but not including `to_ws`, newest first, of the characters of the accounts named, as actor, target or either
//! (`party`), of the kinds and worlds given (empty for all), in one realm or all (none), whose message holds `text`
//! ignoring case (none for any), after `cursor` (a line's `LogLine::cursor`, none from the newest), at most `limit`
//! lines.
//!
//! Kinds are the log's (`chat`, `private`, `trade`, `generic`, `live_feed`, `drop`) with `global` for global chat,
//! which the log holds as private messages to `Global$`: a search for `private` is of the other private messages.
//!
//! The kinds and worlds are sets: Java's are immutable sets, whose order its JVM draws at its start; here they are
//! held, and every list made of them runs, in their natural order.

use crate::accounts::{Refusal, Refused};
use crate::json::Value;
use std::collections::BTreeSet;

/// The kinds, in the order a search of every kind names them.
pub const KINDS: [&str; 7] = ["chat", "global", "private", "trade", "generic", "live_feed", "drop"];
pub const MAX_LIMIT: i32 = 10_000;
pub const MAX_DAYS: i64 = 400;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogQuery {
    pub from_ws: i64,
    pub to_ws: i64,
    pub actor: Option<String>,
    pub target: Option<String>,
    pub party: Option<String>,
    pub kinds: BTreeSet<String>,
    pub worlds: BTreeSet<i32>,
    pub realm: Option<String>,
    pub text: Option<String>,
    pub cursor: Option<String>,
    pub limit: i32,
}

impl LogQuery {
    /// The canonical constructor: refused ([`Refusal::Rules`]) for a span, limit, kind or text out of bounds.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        from_ws: i64,
        to_ws: i64,
        actor: Option<String>,
        target: Option<String>,
        party: Option<String>,
        kinds: BTreeSet<String>,
        worlds: BTreeSet<i32>,
        realm: Option<String>,
        text: Option<String>,
        cursor: Option<String>,
        limit: i32,
    ) -> Result<LogQuery, Refused> {
        let rules = |m: String| Err(Refused::new(Refusal::Rules, m));
        if to_ws <= from_ws {
            return rules("a log search's end is after its start".to_string());
        }
        if to_ws.wrapping_sub(from_ws) > MAX_DAYS * 86_400 {
            return rules(format!("a log search spans at most {MAX_DAYS} days"));
        }
        if !(1..=MAX_LIMIT).contains(&limit) {
            return rules(format!("a log search's limit is 1 to {MAX_LIMIT}"));
        }
        for k in &kinds {
            if !KINDS.contains(&k.as_str()) {
                let mut sorted = KINDS;
                sorted.sort_unstable();
                return rules(format!("no log kind is named {k} (one of [{}])", sorted.join(", ")));
            }
        }
        if let Some(t) = &text {
            let n = t.encode_utf16().count();
            if n == 0 || n > 200 {
                return rules("a log search's text is 1 to 200 characters".to_string());
            }
        }
        Ok(LogQuery { from_ws, to_ws, actor, target, party, kinds, worlds, realm, text, cursor, limit })
    }

    /// The day's lines and the last day's: the default search.
    pub fn last_day(now_ws: i64, limit: i32) -> Result<LogQuery, Refused> {
        LogQuery::new(
            now_ws - 86_400,
            now_ws + 1,
            None,
            None,
            None,
            BTreeSet::new(),
            BTreeSet::new(),
            None,
            None,
            None,
            limit,
        )
    }

    /// What the staff row records of it.
    pub fn args(&self) -> Value {
        let mut m = Value::map();
        m.put("from_ws", self.from_ws);
        m.put("to_ws", self.to_ws);
        put(&mut m, "actor", &self.actor);
        put(&mut m, "target", &self.target);
        put(&mut m, "party", &self.party);
        if !self.kinds.is_empty() {
            m.put("kinds", self.kinds.iter().cloned().collect::<Vec<String>>());
        }
        if !self.worlds.is_empty() {
            m.put("worlds", self.worlds.iter().copied().collect::<Vec<i32>>());
        }
        put(&mut m, "realm", &self.realm);
        put(&mut m, "text", &self.text);
        put(&mut m, "cursor", &self.cursor);
        m.put("limit", self.limit);
        m
    }
}

fn put(m: &mut Value, k: &str, v: &Option<String>) {
    if let Some(v) = v {
        m.put(k, v.as_str());
    }
}
