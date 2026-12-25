//! `fastrsc.backbone.store.WordLists`: the deployment's chat filter lists (`filter_words`), every world's where
//! upstream keeps one world's in its memory and three files (MessageFilter.java:27-126, :406-431),
//! a deliberate deviation (design §2, D-filter-words-shared). A world reads them as it boots and writes each sync's
//! change, in the order its syncs ask, on a thread of its own; the admin module writes them too (`admin.FilterWords`).
//! Every change writes a staff row ([`ACTION`]).
//!
//! Every change of a list (a sync's, the admin module's, a data root's file's words) locks the list's row of
//! `filter_word_versions` and bumps its version, so the list's changes are ordered by their commits, and sends its
//! order, with that version, to every world, the one that made it among them, inside its transaction, as
//! `IpSanctions` sends its own. A world applies an order only past the last version of its list it holds; a world
//! that boots holds the version its load read.

use super::account_rows;
use super::ip_sanctions::{Writer, absolute, io_exception};
use crate::bus::{ALL_WORLDS, Endpoint, Message};
use crate::database::Database;
use crate::social::wire;
use crate::sql::{Conn, Failure, P, SqlError, get};
use fastrsc_java::string as jstr;
use fastrsc_server::persist::{Completion, StoreError};
use fastrsc_server::player::word_filter::{Kind, Stored};
use fastrsc_server::social::staff_order::{FilterWordsChanged, StaffOrder};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;

/// The staff row's action of a list's change: `{"list", "removed", "added"}`, and `"file"` for an import.
pub const ACTION: &str = "filter_words";

/// What the store's calls need on its writer's thread.
struct Inner {
    db: Database,
    bus: Arc<dyn Endpoint>,
    world: i32,
}

pub struct WordLists {
    inner: Arc<Inner>,
    writer: Writer,
}

impl WordLists {
    /// `bus`: where every change's order goes, to every world; `world`: the world whose changes these are.
    pub fn new(db: Database, bus: Arc<dyn Endpoint>, world: i32) -> WordLists {
        WordLists { inner: Arc::new(Inner { db, bus, world }), writer: Writer::new("word lists") }
    }
}

/// The list's next version, its row locked until the transaction ends, so the list's changes commit one at a time.
pub fn bump(c: &mut Conn, kind: Kind) -> Result<i64, SqlError> {
    let rows = c.query(
        "UPDATE filter_word_versions SET version = version + 1 WHERE kind = ? RETURNING version",
        &[P::str(kind.key())],
    )?;
    first_long(&rows)
}

/// The list's version, its row share locked until the transaction ends, so no change of the list commits meanwhile.
pub(crate) fn version(c: &mut Conn, kind: Kind) -> Result<i64, SqlError> {
    let rows = c.query("SELECT version FROM filter_word_versions WHERE kind = ? FOR SHARE", &[P::str(kind.key())])?;
    first_long(&rows)
}

/// `rs.next(); rs.getLong(1)`: the first row's first column, a failure where there is no row.
fn first_long(rows: &[tokio_postgres::Row]) -> Result<i64, SqlError> {
    match rows.first() {
        Some(row) => get::long(row, 1),
        None => Err(SqlError::new(Some("24000"), "ResultSet not positioned properly, perhaps you need to call next.")),
    }
}

/// The list's words, a file's lines, in their order.
pub fn words(c: &mut Conn, kind: Kind) -> Result<Vec<String>, SqlError> {
    let rows = c.query("SELECT word FROM filter_words WHERE kind = ? ORDER BY position", &[P::str(kind.key())])?;
    rows.iter().map(|row| get::string(row, 1)).collect()
}

/// Each of `removed` taken off the list once, the first of it, as `List.remove` takes it (none where the list lacks
/// it), and each of `added` put on at the end, in order; and the staff row of the change, by `issuer`, whose account
/// is `issuer_id` where the caller knows it (else found by name for a world's change), with `more` in its detail: an
/// import's file, the admin module's session and address.
#[allow(clippy::too_many_arguments)]
pub fn change(
    c: &mut Conn,
    world: i32,
    kind: Kind,
    removed: &[String],
    added: &[String],
    issuer: Option<&str>,
    issuer_id: Option<i64>,
    more: &[(&str, &str)],
) -> Result<(), SqlError> {
    change_of_user(c, world, kind, removed, added, issuer, issuer_id, None, more)
}

/// [`change`], by the user `issuer_user` where the caller knows it (a website session's).
#[allow(clippy::too_many_arguments)]
pub fn change_of_user(
    c: &mut Conn,
    world: i32,
    kind: Kind,
    removed: &[String],
    added: &[String],
    issuer: Option<&str>,
    issuer_id: Option<i64>,
    issuer_user: Option<i64>,
    more: &[(&str, &str)],
) -> Result<(), SqlError> {
    for w in removed {
        c.update(
            "DELETE FROM filter_words WHERE kind = ? AND position = (SELECT min(position) FROM filter_words WHERE kind = ? AND word = ?)",
            &[P::str(kind.key()), P::str(kind.key()), P::str(w)],
        )?;
    }
    for w in added {
        c.update("INSERT INTO filter_words (kind, word) VALUES (?, ?)", &[P::str(kind.key()), P::str(w)])?;
    }
    let mut d = String::from("{\"list\": ");
    d.push_str(&json(kind.key()));
    d.push_str(", \"removed\": ");
    d.push_str(&json_list(removed));
    d.push_str(", \"added\": ");
    d.push_str(&json_list(added));
    // A `TreeMap`'s order of the map's keys, each once: `String.compareTo`.
    let mut sorted: Vec<&(&str, &str)> = more.iter().collect();
    sorted.sort_by(|a, b| jstr::compare_to(a.0, b.0).cmp(&0));
    for (key, value) in sorted {
        d.push_str(", ");
        d.push_str(&json(key));
        d.push_str(": ");
        d.push_str(&json(value));
    }
    d.push('}');
    if issuer_user.is_some() {
        account_rows::staff_row_of_user(c, world, None, issuer, issuer_id, issuer_user, None, Some(ACTION), &d)?;
    } else if issuer_id.is_some() {
        account_rows::staff_row_by_account(c, world, None, issuer, issuer_id, Some(ACTION), &d)?;
    } else {
        account_rows::staff_row(c, world, None, None, issuer, Some(ACTION), &d)?;
    }
    Ok(())
}

/// The bus message of a list's change, for every world.
pub fn order(o: FilterWordsChanged) -> Result<Message, StoreError> {
    let body = wire::staff(&wire::Staff { realm: String::new(), order: StaffOrder::FilterWordsChanged(o) })
        .map_err(|e| StoreError::IllegalState(e.to_string()))?;
    Ok(Message::of(ALL_WORLDS, wire::STAFF, body))
}

impl Inner {
    /// `o` to every world as `c`'s transaction commits, or, on a bus outside the database, into `after`.
    fn send(&self, c: &mut Conn, after: &mut Vec<Message>, o: FilterWordsChanged) -> Result<(), Failure> {
        let m = order(o)?;
        if !self.bus.post_within(c, &m)? {
            after.push(m);
        }
        Ok(())
    }

    /// `work` in one transaction ([`Database::tx`], which may run it again), and the orders it sent on a bus outside
    /// the database posted once it has committed: an attempt that failed sends none.
    fn ordered<T>(
        &self,
        mut work: impl FnMut(&mut Conn, &mut Vec<Message>) -> Result<T, Failure>,
    ) -> Result<T, StoreError> {
        let mut after = Vec::new();
        let t = self.db.tx(|c| {
            after.clear();
            work(c, &mut after)
        })?;
        for m in after {
            self.bus.post(m);
        }
        Ok(t)
    }
}

/// A change a thousand words at most, so an order's list stays well inside the wire's count of its words.
const IMPORT_CHANGE: usize = 1_000;

impl WordLists {
    /// The kind's list as a booting world takes it, and the kind's version it is as of (`WordListStore.held`).
    /// Blocks.
    pub fn held(&self, kind: Kind) -> Result<Stored, StoreError> {
        self.inner.db.tx(|c| {
            let version = version(c, kind)?;
            Ok(Stored { words: words(c, kind)?, version })
        })
    }

    /// A sync's change on a world (`WordListStore.change`): each word of `removed` taken off the kind's list once,
    /// the first of it, and each of `added` put on at its end; a staff row by `issuer`; and the change, with the
    /// kind's version it took, sent to every world, this one among them, as it commits. Off the calling thread; done
    /// once the store has it, in the order asked for.
    pub fn change(
        &self,
        kind: Kind,
        removed: Vec<String>,
        added: Vec<String>,
        issuer: Option<String>,
    ) -> Completion<()> {
        let inner = self.inner.clone();
        self.writer.submit(move || {
            inner.ordered(|c, after| {
                let version = bump(c, kind)?;
                change(c, inner.world, kind, &removed, &added, issuer.as_deref(), None, &[])?;
                let made = FilterWordsChanged {
                    kind,
                    removed: removed.clone(),
                    added: added.clone(),
                    version,
                    world: inner.world,
                };
                inner.send(c, after, made)?;
                Ok(())
            })
        })
    }

    /// A data root's `badwords.txt`, `goodwords.txt` and `alertwords.txt`, an upstream world's or a world on its
    /// own's, taken into the store: each line a word as upstream's load keeps it, lower-cased and of three characters
    /// or more (MessageFilter.java:40-92). Each word of a file is taken once (`filter_word_imports`): a word a staff
    /// member has taken off since, or one the operator takes off the file, stays as the store has it, and a word
    /// added to the file is taken at the next boot. A word taken is put on the list's end as many times as the file
    /// holds it, less those the list holds, in the file's order, and every world told as of a change. The files are
    /// left as they are, and a world of a deployment writes none. A file that cannot be read is logged and passed
    /// over.
    pub fn import_files(&self, data_root: &Path, log: &dyn Fn(&str)) -> Result<(), StoreError> {
        for kind in Kind::VALUES {
            self.import_file(&data_root.join(kind.file()), kind, log)?;
        }
        Ok(())
    }

    fn import_file(&self, file: &Path, kind: Kind, log: &dyn Fn(&str)) -> Result<(), StoreError> {
        if !file.is_file() {
            return Ok(());
        }
        let lines = match read_all_lines(file) {
            Ok(lines) => lines,
            Err(e) => {
                log(&format!("could not read {}: {e}", file.display()));
                return Ok(());
            }
        };
        let mut words: Vec<String> = Vec::new();
        for line in &lines {
            let w = jstr::to_lower_case(line);
            if jstr::length(&w) >= 3 {
                words.push(w);
            }
        }
        if words.is_empty() {
            return Ok(());
        }
        let mut distinct: Vec<&String> = Vec::new();
        let mut seen: HashSet<&String> = HashSet::new();
        for w in &words {
            if seen.insert(w) {
                distinct.push(w);
            }
        }
        let path = absolute(file).display().to_string();
        let inner = &self.inner;
        let mut fresh: Vec<String> = Vec::new();
        let added = inner.ordered(|c, after| {
            fresh.clear();
            // How many more of each word new to the imports the list takes: as many as the file holds, less those it has.
            let mut more: HashMap<&str, i64> = HashMap::new();
            for w in &distinct {
                if c.update(
                    "INSERT INTO filter_word_imports (kind, word) VALUES (?, ?) ON CONFLICT DO NOTHING",
                    &[P::str(kind.key()), P::str(w)],
                )? == 1
                {
                    fresh.push(w.to_string());
                    let rows = c.query(
                        "SELECT count(*) FROM filter_words WHERE kind = ? AND word = ?",
                        &[P::str(kind.key()), P::str(w)],
                    )?;
                    more.insert(w.as_str(), -first_long(&rows)?);
                }
            }
            for w in &words {
                if let Some(n) = more.get_mut(w.as_str()) {
                    *n += 1;
                }
            }
            let mut n: Vec<String> = Vec::new();
            for w in &words {
                if let Some(left) = more.get_mut(w.as_str())
                    && *left > 0
                {
                    n.push(w.clone());
                    *left -= 1;
                }
            }
            for part in n.chunks(IMPORT_CHANGE) {
                let version = bump(c, kind)?;
                change(c, inner.world, kind, &[], part, None, None, &[("file", &path)])?;
                let made =
                    FilterWordsChanged { kind, removed: Vec::new(), added: part.to_vec(), version, world: inner.world };
                inner.send(c, after, made)?;
            }
            Ok(n)
        })?;
        if !fresh.is_empty() {
            let name = &kind.file()[..kind.file().len() - 5];
            log(&format!(
                "Took the {} {name}{} of {path} not taken before into the deployment's store, putting {} line{} on its list; the file is left as it is",
                fresh.len(),
                if fresh.len() == 1 { "" } else { "s" },
                added.len(),
                if added.len() == 1 { "" } else { "s" }
            ));
        }
        Ok(())
    }

    /// No more changes are taken; those asked for are made first.
    pub fn close(&self) {
        self.writer.close();
    }
}

impl Drop for WordLists {
    fn drop(&mut self) {
        self.close();
    }
}

/// `Files.readAllLines`: the file as UTF-8, a malformed byte refused as the decoder refuses it, its lines as
/// `BufferedReader.readLine` ends them; the failure as the `IOException`'s `toString` reads.
fn read_all_lines(file: &Path) -> Result<Vec<String>, String> {
    let bytes = std::fs::read(file).map_err(|e| io_exception(file, &e))?;
    let text = match std::str::from_utf8(&bytes) {
        Ok(text) => text,
        Err(e) => {
            return Err(format!(
                "java.nio.charset.MalformedInputException: Input length = {}",
                e.error_len().unwrap_or(1)
            ));
        }
    };
    Ok(jstr::lines(text).into_iter().map(str::to_string).collect())
}

fn json_list(words: &[String]) -> String {
    let mut b = String::from("[");
    for (i, w) in words.iter().enumerate() {
        b.push_str(if i == 0 { "" } else { ", " });
        b.push_str(&json(w));
    }
    b.push(']');
    b
}

fn json(s: &str) -> String {
    let mut b = String::from("\"");
    for ch in s.chars() {
        match ch {
            '"' => b.push_str("\\\""),
            '\\' => b.push_str("\\\\"),
            _ if (ch as u32) < 0x20 => b.push_str(&format!("\\u{:04x}", ch as u32)),
            _ => b.push(ch),
        }
    }
    b.push('"');
    b
}
