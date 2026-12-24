//! Who said what in the last minute.

use std::collections::VecDeque;

const MINUTE: i64 = 60000;

struct Line {
    owner: String,
    message: Option<String>,
    time: i64,
}

/// Who said what, newest first, each stamped on the wall clock as it is added. Its readers are the abuse report's
/// test of who has spoken in the last minute and its row's chat log, neither of which reads a line past that minute,
/// so such lines are dropped, a deliberate deviation (design §2, U27).
#[derive(Default)]
pub struct Snapshots {
    lines: VecDeque<Line>,
}

impl Snapshots {
    /// `addEntryToSnapshots` (World.java:166-168); a message of none is a snapshot that is no chat line.
    pub fn add(&mut self, owner: &str, message: Option<&str>, now: i64) {
        self.lines.push_front(Line { owner: owner.to_string(), message: message.map(str::to_string), time: now });
        while self.lines.back().is_some_and(|l| now - l.time > MINUTE) {
            self.lines.pop_back();
        }
    }

    /// ReportHandler.java:38-60: newest first, the first line older than a minute ends the search; a line of the
    /// name, ignoring case, before it finds it.
    pub fn spoke_within_a_minute(&self, name: &str, now: i64) -> bool {
        for l in &self.lines {
            if now - l.time > MINUTE {
                return false;
            }
            if fastrsc_java::string::equals_ignore_case(&l.owner, name) {
                return true;
            }
        }
        false
    }

    /// GameReport.java:39-50: oldest first, each chat line of the last minute whose speaker's name holds `reported`
    /// (case kept) or is it ignoring case, as `stamp(time)`, the speaker, ": ", the line and a newline; `stamp` is
    /// the host's "[HH:mm:ss dd-MM-yy] " in its zone (DataConversions.java:43, :517-519).
    pub fn chatlog(&self, reported: &str, now: i64, stamp: impl Fn(i64) -> String) -> String {
        let mut out = String::new();
        for l in self.lines.iter().rev() {
            if let Some(message) = &l.message
                && (l.owner.contains(reported) || fastrsc_java::string::equals_ignore_case(&l.owner, reported))
                && now - l.time < MINUTE
            {
                out.push_str(&stamp(l.time));
                out.push_str(&l.owner);
                out.push_str(": ");
                out.push_str(message);
                out.push('\n');
            }
        }
        out
    }
}
