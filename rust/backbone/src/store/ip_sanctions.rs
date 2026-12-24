//! `fastrsc.backbone.store.IpSanctions`: the deployment's IP bans and IP mutes: what every world holds
//! (`ip_sanctions`), for good or until a time, and the hosts kept for good (`ip_sanction_list`), every world's where
//! upstream keeps one world's in its memory and two files (RSCPacketFilter.java:94-140, :198-323), a deliberate
//! deviation (design §2, D-ip-sanctions-shared). A world reads them as it boots and writes them one change at a
//! time, in the order its bans and mutes ask, on a thread of its own. An end is wall time, so every world reads one
//! end for a ban for a while.
//!
//! Every change of a kind (a host's ban or mute, a clear, a reload, a host a data root's file brings) locks the
//! kind's row of `ip_sanction_versions` and bumps its version, so the kind's changes are ordered by their commits,
//! and sends its order, with that version, to every world, the one that made it among them, inside its transaction:
//! on Postgres's bus it is on the bus exactly when it commits; on the memory bus, which has no transaction, it is
//! queued under the row's lock, before the commit, so still in the commits' order. A world applies an order only
//! past the last version of its kind it holds; a world that boots holds the version its load read.

use crate::bus::{ALL_WORLDS, Endpoint, Message};
use crate::database::Database;
use crate::social::wire;
use crate::sql::{Conn, Failure, P, SqlError, get};
use fastrsc_java::string as jstr;
use fastrsc_server::net::packet_filter::{self, Held};
use fastrsc_server::persist::{Completion, StoreError};
use fastrsc_server::social::staff_order::{IpSanctioned, IpSanctionsCleared, IpSanctionsReloaded, Listed, StaffOrder};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::JoinHandle;

const BAN_FILE: &str = "ipbans.txt";
const MUTE_FILE: &str = "ipmutes.txt";

/// What the store's calls need on its writer's thread.
struct Inner {
    db: Database,
    bus: Arc<dyn Endpoint>,
    world: i32,
}

pub struct IpSanctions {
    inner: Arc<Inner>,
    writer: Writer,
}

impl IpSanctions {
    /// `bus`: where every change's order goes, to every world; `world`: the world whose changes these are.
    pub fn new(db: Database, bus: Arc<dyn Endpoint>, world: i32) -> IpSanctions {
        IpSanctions { inner: Arc::new(Inner { db, bus, world }), writer: Writer::new("ip sanctions") }
    }
}

/// The kind's next version, its row locked until the transaction ends, so the kind's changes commit one at a time.
pub(crate) fn bump(c: &mut Conn, mute: bool) -> Result<i64, SqlError> {
    let rows = c.query(
        "UPDATE ip_sanction_versions SET version = version + 1 WHERE kind = ? RETURNING version",
        &[P::str(kind(mute))],
    )?;
    first_long(&rows)
}

/// The kind's version, its row share locked until the transaction ends, so no change of the kind commits meanwhile.
pub(crate) fn version(c: &mut Conn, mute: bool) -> Result<i64, SqlError> {
    let rows = c.query("SELECT version FROM ip_sanction_versions WHERE kind = ? FOR SHARE", &[P::str(kind(mute))])?;
    first_long(&rows)
}

/// `rs.next(); rs.getLong(1)`: the first row's first column, a failure where there is no row.
fn first_long(rows: &[tokio_postgres::Row]) -> Result<i64, SqlError> {
    match rows.first() {
        Some(row) => get::long(row, 1),
        None => Err(SqlError::new(Some("24000"), "ResultSet not positioned properly, perhaps you need to call next.")),
    }
}

impl Inner {
    /// `o` to every world as `c`'s transaction commits, or, on a bus outside the database, into `after` for
    /// [`Inner::ordered`] to post once the commit is answered.
    fn send(&self, c: &mut Conn, after: &mut Vec<Message>, o: StaffOrder) -> Result<(), Failure> {
        let m = order(o)?;
        if !self.bus.post_within(c, &m)? {
            after.push(m);
        }
        Ok(())
    }
}

/// `o` as the message every world takes.
pub fn order(o: StaffOrder) -> Result<Message, StoreError> {
    let body = wire::staff(&wire::Staff { realm: String::new(), order: o })
        .map_err(|e| StoreError::IllegalState(e.to_string()))?;
    Ok(Message::of(ALL_WORLDS, wire::STAFF, body))
}

/// The host held until `until` (wall ms, -1 for good, 0 lifted) as a world's `ipBanHost` or `ipMuteHost` holds it
/// (`PacketFilter`), made outside a world: the kind's version bumped, the list kept for good changed under the
/// world's two tests (a ban for good of a host not held, or held with 0, adds it; a lift of a host held with
/// anything but 0 takes it off) and one more: a ban for good of a host held for a while adds it unless it is listed,
/// so a reload holds it still, a deliberate deviation (design §2, D-sanction-reach). Then the order every world
/// applies, `world` its maker's (0 for none), which the caller sends.
pub fn set(c: &mut Conn, mute: bool, host: &str, until: i64, world: i32) -> Result<IpSanctioned, SqlError> {
    let version = bump(c, mute)?;
    let mut held: Option<i64> = None;
    let rows = c.query(
        "SELECT coalesce(expires_ms, -1) FROM ip_sanctions WHERE kind = ? AND host = ?",
        &[P::str(kind(mute)), P::str(host)],
    )?;
    if let Some(row) = rows.first() {
        held = Some(get::long(row, 1)?);
    }
    let list = if until == -1 {
        let added = add(c, mute, host)?;
        if held.is_none() || held == Some(0) || added { Listed::Added } else { Listed::Untouched }
    } else if until == 0 && held.is_some_and(|h| h != 0) {
        remove(c, mute, host)?;
        Listed::Removed
    } else {
        Listed::Untouched
    };
    hold(c, mute, host, until)?;
    Ok(IpSanctioned { mute, host: host.to_string(), until, list, version, world })
}

/// The hosts of the kind held at wall time `now`, in host order, -1 for good, else the end in wall ms: read only,
/// those ended left for [`held`] to delete.
pub fn holding(c: &mut Conn, mute: bool, now: i64) -> Result<Vec<(String, i64)>, SqlError> {
    let rows = c.query(
        "SELECT host, coalesce(expires_ms, -1) FROM ip_sanctions WHERE kind = ? AND (expires_ms IS NULL OR expires_ms >= ?) ORDER BY host",
        &[P::str(kind(mute)), P::Long(now)],
    )?;
    let mut out = Vec::with_capacity(rows.len());
    for row in &rows {
        out.push((get::string(row, 1)?, get::long(row, 2)?));
    }
    Ok(out)
}

impl Inner {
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

fn kind(mute: bool) -> &'static str {
    if mute { "mute" } else { "ban" }
}

/// The hosts of the kind kept for good, in host order.
pub fn list(c: &mut Conn, mute: bool) -> Result<Vec<String>, SqlError> {
    let rows = c.query("SELECT host FROM ip_sanction_list WHERE kind = ? ORDER BY host", &[P::str(kind(mute))])?;
    rows.iter().map(|row| get::string(row, 1)).collect()
}

/// The hosts of the kind held at wall time `now`, in host order: -1 for good, else the end in wall ms. Those ended
/// before `now` are deleted first.
pub fn held(c: &mut Conn, mute: bool, now: i64) -> Result<Vec<(String, i64)>, SqlError> {
    c.update("DELETE FROM ip_sanctions WHERE kind = ? AND expires_ms < ?", &[P::str(kind(mute)), P::Long(now)])?;
    let rows = c.query(
        "SELECT host, coalesce(expires_ms, -1) FROM ip_sanctions WHERE kind = ? ORDER BY host",
        &[P::str(kind(mute))],
    )?;
    let mut out = Vec::with_capacity(rows.len());
    for row in &rows {
        out.push((get::string(row, 1)?, get::long(row, 2)?));
    }
    Ok(out)
}

/// The host kept for good, where it is not; whether it was added.
pub fn add(c: &mut Conn, mute: bool, host: &str) -> Result<bool, SqlError> {
    Ok(c.update(
        "INSERT INTO ip_sanction_list (kind, host) VALUES (?, ?) ON CONFLICT DO NOTHING",
        &[P::str(kind(mute)), P::str(host)],
    )? == 1)
}

/// The host no longer kept for good; whether it was.
pub fn remove(c: &mut Conn, mute: bool, host: &str) -> Result<bool, SqlError> {
    Ok(c.update("DELETE FROM ip_sanction_list WHERE kind = ? AND host = ?", &[P::str(kind(mute)), P::str(host)])? == 1)
}

/// The host held for good (`until` -1), until the wall time `until`, or (`until` 0) no longer.
pub fn hold(c: &mut Conn, mute: bool, host: &str, until: i64) -> Result<(), SqlError> {
    if until == 0 {
        c.update("DELETE FROM ip_sanctions WHERE kind = ? AND host = ?", &[P::str(kind(mute)), P::str(host)])?;
        return Ok(());
    }
    c.update(
        "INSERT INTO ip_sanctions (kind, host, expires_ms) VALUES (?, ?, ?) ON CONFLICT (kind, host) DO UPDATE SET expires_ms = EXCLUDED.expires_ms",
        &[P::str(kind(mute)), P::str(host), if until == -1 { P::NullLong } else { P::Long(until) }],
    )?;
    Ok(())
}

impl IpSanctions {
    /// The bans (`mute` false) or mutes as a booting world takes them at wall time `now`
    /// (`IpSanctionList.held`). Blocks.
    pub fn held(&self, mute: bool, now: i64) -> Result<Held, StoreError> {
        self.inner.db.tx(|c| {
            let version = version(c, mute)?;
            Ok(Held { held: held(c, mute, now)?, list: list(c, mute)?, version })
        })
    }

    /// How the store holds `host`'s ban (`mute` false) or mute: -1 for good, 0 for none, else its end in wall ms
    /// (`IpSanctionList.stored`). Off the calling thread, in order with the changes.
    pub fn stored(&self, mute: bool, host: &str) -> Completion<i64> {
        let (inner, host) = (self.inner.clone(), host.to_string());
        self.writer.submit(move || {
            inner.db.snapshot(|c| {
                let rows = c.query(
                    "SELECT coalesce(expires_ms, -1) FROM ip_sanctions WHERE kind = ? AND host = ?",
                    &[P::str(kind(mute)), P::str(&host)],
                )?;
                Ok(match rows.first() {
                    Some(row) => get::long(row, 1)?,
                    None => 0,
                })
            })
        })
    }

    /// A ban or mute made, lifted or made for good on a world, as `o` carries it (`IpSanctionList.change`): the
    /// host's hold set or dropped, the list changed as `o.list` says, a hold for good listed whatever it says, and
    /// the change, with the kind's version it took, sent to every world. Off the calling thread; done once the store
    /// has it, in the order asked for.
    pub fn change(&self, o: IpSanctioned) -> Completion<()> {
        let inner = self.inner.clone();
        self.writer.submit(move || {
            inner.ordered(|c, after| {
                let version = bump(c, o.mute)?;
                let mut list = o.list;
                if o.until == -1 {
                    // Every hold for good listed, whatever the world's copy of the list said, as set() lists it: a deliberate deviation (design §2, D-sanction-reach).
                    list = if add(c, o.mute, &o.host)? || list == Listed::Added {
                        Listed::Added
                    } else {
                        Listed::Untouched
                    };
                } else if list == Listed::Removed {
                    remove(c, o.mute, &o.host)?;
                } else if list == Listed::Added {
                    add(c, o.mute, &o.host)?;
                }
                hold(c, o.mute, &o.host, o.until)?;
                let made = IpSanctioned {
                    mute: o.mute,
                    host: o.host.clone(),
                    until: o.until,
                    list,
                    version,
                    world: inner.world,
                };
                inner.send(c, after, StaffOrder::IpSanctioned(made))?;
                Ok(())
            })
        })
    }

    /// `clearAllIpBans` or `clearAllIpMutes` on a world (`IpSanctionList.cleared`): nothing of the kind held, and
    /// every world told as for [`IpSanctions::change`]. In order with the changes.
    pub fn cleared(&self, mute: bool) -> Completion<()> {
        let inner = self.inner.clone();
        self.writer.submit(move || {
            inner.ordered(|c, after| {
                let version = bump(c, mute)?;
                c.update("DELETE FROM ip_sanctions WHERE kind = ?", &[P::str(kind(mute))])?;
                inner.send(c, after, StaffOrder::IpSanctionsCleared(IpSanctionsCleared { mute, version }))?;
                Ok(())
            })
        })
    }

    /// `reloadIpBans` or `reloadIpMutes` on a world (`IpSanctionList.reloaded`): the kind's list held for good, and
    /// nothing else for good, the timed holds kept, every world told as for [`IpSanctions::change`].
    pub fn reloaded(&self, mute: bool) -> Completion<()> {
        let inner = self.inner.clone();
        self.writer.submit(move || {
            inner.ordered(|c, after| {
                let version = bump(c, mute)?;
                // The holds for good made the list's; a timed one stays, a deliberate deviation (design §2, D-sanction-reach).
                c.update("DELETE FROM ip_sanctions WHERE kind = ? AND expires_ms IS NULL", &[P::str(kind(mute))])?;
                c.update(
                    "INSERT INTO ip_sanctions (kind, host, expires_ms) SELECT kind, host, NULL FROM ip_sanction_list WHERE kind = ? ON CONFLICT (kind, host) DO UPDATE SET expires_ms = NULL",
                    &[P::str(kind(mute))],
                )?;
                inner.send(c, after, StaffOrder::IpSanctionsReloaded(IpSanctionsReloaded { mute, version }))?;
                Ok(())
            })
        })
    }

    /// A data root's `ipbans.txt` and `ipmutes.txt`, an upstream world's or a world on its own's, taken into the
    /// store: each line a host for good, trimmed as upstream reads it (RSCPacketFilter.java:107-109), an empty one
    /// passed over. Each host of a file is taken once (`ip_sanction_imports`): a host a staff command has lifted
    /// since, or one the operator takes off the file, stays as the store has it, and a host added to the file is
    /// taken at the next boot. A host new to the list is held for good, and every world told as of a change. The
    /// files are left as they are, and a world of a deployment makes none. A file that cannot be read is logged and
    /// passed over.
    pub fn import_files(&self, data_root: &Path, log: &dyn Fn(&str)) -> Result<(), StoreError> {
        self.import_file(&data_root.join(BAN_FILE), false, log)?;
        self.import_file(&data_root.join(MUTE_FILE), true, log)
    }

    fn import_file(&self, file: &Path, mute: bool, log: &dyn Fn(&str)) -> Result<(), StoreError> {
        if !file.is_file() {
            return Ok(());
        }
        let bytes = match std::fs::read(file) {
            Ok(bytes) => bytes,
            Err(e) => {
                log(&format!("could not read {}: {}", file.display(), io_exception(file, &e)));
                return Ok(());
            }
        };
        // `Charset.defaultCharset()`, UTF-8.
        let text = jstr::decode_utf8(&bytes);
        let mut hosts: Vec<String> = Vec::new();
        let mut seen: HashSet<String> = HashSet::new();
        for line in split_lines(&text) {
            if !jstr::is_blank(line) {
                let host = jstr::trim(line).to_string();
                if seen.insert(host.clone()) {
                    hosts.push(host);
                }
            }
        }
        if hosts.is_empty() {
            return Ok(());
        }
        let inner = &self.inner;
        let mut fresh: Vec<String> = Vec::new();
        let added = inner.ordered(|c, after| {
            fresh.clear();
            let mut n = Vec::new();
            for host in &hosts {
                if c.update(
                    "INSERT INTO ip_sanction_imports (kind, host) VALUES (?, ?) ON CONFLICT DO NOTHING",
                    &[P::str(kind(mute)), P::str(host)],
                )? == 1
                {
                    fresh.push(host.clone());
                    // Held by its key, as a world holds a line it reads, a deliberate deviation (design §2, D-ipv6-sanction-prefix).
                    let held = packet_filter::key(host);
                    if add(c, mute, &held)? {
                        hold(c, mute, &held, -1)?;
                        let version = bump(c, mute)?;
                        let made = IpSanctioned {
                            mute,
                            host: held.clone(),
                            until: -1,
                            list: Listed::Added,
                            version,
                            world: inner.world,
                        };
                        inner.send(c, after, StaffOrder::IpSanctioned(made))?;
                        n.push(held);
                    }
                }
            }
            Ok(n)
        })?;
        if !fresh.is_empty() {
            log(&format!(
                "Took the {} IP {}{} of {} not taken before into the deployment's store, {} of them new to it; the file is left as it is",
                fresh.len(),
                kind(mute),
                if fresh.len() == 1 { "" } else { "s" },
                absolute(file).display(),
                added.len()
            ));
        }
        Ok(())
    }

    /// No more changes are taken; those asked for are made first.
    pub fn close(&self) {
        self.writer.close();
    }
}

impl Drop for IpSanctions {
    fn drop(&mut self) {
        self.close();
    }
}

/// `String.split("\\R")`'s pieces: a line ends at `\r\n` or at any one of `\n`, `\u000B`, `\u000C`, `\r`, `\u0085`,
/// `\u2028` and `\u2029`. The empty pieces at the end, which `split` drops, are kept: the caller passes blank ones
/// over.
fn split_lines(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut from = 0;
    let mut chars = text.char_indices().peekable();
    while let Some((at, ch)) = chars.next() {
        if matches!(ch, '\n' | '\u{000B}' | '\u{000C}' | '\r' | '\u{0085}' | '\u{2028}' | '\u{2029}') {
            out.push(&text[from..at]);
            let mut end = at + ch.len_utf8();
            if ch == '\r' && chars.peek().is_some_and(|&(_, next)| next == '\n') {
                chars.next();
                end += 1;
            }
            from = end;
        }
    }
    out.push(&text[from..]);
    out
}

/// `Path.toAbsolutePath`: a relative path resolved against the working directory, nothing else changed.
pub(crate) fn absolute(file: &Path) -> PathBuf {
    if file.is_absolute() {
        return file.to_path_buf();
    }
    match std::env::current_dir() {
        Ok(dir) => dir.join(file),
        Err(_) => file.to_path_buf(),
    }
}

/// The `IOException` a read of `file` throws for `e`, as its `toString` reads: the JDK's own classes for a file gone
/// or not readable, its message otherwise.
pub(crate) fn io_exception(file: &Path, e: &std::io::Error) -> String {
    match e.kind() {
        std::io::ErrorKind::NotFound => format!("java.nio.file.NoSuchFileException: {}", file.display()),
        std::io::ErrorKind::PermissionDenied => format!("java.nio.file.AccessDeniedException: {}", file.display()),
        _ => format!("java.io.IOException: {e}"),
    }
}

// ---- the writer ----

type Job = Box<dyn FnOnce() + Send>;

/// `Executors.newSingleThreadExecutor`: one thread, started at the first call, that runs the calls in the order they
/// were asked for; closed, it takes no more and waits for those asked for.
pub(crate) struct Writer {
    name: String,
    state: Mutex<WriterState>,
}

struct WriterState {
    queue: Option<Sender<Job>>,
    thread: Option<JoinHandle<()>>,
    closed: bool,
}

fn locked(m: &Mutex<WriterState>) -> MutexGuard<'_, WriterState> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl Writer {
    pub(crate) fn new(name: &str) -> Writer {
        Writer { name: name.to_string(), state: Mutex::new(WriterState { queue: None, thread: None, closed: false }) }
    }

    /// `work` run on the writer's thread, after every call asked for before it; a call asked of a closed writer is
    /// refused.
    pub(crate) fn submit<T: Send + 'static>(
        &self,
        work: impl FnOnce() -> Result<T, StoreError> + Send + 'static,
    ) -> Completion<T> {
        let mut state = locked(&self.state);
        if state.closed {
            return Completion::failed(StoreError::Rejected(format!("{} closed", self.name)));
        }
        if state.queue.is_none() {
            let (send, receive) = channel::<Job>();
            let thread = std::thread::Builder::new().name(self.name.clone()).spawn(move || {
                while let Ok(job) = receive.recv() {
                    job();
                }
            });
            match thread {
                Ok(thread) => {
                    state.queue = Some(send);
                    state.thread = Some(thread);
                }
                Err(e) => {
                    return Completion::failed(StoreError::IllegalState(format!("no thread for {}: {e}", self.name)));
                }
            }
        }
        let (done, out) = Completion::pair();
        let job: Job = Box::new(move || done.complete(work()));
        if let Some(queue) = &state.queue
            && queue.send(job).is_err()
        {
            return Completion::failed(StoreError::Rejected(format!("{} closed", self.name)));
        }
        out
    }

    /// `ExecutorService.close`: no more calls taken, and those asked for run before it returns.
    pub(crate) fn close(&self) {
        let thread = {
            let mut state = locked(&self.state);
            state.closed = true;
            state.queue = None;
            state.thread.take()
        };
        if let Some(thread) = thread
            && thread.thread().id() != std::thread::current().id()
        {
            let _ = thread.join();
        }
    }
}
