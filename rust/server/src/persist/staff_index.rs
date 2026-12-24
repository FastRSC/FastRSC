//! `fastrsc.server.persist.StaffIndex`: what staff commands read of a character that may be offline, in memory, so
//! the game thread answers in the tick it asks (design §7): upstream reads its players table from the plugin thread
//! while the game thread waits for it (PluginTickEvent.java:43-50). One per world, loaded as it boots and kept by
//! this world's own writes: its saves, its logins and its staff commands. Game thread.
//!
//! Names compare as the reference's SQLite compares them (players.xml, MySqlQueries.java): `LIKE` ignoring the case
//! of ASCII letters with `%` and `_` as wildcards and no escape character, `LOWER(a) = LOWER(b)` ignoring it the
//! same way, and `=` exactly. A match is the first by id, the order SQLite scans the table in.

use std::collections::{BTreeMap, HashMap};

/// One character, as the players table and its user's two mute ends hold it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub id: i64,
    pub username: String,
    pub group_id: i32,
    /// `players.banned`: until when (wall ms), -1 for good, 0 for none.
    pub banned: i64,
    pub login_ip: Option<String>,
    pub creation_ip: Option<String>,
    /// `login_date`, wall seconds.
    pub login_date: i64,
    /// `skill_total`, as the last save wrote it.
    pub total_level: i32,
    /// The user's `mute_expires` and `global_mute`, none for none.
    pub mute_expires: Option<i64>,
    pub global_mute: Option<i64>,
}

impl Entry {
    /// The mute's end: `mute_expires` for type 0, `global_mute` for any other; none for none.
    pub fn mute(&self, mute_type: i32) -> Option<i64> {
        if mute_type == 0 { self.mute_expires } else { self.global_mute }
    }

    pub fn set_mute(&mut self, mute_type: i32, v: Option<i64>) {
        if mute_type == 0 {
            self.mute_expires = v;
        } else {
            self.global_mute = v;
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct StaffIndex {
    by_id: BTreeMap<i64, Entry>,
    /// By name with its ASCII letters lowered, which every name of the table differs by: the entry's id.
    by_folded: HashMap<String, i64>,
}

impl StaffIndex {
    pub fn new(entries: Vec<Entry>) -> StaffIndex {
        let mut index = StaffIndex::default();
        for e in entries {
            index.put(e);
        }
        index
    }

    /// A character added, or put again after a rename.
    pub fn put(&mut self, e: Entry) {
        let (id, folded) = (e.id, fold(&e.username));
        if let Some(had) = self.by_id.insert(id, e) {
            self.by_folded.remove(&fold(&had.username));
        }
        self.by_folded.insert(folded, id);
    }

    /// A rename: the entry under its new name.
    pub fn renamed(&mut self, id: i64, new_name: &str) {
        let Some(e) = self.by_id.get_mut(&id) else { return };
        self.by_folded.remove(&fold(&e.username));
        e.username = new_name.to_string();
        self.by_folded.insert(fold(new_name), id);
    }

    pub fn by_id(&self, id: i64) -> Option<&Entry> {
        self.by_id.get(&id)
    }

    pub fn by_id_mut(&mut self, id: i64) -> Option<&mut Entry> {
        self.by_id.get_mut(&id)
    }

    fn folded(&self, name: &str) -> Option<&Entry> {
        self.by_folded.get(&fold(name)).and_then(|id| self.by_id.get(id))
    }

    /// `username LIKE ?`: the first by id whose name the pattern matches.
    pub fn like(&self, pattern: &str) -> Option<&Entry> {
        if !has_wildcard(pattern) {
            return self.folded(pattern);
        }
        self.by_id.values().find(|e| like(pattern, &e.username))
    }

    /// `LOWER(username) = LOWER(?)`.
    pub fn lower_equals(&self, name: &str) -> Option<&Entry> {
        self.folded(name)
    }

    /// `username = ?`: the case as given.
    pub fn exact(&self, name: &str) -> Option<&Entry> {
        self.folded(name).filter(|e| e.username == name)
    }

    /// Every entry whose name `LIKE` matches, by id.
    pub fn all_like(&self, pattern: &str) -> Vec<&Entry> {
        if !has_wildcard(pattern) {
            return self.folded(pattern).into_iter().collect();
        }
        self.by_id.values().filter(|e| like(pattern, &e.username)).collect()
    }

    /// Every entry in id order, as a scan of the table reads them.
    pub fn scan(&self) -> impl Iterator<Item = &Entry> {
        self.by_id.values()
    }
}

fn has_wildcard(pattern: &str) -> bool {
    pattern.contains('%') || pattern.contains('_')
}

/// SQLite's `LOWER` without ICU: the ASCII letters alone.
pub fn fold(s: &str) -> String {
    s.to_ascii_lowercase()
}

/// SQLite's `LIKE` without an `ESCAPE`: `%` any run, `_` any one character (a UTF-16 unit, as the reference's
/// strings count them), ASCII letters in either case, anything else itself.
pub fn like(pattern: &str, s: &str) -> bool {
    let p: Vec<u16> = fold(pattern).encode_utf16().collect();
    let s: Vec<u16> = fold(s).encode_utf16().collect();
    like_at(&p, 0, &s, 0)
}

fn like_at(p: &[u16], mut pi: usize, s: &[u16], mut si: usize) -> bool {
    while pi < p.len() {
        let c = p[pi];
        if c == u16::from(b'%') {
            while pi < p.len() && p[pi] == u16::from(b'%') {
                pi += 1;
            }
            if pi == p.len() {
                return true;
            }
            return (si..=s.len()).any(|k| like_at(p, pi, s, k));
        }
        if si == s.len() {
            return false;
        }
        if c != u16::from(b'_') && c != s[si] {
            return false;
        }
        pi += 1;
        si += 1;
    }
    si == s.len()
}
