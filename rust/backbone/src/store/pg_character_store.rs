//! `fastrsc.backbone.store.PgCharacterStore`: one world's characters in the deployment's Postgres
//! (docs/schema.md §2.2).
//!
//! Each call about a character runs on one of the store's lanes, chosen by the username's hash, so one character's
//! calls run in the order they were made; a group's saves commit in one transaction. The login's read is one
//! statement; a claim is one statement after it. A character's row is written only where its holder is the epoch
//! this world claimed and its save sequence the image's.
//!
//! Not here, each a seam where the store would reach it: the bus (an account or a character made is told to no
//! other world), the account changes' lane (renames, bans, mutes, the security rows), the staff edits a save
//! carries, and the offline writes of a stored character.

use crate::bus::Message;
use crate::database::{Database, Line, Own};
use crate::deployment::{Node, seconds};
use crate::outage::Outage;
use crate::social::wire as social_wire;
use crate::sql::{Conn, Failure, P, SqlError, get};
use crate::store::account_rows;
use crate::store::auction_ops::{self, AuctionOps, Refused};
use crate::store::cache_keys::CacheKeys;
use crate::store::character_rows::{self as rows, Account, Batch, Stored};
use crate::store::hosted_memory_rows;
use crate::store::security_rows;
use crate::store::session_token_rows as tokens;
use crate::store::staff_edit_rows;
use fastrsc_java::map::HashMap as JavaHashMap;
use fastrsc_prelogin::usernames::username_to_hash;
use fastrsc_server::market::auction_store::{self as market, AuctionStore};
use fastrsc_server::model::player::player::BANK_PRESETS;
use fastrsc_server::model::player::player_cache::CacheValue;
use fastrsc_server::persist::character_row::{Slot, cache_text, cache_type};
use fastrsc_server::persist::character_store::{
    self as api, Asked, AuditBarrier, CharacterStore, ContactDetails, ForLogin, ForRecovery, FormerNameChange,
    FormerNameLogin, LoginData, NoAudit, Recovery, SecurityChange, ToSave, TokenKind, with_slots,
};
use fastrsc_server::persist::hosted_memory;
use fastrsc_server::persist::socials::{self, Socials, SocialsAt};
use fastrsc_server::persist::{
    CacheMap, CharacterRow, Completer, Completion, Counts, Handover, JavaKey, NewCharacter, RowRef, Settings,
    StoreError,
};
use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::Instant;

/// A new character's tile and skills, as a registration here makes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RealmDefaults {
    pub x: i32,
    pub y: i32,
    pub level: Vec<i32>,
    pub xp: Vec<i32>,
}

fn locked<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Something that happens once, which any number wait for.
struct Latch {
    done: Mutex<bool>,
    changed: Condvar,
}

impl Latch {
    fn new() -> Arc<Latch> {
        Arc::new(Latch { done: Mutex::new(false), changed: Condvar::new() })
    }

    fn complete(&self) {
        *locked(&self.done) = true;
        self.changed.notify_all();
    }

    fn is_done(&self) -> bool {
        *locked(&self.done)
    }

    fn join(&self) {
        let mut done = locked(&self.done);
        while !*done {
            done = self.changed.wait(done).unwrap_or_else(|e| e.into_inner());
        }
    }
}

/// A session this world holds: lane-confined after the claim.
struct Held {
    account: i64,
    hash: i64,
    epoch: i64,
    image: RowRef,
    /// The character's save sequence as `image` stands in the database.
    seq: i64,
    /// The commit of the last group asked to write the character; none before any. Its later writes wait for it.
    pending: Option<Arc<Latch>>,
    /// Since the character's last answered commit, the database went out of reach at one or more commits, each
    /// with its outcome unknown: the save sequence the last of them would have left (-1 for none), and the
    /// hand-overs stored if it landed and if it did not. Each such commit wrote against the sequence it found, so
    /// the sequence the next write finds tells which; the hand-overs stored then, which the world asks again, are
    /// not written again, however many commits in a row went unanswered.
    unsure_seq: i64,
    /// The save sequences those of them that were a final save's, its session's release in it, would have left.
    unsure_releases: HashSet<i64>,
    unsure_if_landed: Vec<Handover>,
    unsure_if_not: Vec<Handover>,
    /// The other characters of the cluster it was last written with in a group whose transaction met the database
    /// out of reach, so may or may not have landed; empty when none. Until a transaction holding all of them
    /// commits, it is written only in one, and so is every character of a cluster written with it.
    together: HashSet<i64>,
    /// The SHA-256 of the login token whose login this claim is, none for a password's: its logout keeps it open.
    token: Option<Vec<u8>>,
}

type HeldRef = Arc<Mutex<Held>>;

fn held_of(account: i64, hash: i64, epoch: i64, image: RowRef, seq: i64) -> Held {
    Held {
        account,
        hash,
        epoch,
        image,
        seq,
        pending: None,
        unsure_seq: -1,
        unsure_releases: HashSet::new(),
        unsure_if_landed: Vec::new(),
        unsure_if_not: Vec::new(),
        together: HashSet::new(),
        token: None,
    }
}

/// The most writes one transaction commits.
const MOST_WRITES: usize = 256;
const SEEN: usize = 256;

/// What a write makes of the character as last written.
enum Edit {
    /// A save: the row as the world has it.
    Row(RowRef),
    With(Box<dyn Fn(&CharacterRow) -> CharacterRow + Send>),
}

/// A held character's write: what it makes of the character as last written, and whether it ends with the session
/// released.
struct Write {
    id: i64,
    change: Edit,
    release: bool,
    /// The autosave interval's save alone, which may commit without waiting for the log's flush.
    periodic: bool,
    /// The character's username hash, which names its lane.
    hash: i64,
    /// What the character took from others, to keep in the transaction that writes it.
    handovers: Vec<Handover>,
    /// The staff edits its save carries, to mark made in the transaction that writes it.
    staff_edits: Vec<fastrsc_server::persist::StaffEditDone>,
    /// What of a hosted bot's memory changed, written in the transaction that writes the character; none for none.
    hosted: Option<hosted_memory::Saved>,
    /// The cluster of linked characters it is written with, within its group; 0 for none (`ToSave.joint`).
    joint: i64,
    /// The audit log's flush when it was asked for, which its commit waits for; 0 for none.
    audit_flush: i64,
    /// The commit of the character's group queued before this write, which a write alone waits for; taken when the
    /// write is queued, as a group queued after it waits for it in turn.
    after: Option<Arc<Latch>>,
    /// The fields a write alone sets, for which a later write alone of them takes its place while it is queued
    /// ([`Lane::submit`]); none for a save.
    alone: Option<Alone>,
    done: Option<Completer<()>>,
    /// Once the commit that wrote it is in the log on disk; failed once that can no longer be known.
    durable: Option<Completer<()>>,
    /// The answers of the later writes alone it took on ([`Write::take_on`]), given as its own.
    taken_done: Vec<Completer<()>>,
    taken_durable: Vec<Completer<()>>,
}

/// What of a held character a write alone sets, each kind fields no other kind sets: a later write of a kind sets
/// every field an earlier one of it set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Alone {
    Stamp,
    Cache,
    MaxSkill(i32),
}

impl Write {
    fn new(id: i64, change: Edit, release: bool) -> (Write, Completion<()>, Completion<()>) {
        let (done, done_read) = Completion::pair();
        let (durable, durable_read) = Completion::pair();
        let w = Write {
            id,
            change,
            release,
            periodic: false,
            hash: 0,
            handovers: Vec::new(),
            staff_edits: Vec::new(),
            hosted: None,
            joint: 0,
            audit_flush: 0,
            after: None,
            alone: None,
            done: Some(done),
            durable: Some(durable),
            taken_done: Vec::new(),
            taken_durable: Vec::new(),
        };
        (w, done_read, durable_read)
    }

    fn is_done(&self) -> bool {
        self.done.is_none()
    }

    /// `later`, a write alone of the same kind asked after this one, in this one's place: its fields as `later`
    /// sets them, and its answer this one's.
    fn take_on(&mut self, mut later: Write) {
        self.change = later.change;
        self.taken_done.extend(later.done.take());
        self.taken_done.append(&mut later.taken_done);
        self.taken_durable.extend(later.durable.take());
        self.taken_durable.append(&mut later.taken_durable);
    }

    /// The answers of its durability, its own and those of the writes it took on.
    fn durables(&mut self) -> Vec<Completer<()>> {
        let mut all: Vec<Completer<()>> = self.durable.take().into_iter().collect();
        all.append(&mut self.taken_durable);
        all
    }

    /// Committed; durable at once when its commit waited for the log, else once the lane finds the log holds it.
    fn succeed(&mut self, waited: bool) {
        if waited {
            for durable in self.durables() {
                durable.complete(Ok(()));
            }
        }
        for done in self.taken_done.drain(..) {
            done.complete(Ok(()));
        }
        if let Some(done) = self.done.take() {
            done.complete(Ok(()));
        }
    }

    fn fail(&mut self, e: &StoreError) {
        for durable in self.durables() {
            durable.complete(Err(e.clone()));
        }
        for done in self.taken_done.drain(..) {
            done.complete(Err(e.clone()));
        }
        if let Some(done) = self.done.take() {
            done.complete(Err(e.clone()));
        }
    }
}

/// An auction house operation asked with its group's writes, and where its answer goes.
struct OpAsked {
    op: market::Op,
    answer: Completer<Result<market::Answer, market::Failed>>,
}

impl OpAsked {
    fn fail(self, e: StoreError) {
        self.answer.complete(Ok(Err(market::Failed::Store(e))));
    }
}

/// Writes that commit in one transaction of their own: a group's saves,
/// a deliberate deviation (design §2, D-joint-saves), or an auction house operation with its character. It runs on the lowest of its characters' lanes once every
/// other lane of theirs has reached the marker queued with it, so each character's earlier writes are done; a later
/// write of one of its characters waits for the group's commit (`Held.pending`), and no other character's does. A
/// group and its markers are queued by one thread at once, and whatever waits, waits for something queued before
/// it, so no two lanes wait on each other.
struct Group {
    writes: Vec<Write>,
    /// An auction house operation with its characters' writes, the first its player's.
    op: Option<OpAsked>,
    /// What the group waits for: its markers reached, and the earlier groups of its characters committed.
    before: Vec<Arc<Latch>>,
    committed: Arc<Latch>,
}

enum Task {
    /// Any call but a held character's write.
    Call(Box<dyn FnOnce() + Send>),
    Write(Box<Write>),
    Group(Group),
}

/// A commit that did not wait for the log, its writes not yet known durable: the count of connections its lane had
/// opened when it committed, and the log's insert position read on that connection after it, -1 before one is
/// read.
struct Lazy {
    writes: Vec<Completer<()>>,
    opened: u64,
    mark: i64,
}

struct Queue {
    tasks: VecDeque<Task>,
    closing: bool,
    /// How many tasks the lane has taken: a queued task's number less this is its place in `tasks`.
    taken: u64,
    /// The numbers of each character's queued writes alone, by kind, of those queued after its last other task here.
    alone: HashMap<i64, Vec<(Alone, u64)>>,
}

/// A queue holding more than this many tasks lets its room go once it has emptied: a spike's room is not kept.
const KEPT_ROOM: usize = 1024;

impl Queue {
    fn new() -> Queue {
        Queue { tasks: VecDeque::new(), closing: false, taken: 0, alone: HashMap::new() }
    }

    /// `task` queued, or a write alone taken on by the queued write alone of its kind and character, which then sets
    /// what `task` sets. That write is the character's last task queued here and waits for the same group, so
    /// what it writes in its place is what the two would have left, in the order they were asked. A character's
    /// other task, a save or a group's, or a group's marker ([`Lane::submit_naming`]), comes after its writes alone
    /// queued before it.
    fn push(&mut self, task: Task) {
        let number = self.taken + self.tasks.len() as u64;
        match &task {
            Task::Write(w) => match w.alone {
                Some(kind) => {
                    let id = w.id;
                    let Task::Write(w) = task else { unreachable!("matched as a write") };
                    let Some(w) = self.take_on(w, kind) else { return };
                    self.tasks.push_back(Task::Write(w));
                    let queued = self.alone.entry(id).or_default();
                    queued.retain(|q| q.0 != kind);
                    queued.push((kind, number));
                    return;
                }
                None => self.forget(&[w.id]),
            },
            Task::Group(g) => {
                let ids: Vec<i64> = g.writes.iter().map(|w| w.id).collect();
                self.forget(&ids);
            }
            Task::Call(_) => {}
        }
        self.tasks.push_back(task);
    }

    /// `w` taken on by the queued write alone of `kind` of its character, if there is one; else `w` as it was.
    fn take_on(&mut self, w: Box<Write>, kind: Alone) -> Option<Box<Write>> {
        let Some(&(_, number)) = self.alone.get(&w.id).and_then(|q| q.iter().find(|q| q.0 == kind)) else {
            return Some(w);
        };
        let Some(Task::Write(queued)) = self.tasks.get_mut((number - self.taken) as usize) else {
            unreachable!("a write alone named queued is in the queue");
        };
        let same_group = match (&queued.after, &w.after) {
            (None, None) => true,
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            _ => false,
        };
        if queued.id != w.id || !same_group {
            return Some(w);
        }
        queued.take_on(*w);
        None
    }

    /// The writes alone queued of `ids` are no more taken on: a task of theirs is queued after them.
    fn forget(&mut self, ids: &[i64]) {
        for id in ids {
            self.alone.remove(id);
        }
    }

    /// The task at the queue's head, taken; the queue's room let go once a spike has emptied it.
    fn pop(&mut self) -> Option<Task> {
        let task = self.tasks.pop_front()?;
        let number = self.taken;
        self.taken += 1;
        if let Task::Write(w) = &task
            && let Some(kind) = w.alone
            && let Some(queued) = self.alone.get_mut(&w.id)
        {
            queued.retain(|q| *q != (kind, number));
            if queued.is_empty() {
                self.alone.remove(&w.id);
            }
        }
        if self.tasks.is_empty() && self.tasks.capacity() > KEPT_ROOM {
            self.tasks = VecDeque::new();
        }
        if self.alone.is_empty() && self.alone.capacity() > KEPT_ROOM {
            self.alone = HashMap::new();
        }
        Some(task)
    }
}

/// One thread taking its queue in order. A run of writes at the queue's head, as many as are waiting there, commits
/// in one transaction (`commit`): writes that arrive while a commit waits on the log's flush share the next one.
struct Lane {
    name: String,
    queue: Mutex<Queue>,
    more: Condvar,
    thread: Mutex<Option<JoinHandle<()>>>,
    /// The lane's writes' connection, its own: a write may wait on a row another world's work holds, so no other
    /// world's calls wait behind it.
    line: Arc<Line>,
    /// The lazy commits on this lane not yet known durable, in commit order.
    unflushed: Mutex<VecDeque<Lazy>>,
    /// Whether `unflushed` holds any, for the beat's thread; and whether a reading of the log is queued.
    any_lazy: AtomicBool,
    reading: AtomicBool,
}

impl Lane {
    /// `lazy`: whether the connection's transactions commit without waiting for the flush unless they say
    /// otherwise: a save lane's, whose common transaction is an autosave (docs/schema.md §2.4).
    fn new(db: &Database, name: String, lazy: bool) -> Arc<Lane> {
        let line = db.line(&name, if lazy { Some("SET synchronous_commit = off") } else { None });
        Arc::new(Lane {
            name,
            queue: Mutex::new(Queue::new()),
            more: Condvar::new(),
            thread: Mutex::new(None),
            line,
            unflushed: Mutex::new(VecDeque::new()),
            any_lazy: AtomicBool::new(false),
            reading: AtomicBool::new(false),
        })
    }

    fn closed(&self) -> StoreError {
        StoreError::Rejected(format!("{} is closed", self.name))
    }

    /// Fails as `submit` would on a lane let go, queueing nothing.
    fn refuse_if_closed(&self) -> Result<(), StoreError> {
        if locked(&self.queue).closing { Err(self.closed()) } else { Ok(()) }
    }

    /// Queues `tasks` together, so a run of writes among them is taken at once ([`Queue::push`]).
    fn submit(&self, tasks: Vec<Task>) -> Result<(), StoreError> {
        self.submit_naming(tasks, &[])
    }

    /// [`Lane::submit`], the tasks about the characters `names` as well: a group's marker.
    fn submit_naming(&self, tasks: Vec<Task>, names: &[i64]) -> Result<(), StoreError> {
        let mut queue = locked(&self.queue);
        if queue.closing {
            return Err(self.closed());
        }
        queue.forget(names);
        for task in tasks {
            queue.push(task);
        }
        self.more.notify_one();
        Ok(())
    }

    /// How many tasks are queued.
    fn depth(&self) -> usize {
        locked(&self.queue).tasks.len()
    }

    /// Takes the queue until the lane is let go. A task that panics is a programming bug: what it held is answered
    /// as failed (its completers dropped), the world fails fast ([`Node::bug`]), and the lane goes on with the tasks
    /// after it, the stop's final saves among them, as Java's lane goes on past a write that threw
    /// (PgCharacterStore.java:506-560).
    fn run(self: &Arc<Lane>, store: &Arc<Shared>) {
        loop {
            let head;
            let mut writes: Vec<Write> = Vec::new();
            {
                let mut queue = locked(&self.queue);
                while queue.tasks.is_empty() {
                    if queue.closing {
                        return;
                    }
                    queue = self.more.wait(queue).unwrap_or_else(|e| e.into_inner());
                }
                match queue.pop().expect("not empty") {
                    Task::Write(w) => {
                        writes.push(*w);
                        while writes.len() < MOST_WRITES && matches!(queue.tasks.front(), Some(Task::Write(_))) {
                            if let Some(Task::Write(next)) = queue.pop() {
                                writes.push(*next);
                            }
                        }
                        head = None;
                    }
                    other => head = Some(other),
                }
            }
            let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| match head {
                Some(Task::Call(call)) => call(),
                Some(Task::Group(g)) => {
                    for before in &g.before {
                        before.join();
                    }
                    store.write(self, g.writes, true, g.op);
                    g.committed.complete();
                }
                _ => store.write(self, writes, false, None),
            }));
            if let Err(panic) = ran {
                store.node.bug(format!("a panic on {}: {}", self.name, fastrsc_server::fault::panic_message(&*panic)));
            }
        }
    }

    /// A commit that did not wait for the log answered `writes`, on `line` as it now is.
    fn committed_lazily(&self, line: &Own, writes: Vec<Completer<()>>) {
        locked(&self.unflushed).push_back(Lazy { writes, opened: line.opened(), mark: -1 });
        self.any_lazy.store(true, Ordering::SeqCst);
    }

    /// A commit that waited for the log and wrote returned on `line`: each lazy commit before it on the same
    /// connection is durable, since the log is written in order. One on a connection since given up may have been
    /// lost with the run of the server that ended it, and is never known durable.
    fn committed_durably(&self, line: &Own) {
        let mut unflushed = locked(&self.unflushed);
        while let Some(l) = unflushed.pop_front() {
            let known = l.opened == line.opened();
            durable(l, known);
        }
        if unflushed.capacity() > KEPT_ROOM {
            *unflushed = VecDeque::new();
        }
        self.any_lazy.store(false, Ordering::SeqCst);
    }

    /// After a beat, with lazy commits waiting: the log's insert and flush positions read on `line`. A lazy commit
    /// marked at an earlier reading on the same connection, with the insert position then, which its commit came
    /// before, is durable once the flush has passed that mark; the others take this reading's insert position as
    /// their mark.
    fn read_log(&self) -> Result<(), StoreError> {
        if locked(&self.unflushed).is_empty() {
            return Ok(());
        }
        let mut line = self.line.lock();
        let at = line.auto_commit(|c| {
            let rows = c.query(
                "SELECT pg_current_wal_insert_lsn() - '0/0'::pg_lsn, pg_current_wal_flush_lsn() - '0/0'::pg_lsn",
                &[],
            )?;
            Ok((get::long(&rows[0], 1)?, get::long(&rows[0], 2)?))
        })?;
        let opened = line.opened();
        let mut unflushed = locked(&self.unflushed);
        let mut kept = VecDeque::new();
        while let Some(mut l) = unflushed.pop_front() {
            if l.opened != opened || l.mark >= 0 && l.mark <= at.1 {
                let known = l.opened == opened;
                durable(l, known);
            } else {
                if l.mark < 0 {
                    l.mark = at.0;
                }
                kept.push_back(l);
            }
        }
        *unflushed = kept;
        self.any_lazy.store(!unflushed.is_empty(), Ordering::SeqCst);
        Ok(())
    }

    /// Lets the lane go once every call already queued has run.
    fn close(&self) {
        {
            let mut queue = locked(&self.queue);
            queue.closing = true;
            self.more.notify_one();
        }
        if let Some(thread) = locked(&self.thread).take() {
            // A lane that panicked has failed what it held: there is nothing more of it to wait for.
            let _ = thread.join();
        }
        let mut unflushed = locked(&self.unflushed);
        while let Some(l) = unflushed.pop_front() {
            durable(l, false);
        }
        drop(unflushed);
        self.line.lock().close();
    }
}

/// `l`'s writes durable, or, when `known` is false, never known to be.
fn durable(l: Lazy, known: bool) {
    for w in l.writes {
        w.complete(if known {
            Ok(())
        } else {
            Err(StoreError::IllegalState(
                "a commit that did not wait for the log, on a connection given up since: a crash of the database may have lost it"
                    .to_string(),
            ))
        });
    }
}

/// A login read's character and the session it saw: the epoch, whether no world held it, the save sequence.
struct Seen {
    row: RowRef,
    epoch: i64,
    free: bool,
    seq: i64,
}

/// A login read's character and the SHA-256 of the login token that opened it.
struct Opened {
    row: RowRef,
    token: Vec<u8>,
}

/// What the logins' lane alone touches.
struct Logins {
    /// The logins' connection, its own: no save waits ahead of a login, nor takes its connection, and a claim that
    /// waits on another world's row holds up no other world's logins.
    line: Arc<Line>,
    /// The sessions as the login lane's login reads saw them, oldest first, for the claims that follow. A world
    /// reads the logins of its lane ahead of their claims, which come in the order of the reads, so a claim lets go
    /// of the reads before its own, whose logins were refused or read again; at most [`SEEN`] are kept.
    seen: VecDeque<Seen>,
    /// The login reads a login token opened, oldest first, for the claims that follow, as `seen` keeps the reads;
    /// at most [`SEEN`].
    opened: VecDeque<Opened>,
}

/// An account as one read sees it: the account, its character's session in this realm (epoch -1 without a row), its
/// socials, and its character in this realm, none without one.
struct Read {
    account: Account,
    session_epoch: i64,
    session_free: bool,
    stored: Option<Stored>,
    token: bool,
}

const READ_SESSION: usize = rows::ACCOUNT_COLUMN_COUNT + 1;
const READ_CHARACTER: usize = READ_SESSION + 2;
const READ_FRIENDS: usize = READ_CHARACTER + rows::COLUMN_COUNT;
const READ_IGNORES: usize = READ_FRIENDS + 3;
const READ_PRESETS: usize = READ_IGNORES + 2;
const READ_RECOVERY_CHANGE: usize = READ_PRESETS + 6;
const READ_TOKEN: usize = READ_RECOVERY_CHANGE + 1;

/// `image` with its account's friends, ignores, four stored privacy settings and waiting delayed ignores as they stand
/// at the bus's head: the stored ones and every change to them on the bus after the place they hold, made in the bus's
/// order, all read in one snapshot, a deliberate deviation (design §2, D-socials-every-realm). The bus commits its
/// messages in the order of their ids, so the snapshot holds every change up to its head; those of a partition the
/// prune has dropped are in `bus_socials`, which the prune fills in the transaction that drops it.
fn socials_now(c: &mut Conn, account: i64, image: &CharacterRow) -> Result<CharacterRow, Failure> {
    let found = c.query(
        &format!(
            "SELECT a.socials_version, a.block_chat, a.block_private, a.block_trade, a.block_duel, a.delayed_ignores, fr.h, fr.n, fr.f, ig.h, ig.f, h.last_id, m.body FROM accounts a CROSS JOIN bus_head h {} LEFT JOIN LATERAL (SELECT id, body FROM bus_messages WHERE kind = 15 AND substring(body FROM 1 FOR 8) = int8send(a.username_hash) AND id > a.socials_version UNION ALL SELECT id, body FROM bus_socials WHERE account_id = a.id AND id > a.socials_version) m ON true WHERE a.id = ? ORDER BY m.id",
            rows::SOCIALS
        ),
        &[P::Long(account)],
    )?;
    let Some(first) = found.first() else {
        return Err(illegal(format!("no account {account} under its claim")));
    };
    let mut row = image.clone();
    row.friends = rows::friends(first, 7)?;
    row.ignores = rows::ignores(first, 10)?;
    row.settings.block_chat = get::int(first, 2)?;
    row.settings.block_private = get::int(first, 3)?;
    row.settings.block_trade = get::int(first, 4)?;
    row.settings.block_duel = get::int(first, 5)?;
    if get::long(first, 1)? > 0 {
        let key = JavaKey(socials::DELAYED_IGNORES_KEPT.to_string());
        match get::string(first, 6)? {
            kept if kept.is_empty() => row.cache.remove(&key),
            kept => row.cache.insert(key, CacheValue::Str(kept)),
        };
    }
    // With no change on the bus, the stored lists in their stored order.
    let mut changes = Vec::new();
    for rs in &found {
        if let Some(body) = get::bytes(rs, 13)? {
            changes.push(body);
        }
    }
    if !changes.is_empty() {
        let mut now = Socials::of(&row);
        for body in &changes {
            let (_, _, change) = social_wire::read_socials(body)
                .map_err(|e| illegal(format!("a change to the socials of account {account} the bus holds: {e}")))?;
            // A delayed ignore due comes off as the player's join takes it.
            now.apply(&change, i64::MIN);
        }
        now.put(&mut row);
    }
    row.socials = SocialsAt::At(get::long(first, 12)?);
    Ok(row)
}

/// Every row of an account in one statement, one snapshot: the account, its session, its character in the realm
/// with its bank and presets, its friends and ignores gathered into arrays in the order a login puts them back,
/// when its pending recovery change was asked (its primary key's row), and whether the login token its first
/// parameter is the SHA-256 of opens it here ([`tokens::opens`]; null asks for none). Without its `WHERE`.
fn read_from() -> String {
    format!(
        "SELECT {}, se.epoch, se.world IS NULL, {}, fr.h, fr.n, fr.f, ig.h, ig.f, ps.ps, ps.ct, ps.sl, ps.id, ps.am, ps.nt, (SELECT r.set_ws FROM account_recovery r WHERE r.account_id = a.id AND r.pending), {} FROM {} LEFT JOIN characters c ON c.account_id = a.id AND c.realm = ? LEFT JOIN game_sessions se ON se.account_id = a.id AND se.realm = c.realm LEFT JOIN character_banks b ON b.character_id = c.id {} {}",
        rows::ACCOUNT_COLUMNS,
        rows::COLUMNS,
        tokens::opens(),
        rows::ACCOUNTS,
        rows::SOCIALS,
        rows::PRESETS
    )
}

fn read_sql() -> String {
    format!("{} WHERE lower(a.username) = lower(?)", read_from())
}

/// The read of the account of the character by its id: a rename on the account lane does not move it.
fn read_by_id_sql() -> String {
    format!("{} WHERE a.id = (SELECT account_id FROM characters WHERE id = ?)", read_from())
}

fn read_with(c: &mut Conn, sql: &str, params: &[P], keys: &CacheKeys) -> Result<Option<Read>, Failure> {
    let found = c.query(sql, params)?;
    let Some(rs) = found.first() else {
        return Ok(None);
    };
    let account = Account::read(rs, 1)?;
    let epoch = if get::is_null(rs, READ_SESSION)? { -1 } else { get::long(rs, READ_SESSION)? };
    let free = get::bool(rs, READ_SESSION + 1)?;
    let friends = rows::friends(rs, READ_FRIENDS)?;
    let ignores = rows::ignores(rs, READ_IGNORES)?;
    let stored = if get::is_null(rs, READ_CHARACTER)? {
        None
    } else {
        Some(rows::character(
            c,
            rs,
            READ_CHARACTER,
            &account,
            friends,
            ignores,
            READ_PRESETS,
            get::long(rs, READ_RECOVERY_CHANGE)?,
            keys,
        )?)
    };
    Ok(Some(Read { account, session_epoch: epoch, session_free: free, stored, token: get::bool(rs, READ_TOKEN)? }))
}

fn read_account(
    c: &mut Conn,
    realm: i16,
    username: &str,
    token: Option<&[u8]>,
    hosted: bool,
    keys: &CacheKeys,
) -> Result<Option<Read>, Failure> {
    read_with(
        c,
        &read_sql(),
        &[P::Bytes(token.map(<[u8]>::to_vec)), P::Bool(hosted), P::Short(realm), P::str(username)],
        keys,
    )
}

/// `username`'s character in `realm` as a login reads it, none without one.
pub fn read_character(
    c: &mut Conn,
    realm: i16,
    username: &str,
    keys: &CacheKeys,
) -> Result<Option<CharacterRow>, Failure> {
    Ok(read_account(c, realm, username, None, false, keys)?.and_then(|r| r.stored).map(|s| s.row))
}

/// The id of the realm named `realm`.
pub fn realm_id(c: &mut Conn, realm: &str) -> Result<i16, SqlError> {
    let found = c.query("SELECT id FROM realms WHERE name = ?", &[P::str(realm)])?;
    match found.first() {
        Some(row) => get::short(row, 1),
        None => Err(SqlError::new(None, format!("no realm {realm}"))),
    }
}

fn illegal(message: String) -> Failure {
    Failure::Thrown(StoreError::IllegalState(message))
}

/// `PgCharacterStore.readStored`: the character `character_id` as a login reads it, with its save sequence: for a
/// write of a character no world holds, made by the caller under its session's and its row's locks
/// (docs/staff-edits.md §3); none without it.
pub fn read_stored(c: &mut Conn, character_id: i64, keys: &CacheKeys) -> Result<Option<Stored>, Failure> {
    let found = c.query("SELECT realm FROM characters WHERE id = ?", &[P::Long(character_id)])?;
    let Some(rs) = found.first() else {
        return Ok(None);
    };
    let realm = get::short(rs, 1)?;
    let read = read_with(
        c,
        &read_by_id_sql(),
        &[P::Bytes(None), P::Bool(false), P::Short(realm), P::Long(character_id)],
        keys,
    )?;
    Ok(read.and_then(|r| r.stored))
}

/// `PgCharacterStore.writeStored`: `next` written over `stored`, read by [`read_stored`] under the locks the caller
/// still holds, of a character no session holds (its holder 0); its save sequence moved on, so a login that read it
/// before reads it again at its claim. Thrown when the row moved since the read or is held, which the caller's locks
/// and test rule out.
pub fn write_stored(c: &mut Conn, keys: &CacheKeys, stored: &Stored, next: &CharacterRow) -> Result<(), Failure> {
    let named = Batch::keys_of(next);
    keys.add(named.iter().map(String::as_str))?;
    let mut b = Batch::new(keys);
    b.add(0, 0, stored.seq, false, &stored.row, next)?;
    if !b.flush_characters(c)?.is_empty() {
        return Err(illegal(format!("character {} moved while its session and row were locked", next.id)));
    }
    b.flush_dependents(c, &HashSet::new())?;
    Ok(())
}

/// `PgCharacterStore.writeUnheld` (PgCharacterStore.java:1379-1387): `next` written over `stored`, which
/// [`Shared::unheld`] read under the session's lock the caller still holds, its save sequence moved on.
fn write_unheld(c: &mut Conn, keys: &CacheKeys, stored: &Stored, next: &CharacterRow) -> Result<(), Failure> {
    let mut b = Batch::new(keys);
    b.add(0, 0, stored.seq, false, &stored.row, next)?;
    if !b.flush_characters(c)?.is_empty() {
        return Err(Failure::Thrown(StoreError::Sql {
            state: None,
            message: format!("character {} moved while its session was locked", next.id),
        }));
    }
    b.flush_dependents(c, &HashSet::new())?;
    Ok(())
}

/// The character a registration makes of `n` (CharacterCreateRequest.java:201-203, GameDatabase.java:352-394): the
/// players table's row with its defaults and the skills at their definitions' minimum, no items, no iron man row;
/// its first login (a last login of 0) gives the rest.
pub fn registered(n: &NewCharacter) -> CharacterRow {
    CharacterRow {
        id: 0,
        username: n.username.clone(),
        password: n.password.clone(),
        group_id: n.group_id,
        x: n.x,
        y: n.y,
        created_at: n.created_at,
        last_login: n.last_login,
        last_ip: n.last_ip.clone(),
        fatigue: 0,
        combat_style: 0,
        quest_points: 0,
        level: n.level.clone(),
        max_level: n.level.clone(),
        xp: CharacterRow::xp(&n.xp),
        inventory: Vec::new(),
        equipment: Vec::new(),
        bank: Vec::new(),
        cache: CacheMap::new(),
        quests: Vec::new(),
        kills: Vec::new(),
        appearance: rows::NEW_APPEARANCE,
        counts: Counts { pk_kills: 0, pk_deaths: 0, npc_kills: 0 },
        settings: Settings::DEFAULT,
        iron_man: None,
        friends: Vec::new(),
        ignores: Vec::new(),
        presets: Some(CharacterRow::no_presets(BANK_PRESETS)),
        exp_caps: None,
        account_version: 0,
        account_banned: 0,
        user_flags: api::UserFlags::NONE,
        recovery_change_set: 0,
        socials: Default::default(),
    }
}

/// An account as a registration of it read: its name, password, rank, creation time and address.
struct Made {
    id: i64,
    username: String,
    password: String,
    rank: i32,
    created_at: i64,
    creation_ip: String,
}

const MADE: &str = "SELECT a.id, a.username, u.password, u.rank, a.created_ws, a.creation_ip FROM accounts a JOIN users u ON u.id = a.user_id";

fn made(rs: &tokio_postgres::Row) -> Result<Made, SqlError> {
    Ok(Made {
        id: get::long(rs, 1)?,
        username: get::string(rs, 2)?,
        password: get::string(rs, 3)?,
        rank: get::int(rs, 4)?,
        created_at: get::long(rs, 5)?,
        creation_ip: get::string(rs, 6)?,
    })
}

fn make(c: &mut Conn, a: &Made, realm: i16, d: &RealmDefaults, keys: &CacheKeys) -> Result<i64, Failure> {
    let n = NewCharacter {
        username: a.username.clone(),
        password: a.password.clone(),
        creation_ip: a.creation_ip.clone(),
        last_ip: "0.0.0.0".to_string(),
        group_id: a.rank,
        x: d.x,
        y: d.y,
        created_at: a.created_at,
        last_login: 0,
        level: d.level.clone(),
        xp: d.xp.clone(),
    };
    rows::insert(c, a.id, realm, &registered(&n), 0, keys)
}

/// Makes the account's character in every realm whose new character a world has written where it has none, as a
/// registration there makes it ([`registered`]): made when the account was, from its address, never logged in. The
/// realms' rows are read FOR SHARE, so a store writing its realm's (`settle_realm`) waits for this transaction and
/// then sees the account. Returns the message that tells each realm's worlds of its character, for the caller to
/// post on the bus (PgCharacterStore.java:1864-1899).
pub fn new_characters(c: &mut Conn, account: i64, keys: &CacheKeys) -> Result<Vec<crate::bus::Message>, Failure> {
    let mut realms: Vec<(i16, String, RealmDefaults)> = Vec::new();
    for rs in c.query(
        "SELECT r.id, r.name, r.new_x, r.new_y, r.new_level, r.new_xp FROM realms r WHERE r.new_level IS NOT NULL AND NOT EXISTS (SELECT 1 FROM characters ch WHERE ch.account_id = ? AND ch.realm = r.id) ORDER BY r.id FOR SHARE OF r",
        &[P::Long(account)],
    )? {
        realms.push((
            get::short(&rs, 1)?,
            get::string(&rs, 2)?,
            RealmDefaults { x: get::int(&rs, 3)?, y: get::int(&rs, 4)?, level: get::ints(&rs, 5)?, xp: get::ints(&rs, 6)? },
        ));
    }
    if realms.is_empty() {
        return Ok(Vec::new());
    }
    let found = c.query(&format!("{MADE} WHERE a.id = ?"), &[P::Long(account)])?;
    let a = made(&found[0])?;
    let mut told = Vec::new();
    for (realm, name, defaults) in &realms {
        let id = make(c, &a, *realm, defaults, keys)?;
        let total = defaults.level.iter().fold(0i32, |t, &l| t.wrapping_add(l));
        let made = fastrsc_server::social::staff_order::CharacterMade {
            id,
            username: a.username.clone(),
            group_id: a.rank,
            login_ip: "0.0.0.0".to_string(),
            creation_ip: a.creation_ip.clone(),
            login_date: 0,
            total_level: total,
            realm: name.clone(),
        };
        let body = crate::social::wire::staff(&crate::social::wire::Staff {
            realm: name.clone(),
            order: fastrsc_server::social::staff_order::StaffOrder::CharacterMade(made),
        })
        .map_err(|e| Failure::Thrown(StoreError::IllegalState(e.to_string())))?;
        told.push(crate::bus::Message::of(crate::bus::EVERY_WORLD, crate::social::wire::STAFF, body));
    }
    Ok(told)
}

fn taken(c: &mut Conn, username: &str, hash: i64) -> Result<(), Failure> {
    let found = c.query(
        "SELECT 1 FROM accounts WHERE lower(username) = lower(?) OR username_hash = ?",
        &[P::str(username), P::Long(hash)],
    )?;
    if found.is_empty() { Ok(()) } else { Err(Failure::Thrown(StoreError::NameTaken(username.to_string()))) }
}

/// Inserts an account, owned by a user of its own made with it (the user holds the password and the rank, as the
/// account held them); [`StoreError::NameTaken`] when the name or its hash is held. Each character's session row is
/// made when a claim or an account change first needs it.
pub fn insert_account(
    c: &mut Conn,
    username: &str,
    hash: i64,
    password: &str,
    rank: i32,
    created_at: i64,
    creation_ip: &str,
) -> Result<i64, Failure> {
    taken(c, username, hash)?;
    let found = c.query(
        "INSERT INTO users (label, rank, password, created_ms) VALUES (?, ?, ?, ?) RETURNING id",
        &[P::str(username), P::Int(rank), P::str(password), P::Long(created_at * 1000)],
    )?;
    let user = get::long(&found[0], 1)?;
    insert_account_of(c, user, username, hash, created_at, creation_ip)
}

/// Inserts an account owned by the user `user`, which holds its password and rank; [`StoreError::NameTaken`] when
/// the name or its hash is held.
pub fn insert_account_of(
    c: &mut Conn,
    user: i64,
    username: &str,
    hash: i64,
    created_at: i64,
    creation_ip: &str,
) -> Result<i64, Failure> {
    taken(c, username, hash)?;
    let inserted = c.query(
        "INSERT INTO accounts (username, username_hash, user_id, created_ws, creation_ip) VALUES (?, ?, ?, ?, ?) RETURNING id",
        &[P::str(username), P::Long(hash), P::Long(user), P::Long(created_at), P::str(creation_ip)],
    );
    match inserted {
        Ok(found) => Ok(get::long(&found[0], 1)?),
        Err(e) if e.state.as_deref() == Some("23505") => {
            Err(Failure::Thrown(StoreError::NameTaken(username.to_string())))
        }
        Err(e) => Err(e.into()),
    }
}

/// A made character of `account` in `realm`, and with `socials` its friends and ignores (PgCharacterStore.java:3420-3429).
pub fn insert_character(
    c: &mut Conn,
    account: i64,
    realm: i16,
    row: &CharacterRow,
    socials: bool,
    keys: &CacheKeys,
) -> Result<i64, Failure> {
    let id = rows::insert(c, account, realm, row, 0, keys)?;
    if socials {
        let mut b = Batch::new(keys);
        b.socials(id, account, &[], &row.friends, &[], &row.ignores);
        b.flush_dependents(c, &HashSet::new())?;
    }
    Ok(id)
}

/// One character's save in `c`'s transaction as a lane's transaction makes it, for a bench of the store's writes: its
/// row where its holder and save sequence are `holder` and `seq`, then what differs from `before`; false when its row
/// was not written (PgCharacterStore.java:3437-3445).
#[must_use = "false: the row was not written"]
pub fn save_one(
    c: &mut Conn,
    account: i64,
    holder: i64,
    seq: i64,
    before: &CharacterRow,
    next: &CharacterRow,
    keys: &CacheKeys,
) -> Result<bool, Failure> {
    let wanted = Batch::keys_of(next);
    keys.add(wanted.iter().map(String::as_str)).map_err(Failure::Thrown)?;
    let mut b = Batch::new(keys);
    b.add(account, holder, seq, false, before, next).map_err(Failure::Thrown)?;
    let missed = b.flush_characters(c)?;
    b.flush_dependents(c, &missed)?;
    Ok(missed.is_empty())
}

// ---- the image: a row as the next save compares with it ----

fn text_cache(cache: &CacheMap) -> CacheMap {
    cache
        .iter()
        .map(|(k, v)| (k.clone(), if cache_type(v) == 1 { CacheValue::Str(cache_text(v)) } else { v.clone() }))
        .collect()
}

/// `row` as a later read returns it: the image the next save is compared with.
fn stored(row: &CharacterRow) -> RowRef {
    let mut image = row.clone();
    image.cache = text_cache(&row.cache);
    Arc::new(image)
}

/// `r` with the account's state `a`: its rank, ban, version and its user's flags.
fn with_account(r: &CharacterRow, a: &Account) -> CharacterRow {
    CharacterRow {
        group_id: a.rank,
        account_version: a.version,
        account_banned: a.banned,
        user_flags: a.flags,
        ..r.clone()
    }
}

/// A character's writes in one transaction: what they make of its image, and whether it is released.
struct Change {
    held: HeldRef,
    id: i64,
    account: i64,
    epoch: i64,
    username: String,
    writes: Vec<Write>,
    next: RowRef,
    release: bool,
}

/// What a character's writes make of `image`, in the order they were made.
fn folded(writes: &[Write], image: &RowRef) -> RowRef {
    let mut next = image.clone();
    for w in writes {
        let was = next;
        next = match &w.change {
            Edit::Row(row) => row.clone(),
            Edit::With(change) => Arc::new(change(&was)),
        };
        // A world without bank presets leaves the stored ones as they are.
        if next.presets.is_none() && was.presets.is_some() {
            next = Arc::new(CharacterRow { presets: was.presets.clone(), ..(*next).clone() });
        }
        if next.exp_caps.is_none() && was.exp_caps.is_some() {
            next = Arc::new(CharacterRow { exp_caps: was.exp_caps.clone(), ..(*next).clone() });
        }
    }
    next
}

/// A character's write in a transaction: the save sequence it wrote against, the hand-overs known stored then, and
/// those it wrote.
struct Tried {
    against: i64,
    known: Vec<Handover>,
    written: Vec<Handover>,
}

/// What a transaction of saves found: the characters whose session was lost, those read again, as stored, the
/// hand-overs unanswered commits stored before it, as the sequence read again tells, and what each character's
/// write was.
#[derive(Default)]
struct Outcome {
    landed: HashMap<i64, Vec<Handover>>,
    tried: HashMap<i64, Tried>,
    lost: HashSet<i64>,
    /// The final saves an earlier commit of their own made, landed with its answer lost, the session kept.
    released_before: HashSet<i64>,
    reread: HashMap<i64, Stored>,
    reread_next: HashMap<i64, RowRef>,
    /// What the auction house operation wrote.
    answer: Option<market::Answer>,
    /// Bus messages to post once the transaction has committed, for a bus outside the database.
    after: Vec<Message>,
}

/// What a claim's statement saw and did.
struct Claimed {
    account: i64,
    epoch_before: i64,
    free: bool,
    held: bool,
    stale: bool,
    world: i32,
    instance: i64,
    up: bool,
    epoch: i64,
    seq: i64,
    full: bool,
    via_map: bool,
}

/// What a claim's statements fail with.
enum ClaimError {
    /// The session is held by another instance that is up with a heartbeat older than the expiry: not yet reaped,
    /// so still able to write the characters it holds.
    StaleHolder {
        world: i32,
        instance: i64,
    },
    Store(StoreError),
}

impl From<StoreError> for ClaimError {
    fn from(e: StoreError) -> ClaimError {
        ClaimError::Store(e)
    }
}

/// A claim refused by the online limit: the account's user has as many of their other accounts' sessions in its
/// realm held by live world instances as their limit (`online_admits`, V31__online_limit_per_realm.sql), counted
/// under the user's advisory lock for the realm in the claim's own transaction after its session's row lock, so
/// claims of one user's accounts in a realm at once never pass it together. A deliberate deviation (design §2, D-online-limit).
fn full(loaded: &CharacterRow) -> StoreError {
    StoreError::OnlineLimitReached(format!("{}'s user has their online limit's characters logged in", loaded.username))
}

struct Shared {
    node: Node,
    db: Database,
    realm: String,
    realm_id: i16,
    auctions: AuctionOps,
    keys: CacheKeys,
    lanes: Vec<Arc<Lane>>,
    /// The logins' lane: its work runs on `logins.line`.
    login_lane: Arc<Lane>,
    logins: Mutex<Logins>,
    /// The account changes' lane, one at a time on its own connection, so one account's changes keep their order.
    account_lane: Arc<Lane>,
    /// The reads that are no character's: one at a time, on the pool.
    market: Arc<Lane>,
    held: Mutex<HashMap<i64, HeldRef>>,
    /// The names of the accounts whose claim or release here failed, its commit perhaps landed: a session that may
    /// name this instance with nothing held for it, which `settle` releases once the database answers again.
    doubtful: Mutex<HashSet<String>>,
    /// Whether a settling of the doubtful sessions is queued on the login lane.
    settling: AtomicBool,
    epochs: Mutex<HashMap<i64, i64>>,
    /// Told the hash of each epoch put or removed, on the lane that did it.
    epoch_moved: Mutex<Arc<dyn Fn(i64) + Send + Sync>>,
    /// Whether a transaction of autosaves alone commits without waiting for the log's flush (`synchronous_commit`
    /// off), on unless turned off (design §7): a crash of the database loses the last fraction of a second of
    /// them, a deliberate deviation (design §2, D-lazy-autosaves).
    lazy_autosaves: AtomicBool,
    /// The game logs' connection, its own, whose transactions commit without waiting for the flush unless a batch
    /// holds a record ([`game_logs::write`]); a batch at a time, the store's close waiting for one in flight.
    log_line: Arc<Line>,
    /// The login history's connection, its own, whose transactions commit without waiting for the flush; a batch at
    /// a time.
    history_line: Arc<Line>,
    /// The world's audit log, whose flush before the saves were asked for each commit of them waits for.
    audit: Mutex<Arc<dyn AuditBarrier>>,
    /// When the login tokens of this world's logins were last kept open.
    tokens_kept: Mutex<Instant>,
    keeping: AtomicBool,
    /// The account lane's outages, waited out ([`Shared::wait_out`]).
    account_outage: Outage,
    /// Takes the store's work off the heartbeat (PgCharacterStore.java:216-220, `stopSettling`).
    stop_settling: Mutex<Option<Box<dyn Fn() + Send + Sync>>>,
    /// Whether the store is closing, and what a wait of the account lane's sleeps on, woken at the close.
    stopped: (Mutex<bool>, Condvar),
}

/// One world's characters in the deployment's Postgres.
pub struct PgCharacterStore {
    shared: Arc<Shared>,
}

impl PgCharacterStore {
    /// `defaults`: the character a registration here makes, written as the realm's and made at once for every
    /// account without a character here (`settle_realm`); none to leave the realm's as they are. `lanes`: how many
    /// transactions of writes run at once.
    pub fn new(node: Node, defaults: Option<RealmDefaults>, lanes: usize) -> Result<PgCharacterStore, StoreError> {
        let db = node.db().clone();
        let keys = CacheKeys::new(db.clone());
        if let Some(defaults) = &defaults {
            let made = settle_realm(&db, node.realm_id, defaults, &keys)?;
            if made > 0 {
                node.log_line(&format!("made {made} accounts' characters in realm {}", node.realm));
            }
        }
        let number = node.number;
        let save_lanes: Vec<Arc<Lane>> =
            (0..lanes).map(|i| Lane::new(&db, format!("store {number} lane {i}"), true)).collect();
        let shared = Arc::new(Shared {
            realm: node.realm.clone(),
            realm_id: node.realm_id,
            auctions: AuctionOps { realm: node.realm.clone(), realm_id: node.realm_id, instance: node.instance },
            keys,
            lanes: save_lanes,
            logins: Mutex::new(Logins {
                line: db.line(&format!("logins {number}"), None),
                seen: VecDeque::new(),
                opened: VecDeque::new(),
            }),
            log_line: db.line("game logs", Some("SET synchronous_commit = off")),
            history_line: db.line("login history", Some("SET synchronous_commit = off")),
            login_lane: Lane::new(&db, format!("store {number} logins"), false),
            account_lane: Lane::new(&db, format!("store {number} accounts"), false),
            market: Lane::new(&db, format!("store {number} market"), false),
            held: Mutex::new(HashMap::new()),
            doubtful: Mutex::new(HashSet::new()),
            settling: AtomicBool::new(false),
            epochs: Mutex::new(HashMap::new()),
            epoch_moved: Mutex::new(Arc::new(|_| {})),
            lazy_autosaves: AtomicBool::new(true),
            audit: Mutex::new(Arc::new(NoAudit)),
            tokens_kept: Mutex::new(Instant::now()),
            keeping: AtomicBool::new(false),
            account_outage: Outage::new(&format!("account changes of world {number}"), {
                let node = node.clone();
                Arc::new(move |line: &str| node.log_line(line))
            }),
            stopped: (Mutex::new(false), Condvar::new()),
            stop_settling: Mutex::new(None),
            db,
            node,
        });
        for lane in shared.lanes.iter().chain([&shared.login_lane, &shared.account_lane, &shared.market]) {
            let (store, own) = (shared.clone(), lane.clone());
            let thread = std::thread::Builder::new()
                .name(lane.name.clone())
                .spawn(move || own.run(&store))
                .map_err(|e| StoreError::IllegalState(format!("no thread for {}: {e}", lane.name)))?;
            *locked(&lane.thread) = Some(thread);
        }
        // PgCharacterStore.java:216-220: after each beat that reached the database, the doubtful sessions settled,
        // the log's positions read for the lazy commits, and the login tokens of this world's logins kept open.
        let beaten = Arc::downgrade(&shared);
        let stop = shared.node.after_each_beat(Arc::new(move || {
            if let Some(store) = beaten.upgrade() {
                store.after_beat();
            }
        }));
        *locked(&shared.stop_settling) = Some(Box::new(stop));
        Ok(PgCharacterStore { shared })
    }

    /// Lets a transaction of the autosave interval's saves alone commit without waiting for the log's flush; every
    /// other write (a final save, a trade's or duel's, the login stamp) still waits for it.
    pub fn lazy_autosaves(&self, on: bool) {
        self.shared.lazy_autosaves.store(on, Ordering::SeqCst);
    }

    /// Who is told each hash whose `epoch_of` moves, on the store's thread that moved it.
    pub fn on_epoch_moved(&self, moved: Arc<dyn Fn(i64) + Send + Sync>) {
        *locked(&self.shared.epoch_moved) = moved;
    }

    /// Returns once each lane has run what was queued on it before the call, a beat's reading of the log among
    /// it: for a host that orders its statements against the lanes', a test's.
    pub fn lanes_drained(&self) {
        let (done, waits) = std::sync::mpsc::channel::<()>();
        let mut asked = 0;
        for lane in &self.shared.lanes {
            let done = done.clone();
            if lane
                .submit(vec![Task::Call(Box::new(move || {
                    let _waiter_gone = done.send(());
                }))])
                .is_ok()
            {
                asked += 1;
            }
        }
        drop(done);
        for _ in 0..asked {
            if waits.recv().is_err() {
                break;
            }
        }
    }

    /// How many tasks each character lane holds queued.
    pub fn lane_depths(&self) -> Vec<usize> {
        self.shared.lanes.iter().map(|l| l.depth()).collect()
    }

    pub fn cache_keys(&self) -> &CacheKeys {
        &self.shared.keys
    }
}

/// Writes `defaults` as this realm's new character, moves every character here never logged in to its tile, and
/// makes it for every account without a character here as [`new_characters`] would have: at boot, before any load.
/// The realm's row is locked first, so an account made at the same time either sees the new character or is seen
/// here. Returns how many it made.
fn settle_realm(db: &Database, realm_id: i16, defaults: &RealmDefaults, keys: &CacheKeys) -> Result<usize, StoreError> {
    db.tx(|c| {
        c.update(
            "UPDATE realms SET new_x = ?, new_y = ?, new_level = ?, new_xp = ? WHERE id = ?",
            &[
                P::Int(defaults.x),
                P::Int(defaults.y),
                P::Ints(defaults.level.clone()),
                P::Ints(defaults.xp.clone()),
                P::Short(realm_id),
            ],
        )?;
        c.update(
            "UPDATE characters SET x = ?, y = ? WHERE realm = ? AND last_login_ws = 0 AND (x <> ? OR y <> ?)",
            &[P::Int(defaults.x), P::Int(defaults.y), P::Short(realm_id), P::Int(defaults.x), P::Int(defaults.y)],
        )?;
        let mut missing = Vec::new();
        for rs in c.query(
            &format!("{MADE} WHERE NOT EXISTS (SELECT 1 FROM characters ch WHERE ch.account_id = a.id AND ch.realm = ?) ORDER BY a.id"),
            &[P::Short(realm_id)],
        )? {
            missing.push(made(&rs)?);
        }
        for a in &missing {
            make(c, a, realm_id, defaults, keys)?;
        }
        Ok(missing.len())
    })
}

/// An account change with no rank, password, command or issuer: a ban's (`banned`), a mute's (`flags`).
fn account_change(
    username: &str,
    banned: Option<i64>,
    flags: Vec<api::FlagChange>,
    kick: bool,
    action: &str,
) -> api::AccountChange {
    api::AccountChange {
        username: username.to_string(),
        rank: None,
        banned,
        flags,
        kick,
        issuer: None,
        action: action.to_string(),
        password_of: None,
        command: None,
    }
}

/// `new FlagChange(flag, end, mode)`: an end, a Long.
fn flag_change(flag: api::Flag, end: i64, mode: api::FlagMode) -> api::FlagChange {
    api::FlagChange { flag, value: CacheValue::Long(end), mode, expected: CacheValue::Null }
}

/// `f.thenApply(o -> null)`.
fn done_of<T: Send + 'static>(f: Completion<T>) -> Completion<()> {
    let (done, out) = Completion::pair();
    f.when_complete(move |r| done.complete(r.map(|_| ())));
    out
}

/// `f.thenCompose(then)`.
fn compose<T: Send + 'static, U: Send + 'static>(
    f: Completion<T>,
    then: impl FnOnce(T) -> Completion<U> + Send + 'static,
) -> Completion<U> {
    let (done, out) = Completion::pair();
    f.when_complete(move |r| match r {
        Ok(v) => then(v).when_complete(move |r| done.complete(r)),
        Err(e) => done.complete(Err(e)),
    });
    out
}

/// What [`all_of`] waits on: the futures left, each one's failure, and the answer.
type AllOf = (usize, Vec<Option<StoreError>>, Option<Completer<()>>);

/// `CompletableFuture.allOf(each)`: done once each is, failed with the first failure in their order.
fn all_of<T: Send + 'static>(each: Vec<Completion<T>>) -> Completion<()> {
    if each.is_empty() {
        return Completion::done(());
    }
    let (done, out) = Completion::pair();
    let n = each.len();
    let state: Arc<Mutex<AllOf>> = Arc::new(Mutex::new((n, vec![None; n], Some(done))));
    for (i, f) in each.into_iter().enumerate() {
        let state = state.clone();
        f.when_complete(move |r| {
            let mut g = locked(&state);
            if let Err(e) = r {
                g.1[i] = Some(e);
            }
            g.0 -= 1;
            if g.0 == 0 {
                let done = g.2.take().expect("the last answer completes it");
                let failed = g.1.iter_mut().find_map(Option::take);
                drop(g);
                done.complete(failed.map_or(Ok(()), Err));
            }
        });
    }
    out
}

impl Shared {
    /// One transaction on the account lane (PgCharacterStore.java:949-980): the session read under a share lock when
    /// the change kicks, the account's row locked, the change applied with its version, its staff row, and every
    /// other world told within the transaction, so the change is on the bus exactly when it commits. Waits out an
    /// outage, logged once as it starts, so one account's changes keep their order, until the store closes
    /// ([`Shared::wait_out`]); any other failure is the change's own.
    fn change_account(
        self: &Arc<Shared>,
        change: api::AccountChange,
        out_of_reach: Option<api::OutOfReach>,
    ) -> Completion<api::ChangeOutcome> {
        let lane = self.account_lane.clone();
        self.call(&self.account_lane, move |store| {
            let number = store.node.number;
            // The version an attempt wrote, kept for the next: an outage at the commit leaves its outcome unknown.
            let mut attempted: Option<i64> = None;
            let mut out_of_reach = out_of_reach;
            loop {
                let mut after: Vec<Message> = Vec::new();
                let tried = lane.line.lock().tx(|c| {
                    after.clear();
                    let tried = attempted;
                    let o = account_rows::change(c, &change, number, &mut |c, m| store.post(c, &mut after, m), tried)?;
                    if o.changed == api::Changed::Made {
                        let state = o.state.as_ref().expect("a change made has its state");
                        let landed = match tried {
                            None => false,
                            Some(t) => account_rows::landed(c, state.id, number, t)?,
                        };
                        if !landed {
                            attempted = Some(state.version);
                        }
                    }
                    Ok(o)
                });
                match tried {
                    Ok(out) => {
                        for m in after {
                            store.node.endpoint.post(m);
                        }
                        store.account_outage.reached();
                        return Ok(out);
                    }
                    Err(e) => {
                        let what = format!("the account change \"{}\" of {}", change.action, change.username);
                        store.wait_out(e, out_of_reach.take(), &what)?;
                    }
                }
            }
        })
    }

    /// `PgCharacterStore.waitOut` (PgCharacterStore.java:989-1006): an account lane call's attempt failed with `e`:
    /// returns after a pause to try again when the database is out of reach, first running `out_of_reach` unless
    /// none; fails with `e` on any other failure. Once the store is closing it fails with `e` too, an ALERT logged
    /// naming `what`: a stop is not held up by an outage, as its final saves are not (docs/item-integrity.md §12,
    /// F8), and the change is made only if an attempt of it landed with its answer lost.
    fn wait_out(&self, e: StoreError, out_of_reach: Option<api::OutOfReach>, what: &str) -> Result<(), StoreError> {
        if !self.account_outage.wait_out(&e) {
            return Err(e);
        }
        if *locked(&self.stopped.0) {
            self.node.log_line(&format!(
                "ALERT the store closes with {what} waiting out the database: given up, made only if an attempt whose \
                 answer was lost landed: {e}"
            ));
            return Err(e);
        }
        if let Some(run) = out_of_reach {
            run();
        }
        let stopped = locked(&self.stopped.0);
        if !*stopped {
            let _woken = self
                .stopped
                .1
                .wait_timeout(stopped, std::time::Duration::from_secs(1))
                .unwrap_or_else(std::sync::PoisonError::into_inner);
        }
        Ok(())
    }

    /// `PgCharacterStore.post` (PgCharacterStore.java:2032-2040): `m` on the bus inside `c`'s transaction when the bus
    /// is the database's, else kept in `after` for once it commits.
    fn post(&self, c: &mut Conn, after: &mut Vec<Message>, m: Message) -> Result<(), Failure> {
        if !self.node.endpoint.post_within(c, &m)? {
            after.push(m);
        }
        Ok(())
    }

    /// `PgCharacterStore.rename` (PgCharacterStore.java:1018-1046): a rename is the account's, deployment-wide, as its
    /// name is: the account's name, hash and former name, every account's friend and ignore entries of the old
    /// name, and its former names, with the version, its staff row and every other world told. A free session's
    /// epoch moves on, so a login that read the character before the rename reads it again at its claim. A session
    /// this world still holds for its player logging out (a rename after a save of a player logging out,
    /// UsernameChange.java:37-41) keeps its epoch, or its own final save would be refused; a login that read it held
    /// reads again at its claim anyway. A session held otherwise, by another world or by this one's claim or player
    /// in play, gets the rename parked, never made under its player (docs/account-changes.md §4.9).
    fn rename(
        self: &Arc<Shared>,
        r: api::Rename,
        how: api::Renaming,
        out_of_reach: Option<api::OutOfReach>,
    ) -> Completion<api::Renamed> {
        let lane = self.account_lane.clone();
        self.call(&self.account_lane, move |store| {
            // Whether an attempt's commit may have landed unseen: an outage at the commit leaves its outcome unknown.
            let mut tried = false;
            let mut out_of_reach = out_of_reach;
            loop {
                let mut after: Vec<Message> = Vec::new();
                let made = lane.line.lock().tx(|c| {
                    after.clear();
                    let o = store.rename_rows(c, &r, &how, tried, &mut |c, m| store.post(c, &mut after, m))?;
                    tried = true;
                    Ok(o)
                });
                match made {
                    Ok(out) => {
                        for m in after {
                            store.node.endpoint.post(m);
                        }
                        store.account_outage.reached();
                        return Ok(out);
                    }
                    Err(e) => {
                        let what = format!("the rename of {} to {}", r.old_name, r.new_name);
                        store.wait_out(e, out_of_reach.take(), &what)?;
                    }
                }
            }
        })
    }

    /// `PgCharacterStore.renameRows` (PgCharacterStore.java:1057-1149): [`Shared::rename`]'s transaction. The account
    /// is found by the character the rename names, else by its old name (the account tools' names none), and its row
    /// locked: nothing is made unless it still has the old name and no other account the new one. A rename asked
    /// again after a commit that may have landed unseen finds the account under its new name, and is the rename
    /// made. Then the session: free, or this world's own whose player is logging out at `how.logout_epoch`, the
    /// rename is made; held otherwise, parked with the holder at its epoch while that world is up with a fresh
    /// heartbeat, so its player is never renamed under it.
    fn rename_rows(
        &self,
        c: &mut Conn,
        r: &api::Rename,
        how: &api::Renaming,
        tried: bool,
        post: account_rows::Post<'_>,
    ) -> Result<api::Renamed, Failure> {
        let found = if r.character_id != 0 {
            c.query(
                "SELECT a.id, a.username FROM characters ch JOIN accounts a ON a.id = ch.account_id WHERE ch.id = ? FOR UPDATE OF a",
                &[P::Long(r.character_id)],
            )?
        } else {
            c.query(
                "SELECT id, username FROM accounts WHERE lower(username) = lower(?) FOR UPDATE",
                &[P::str(&r.old_name)],
            )?
        };
        let Some(rs) = found.first() else { return Ok(api::Renamed::Gone) };
        let (account, name) = (get::long(rs, 1)?, get::string(rs, 2)?);
        let case_only = fastrsc_java::string::equals_ignore_case(&r.new_name, &r.old_name);
        if name == r.new_name && r.new_name != r.old_name {
            // Named anew already: by this rename's earlier attempt, or by the same rename asked twice.
            return Ok(if tried { api::Renamed::Made } else { api::Renamed::Gone });
        }
        if !fastrsc_java::string::equals_ignore_case(&name, &r.old_name) {
            return Ok(api::Renamed::Gone);
        }
        if !case_only
            && !c
                .query(
                    "SELECT 1 FROM accounts WHERE (lower(username) = lower(?) OR username_hash = ?) AND id <> ?",
                    &[P::str(&r.new_name), P::Long(username_to_hash(&r.new_name)), P::Long(account)],
                )?
                .is_empty()
        {
            return Ok(api::Renamed::Taken);
        }
        // The name is every realm's: each character's session free, or this world's own whose player is logging out;
        // the rename parks with the first realm's holder of the others, and parks again with the next at that one's
        // logout. Each character's row is made first, so a first claim in a realm waits on this lock as on one
        // already there.
        c.update(
            "INSERT INTO game_sessions (account_id, realm) SELECT account_id, realm FROM characters WHERE account_id = ? ORDER BY realm ON CONFLICT DO NOTHING",
            &[P::Long(account)],
        )?;
        let sessions = c.query(
            "SELECT s.world, s.epoch, s.instance FROM game_sessions s WHERE s.account_id = ? ORDER BY s.realm FOR SHARE",
            &[P::Long(account)],
        )?;
        for rs in &sessions {
            let held = get::opt_int(rs, 1)?;
            let epoch = get::long(rs, 2)?;
            let instance = get::long(rs, 3)?;
            let logging_out = held == Some(self.node.number) && how.logout_epoch != 0 && epoch == how.logout_epoch;
            let Some(held) = held.filter(|_| !logging_out) else { continue };
            if !how.park {
                return Ok(api::Renamed::Held);
            }
            if !self.alive(c, held, instance, true)? {
                return Ok(api::Renamed::Stale);
            }
            let mut parked = r.clone();
            if r.character_id == 0 {
                // The account named by one of its characters from here on, so a rename asked again never meets
                // another account that has taken the old name since.
                let ids = c.query("SELECT min(id) FROM characters WHERE account_id = ?", &[P::Long(account)])?;
                parked.character_id = get::long(&ids[0], 1)?;
            }
            post(
                c,
                account_rows::parked(&fastrsc_server::social::staff_order::RenameParked {
                    rename: parked,
                    held_world: held,
                    held_epoch: epoch,
                    lines: how.lines.clone(),
                    issuer: how.issuer.clone(),
                })?,
            )?;
            return Ok(api::Renamed::Parked);
        }
        account_rows::rename(c, account, r, self.node.number, post)?;
        c.update(
            "UPDATE game_sessions SET epoch = epoch + 1, token_hash = NULL WHERE account_id = ? AND world IS NULL",
            &[P::Long(account)],
        )?;
        Ok(api::Renamed::Made)
    }

    /// `PgCharacterStore.unheld` (PgCharacterStore.java:1345-1376): locks the character's session, free, and its row:
    /// a stored character changed outside a save is refused with `SessionHeld` while any world holds the session,
    /// since that world's saves write only what differs from what it loaded and would keep or undo the change by
    /// chance. No claim comes between the lock and the commit, and the epoch moves on with the write, so a login that
    /// read the character before it reads it again at its claim. Upstream has one world, so a player it does not
    /// hold is offline (Admins.java:1738-1754): a deliberate deviation (design §2, D-stored-writes-held).
    fn unheld(&self, c: &mut Conn, username: &str, character_id: i64) -> Result<Option<Stored>, Failure> {
        c.update(
            "INSERT INTO game_sessions (account_id, realm) SELECT account_id, realm FROM characters WHERE id = ? ON CONFLICT DO NOTHING",
            &[P::Long(character_id)],
        )?;
        let found = c.query(
            "SELECT s.world, a.username, s.realm FROM game_sessions s JOIN characters ch ON ch.account_id = s.account_id AND ch.realm = s.realm JOIN accounts a ON a.id = s.account_id WHERE ch.id = ? FOR UPDATE OF s",
            &[P::Long(character_id)],
        )?;
        let Some(rs) = found.first() else { return Ok(None) };
        if let Some(world) = get::opt_int(rs, 1)? {
            return Err(Failure::Thrown(StoreError::SessionHeld(format!(
                "{username} is online on world {world}: its stored items change only once it has logged out"
            ))));
        }
        let read = self.read(c, &get::string(rs, 2)?)?;
        let Some(r) = read else { return Ok(None) };
        let Some(stored) = r.stored.filter(|s| s.row.id == character_id) else { return Ok(None) };
        c.update(
            "UPDATE game_sessions SET epoch = epoch + 1, token_hash = NULL WHERE account_id = ? AND realm = ?",
            &[P::Long(r.account.id), P::Short(get::short(rs, 3)?)],
        )?;
        Ok(Some(stored))
    }

    /// The accounts of `character_ids`' characters, each named once, in order; each changed by `each` in a
    /// transaction of its own, one after another.
    fn each_account(
        self: &Arc<Shared>,
        character_ids: Vec<i64>,
        each: impl Fn(&str) -> api::AccountChange + Send + 'static,
    ) -> Completion<()> {
        let names = self.pooled(move |store| {
            store.db.idempotent(|c| {
                let mut out = Vec::new();
                for rs in c.query(
                    "SELECT DISTINCT ON (a.id) a.username FROM characters ch JOIN accounts a ON a.id = ch.account_id \
                     WHERE ch.id = ANY (?) ORDER BY a.id",
                    &[P::Longs(character_ids.clone())],
                )? {
                    out.push(get::string(&rs, 1)?);
                }
                Ok(out)
            })
        });
        let shared = self.clone();
        compose(names, move |names| all_of(names.iter().map(|n| shared.change_account(each(n), None)).collect()))
    }

    fn lane(&self, hash: i64) -> &Arc<Lane> {
        &self.lanes[self.lane_of(hash)]
    }

    fn lane_of(&self, hash: i64) -> usize {
        hash.rem_euclid(self.lanes.len() as i64) as usize
    }

    fn held(&self, id: i64) -> Option<HeldRef> {
        locked(&self.held).get(&id).cloned()
    }

    fn expiry(&self) -> f64 {
        seconds(self.node.deployment.expiry())
    }

    /// A call on `lane`, answered with what `work` returns.
    fn call<T: Send + 'static>(
        self: &Arc<Shared>,
        lane: &Lane,
        work: impl FnOnce(&Arc<Shared>) -> Result<T, StoreError> + Send + 'static,
    ) -> Completion<T> {
        let (done, read) = Completion::pair();
        let store = self.clone();
        let queued = lane.submit(vec![Task::Call(Box::new(move || done.complete(work(&store))))]);
        match queued {
            Ok(()) => read,
            Err(e) => Completion::failed(e),
        }
    }

    /// A login's call, on the logins' lane: its work runs on the logins' connection.
    fn login<T: Send + 'static>(
        self: &Arc<Shared>,
        work: impl FnOnce(&Arc<Shared>, &mut Logins) -> Result<T, StoreError> + Send + 'static,
    ) -> Completion<T> {
        self.call(&self.login_lane, move |store| work(store, &mut locked(&store.logins)))
    }

    /// A read that is no character's, one at a time on a pooled connection.
    fn pooled<T: Send + 'static>(
        self: &Arc<Shared>,
        work: impl FnOnce(&Arc<Shared>) -> Result<T, StoreError> + Send + 'static,
    ) -> Completion<T> {
        self.call(&self.market, work)
    }

    /// The account named `username`, none without one.
    fn read(&self, c: &mut Conn, username: &str) -> Result<Option<Read>, Failure> {
        read_account(c, self.realm_id, username, None, false, &self.keys)
    }

    /// The character `id`'s account and the character, as `read` gives them; none without it.
    fn read_by_id(&self, c: &mut Conn, id: i64) -> Result<Option<Read>, Failure> {
        read_with(
            c,
            &read_by_id_sql(),
            &[P::Bytes(None), P::Bool(false), P::Short(self.realm_id), P::Long(id)],
            &self.keys,
        )
    }

    // ---- the beat's work ----

    /// After a beat that reached the database, once a minute: the login tokens that opened the logins this world
    /// holds kept open ([`tokens::keep_open`]), on the login lane, one at a time; a failure is tried again a minute
    /// on.
    fn keep_tokens_open(self: &Arc<Shared>) {
        {
            let mut kept = locked(&self.tokens_kept);
            if kept.elapsed().as_secs() < 60 || self.keeping.swap(true, Ordering::SeqCst) {
                return;
            }
            *kept = Instant::now();
        }
        let _unanswered = self.login(|store, logins| {
            let (world, instance) = (store.node.number, store.node.instance);
            let kept = logins.line.lock().tx(|c| Ok(tokens::keep_open(c, world, instance)?));
            store.keeping.store(false, Ordering::SeqCst);
            if let Err(e) = &kept
                && !e.out_of_reach()
            {
                store.node.log_line(&format!(
                    "could not keep the login tokens of this world's logins open, trying again in a minute: {e}"
                ));
            }
            kept.map(|_| ())
        });
        if self.login_lane.refuse_if_closed().is_err() {
            self.keeping.store(false, Ordering::SeqCst);
        }
    }

    /// After a beat that reached the database: the doubtful sessions settled on the login lane, serial with the
    /// claims, one settling queued at a time. One the database fails is tried again at the next beat that reaches
    /// it.
    fn settle_doubts(self: &Arc<Shared>) {
        if locked(&self.doubtful).is_empty() || self.settling.swap(true, Ordering::SeqCst) {
            return;
        }
        let _unanswered = self.login(|store, logins| {
            let settled = store.settle(logins);
            store.settling.store(false, Ordering::SeqCst);
            if let Err(e) = &settled
                && !e.out_of_reach()
            {
                store.node.log_line(&format!(
                    "could not release the sessions of lost claims, trying again at the next beat: {e}"
                ));
            }
            settled
        });
        if self.login_lane.refuse_if_closed().is_err() {
            self.settling.store(false, Ordering::SeqCst);
        }
    }

    /// After a beat that reached the database: each lane holding lazy commits not yet known durable reads the log's
    /// positions, one reading queued a lane at a time ([`Lane::read_log`]). A reading the database fails leaves
    /// them for the next beat.
    fn read_logs(self: &Arc<Shared>) {
        for lane in &self.lanes {
            if !lane.any_lazy.load(Ordering::SeqCst) || lane.reading.swap(true, Ordering::SeqCst) {
                continue;
            }
            let reader = lane.clone();
            let queued = lane.submit(vec![Task::Call(Box::new(move || {
                let _left_for_the_next_beat = reader.read_log();
                reader.reading.store(false, Ordering::SeqCst);
            }))]);
            if queued.is_err() {
                lane.reading.store(false, Ordering::SeqCst);
            }
        }
    }

    /// Each doubtful account's session released where it still names this world's instance and the store holds no
    /// character of it, in one transaction under the sessions' row locks, its characters' holder cleared where it
    /// is the epoch the lock read: a claim whose answer was lost, or a release that failed, leaves no session held
    /// with nothing behind it until a login takes it back. Every name looked at leaves the set: one claimed here
    /// again since, one held by another world or none, and one released.
    fn settle(&self, logins: &mut Logins) -> Result<(), StoreError> {
        let names: Vec<String> = locked(&self.doubtful).iter().cloned().collect();
        let (realm, world, instance) = (self.realm_id, self.node.number, self.node.instance);
        let released = logins.line.lock().tx(|c| {
            let mut free: Vec<(i64, i64)> = Vec::new();
            let mut out = Vec::new();
            for rs in c.query(
                "SELECT a.username, s.account_id, s.epoch, coalesce(ch.id, 0) FROM game_sessions s JOIN accounts a ON a.id = s.account_id LEFT JOIN characters ch ON ch.account_id = a.id AND ch.realm = s.realm WHERE s.realm = ? AND lower(a.username) IN (SELECT lower(n) FROM unnest(?::text[]) n) AND s.world = ? AND s.instance = ? ORDER BY s.account_id FOR UPDATE OF s",
                &[P::Short(realm), P::Texts(names.clone()), P::Int(world), P::Long(instance)],
            )? {
                // Held entries are put only on this lane: one absent now stays absent to the commit.
                if self.held(get::long(&rs, 4)?).is_none() {
                    free.push((get::long(&rs, 2)?, get::long(&rs, 3)?));
                    out.push(format!("{} at epoch {}", get::string(&rs, 1)?, get::long(&rs, 3)?));
                }
            }
            if !free.is_empty() {
                let each: Vec<Vec<P>> = free.iter().map(|f| vec![P::Long(f.0), P::Short(realm), P::Long(f.1)]).collect();
                c.batch(
                    "UPDATE game_sessions SET world = NULL, instance = NULL WHERE account_id = ? AND realm = ? AND epoch = ?",
                    &each,
                )?;
                c.batch("UPDATE characters SET holder = 0 WHERE account_id = ? AND realm = ? AND holder = ?", &each)?;
            }
            Ok(out)
        })?;
        {
            let mut doubtful = locked(&self.doubtful);
            for name in &names {
                doubtful.remove(name);
            }
        }
        for r in released {
            self.node.log_line(&format!(
                "released the session of {r}, held here with no character held: a claim's answer or a release was lost"
            ));
        }
        Ok(())
    }

    // ---- sessions ----

    fn claim(
        self: &Arc<Shared>,
        logins: &mut Logins,
        loaded: &RowRef,
        via_map: bool,
    ) -> Result<Option<RowRef>, StoreError> {
        let hash = username_to_hash(&loaded.username);
        let seen = seen_by(&mut logins.seen, loaded);
        let token = opened_by(&mut logins.opened, loaded);
        // A claim that lost its answer leaves no entry.
        let retake = self.held(loaded.id).is_none();
        let taken = match self.take(logins, loaded, hash, seen, retake, via_map) {
            Ok(taken) => taken,
            // Refused before any write: nothing to release.
            Err(e @ (StoreError::OnlineLimitReached(_) | StoreError::HeldByMap { .. })) => return Err(e),
            Err(e) => {
                // Its commit may have landed with the answer lost: the session is released once the database answers.
                locked(&self.doubtful).insert(loaded.username.clone());
                return Err(e);
            }
        };
        let Some(mut h) = taken else {
            return Ok(None);
        };
        let account = h.account;
        let image = h.image.clone();
        match logins.line.lock().auto_commit(|c| socials_now(c, account, &image)) {
            Ok(now) => h.image = Arc::new(now),
            Err(e) => {
                locked(&self.doubtful).insert(loaded.username.clone());
                return Err(e);
            }
        }
        let mut opener = true;
        if let Some(token) = &token {
            h.token = Some(token.clone());
            let (account, realm, epoch) = (h.account, self.realm_id, h.epoch);
            match logins.line.lock().tx(|c| Ok(tokens::claimed(c, token, account, realm, epoch)?)) {
                Ok(opens) => opener = opens,
                Err(e) => {
                    // A login whose opener is not recorded would outlive its token's revocation: refused.
                    locked(&self.doubtful).insert(loaded.username.clone());
                    return Err(e);
                }
            }
        }
        if !opener {
            h.token = None;
        }
        let (id, image, epoch) = (h.image.id, h.image.clone(), h.epoch);
        locked(&self.held).insert(id, Arc::new(Mutex::new(h)));
        locked(&self.epochs).insert(hash, epoch);
        self.epoch_moved(hash);
        if !opener {
            // Revoked or lapsed since the read: the session let go behind this claim on the login lane.
            let _released_behind = self.release(id);
            return Err(StoreError::SessionTokenRefused(format!(
                "the login token of {} no longer opens it",
                loaded.username
            )));
        }
        Ok(Some(image))
    }

    fn epoch_moved(&self, hash: i64) {
        let moved = locked(&self.epoch_moved).clone();
        moved(hash);
    }

    /// The claim's statements, the stale holder reaped first: none when refused.
    fn take(
        &self,
        logins: &mut Logins,
        loaded: &RowRef,
        hash: i64,
        seen: Option<Seen>,
        retake: bool,
        via_map: bool,
    ) -> Result<Option<Held>, StoreError> {
        let taken = match seen {
            Some(s) => self.quick_claim(logins, loaded, hash, &s, retake, via_map),
            None => self.full_claim(logins, loaded, hash, retake, via_map),
        };
        match taken {
            Ok(h) => Ok(h),
            Err(ClaimError::Store(e)) => Err(e),
            Err(ClaimError::StaleHolder { world, instance }) => {
                if !self.node.reaps() {
                    return Ok(None);
                }
                // The claim again once the stale holder is reaped, by this claim or by a heartbeat meanwhile, so that
                // none of the holder's saves is written after it: a group of its, one member's session taken, commits
                // no member. Refused should the holder have beaten again, or another stale holder have taken the
                // session.
                if self.node.deployment.reap_stale(world, instance)? {
                    self.node.log_line(&format!(
                        "a claim of {} reaped world {world} (instance {instance}), its heartbeat older than the expiry",
                        loaded.username
                    ));
                }
                match self.full_claim(logins, loaded, hash, retake, via_map) {
                    Ok(h) => Ok(h),
                    Err(ClaimError::StaleHolder { .. }) => Ok(None),
                    Err(ClaimError::Store(e)) => Err(e),
                }
            }
        }
    }

    fn took_back(&self, loaded: &CharacterRow, epoch: i64) {
        self.node.log_line(&format!(
            "a claim of {} takes back its session, held here at epoch {epoch} with the character not held: a claim's answer or a release was lost",
            loaded.username
        ));
    }

    /// The claim of a character the login read just before, in one statement and its commit: the character's
    /// session in this realm locked (one a realm, so a name plays once in each realm at once:
    /// a deliberate deviation (design §2, D-session-per-realm)), its holder's liveness and this instance's tested,
    /// the next epoch taken and put on the character as its holder, the account's characters in other realms and
    /// their sessions left as they are; then the account's state read. A save of the character between that read
    /// and this claim had to hold the session, so the read is current unless the session it saw was held or has
    /// moved since, or the character's save sequence has; then the character is read again, under the claim now
    /// taken, which no other world can write past.
    fn quick_claim(
        &self,
        logins: &mut Logins,
        loaded: &RowRef,
        hash: i64,
        s: &Seen,
        retake: bool,
        via_map: bool,
    ) -> Result<Option<Held>, ClaimError> {
        let (number, instance, realm, expiry) = (self.node.number, self.node.instance, self.realm_id, self.expiry());
        let got = logins.line.lock().auto_commit(|c| {
            let found = c.query(
                "WITH s AS (SELECT account_id, epoch, world, instance, via_map FROM game_sessions WHERE account_id = (SELECT id FROM accounts WHERE lower(username) = lower(?)) AND realm = ? FOR UPDATE), k AS (SELECT s.*, (SELECT w.heartbeat > now() - make_interval(secs => ?) FROM worlds w WHERE w.number = s.world AND w.instance = s.instance AND w.up) AS fresh FROM s), v AS (SELECT k.account_id, k.epoch, k.world IS NULL AS free, CASE WHEN (k.world, k.instance) = (?, ?) THEN NOT ? ELSE coalesce(k.fresh, false) END AS held, NOT coalesce(k.fresh, true) AND (k.world, k.instance) <> (?, ?) AS stale, k.world, k.instance, EXISTS (SELECT 1 FROM worlds w WHERE w.number = ? AND w.instance = ? AND w.up) AS up, k.via_map FROM k), o AS (SELECT online_admits(v.account_id, ?, ?) AS admits FROM v WHERE NOT v.held AND NOT v.stale AND v.up), u AS (UPDATE game_sessions t SET epoch = v.epoch + 1, world = ?, instance = ?, claimed_at = now(), token_hash = NULL, via_map = ? FROM v, o WHERE t.account_id = v.account_id AND t.realm = ? AND o.admits RETURNING t.account_id, t.epoch), h AS (UPDATE characters ch SET holder = u.epoch FROM u WHERE ch.account_id = u.account_id AND ch.realm = ? RETURNING ch.save_seq) SELECT v.account_id, v.epoch, v.free, v.held, v.stale, v.world, v.instance, v.up, (SELECT epoch FROM u), (SELECT save_seq FROM h), coalesce((SELECT NOT admits FROM o), false), v.via_map FROM v",
                &[
                    P::str(&loaded.username),
                    P::Short(realm),
                    P::Double(expiry),
                    P::Int(number),
                    P::Long(instance),
                    P::Bool(retake),
                    P::Int(number),
                    P::Long(instance),
                    P::Int(number),
                    P::Long(instance),
                    P::Short(realm),
                    P::Double(expiry),
                    P::Int(number),
                    P::Long(instance),
                    P::Bool(via_map),
                    P::Short(realm),
                    P::Short(realm),
                ],
            )?;
            let Some(rs) = found.first() else {
                return Ok(None);
            };
            Ok(Some(Claimed {
                account: get::long(rs, 1)?,
                epoch_before: get::long(rs, 2)?,
                free: get::bool(rs, 3)?,
                held: get::bool(rs, 4)?,
                stale: get::bool(rs, 5)?,
                world: get::int(rs, 6)?,
                instance: get::long(rs, 7)?,
                up: get::bool(rs, 8)?,
                epoch: get::opt_long(rs, 9)?.unwrap_or(-1),
                seq: get::opt_long(rs, 10)?.unwrap_or(-1),
                full: get::bool(rs, 11)?,
                via_map: get::bool(rs, 12)?,
            }))
        })?;
        let Some(got) = got else {
            return self.full_claim(logins, loaded, hash, retake, via_map);
        };
        if got.held {
            if got.via_map && got.world != number {
                return Err(StoreError::HeldByMap { world: got.world }.into());
            }
            return Ok(None);
        }
        if got.stale {
            return Err(ClaimError::StaleHolder { world: got.world, instance: got.instance });
        }
        if !got.up {
            return Err(StoreError::Fenced { world: number }.into());
        }
        if got.full {
            return Err(full(loaded).into());
        }
        if !got.free && got.world == number && got.instance == instance {
            self.took_back(loaded, got.epoch_before);
        }
        let current = s.free && got.free && got.epoch_before == s.epoch && got.seq == s.seq;
        if current {
            // The account read again: a change that held the session (a ban's kick) while the claim waited for it
            // committed after the claim's statement took its snapshot (docs/account-changes.md §4.4).
            let account = got.account;
            let now = logins.line.lock().auto_commit(|c| {
                let found = c.query(
                    &format!("SELECT {} FROM {} WHERE a.id = ?", rows::ACCOUNT_COLUMNS, rows::ACCOUNTS),
                    &[P::Long(account)],
                )?;
                Ok(Account::read(&found[0], 1)?)
            })?;
            return Ok(Some(held_of(got.account, hash, got.epoch, stored(&with_account(loaded, &now)), got.seq)));
        }
        let again = logins.line.lock().auto_commit(|c| self.read(c, &loaded.username))?;
        let again = again
            .and_then(|r| r.stored)
            .ok_or_else(|| StoreError::IllegalState(format!("no character of {} under its claim", loaded.username)))?;
        Ok(Some(held_of(got.account, hash, got.epoch, stored(&again.row), again.seq)))
    }

    /// The claim as one transaction: the character's session row in this realm made if it is missing, locked, its
    /// holder's liveness and this instance's tested, the next epoch taken and put on the character as its holder,
    /// and the character read under the lock, or stored when this is its first login in this realm.
    fn full_claim(
        &self,
        logins: &mut Logins,
        loaded: &RowRef,
        hash: i64,
        retake: bool,
        via_map: bool,
    ) -> Result<Option<Held>, ClaimError> {
        let (number, own_instance, realm) = (self.node.number, self.node.instance, self.realm_id);
        let mut stale: Option<(i32, i64)> = None;
        let claimed = logins.line.lock().tx(|c| {
            stale = None;
            let found = c.query("SELECT id FROM accounts WHERE lower(username) = lower(?)", &[P::str(&loaded.username)])?;
            let Some(rs) = found.first() else {
                // A login read under a name a rename has since taken from the account.
                return Err(illegal(format!("no account {}", loaded.username)));
            };
            let account = get::long(rs, 1)?;
            c.update(
                "INSERT INTO game_sessions (account_id, realm) SELECT account_id, realm FROM characters WHERE account_id = ? AND realm = ? ON CONFLICT DO NOTHING",
                &[P::Long(account), P::Short(realm)],
            )?;
            let found = c.query(
                "SELECT epoch, world, instance, via_map FROM game_sessions WHERE account_id = ? AND realm = ? FOR UPDATE",
                &[P::Long(account), P::Short(realm)],
            )?;
            let Some(rs) = found.first() else {
                // Every account has its character in every realm whose store has booted (settle_realm).
                return Err(illegal(format!("no character of {} in realm {}", loaded.username, self.realm)));
            };
            let epoch = get::long(rs, 1)?;
            let held_by_map = get::bool(rs, 4)?;
            let world = get::opt_int(rs, 2)?;
            let instance = if world.is_some() { get::long(rs, 3)? } else { 0 };
            let ours = world == Some(number) && instance == own_instance;
            let held = match world {
                _ if ours => !retake,
                Some(world) => self.alive(c, world, instance, true)?,
                None => false,
            };
            if held {
                if let Some(world) = world
                    && held_by_map
                    && world != number
                {
                    return Err(Failure::Thrown(StoreError::HeldByMap { world }));
                }
                return Ok(None);
            }
            if let Some(world) = world
                && !ours
                && self.alive(c, world, instance, false)?
            {
                stale = Some((world, instance));
                return Err(illegal(format!("world {world} instance {instance} is up with a stale heartbeat")));
            }
            if !self.alive(c, number, own_instance, false)? {
                return Err(Failure::Thrown(StoreError::Fenced { world: number }));
            }
            let found = c.query(
                "SELECT online_admits(?, ?, ?)",
                &[P::Long(account), P::Short(realm), P::Double(self.expiry())],
            )?;
            if !get::bool(&found[0], 1)? {
                return Err(Failure::Thrown(full(loaded)));
            }
            if ours {
                self.took_back(loaded, epoch);
            }
            c.update(
                "UPDATE game_sessions SET epoch = ?, world = ?, instance = ?, claimed_at = now(), token_hash = NULL, via_map = ? WHERE account_id = ? AND realm = ?",
                &[P::Long(epoch + 1), P::Int(number), P::Long(own_instance), P::Bool(via_map), P::Long(account), P::Short(realm)],
            )?;
            c.update(
                "UPDATE characters SET holder = ? WHERE account_id = ? AND realm = ?",
                &[P::Long(epoch + 1), P::Long(account), P::Short(realm)],
            )?;
            let r = self
                .read(c, &loaded.username)?
                .and_then(|r| r.stored)
                .ok_or_else(|| illegal(format!("no character of {} under its claim", loaded.username)))?;
            Ok(Some(held_of(account, hash, epoch + 1, stored(&r.row), r.seq)))
        });
        match (claimed, stale) {
            (Err(_), Some((world, instance))) => Err(ClaimError::StaleHolder { world, instance }),
            (claimed, _) => Ok(claimed?),
        }
    }

    /// Whether the world instance is up; with `fresh`, also that its heartbeat is younger than the deployment's
    /// expiry, which a session's holder must be.
    fn alive(&self, c: &mut Conn, world: i32, instance: i64, fresh: bool) -> Result<bool, SqlError> {
        let found = c.query(
            "SELECT up AND instance = ? AND (NOT ? OR heartbeat > now() - make_interval(secs => ?)) FROM worlds WHERE number = ?",
            &[P::Long(instance), P::Bool(fresh), P::Double(self.expiry()), P::Int(world)],
        )?;
        match found.first() {
            Some(rs) => get::bool(rs, 1),
            None => Ok(false),
        }
    }

    fn not_held(&self, id: i64) -> StoreError {
        StoreError::SessionLost(format!("world {} holds no session for character {id}", self.node.number))
    }

    fn lost(&self, ch: &Change) -> StoreError {
        StoreError::SessionLost(format!(
            "world {} no longer holds the session of {} at epoch {}",
            self.node.number, ch.username, ch.epoch
        ))
    }

    fn drop_held(&self, h: &HeldRef) {
        let (id, hash, epoch, together) = {
            let held = locked(h);
            (held.image.id, held.hash, held.epoch, held.together.clone())
        };
        {
            let mut map = locked(&self.held);
            if !map.get(&id).is_some_and(|there| Arc::ptr_eq(there, h)) {
                return;
            }
            map.remove(&id);
        }
        {
            let mut epochs = locked(&self.epochs);
            if epochs.get(&hash) == Some(&epoch) {
                epochs.remove(&hash);
            }
        }
        self.epoch_moved(hash);
        // A character this world no longer holds is written by it no more: the rest of its cluster go on without it.
        for other in together {
            if let Some(o) = self.held(other) {
                locked(&o).together.remove(&id);
            }
        }
        locked(h).together.clear();
    }

    /// Each lane's saves queued at once, so they commit together; a group's as a [`Group`] on the lowest lane among
    /// them.
    fn save_all(&self, saves: Vec<ToSave>) -> Result<Asked, StoreError> {
        let mut by_lane: Vec<(usize, Vec<Task>)> = Vec::new();
        let mut groups: Vec<(i32, Vec<Write>)> = Vec::new();
        let mut out = Vec::with_capacity(saves.len());
        let mut durable = Vec::with_capacity(saves.len());
        let flushed = locked(&self.audit).handed();
        for s in saves {
            let (mut w, done, lasting) = Write::new(s.row.id, Edit::Row(s.row.clone()), s.release);
            w.audit_flush = flushed;
            // A group's saves wait for the log's flush whatever asked for them: a lazy commit a crash of the database
            // lost would leave its members to be written again one at a time, each from its own image, so an item
            // passed between them could be held by both or neither (docs/item-integrity.md §3).
            // A save carrying staff edits waits for the log too: the edits and their marks are durable once it is
            // answered.
            w.periodic = s.periodic && !s.release && s.group == 0 && s.staff_edits.is_empty();
            w.after = self.held(s.row.id).and_then(|h| locked(&h).pending.clone());
            w.hash = username_to_hash(&s.row.username);
            w.handovers = s.handovers;
            w.staff_edits = s.staff_edits;
            w.hosted = s.hosted;
            w.joint = s.joint;
            if s.group == 0 {
                let lane = self.lane_of(w.hash);
                match by_lane.iter_mut().find(|l| l.0 == lane) {
                    Some(l) => l.1.push(Task::Write(Box::new(w))),
                    None => by_lane.push((lane, vec![Task::Write(Box::new(w))])),
                }
            } else {
                match groups.iter_mut().find(|g| g.0 == s.group) {
                    Some(g) => g.1.push(w),
                    None => groups.push((s.group, vec![w])),
                }
            }
            out.push(done);
            durable.push(lasting);
        }
        // A call that fails queues nothing, so its caller may ask for each save again (docs/item-integrity.md §15.4):
        // a lane let go refuses here, before any of the pass is queued or a character's last commit moved.
        for l in &self.lanes {
            l.refuse_if_closed()?;
        }
        for (lane, tasks) in by_lane {
            self.lanes[lane].submit(tasks)?;
        }
        for (_, writes) in groups {
            let on: BTreeSet<usize> = writes.iter().map(|w| self.lane_of(w.hash)).collect();
            let committed = Latch::new();
            let mut before = Vec::new();
            for w in &writes {
                if let Some(h) = self.held(w.id) {
                    let mut h = locked(&h);
                    // A character twice in the group (its save and its logout's in one pass) waits for an earlier
                    // group once: the second finds this group's own commit, which it must not wait for.
                    if let Some(earlier) = &h.pending
                        && !Arc::ptr_eq(earlier, &committed)
                        && !earlier.is_done()
                    {
                        before.push(earlier.clone());
                    }
                    h.pending = Some(committed.clone());
                }
            }
            let first = *on.first().expect("a group has a write");
            let mut markers = Vec::new();
            for &lane in on.iter().skip(1) {
                // What another lane of the group's characters runs when it comes to it: it tells the group it is
                // reached.
                let here = Latch::new();
                before.push(here.clone());
                markers.push((lane, self.on_lane(&writes, lane), Task::Call(Box::new(move || here.complete()))));
            }
            self.lanes[first].submit(vec![Task::Group(Group { writes, op: None, before, committed })])?;
            for (lane, names, marker) in markers {
                self.lanes[lane].submit_naming(vec![marker], &names)?;
            }
        }
        Ok(Asked { saves: out, durable })
    }

    /// The characters of `writes` on lane `lane`.
    fn on_lane(&self, writes: &[Write], lane: usize) -> Vec<i64> {
        writes.iter().filter(|w| self.lane_of(w.hash) == lane).map(|w| w.id).collect()
    }

    /// One of a held character's writes alone, of the fields `kind` names, on its lane; refused at once when this
    /// world holds no session for it. One still queued of the same kind takes it on ([`Queue::push`]).
    fn write_alone(&self, id: i64, kind: Alone, change: Edit) -> Completion<()> {
        let Some(known) = self.held(id) else {
            return Completion::failed(self.not_held(id));
        };
        let (mut w, done, _durable) = Write::new(id, change, false);
        w.alone = Some(kind);
        let hash = {
            let known = locked(&known);
            w.after = known.pending.clone();
            known.hash
        };
        match self.lane(hash).submit(vec![Task::Write(Box::new(w))]) {
            Ok(()) => done,
            Err(e) => Completion::failed(e),
        }
    }

    /// A run of writes, on a lane: each character's in the order they were made, folded into what it becomes, then
    /// all of them, and an auction house operation's rows, committed together (`commit`).
    fn write(&self, lane: &Lane, mut run: Vec<Write>, grouped: bool, op: Option<OpAsked>) {
        if self.apart(&mut run, grouped, op.is_some()) {
            if let Some(op) = op {
                op.fail(StoreError::sql(
                    "08000",
                    "an auction house operation's cluster is written only with the rest of a cluster whose transaction met the database out of reach",
                ));
            }
            return;
        }
        let actor = run.first().map(|w| w.id);
        let mut changes: Vec<Change> = Vec::new();
        for mut w in run {
            if w.is_done() {
                continue;
            }
            let at = match changes.iter().position(|ch| ch.id == w.id) {
                Some(at) => {
                    if changes[at].release {
                        w.fail(&self.not_held(w.id));
                        continue;
                    }
                    at
                }
                None => {
                    let Some(h) = self.held(w.id) else {
                        w.fail(&self.not_held(w.id));
                        continue;
                    };
                    // A write alone queued behind a group of the character's on another lane waits for that group's
                    // commit; a group's own writes wait as their group does (`Group.before`).
                    if !grouped && let Some(after) = &w.after {
                        after.join();
                    }
                    let (account, epoch, image) = {
                        let held = locked(&h);
                        (held.account, held.epoch, held.image.clone())
                    };
                    changes.push(Change {
                        held: h,
                        id: w.id,
                        account,
                        epoch,
                        username: image.username.clone(),
                        writes: Vec::new(),
                        next: image,
                        release: false,
                    });
                    changes.len() - 1
                }
            };
            changes[at].release |= w.release;
            changes[at].writes.push(w);
        }
        for ch in &mut changes {
            let image = locked(&ch.held).image.clone();
            ch.next = folded(&ch.writes, &image);
        }
        let op = match (op, actor) {
            (Some(op), Some(actor)) if !changes.iter().any(|ch| ch.id == actor) => {
                // The player's write was refused before the transaction: the session is not this world's. The
                // others' are not written without it.
                let e = self.not_held(actor);
                for w in changes.iter_mut().flat_map(|ch| &mut ch.writes) {
                    w.fail(&e);
                }
                op.fail(e);
                return;
            }
            (op, _) => op,
        };
        if !changes.is_empty() {
            let mut line = lane.line.lock();
            self.commit(lane, &mut line, &mut changes, grouped, op);
        }
    }

    /// A cluster that met the database out of reach may have landed or not: none of its characters is written
    /// without the rest of it until a transaction holding all of them commits, nor is any character written in a
    /// cluster with one of them (docs/item-integrity.md §14.4). A write that would is failed here, before the
    /// transaction, as out of reach, which the world asks again: a write alone, or every write of the cluster it is
    /// written with. Whether the whole run was failed so: an auction house operation, whose writes are one cluster
    /// (`all`), with its answer.
    fn apart(&self, run: &mut [Write], grouped: bool, all: bool) -> bool {
        let together: Vec<Option<HashSet<i64>>> =
            run.iter().map(|w| self.held(w.id).map(|h| locked(&h).together.clone())).collect();
        if !together.iter().any(|t| t.as_ref().is_some_and(|t| !t.is_empty())) {
            return false;
        }
        // Written here: every character of the run but those refused, until no more is refused, since a refused one
        // may be another's mark.
        let mut here: HashSet<i64> = run.iter().map(|w| w.id).collect();
        let mut refused: HashSet<i64> = HashSet::new();
        let mut more = true;
        while more {
            more = false;
            for k in 0..run.len() {
                let (id, joint) = (run[k].id, run[k].joint);
                let Some(marks) = together[k].as_ref().filter(|t| !t.is_empty()) else {
                    continue;
                };
                if refused.contains(&id) || grouped && marks.iter().all(|m| here.contains(m)) {
                    continue;
                }
                for x in run.iter() {
                    if x.id == id || grouped && joint != 0 && x.joint == joint {
                        refused.insert(x.id);
                        here.remove(&x.id);
                    }
                }
                more = true;
            }
        }
        if refused.is_empty() {
            return false;
        }
        for w in run.iter_mut() {
            if (all || refused.contains(&w.id)) && !w.is_done() {
                w.fail(&StoreError::sql(
                    "08000",
                    format!(
                        "character {} is written only with the rest of its cluster, whose transaction met the database out of reach",
                        w.id
                    ),
                ));
            }
        }
        all || here.is_empty()
    }

    /// The characters' writes in one transaction: every character's row in one batch, each written only where its
    /// holder is the epoch this world claimed and its save sequence the image's, a final save's with its holder
    /// cleared, then the dependent rows of those written, the hand-overs and the auction house's rows. A character whose holder moved has
    /// lost its session: left out, the others committed. A character whose save sequence moved (a commit whose
    /// outcome the store did not know, a lazy commit lost in a crash of the database) is read again under its row
    /// lock and written against what is stored, in the same transaction (docs/schema.md §2.3); so is a final save
    /// that an earlier commit of its own made, landed with its answer lost (`final_commit_landed`). Once it
    /// commits, the final saves' sessions are released (`release_sessions`). While the database is out of reach
    /// nothing is written and every write fails as such, to be asked again together. Any other failure has the
    /// transaction written again one character at a time, so it fails only what it is about: a group's save that
    /// cannot be written does not keep the others' from being (`docs/item-integrity.md`).
    fn commit(&self, lane: &Lane, line: &mut Own, changes: &mut [Change], grouped: bool, op: Option<OpAsked>) {
        // The audit log's lines of what the saves cover reach the operating system before the commit is sent
        // (`AuditBarrier`).
        let flushed = changes.iter().flat_map(|ch| &ch.writes).map(|w| w.audit_flush).max().unwrap_or(0).max(0);
        let audit = locked(&self.audit).clone();
        audit.await_written(flushed);
        let lazy = self.lazy_autosaves.load(Ordering::SeqCst)
            && op.is_none()
            && changes.iter().all(|ch| ch.writes.iter().all(|w| w.periodic));
        let mut attempt: Option<Outcome> = None;
        let mut refused: Option<Refused> = None;
        let ran = (|| {
            // In the order a `java.util.HashSet` gives them, which is the order the dictionary's ids are drawn in.
            let mut named: JavaHashMap<String, ()> = JavaHashMap::new();
            for ch in changes.iter() {
                for key in Batch::keys_of(&ch.next) {
                    named.put(key, ());
                }
            }
            self.keys.add(named.keys().map(String::as_str))?;
            line.tx(|c| {
                let o = attempt.insert(Outcome::default());
                if !lazy {
                    c.update("SET LOCAL synchronous_commit = on", &[])?;
                }
                for ch in changes.iter() {
                    if self.final_commit_landed(c, ch)? {
                        o.released_before.insert(ch.id);
                    }
                }
                let mut rows = Batch::new(&self.keys);
                for ch in changes.iter() {
                    if !o.lost.contains(&ch.id) && !o.released_before.contains(&ch.id) {
                        let (seq, image) = {
                            let held = locked(&ch.held);
                            (held.seq, held.image.clone())
                        };
                        rows.add(ch.account, ch.epoch, seq, ch.release, &image, &ch.next)?;
                    }
                }
                let unwritten = rows.flush_characters(c)?;
                // The ids as the Java store's sets hold them: those the batch missed copied into a set sized for
                // them, then the final saves an earlier commit made.
                let mut first: JavaHashMap<i64, ()> = JavaHashMap::new();
                let mut before: JavaHashMap<i64, ()> = JavaHashMap::new();
                for ch in changes.iter() {
                    if unwritten.contains(&ch.id) {
                        first.put(ch.id, ());
                    }
                    if o.released_before.contains(&ch.id) {
                        before.put(ch.id, ());
                    }
                }
                let mut ordered: JavaHashMap<i64, ()> =
                    JavaHashMap::with_capacity(((first.len() as f32 / 0.75) as i32 + 1).max(16));
                for id in first.keys().chain(before.keys()) {
                    ordered.put(*id, ());
                }
                let ids: Vec<i64> = ordered.keys().copied().collect();
                let missed: HashSet<i64> = ids.iter().copied().collect();
                if !missed.is_empty() {
                    self.reread(c, changes, &ids, &missed, o)?;
                }
                let mut skip = o.lost.clone();
                skip.extend(missed.iter().copied());
                rows.flush_dependents(c, &skip)?;
                self.write_handovers(c, changes, o)?;
                self.write_staff_edits(c, changes, o)?;
                self.write_hosted_memory(c, changes, o)?;
                if let Some(asked) = &op {
                    refused = None;
                    // The operation's player's session lost: nothing of the group is written, so its answer, the
                    // loss, is that of a transaction that wrote nothing.
                    if o.lost.contains(&changes[0].id) {
                        return Err(Failure::Thrown(self.lost(&changes[0])));
                    }
                    let mut posts = Vec::new();
                    let wrote = self.auctions.apply(c, &asked.op, changes[0].id, &mut posts);
                    let wrote = wrote.map_err(|stopped| stopped.into_failure(&mut refused))?;
                    for m in posts {
                        self.post(c, &mut o.after, m)?;
                    }
                    o.answer = Some(wrote);
                }
                Ok(())
            })
        })();
        if let Err(e) = ran {
            let unsure = e.out_of_reach();
            // An auction house operation and its group commit together or not at all: never split.
            if op.is_none() && changes.len() > 1 && !unsure {
                for ch in changes.iter_mut() {
                    self.commit(lane, line, std::slice::from_mut(ch), false, None);
                }
                return;
            }
            if unsure && grouped {
                // Each cluster's characters are written afterwards only together, each joining the others' marks.
                let mut clusters: HashMap<i64, HashSet<i64>> = HashMap::new();
                for ch in changes.iter() {
                    let joint = ch.writes[0].joint;
                    if joint != 0 {
                        clusters.entry(joint).or_default().insert(ch.id);
                    }
                }
                for ch in changes.iter() {
                    if let Some(cluster) = clusters.get(&ch.writes[0].joint)
                        && cluster.len() > 1
                    {
                        let mut held = locked(&ch.held);
                        held.together.extend(cluster.iter().copied());
                        held.together.remove(&ch.id);
                    }
                }
            }
            for ch in changes.iter_mut() {
                // A write that ran may have landed: what it would leave. One that never ran leaves what was known.
                if unsure && let Some(t) = attempt.as_mut().and_then(|o| o.tried.remove(&ch.id)) {
                    let mut held = locked(&ch.held);
                    let mut if_landed = t.known.clone();
                    if_landed.extend(t.written);
                    held.unsure_seq = t.against + 1;
                    if ch.release {
                        let seq = held.unsure_seq;
                        held.unsure_releases.insert(seq);
                    }
                    held.unsure_if_landed = if_landed;
                    held.unsure_if_not = t.known;
                }
                for w in &mut ch.writes {
                    w.fail(&e);
                }
            }
            if let Some(asked) = op {
                if matches!(e, StoreError::SessionLost(_)) {
                    self.drop_held(&changes[0].held);
                }
                match refused {
                    Some(r) => asked.answer.complete(Ok(Err(market::Failed::Refused { why: r.why, rows: r.rows }))),
                    None => asked.fail(e),
                }
            }
            return;
        }
        let mut outcome = attempt.take().unwrap_or_default();
        let mut released: Vec<&mut Change> = Vec::new();
        let mut committed: Vec<&mut Change> = Vec::new();
        let total = changes.len();
        for ch in changes.iter_mut() {
            if outcome.lost.contains(&ch.id) {
                self.drop_held(&ch.held);
                let e = self.lost(ch);
                for w in &mut ch.writes {
                    w.fail(&e);
                }
                continue;
            }
            {
                let mut held = locked(&ch.held);
                held.unsure_seq = -1;
                held.unsure_releases.clear();
                held.unsure_if_landed.clear();
                held.unsure_if_not.clear();
                held.together.clear();
                if !ch.release {
                    match (outcome.reread.get(&ch.id), outcome.reread_next.get(&ch.id)) {
                        (Some(read), Some(next)) => {
                            held.image = stored(next);
                            held.seq = read.seq + 1;
                        }
                        _ => {
                            held.image = stored(&ch.next);
                            held.seq += 1;
                        }
                    }
                }
            }
            if ch.release { released.push(ch) } else { committed.push(ch) }
        }
        // On the connection the commit ran on, before the release's transaction may open another.
        if lazy {
            let lasting: Vec<Completer<()>> =
                committed.iter_mut().flat_map(|ch| &mut ch.writes).flat_map(|w| w.durables()).collect();
            if !lasting.is_empty() {
                lane.committed_lazily(line, lasting);
            }
        } else if outcome.lost.len() < total {
            lane.committed_durably(line);
        }
        // Let go before the release, so that one which fails leaves a doubtful account the beat's settling finds held
        // by no character here, and releases.
        for ch in &released {
            self.drop_held(&ch.held);
        }
        if !released.is_empty() {
            self.release_sessions(line, &released);
        }
        for ch in committed {
            for w in &mut ch.writes {
                w.succeed(!lazy);
            }
        }
        for ch in released {
            for w in &mut ch.writes {
                w.succeed(true);
            }
        }
        if let Some(asked) = op {
            for m in std::mem::take(&mut outcome.after) {
                self.node.endpoint.post(m);
            }
            asked.answer.complete(Ok(Ok(outcome.answer.take().unwrap_or_default())));
        }
    }

    // ---- the auction house: the realm's, shared by its worlds (docs/auction-house.md) ----

    /// The operation with its rows as one [`Group`], as a joint save is one (D-joint-saves): on the lowest of their
    /// characters' lanes once each other lane has reached its marker, after each character's earlier writes, so the
    /// player and the players its saves go with are written as the operation leaves them or not at all. With no
    /// rows, a transaction of its own.
    fn auction(self: &Arc<Shared>, op: market::Op, rows: Vec<ToSave>) -> Result<market::Submitted, StoreError> {
        let (answer, read) = Completion::pair();
        if rows.is_empty() {
            let store = self.clone();
            self.market.submit(vec![Task::Call(Box::new(move || {
                let mut refused: Option<Refused> = None;
                let mut after: Vec<Message> = Vec::new();
                let ran = store.db.tx(|c| {
                    c.update("SET LOCAL synchronous_commit = on", &[])?;
                    refused = None;
                    after.clear();
                    let mut posts = Vec::new();
                    let a = store
                        .auctions
                        .apply(c, &op, -1, &mut posts)
                        .map_err(|stopped| stopped.into_failure(&mut refused))?;
                    for m in posts {
                        store.post(c, &mut after, m)?;
                    }
                    Ok(a)
                });
                if ran.is_ok() {
                    for m in after {
                        store.node.endpoint.post(m);
                    }
                }
                answer.complete(Ok(match (ran, refused) {
                    (Ok(a), _) => Ok(a),
                    (Err(_), Some(r)) => Err(market::Failed::Refused { why: r.why, rows: r.rows }),
                    (Err(e), None) => Err(market::Failed::Store(e)),
                }));
            }))])?;
            return Ok(market::Submitted { answer: read, rows: Vec::new() });
        }
        let actor = rows[0].row.id;
        if self.held(actor).is_none() {
            let e = self.not_held(actor);
            answer.complete(Ok(Err(market::Failed::Store(e.clone()))));
            return Ok(market::Submitted {
                answer: read,
                rows: rows.iter().map(|_| Completion::failed(e.clone())).collect(),
            });
        }
        for l in &self.lanes {
            l.refuse_if_closed()?;
        }
        let mut writes = Vec::with_capacity(rows.len());
        let mut written = Vec::with_capacity(rows.len());
        let flushed = locked(&self.audit).handed();
        for t in rows {
            let (mut w, done, _durable) = Write::new(t.row.id, Edit::Row(t.row.clone()), false);
            w.audit_flush = flushed;
            w.hash = username_to_hash(&t.row.username);
            w.handovers = t.handovers;
            w.staff_edits = t.staff_edits;
            w.hosted = t.hosted;
            w.joint = t.joint;
            writes.push(w);
            written.push(done);
        }
        let on: BTreeSet<usize> = writes.iter().map(|w| self.lane_of(w.hash)).collect();
        let committed = Latch::new();
        let mut before = Vec::new();
        for w in &writes {
            if let Some(h) = self.held(w.id) {
                let mut h = locked(&h);
                if let Some(earlier) = &h.pending
                    && !Arc::ptr_eq(earlier, &committed)
                    && !earlier.is_done()
                {
                    before.push(earlier.clone());
                }
                h.pending = Some(committed.clone());
            }
        }
        let first = *on.first().expect("an operation's rows have a write");
        let mut markers = Vec::new();
        for &lane in on.iter().skip(1) {
            let here = Latch::new();
            before.push(here.clone());
            markers.push((lane, self.on_lane(&writes, lane), Task::Call(Box::new(move || here.complete()))));
        }
        let group = Group { writes, op: Some(OpAsked { op, answer }), before, committed };
        self.lanes[first].submit(vec![Task::Group(group)])?;
        for (lane, names, marker) in markers {
            self.lanes[lane].submit_naming(vec![marker], &names)?;
        }
        Ok(market::Submitted { answer: read, rows: written })
    }

    /// Whether the operation landed: its mark, read under the character's row lock, so a commit still finishing is
    /// waited for. On the character's lane, after its writes asked for before.
    fn auction_landed(self: &Arc<Shared>, character_id: i64, key: i64) -> Completion<bool> {
        let Some(known) = self.held(character_id) else {
            return Completion::failed(self.not_held(character_id));
        };
        let hash = locked(&known).hash;
        let lane = self.lane(hash).clone();
        self.call(&lane, move |store| {
            store.db.tx(|c| {
                c.query("SELECT 1 FROM characters WHERE id = ? FOR UPDATE", &[P::Long(character_id)])?;
                let rows = c.query(
                    "SELECT instance, op_key FROM auction_marks WHERE character_id = ?",
                    &[P::Long(character_id)],
                )?;
                Ok(match rows.first() {
                    Some(rs) => get::long(rs, 1)? == store.node.instance && get::long(rs, 2)? == key,
                    None => false,
                })
            })
        })
    }

    /// The sessions of final saves whose commit has been answered, released in a transaction of their own that
    /// waits for the log: each where it is still this world's at the epoch it claimed. The final save's transaction
    /// cleared the character's holder and kept the session, so until this world has its answer no other world's
    /// claim takes the session, and no other world plays the character while this world may still change it: a
    /// final save whose answer was lost is asked again and written first (docs/backbone.md, Sessions). A release
    /// that fails leaves its account doubtful, its session released at the next beat that reaches the database
    /// (`settle`); its save has committed all the same.
    fn release_sessions(&self, line: &mut Own, released: &[&mut Change]) {
        let (realm, number, instance) = (self.realm_id, self.node.number, self.node.instance);
        let each: Vec<Vec<P>> = released
            .iter()
            .map(|ch| vec![P::Long(ch.account), P::Short(realm), P::Long(ch.epoch), P::Int(number), P::Long(instance)])
            .collect();
        let opened: Vec<Vec<u8>> = released.iter().filter_map(|ch| locked(&ch.held).token.clone()).collect();
        let let_go = line.tx(|c| {
            c.update("SET LOCAL synchronous_commit = on", &[])?;
            c.batch(
                "UPDATE game_sessions SET world = NULL, instance = NULL WHERE account_id = ? AND realm = ? AND epoch = ? AND world = ? AND instance = ?",
                &each,
            )?;
            for token in &opened {
                tokens::logged_out(c, token)?;
            }
            Ok(())
        });
        if let Err(e) = let_go {
            let mut doubtful = locked(&self.doubtful);
            for ch in released {
                doubtful.insert(ch.username.clone());
            }
            self.node.log_line(&format!(
                "could not release the sessions of {} final saves, released at the next beat that reaches the database: {e}",
                released.len()
            ));
        }
    }

    /// Whether `ch`, a final save, finds an earlier commit of its own landed with its answer lost: the session
    /// still this world's at the epoch it claimed, and the character as that commit left it, its holder cleared and
    /// its save sequence one that an unanswered final commit since the last answered one would have left, which
    /// only a write of this world's moves it to. Both rows locked, the session's first, the claims' order. A
    /// session reaped or claimed since is not this world's: the save is then a session lost, and writes nothing.
    fn final_commit_landed(&self, c: &mut Conn, ch: &Change) -> Result<bool, SqlError> {
        let releases = locked(&ch.held).unsure_releases.clone();
        if !ch.release || releases.is_empty() {
            return Ok(false);
        }
        let found = c.query(
            "SELECT epoch = ? AND world = ? AND instance = ? FROM game_sessions WHERE account_id = ? AND realm = ? FOR UPDATE",
            &[
                P::Long(ch.epoch),
                P::Int(self.node.number),
                P::Long(self.node.instance),
                P::Long(ch.account),
                P::Short(self.realm_id),
            ],
        )?;
        match found.first() {
            Some(rs) if get::bool(rs, 1)? => {}
            _ => return Ok(false),
        }
        let found = c.query("SELECT holder, save_seq FROM characters WHERE id = ? FOR UPDATE", &[P::Long(ch.id)])?;
        Ok(match found.first() {
            Some(rs) => get::long(rs, 1)? == 0 && releases.contains(&get::long(rs, 2)?),
            None => false,
        })
    }

    /// The characters whose row the batch did not write: under their row locks, a holder that moved is a session
    /// lost, and a save sequence that moved an image to read again, written against what is stored.
    fn reread(
        &self,
        c: &mut Conn,
        changes: &[Change],
        ids: &[i64],
        missed: &HashSet<i64>,
        o: &mut Outcome,
    ) -> Result<(), Failure> {
        let mut found: HashMap<i64, (i64, i64)> = HashMap::new();
        for rs in c.query(
            "SELECT id, holder, save_seq FROM characters WHERE id = ANY (?) FOR UPDATE",
            &[P::Longs(ids.to_vec())],
        )? {
            found.insert(get::long(&rs, 1)?, (get::long(&rs, 2)?, get::long(&rs, 3)?));
        }
        let mut again = Batch::new(&self.keys);
        for ch in changes {
            let id = ch.id;
            if !missed.contains(&id) {
                continue;
            }
            // A final save whose release an earlier commit of its own made finds the holder that commit cleared.
            let holder = if o.released_before.contains(&id) { 0 } else { ch.epoch };
            if found.get(&id).is_none_or(|f| f.0 != holder) {
                o.lost.insert(id);
                continue;
            }
            let Some(read) = self.read_by_id(c, id)?.and_then(|r| r.stored).filter(|s| s.row.id == id) else {
                o.lost.insert(id);
                continue;
            };
            let image = stored(&read.row);
            {
                let held = locked(&ch.held);
                if held.unsure_seq >= 0 {
                    o.landed.insert(
                        id,
                        if read.seq == held.unsure_seq {
                            held.unsure_if_landed.clone()
                        } else {
                            held.unsure_if_not.clone()
                        },
                    );
                }
            }
            let next = folded(&ch.writes, &image);
            again.add(ch.account, holder, read.seq, ch.release, &image, &next)?;
            o.reread.insert(id, Stored { row: (*image).clone(), seq: read.seq });
            o.reread_next.insert(id, next);
        }
        if again.any() {
            if !again.flush_characters(c)?.is_empty() {
                return Err(SqlError::new(None, "a character read again under its row lock was not written").into());
            }
            again.flush_dependents(c, &o.lost)?;
        }
        Ok(())
    }

    /// The hand-overs the saves carry, each a row in the transaction that writes its taker: stored exactly when the
    /// taker's gain is, a deliberate deviation (design §2, D-handover-rows).
    fn write_handovers(&self, c: &mut Conn, changes: &[Change], o: &mut Outcome) -> Result<(), SqlError> {
        let mut each: Vec<Vec<P>> = Vec::new();
        for ch in changes {
            let id = ch.id;
            if o.lost.contains(&id) {
                continue;
            }
            // Those unanswered commits stored already, each once.
            let (seq, if_not) = {
                let held = locked(&ch.held);
                (held.seq, held.unsure_if_not.clone())
            };
            let known = o.landed.get(&id).cloned().unwrap_or(if_not);
            let mut stored = known.clone();
            let mut written = Vec::new();
            for w in &ch.writes {
                for h in &w.handovers {
                    if let Some(at) = stored.iter().position(|s| s == h) {
                        stored.remove(at);
                        continue;
                    }
                    written.push(h.clone());
                    each.push(vec![
                        P::Short(self.realm_id),
                        P::Int(self.node.number),
                        P::Long(h.pass),
                        P::Long(h.pair),
                        P::Long(h.giver),
                        P::Long(h.taker),
                        P::Int(h.item),
                        P::Bool(h.noted),
                        P::Long(h.amount),
                        P::str(&h.cause),
                        P::TimestampMs(h.time_ms),
                    ]);
                }
            }
            let against = o.reread.get(&id).map_or(seq, |r| r.seq);
            o.tried.insert(id, Tried { against, known, written });
        }
        // An INSERT … VALUES: the driver's batch of it is rewritten into multi-row inserts.
        c.insert_batch(
            "INSERT INTO handovers (realm, world, save_pass, pairing, giver, taker, item_id, noted, amount, cause, at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            &each,
        )
    }

    /// The staff edits the written characters' saves carry, each marked made with its staff row while it is still
    /// open, in the transaction that writes the character as the edit left it; a character whose session was lost
    /// writes none (docs/staff-edits.md §4).
    fn write_staff_edits(&self, c: &mut Conn, changes: &[Change], o: &Outcome) -> Result<(), SqlError> {
        for ch in changes {
            if o.lost.contains(&ch.id) {
                continue;
            }
            let mut seen: HashSet<&str> = HashSet::new();
            for w in &ch.writes {
                for d in &w.staff_edits {
                    if seen.insert(&d.request_id) {
                        staff_edit_rows::made(c, self.node.number, &d.request_id, &d.before, &d.after, &d.line)?;
                    }
                }
            }
        }
        Ok(())
    }

    /// What of hosted bots' memory the written characters' saves carry, in the transaction that writes them: each
    /// store as the latest save that changed it has it (docs/hosted-engine.md §10). A character whose session was
    /// lost writes none.
    /// A deliberate deviation (design §2, D-hosted-engine).
    fn write_hosted_memory(&self, c: &mut Conn, changes: &[Change], o: &Outcome) -> Result<(), SqlError> {
        for ch in changes {
            if o.lost.contains(&ch.id) {
                continue;
            }
            let mut last: Option<&hosted_memory::Saved> = None;
            let (mut bot, mut mine, mut user) = (None, None, None);
            for w in &ch.writes {
                let Some(h) = &w.hosted else {
                    continue;
                };
                last = Some(h);
                bot = h.bot.as_ref().or(bot);
                mine = h.world_memory.as_ref().or(mine);
                user = h.user.as_ref().or(user);
            }
            if let Some(last) = last {
                hosted_memory_rows::write(c, ch.id, last.user_id, last.world, bot, mine, user)?;
            }
        }
        Ok(())
    }

    /// One of the kept memory's rows read or written, on the lane of the character `character`, or of user
    /// `user_id` where `character_id` is 0: in order with the character's saves.
    fn hosted_memory_lane<T: Send + 'static>(
        self: &Arc<Shared>,
        user_id: i64,
        character_id: i64,
        character: &str,
        mut work: impl FnMut(&mut Conn) -> Result<T, SqlError> + Send + 'static,
    ) -> Completion<T> {
        let hash = username_to_hash(&if character_id != 0 { character.to_string() } else { format!("u{user_id}") });
        let lane = self.lanes[self.lane_of(hash)].clone();
        self.call(&lane, move |store| store.db.tx(|c| Ok(work(c)?)))
    }

    fn release(self: &Arc<Shared>, id: i64) -> Completion<()> {
        if self.held(id).is_none() {
            return Completion::done(());
        }
        self.login(move |store, logins| {
            let Some(h) = store.held(id) else {
                return Ok(());
            };
            let (account, epoch, token, username) = {
                let held = locked(&h);
                (held.account, held.epoch, held.token.clone(), held.image.username.clone())
            };
            let (realm, number, instance) = (store.realm_id, store.node.number, store.node.instance);
            let let_go = logins.line.lock().tx(|c| {
                c.update(
                    "WITH f AS (UPDATE game_sessions SET world = NULL, instance = NULL WHERE account_id = ? AND realm = ? AND epoch = ? AND world = ? AND instance = ? RETURNING account_id) UPDATE characters SET holder = 0 WHERE id = ? AND holder = ? AND EXISTS (SELECT 1 FROM f)",
                    &[
                        P::Long(account),
                        P::Short(realm),
                        P::Long(epoch),
                        P::Int(number),
                        P::Long(instance),
                        P::Long(id),
                        P::Long(epoch),
                    ],
                )?;
                if let Some(token) = &token {
                    tokens::logged_out(c, token)?;
                }
                Ok(())
            });
            if let_go.is_err() {
                // Its commit may have landed with the answer lost: the session is released once the database answers.
                locked(&store.doubtful).insert(username);
            }
            // The world let the claim go: a release that failed leaves the session this instance's, which the next
            // claim here takes back, or the next beat that reaches the database releases.
            store.drop_held(&h);
            let_go
        })
    }

    /// What the world's heartbeat runs after each beat that reached the database ([`PgCharacterStore::new`]).
    fn after_beat(self: &Arc<Shared>) {
        self.settle_doubts();
        self.read_logs();
        self.keep_tokens_open();
    }

    fn close(&self) {
        *locked(&self.stopped.0) = true;
        self.stopped.1.notify_all();
        if let Some(stop) = locked(&self.stop_settling).take() {
            stop();
        }
        for lane in &self.lanes {
            lane.close();
        }
        self.login_lane.close();
        locked(&self.logins).line.lock().close();
        self.account_lane.close();
        self.market.close();
    }
}

/// The token that opened the read of `loaded`, taken off with every one kept before it; none for none.
fn opened_by(opened: &mut VecDeque<Opened>, loaded: &RowRef) -> Option<Vec<u8>> {
    let at = opened.iter().position(|o| Arc::ptr_eq(&o.row, loaded))?;
    opened.drain(..=at).next_back().map(|o| o.token)
}

/// The read that loaded `loaded`, taken off with every read before it; none for none kept.
fn seen_by(seen: &mut VecDeque<Seen>, loaded: &RowRef) -> Option<Seen> {
    let at = seen.iter().position(|s| Arc::ptr_eq(&s.row, loaded))?;
    seen.drain(..=at).next_back()
}

fn login_data(rs: &tokio_postgres::Row, at: usize) -> Result<LoginData, SqlError> {
    Ok(LoginData { password: get::string(rs, at)?, salt: get::string(rs, at + 1)?, banned: get::long(rs, at + 2)? })
}

impl AuctionStore for PgCharacterStore {
    fn load_auctions(&self) -> Completion<market::Tables> {
        self.shared.pooled(|store| {
            store.db.idempotent(|c| {
                let mut auctions = Vec::new();
                for rs in c.query(
                    "SELECT id, item_id, amount, amount_left, price, seller, seller_name, buyers, sold_out, cancelled, time_ws, version FROM auctions WHERE realm = ? ORDER BY id",
                    &[P::Short(store.realm_id)],
                )? {
                    auctions.push(auction_ops::auction_of(&rs)?);
                }
                let mut claims = Vec::new();
                for rs in c.query(
                    "SELECT id, character_id, item_id, amount, time_ws, claim_ws, claimed, explanation, version FROM auction_claims WHERE realm = ? ORDER BY id",
                    &[P::Short(store.realm_id)],
                )? {
                    claims.push(auction_ops::claim_of(&rs)?);
                }
                Ok(market::Tables { auctions, claims })
            })
        })
    }

    fn auction(&self, op: market::Op, rows: Vec<ToSave>) -> Result<market::Submitted, StoreError> {
        self.shared.auction(op, rows)
    }

    fn auction_landed(&self, character_id: i64, key: i64) -> Completion<bool> {
        self.shared.auction_landed(character_id, key)
    }

    fn staff_refused(&self, request: &str, line: &str) -> Completion<()> {
        let (request, line) = (request.to_string(), line.to_string());
        self.shared
            .pooled(move |store| store.db.tx(|c| Ok(auction_ops::staff_refused(c, &request, &line)?)).map(|_| ()))
    }
}

impl CharacterStore for PgCharacterStore {
    /// One transaction on the account lane (PgCharacterStore.java:929-960): the account's user and its accounts
    /// locked, the change applied with its version and its staff row. Telling the other worlds is the bus's, and
    /// waiting out an outage of the database is not built: the change fails as its transaction does.
    fn staff_edit_not_made(&self, request_id: &str, attempt: i32, line: Option<&str>) -> Completion<()> {
        let hash = i64::from(fastrsc_java::hash::utf16_hash(request_id.encode_utf16()));
        let lane = self.shared.lanes[self.shared.lane_of(hash)].clone();
        let (request_id, line) = (request_id.to_string(), line.map(str::to_string));
        self.shared.call(&lane, move |store| {
            store.db.tx(|c| Ok(staff_edit_rows::not_made(c, &request_id, attempt, line.as_deref())?)).map(|_| ())
        })
    }

    fn change_account(
        &self,
        change: api::AccountChange,
        out_of_reach: Option<api::OutOfReach>,
    ) -> Completion<api::ChangeOutcome> {
        self.shared.change_account(change, out_of_reach)
    }

    fn rename(
        &self,
        r: api::Rename,
        how: api::Renaming,
        out_of_reach: Option<api::OutOfReach>,
    ) -> Completion<api::Renamed> {
        self.shared.rename(r, how, out_of_reach)
    }

    /// The lines told, through every world, to each other account of `username`'s user that a world holds: the
    /// world holding it tells its player (`StaffOrder.Told`) (PgCharacterStore.java:1254-1281).
    fn tell_other_characters(&self, username: &str, lines: Vec<String>) -> Completion<()> {
        if lines.is_empty() {
            return Completion::done(());
        }
        let username = username.to_string();
        self.shared.pooled(move |store| {
            let names = store.db.idempotent(|c| {
                let mut out = Vec::new();
                for rs in c.query(
                    "SELECT o.username FROM accounts a JOIN accounts o ON o.user_id = a.user_id AND o.id <> a.id WHERE lower(a.username) = lower(?) AND EXISTS (SELECT 1 FROM game_sessions s WHERE s.account_id = o.id AND s.world IS NOT NULL) ORDER BY o.id",
                    &[P::str(&username)],
                )? {
                    out.push(get::string(&rs, 1)?);
                }
                Ok(out)
            })?;
            for name in names {
                let told = fastrsc_server::social::staff_order::Told { username: name, lines: lines.clone() };
                let body = crate::social::wire::staff(&crate::social::wire::Staff {
                    realm: String::new(),
                    order: fastrsc_server::social::staff_order::StaffOrder::Told(told),
                })
                .map_err(|e| StoreError::IllegalState(e.to_string()))?;
                store.node.endpoint.post(Message::of(crate::bus::ALL_WORLDS, crate::social::wire::STAFF, body));
            }
            Ok(())
        })
    }

    /// The character's tile, under its session's lock as an item's removal is ([`Shared::unheld`]): refused with
    /// `SessionHeld` while any world holds the character, whose next save would write its own tile over this one
    /// (PgCharacterStore.java:1318-1333).
    fn move_character(&self, username: &str, character_id: i64, x: i32, y: i32) -> Completion<()> {
        let username = username.to_string();
        let lane = self.shared.lane(username_to_hash(&username)).clone();
        self.shared.call(&lane, move |store| {
            store.db.tx(|c| {
                if store.unheld(c, &username, character_id)?.is_none() {
                    return Ok(());
                }
                // The save sequence moved on, so a login that read the character before reads it again at its claim.
                c.update(
                    "UPDATE characters SET x = ?, y = ?, save_seq = save_seq + 1 WHERE id = ? AND realm = ?",
                    &[P::Int(x), P::Int(y), P::Long(character_id), P::Short(store.realm_id)],
                )?;
                Ok(())
            })
        })
    }

    /// One stored item gone, under its session's lock as a move is ([`Shared::unheld`]).
    fn remove_item(&self, username: &str, character_id: i64, container: i32, loaded: Slot) -> Completion<()> {
        let username = username.to_string();
        let lane = self.shared.lane(username_to_hash(&username)).clone();
        self.shared.call(&lane, move |store| {
            store.db.tx(|c| {
                if let Some(s) = store.unheld(c, &username, character_id)? {
                    // Only the item loaded, where a save since may have put another in its slot: its slot holding
                    // it as loaded stands for it, a deliberate deviation (design §2, U177).
                    let next = with_slots(&s.row, container, |slots| {
                        if let Some(at) = slots.iter().position(|x| *x == loaded) {
                            slots.remove(at);
                        }
                    });
                    write_unheld(c, &store.keys, &s, &next)?;
                }
                Ok(())
            })
        })
    }

    /// A stored stack cut to `amount`, the item taken as [`Self::remove_item`] takes it.
    fn set_item_amount(
        &self,
        username: &str,
        character_id: i64,
        container: i32,
        loaded: Slot,
        amount: i32,
    ) -> Completion<()> {
        let username = username.to_string();
        let lane = self.shared.lane(username_to_hash(&username)).clone();
        self.shared.call(&lane, move |store| {
            store.db.tx(|c| {
                if let Some(s) = store.unheld(c, &username, character_id)? {
                    let next = with_slots(&s.row, container, |slots| {
                        for x in slots.iter_mut().filter(|x| **x == loaded) {
                            x.amount = amount;
                        }
                    });
                    write_unheld(c, &store.keys, &s, &next)?;
                }
                Ok(())
            })
        })
    }

    /// A staff ban is the account's, in every realm: a ban sets its end, a lift clears it.
    fn ban(&self, username: &str, until: i64) -> Completion<()> {
        let action = if until == 0 { "unban" } else { "ban" };
        done_of(self.shared.change_account(account_change(username, Some(until), Vec::new(), false, action), None))
    }

    /// Each account banned until `until` ms, -1 for good, none at 0, one after another, each in a transaction of its
    /// own; those of `kick` kicked where their session is held, as upstream's one world kicks its banned players
    /// online (GameDatabase.java:465-469, :490-493).
    fn ban_all(&self, usernames: Vec<String>, until: i64, kick: Vec<String>) -> Completion<()> {
        let kicked: HashSet<String> = kick.iter().map(|k| fastrsc_java::string::to_lower_case(k)).collect();
        let action = if until == 0 { "unban" } else { "ban" };
        let each = usernames
            .iter()
            .map(|u| {
                let kicks = kicked.contains(&fastrsc_java::string::to_lower_case(u));
                self.shared.change_account(account_change(u, Some(until), Vec::new(), kicks, action), None)
            })
            .collect();
        all_of(each)
    }

    /// An offline mute (`queryInsertPlayerMute`): the user's `flag` of each character's account set.
    fn insert_mute(&self, _username: &str, character_ids: Vec<i64>, flag: api::Flag, end: i64) -> Completion<()> {
        self.shared.each_account(character_ids, move |name| {
            account_change(name, None, vec![flag_change(flag, end, api::FlagMode::Set)], false, "mute")
        })
    }

    /// `updateMute`: the user's `flag` of each character's account set where one is stored.
    fn update_mute(&self, _username: &str, character_ids: Vec<i64>, flag: api::Flag, end: i64) -> Completion<()> {
        self.shared.each_account(character_ids, move |name| {
            account_change(name, None, vec![flag_change(flag, end, api::FlagMode::Update)], false, "mute")
        })
    }

    /// Every account whose character in this realm last logged in from the IP, its user's mutes that are stored set
    /// to 0.
    fn clear_mutes_by_login_ip(&self, ip: &str) -> Completion<()> {
        let held = fastrsc_addresses::client_addresses::held(ip);
        let names = self.shared.pooled(move |store| {
            store.db.idempotent(|c| {
                let mut out = Vec::new();
                for rs in c.query(
                    "SELECT a.username FROM characters ch JOIN accounts a ON a.id = ch.account_id WHERE ch.realm = ? \
                     AND ch.last_ip = ANY (?) ORDER BY a.id",
                    &[P::Short(store.realm_id), P::Texts(held.clone())],
                )? {
                    out.push(get::string(&rs, 1)?);
                }
                Ok(out)
            })
        });
        let shared = self.shared.clone();
        compose(names, move |names| {
            all_of(
                names
                    .iter()
                    .map(|name| {
                        shared.change_account(
                            account_change(
                                name,
                                None,
                                vec![
                                    flag_change(api::Flag::MuteExpires, 0, api::FlagMode::Update),
                                    flag_change(api::Flag::GlobalMute, 0, api::FlagMode::Update),
                                ],
                                false,
                                "unmute by IP",
                            ),
                            None,
                        )
                    })
                    .collect(),
            )
        })
    }

    /// An account change of the account named `to`: the password and legacy salt of the one named `from`.
    fn copy_password(&self, from: &str, to: &str) -> Completion<()> {
        let mut change = account_change(to, None, Vec::new(), false, "copy password");
        change.password_of = Some(from.to_string());
        done_of(self.shared.change_account(change, None))
    }

    /// Upstream's `login_ip` is the character's `last_ip`; an account with no character here has no row.
    fn player_ips(&self, username: &str) -> Completion<Option<api::PlayerIps>> {
        let username = username.to_string();
        let lane = self.shared.lane(username_to_hash(&username)).clone();
        self.shared.call(&lane, move |store| {
            store.db.idempotent(|c| {
                let found = c.query(
                    "SELECT c.last_ip, a.creation_ip FROM characters c JOIN accounts a ON a.id = c.account_id WHERE \
                     lower(a.username) = lower(?) AND c.realm = ?",
                    &[P::str(&username), P::Short(store.realm_id)],
                )?;
                match found.first() {
                    None => Ok(None),
                    Some(rs) => Ok(Some(api::PlayerIps {
                        login_ip: get::opt_string(rs, 1)?.unwrap_or_default(),
                        creation_ip: get::opt_string(rs, 2)?.unwrap_or_default(),
                    })),
                }
            })
        })
    }

    /// The addresses matched exactly against each character's login and creation IP; `banned`, the group and the
    /// mutes are the account's, as they stand. In character order. An address matches only itself:
    /// a deliberate deviation (design §2, D-related-addresses).
    fn linked_players(&self, ips: Vec<String>) -> Completion<Vec<api::LinkedPlayer>> {
        if ips.is_empty() {
            return Completion::done(Vec::new());
        }
        self.shared.pooled(move |store| {
            store.db.idempotent(|c| {
                let mut out = Vec::new();
                for rs in c.query(
                    &format!(
                        "SELECT c.id, a.username, u.banned_until_ms, u.rank, u.mute_until_ms, u.global_mute_until_ms \
                         FROM characters c JOIN {} ON a.id = c.account_id WHERE c.realm = ? AND (c.last_ip = ANY (?) \
                         OR a.creation_ip = ANY (?)) ORDER BY c.id",
                        rows::ACCOUNTS
                    ),
                    &[P::Short(store.realm_id), P::Texts(ips.clone()), P::Texts(ips.clone())],
                )? {
                    out.push(api::LinkedPlayer {
                        id: get::long(&rs, 1)?,
                        username: get::string(&rs, 2)?,
                        banned: get::long(&rs, 3)?,
                        group_id: get::int(&rs, 4)?,
                        mute_expires: get::opt_long(&rs, 5)?,
                        global_mute: get::opt_long(&rs, 6)?,
                    });
                }
                Ok(out)
            })
        })
    }

    /// Read as it stands, on the market's pool as [`CharacterStore::linked_players`] is.
    fn sanctions(&self, usernames: Vec<String>) -> Completion<HashMap<String, api::Sanctions>> {
        let lowered: Vec<String> = usernames.iter().map(|u| fastrsc_java::string::to_lower_case(u)).collect();
        self.shared.pooled(move |store| {
            store.db.idempotent(|c| {
                let mut out = HashMap::new();
                for rs in c.query(
                    &format!(
                        "SELECT a.username, u.banned_until_ms, u.mute_until_ms, u.global_mute_until_ms FROM {} WHERE \
                         lower(a.username) = ANY (?)",
                        rows::ACCOUNTS
                    ),
                    &[P::Texts(lowered.clone())],
                )? {
                    out.insert(
                        fastrsc_java::string::to_lower_case(&get::string(&rs, 1)?),
                        api::Sanctions {
                            banned: get::long(&rs, 2)?,
                            mute_expires: get::long(&rs, 3)?,
                            global_mute: get::long(&rs, 4)?,
                        },
                    );
                }
                Ok(out)
            })
        })
    }

    fn load(&self, username: &str) -> Completion<Option<RowRef>> {
        let username = username.to_string();
        self.shared.login(move |store, logins| {
            let read = logins.line.lock().auto_commit(|c| store.read(c, &username))?;
            Ok(read.and_then(|r| r.stored).map(|s| Arc::new(s.row)))
        })
    }

    /// The row, its login data and whether login token `token` opens it here, from one read; the session as that
    /// read saw it is kept for the claim that follows, so the claim need not read the character again, and so is
    /// the token that opened it, which the claim and the logout keep open ([`tokens`]).
    fn load_for_login(&self, username: &str, token: Option<&[u8]>) -> Completion<Option<ForLogin>> {
        self.load_for_login_hosted(username, token, false)
    }

    /// [`CharacterStore::load_for_login`], a hosted bot's token opening a hosted seat's login alone,
    /// a deliberate deviation (design §2, D-hosted-engine).
    fn load_for_login_hosted(
        &self,
        username: &str,
        token: Option<&[u8]>,
        hosted: bool,
    ) -> Completion<Option<ForLogin>> {
        let username = username.to_string();
        let token = token.map(<[u8]>::to_vec);
        self.shared.login(move |store, logins| {
            let read = logins
                .line
                .lock()
                .auto_commit(|c| read_account(c, store.realm_id, &username, token.as_deref(), hosted, &store.keys))?;
            let Some(r) = read else {
                return Ok(None);
            };
            // An account without a character here is a realm whose store has not booted with its defaults, and
            // loads as no account.
            let Some(stored) = r.stored else {
                return Ok(None);
            };
            let row: RowRef = Arc::new(stored.row);
            if r.session_epoch >= 0 {
                if logins.seen.len() == SEEN {
                    logins.seen.pop_front();
                }
                logins.seen.push_back(Seen {
                    row: row.clone(),
                    epoch: r.session_epoch,
                    free: r.session_free,
                    seq: stored.seq,
                });
            }
            if r.token
                && let Some(token) = token
            {
                if logins.opened.len() == SEEN {
                    logins.opened.pop_front();
                }
                logins.opened.push_back(Opened { row: row.clone(), token });
            }
            Ok(Some(ForLogin {
                row,
                data: LoginData { password: r.account.password, salt: r.account.salt, banned: r.account.banned },
                token: r.token,
            }))
        })
    }

    fn token_kind(&self, token: &[u8]) -> Completion<(TokenKind, i64)> {
        let token = token.to_vec();
        self.shared.login(move |_, logins| logins.line.lock().auto_commit(|c| Ok(tokens::kind(c, &token)?)))
    }

    fn keep_hosted_token(&self, username: &str, token: &str, unused_ms: i64, idle_ms: i64) -> Completion<bool> {
        let (username, token) = (username.to_string(), token.to_string());
        self.shared.login(move |store, logins| {
            let realm = store.realm_id;
            logins
                .line
                .lock()
                .auto_commit(|c| Ok(tokens::keep_hosted(c, &username, realm, &token, unused_ms, idle_ms)?))
        })
    }

    fn keep_link_token(&self, username: &str, token: &str, unused_ms: i64, idle_ms: i64) -> Completion<bool> {
        let (username, token) = (username.to_string(), token.to_string());
        self.shared.login(move |_, logins| {
            logins.line.lock().auto_commit(|c| Ok(tokens::keep_link(c, &username, &token, unused_ms, idle_ms)?))
        })
    }

    fn hosted_memory(&self, id: i64, world: i32) -> Completion<Option<hosted_memory::Loaded>> {
        self.shared
            .login(move |_, logins| logins.line.lock().auto_commit(|c| Ok(hosted_memory_rows::read(c, id, world)?)))
    }

    fn hosted_memory_rows(
        &self,
        user_id: i64,
        character_id: i64,
        character: &str,
        world: i32,
    ) -> Completion<hosted_memory::Loaded> {
        self.shared.hosted_memory_lane(user_id, character_id, character, move |c| {
            hosted_memory_rows::rows(c, user_id, character_id, world)
        })
    }

    fn hosted_memory_replace(
        &self,
        user_id: i64,
        character_id: i64,
        character: &str,
        world: i32,
        was: hosted_memory::Loaded,
        kept: hosted_memory::Kept,
        user: hosted_memory::User,
    ) -> Completion<bool> {
        // On the character's lane, so it lands in order with the character's saves.
        self.shared.hosted_memory_lane(user_id, character_id, character, move |c| {
            hosted_memory_rows::replace(c, user_id, character_id, world, &was, &kept, &user)
        })
    }

    fn map_token_key(&self, id: i64) -> Completion<Option<Vec<u8>>> {
        self.shared.login(move |_, logins| {
            logins.line.lock().auto_commit(|c| {
                let found = c.query("SELECT secret FROM map_token_keys WHERE id = ?", &[P::Long(id)])?;
                Ok(match found.first() {
                    Some(rs) => get::bytes(rs, 1)?,
                    None => None,
                })
            })
        })
    }

    fn usernames(&self) -> Completion<Vec<String>> {
        self.shared.pooled(|store| {
            store.db.idempotent(|c| {
                let mut out = Vec::new();
                for rs in c.query(
                    "SELECT a.username FROM characters c JOIN accounts a ON a.id = c.account_id WHERE c.realm = ?",
                    &[P::Short(store.realm_id)],
                )? {
                    out.push(get::string(&rs, 1)?);
                }
                out.sort_by(|a, b| fastrsc_java::string::compare_to(a, b).cmp(&0));
                Ok(out)
            })
        })
    }

    /// Every account of the deployment, its group the account's rank, the same in every realm.
    fn accounts(&self) -> Completion<Vec<api::Account>> {
        self.shared.pooled(|store| {
            store.db.idempotent(|c| {
                let mut out = Vec::new();
                for rs in c.query(
                    &format!("SELECT a.username, a.former_name, u.rank FROM {} ORDER BY a.id", rows::ACCOUNTS),
                    &[],
                )? {
                    out.push(api::Account {
                        username: get::string(&rs, 1)?,
                        former_name: get::string(&rs, 2)?,
                        group_id: get::int(&rs, 3)?,
                    });
                }
                Ok(out)
            })
        })
    }

    fn registered_since(&self, ip: &str, since_sec: i64) -> Completion<i32> {
        let ip = ip.to_string();
        self.shared.pooled(move |store| {
            store.db.idempotent(|c| {
                let found = c.query(
                    "SELECT count(*) FROM accounts WHERE creation_ip = ? AND created_ws > ?",
                    &[P::str(&ip), P::Long(since_sec)],
                )?;
                Ok(get::int(&found[0], 1)?)
            })
        })
    }

    /// The account's password, legacy salt and ban, as upstream's one `banned` column reads.
    /// A nonce a login has used before is no row (PgCharacterStore.java:1702-1717).
    fn insert_login_attempt(
        &self,
        player_id: i64,
        ip: &str,
        time_sec: i64,
        client_version: i32,
        nonce: Option<&str>,
    ) -> Completion<bool> {
        let Some(nonce) = nonce.map(str::to_string) else { return Completion::done(true) };
        let ip = ip.to_string();
        self.shared.login(move |_, logins| {
            logins.line.lock().auto_commit(|c| {
                let made = c.update(
                    "INSERT INTO login_nonces (nonce, character_id, at_ws, ip, client_version) VALUES (?, ?, ?, ?, ?) \
                     ON CONFLICT (nonce) DO NOTHING",
                    &[P::str(&nonce), P::Long(player_id), P::Long(time_sec), P::str(&ip), P::Int(client_version)],
                )?;
                Ok(made == 1)
            })
        })
    }

    fn login_data(&self, username: &str) -> Completion<Option<LoginData>> {
        let username = username.to_string();
        self.shared.login(move |_, logins| {
            logins.line.lock().auto_commit(|c| {
                let found = c.query(
                    &format!(
                        "SELECT u.password, u.password_salt, u.banned_until_ms FROM {} WHERE lower(a.username) = lower(?)",
                        rows::ACCOUNTS
                    ),
                    &[P::str(&username)],
                )?;
                Ok(found.first().map(|rs| login_data(rs, 1)).transpose()?)
            })
        })
    }

    /// The former names are the deployment's (`account_former_names`); the account is the same whether or not it
    /// has a character in this realm. The latest change wins, the later recorded on a tie.
    fn involuntary_change(&self, attempted: &str) -> Completion<Option<FormerNameChange>> {
        let attempted = attempted.to_string();
        self.shared.login(move |_, logins| {
            logins.line.lock().auto_commit(|c| {
                let found = c.query(
                    "SELECT a.username, f.change_type FROM account_former_names f JOIN accounts a ON a.id = f.account_id WHERE lower(f.former_name) = lower(?) AND f.change_type IN (1, 3) ORDER BY f.changed_ws DESC, f.account_id DESC, f.ord DESC LIMIT 1",
                    &[P::str(&attempted)],
                )?;
                Ok(match found.first() {
                    Some(rs) => Some(FormerNameChange { username: get::string(rs, 1)?, change_type: get::int(rs, 2)? }),
                    None => None,
                })
            })
        })
    }

    /// The account's former name (`accounts.former_name`), the first by id; its ban as `login_data`'s.
    fn login_data_by_former_name(&self, former_name: &str) -> Completion<Option<FormerNameLogin>> {
        let former_name = former_name.to_string();
        self.shared.login(move |_, logins| {
            logins.line.lock().auto_commit(|c| {
                let found = c.query(
                    &format!(
                        "SELECT a.username, u.password, u.password_salt, u.banned_until_ms FROM {} WHERE lower(a.former_name) = lower(?) AND a.former_name <> '' ORDER BY a.id LIMIT 1",
                        rows::ACCOUNTS
                    ),
                    &[P::str(&former_name)],
                )?;
                Ok(match found.first() {
                    Some(rs) => Some(FormerNameLogin { username: get::string(rs, 1)?, data: login_data(rs, 2)? }),
                    None => None,
                })
            })
        })
    }

    fn change_password(&self, username: &str, hash: &str, previous: Option<&str>) -> Completion<()> {
        let (username, hash, previous) = (username.to_string(), hash.to_string(), previous.map(str::to_string));
        self.shared.call(self.shared.lane(username_to_hash(&username)), move |store| {
            store.db.tx(|c| security_rows::change_password(c, &username, &hash, previous.as_deref()))
        })
    }

    fn contact_details(&self, username: &str) -> Completion<Option<ContactDetails>> {
        let username = username.to_string();
        self.shared.call(self.shared.lane(username_to_hash(&username)), move |store| {
            store.db.snapshot(|c| security_rows::contact_details(c, &username))
        })
    }

    fn put_contact_details(&self, username: &str, d: ContactDetails, insert: bool) -> Completion<()> {
        let username = username.to_string();
        self.shared.call(self.shared.lane(username_to_hash(&username)), move |store| {
            store.db.tx(|c| security_rows::put_contact_details(c, &username, &d, insert))
        })
    }

    fn recovery(&self, username: &str, pending: bool) -> Completion<Option<Recovery>> {
        let username = username.to_string();
        self.shared.call(self.shared.lane(username_to_hash(&username)), move |store| {
            store.db.snapshot(|c| security_rows::recovery(c, &username, pending))
        })
    }

    fn add_recovery(&self, username: &str, r: Recovery, pending: bool) -> Completion<()> {
        let username = username.to_string();
        self.shared.call(self.shared.lane(username_to_hash(&username)), move |store| {
            store.db.tx(|c| security_rows::add_recovery(c, &username, &r, pending))
        })
    }

    fn cancel_recovery_change(&self, username: &str) -> Completion<()> {
        let username = username.to_string();
        self.shared.call(self.shared.lane(username_to_hash(&username)), move |store| {
            store.db.tx(|c| security_rows::cancel_recovery_change(c, &username))
        })
    }

    fn add_security_change(&self, username: &str, change: SecurityChange) -> Completion<()> {
        let username = username.to_string();
        self.shared.call(self.shared.lane(username_to_hash(&username)), move |store| {
            let world = store.node.number;
            store.db.tx(|c| security_rows::add_security_change(c, &username, world, &change))
        })
    }

    fn security_changes(&self, username: &str) -> Completion<Vec<SecurityChange>> {
        let username = username.to_string();
        self.shared.call(self.shared.lane(username_to_hash(&username)), move |store| {
            store.db.snapshot(|c| security_rows::security_changes(c, &username))
        })
    }

    fn for_recovery(&self, username: &str) -> Completion<Option<ForRecovery>> {
        let username = username.to_string();
        self.shared.call(self.shared.lane(username_to_hash(&username)), move |store| {
            let expiry = store.expiry();
            store.db.snapshot(|c| security_rows::for_recovery(c, &username, expiry))
        })
    }

    fn add_recovery_attempt(&self, username: &str, time_sec: i64, ip: &str) -> Completion<()> {
        let (username, ip) = (username.to_string(), ip.to_string());
        self.shared.call(self.shared.lane(username_to_hash(&username)), move |store| {
            store.db.tx(|c| security_rows::add_recovery_attempt(c, &username, time_sec, &ip))
        })
    }

    /// The account and its user made, its character here and in every other realm whose new character a world has
    /// written, in one transaction. The other worlds would be told of the account and of each character over the
    /// bus, which is not here.
    fn create(&self, n: NewCharacter) -> Completion<RowRef> {
        let hash = username_to_hash(&n.username);
        self.shared.login(move |store, logins| {
            let row = logins.line.lock().tx(|c| {
                let account =
                    insert_account(c, &n.username, hash, &n.password, n.group_id, n.created_at, &n.creation_ip)?;
                rows::insert(c, account, store.realm_id, &registered(&n), 0, &store.keys)?;
                // The messages are the bus's, which is not here.
                let _told = new_characters(c, account, &store.keys)?;
                store
                    .read(c, &n.username)?
                    .and_then(|r| r.stored)
                    .map(|s| s.row)
                    .ok_or_else(|| illegal(format!("no character of {} after its registration", n.username)))
            })?;
            Ok(Arc::new(row))
        })
    }

    /// Claims the account's session for this world, once the login's password has checked, and reads the character
    /// under it: the row a login goes on with, never older than the last save of the world that held it before,
    /// with the account's state as the claim reads it. A first login here stores the character it loaded as. None
    /// while the session is held by another world instance that is up and whose heartbeat is fresh, or by this one
    /// while it holds the character: a second login of an account pending or joined here is refused,
    /// deliberate deviations (design §2, U1, U2). Another instance up with a stale heartbeat is reaped first.
    /// Failed with [`StoreError::OnlineLimitReached`], nothing written, while the account's user has their online
    /// limit's other characters logged in. The session is marked held for a map login or not
    /// (`game_sessions.via_map`); a session another world holds for a map login fails the claim with
    /// [`StoreError::HeldByMap`], nothing written. A deliberate deviation (design §2, D-map-control).
    ///
    /// A session this instance holds with the character not held here is taken again: a claim whose commit landed
    /// while its answer was lost, the login answered 0 and nothing loaded, or a release that failed. Held entries
    /// are put only on this lane, and one leaves the map only once a final save's release has committed, its
    /// session is lost or the world lets go a claim that never joined, so a character whose logout is still being
    /// written is held here and its session refused. A claim that fails leaves its account doubtful, its session
    /// released at the next beat that reaches the database unless a claim here has taken it back first.
    fn claim(&self, loaded: &RowRef, via_map: bool) -> Completion<Option<RowRef>> {
        let loaded = loaded.clone();
        self.shared.login(move |store, logins| store.claim(logins, &loaded, via_map))
    }

    fn save(&self, row: RowRef) -> Completion<()> {
        match self.shared.save_all(vec![ToSave::of(row, false, false)]) {
            Ok(mut asked) => asked.saves.remove(0),
            Err(e) => Completion::failed(e),
        }
    }

    fn save_and_release(&self, row: RowRef) -> Completion<()> {
        match self.shared.save_all(vec![ToSave::of(row, true, false)]) {
            Ok(mut asked) => asked.saves.remove(0),
            Err(e) => Completion::failed(e),
        }
    }

    fn save_all(&self, saves: Vec<ToSave>) -> Result<Asked, StoreError> {
        self.shared.save_all(saves)
    }

    fn audit_barrier(&self, barrier: Arc<dyn AuditBarrier>) {
        *locked(&self.shared.audit) = barrier;
    }

    fn epoch_of(&self, username_hash: i64) -> i64 {
        locked(&self.shared.epochs).get(&username_hash).copied().unwrap_or(0)
    }

    fn release(&self, id: i64) -> Completion<()> {
        self.shared.release(id)
    }

    fn save_max_skill(&self, id: i64, skill: i32, max: i32) -> Completion<()> {
        self.shared.write_alone(
            id,
            Alone::MaxSkill(skill),
            Edit::With(Box::new(move |r| {
                let mut next = r.clone();
                if skill >= 0 && (skill as usize) < next.max_level.len() {
                    next.max_level[skill as usize] = max;
                }
                next
            })),
        )
    }

    /// Upstream's `login_date` and `login_ip` are the character's `last_login_ws` and `last_ip`.
    fn stamp_login(&self, id: i64, login_date_sec: i64, ip: &str) -> Completion<()> {
        let ip = ip.to_string();
        self.shared.write_alone(
            id,
            Alone::Stamp,
            Edit::With(Box::new(move |r| CharacterRow {
                last_login: login_date_sec,
                last_ip: ip.clone(),
                ..r.clone()
            })),
        )
    }

    fn save_cache(&self, id: i64, cache: CacheMap) -> Completion<()> {
        let next = text_cache(&cache);
        self.shared.write_alone(
            id,
            Alone::Cache,
            Edit::With(Box::new(move |r| CharacterRow { cache: next.clone(), ..r.clone() })),
        )
    }

    /// As a save writes them, at once, on the character's lane: the friends and ignores the account's, the privacy
    /// settings its character's and those of its characters in the other realms that no session holds
    /// (`character_rows::Batch`).
    /// The deployment's `staff_rules`, read as the admin module reads them (`StaffRuleRows.read`): the defaults
    /// with each row's least group in its capability's place. A row naming a capability this server does not have
    /// is refused, as a group off the staff chain is.
    fn staff_rules(&self) -> Completion<fastrsc_server::staff::StaffRules> {
        self.shared.pooled(|store| {
            store.db.idempotent(|c| {
                let mut min = Vec::new();
                for rs in c.query("SELECT capability, min_group FROM staff_rules", &[])? {
                    let capability = fastrsc_server::staff::Capability::of_key(&get::string(&rs, 1)?)
                        .map_err(|e| SqlError::new(None, e.to_string()))?;
                    min.push((capability, get::int(&rs, 2)?));
                }
                Ok(fastrsc_server::staff::StaffRules::with(&min).map_err(|e| SqlError::new(None, e.to_string()))?)
            })
        })
    }

    /// Every account of the deployment with a character, by its character's id: this realm's character where it
    /// has one, else its most recent (docs/account-changes.md §4.8). The account's fields (name, rank, ban, mutes)
    /// are the account's; the character's (IPs, login date, skill total) that character's.
    fn staff_index(&self) -> Completion<Vec<fastrsc_server::persist::staff_index::Entry>> {
        self.shared.pooled(|store| {
            store.db.idempotent(|c| {
                let mut out = Vec::new();
                for rs in c.query(
                    &format!(
                        "SELECT c.id, a.username, u.rank, u.banned_until_ms, c.last_ip, a.creation_ip, \
                         c.last_login_ws, (SELECT coalesce(sum(m), 0) FROM unnest(c.skill_max) m), u.mute_until_ms, \
                         u.global_mute_until_ms FROM {} JOIN LATERAL (SELECT * FROM characters ch WHERE \
                         ch.account_id = a.id ORDER BY ch.realm = ? DESC, ch.last_login_ws DESC, ch.id LIMIT 1) c ON \
                         true ORDER BY c.id",
                        rows::ACCOUNTS
                    ),
                    &[P::Short(store.realm_id)],
                )? {
                    out.push(fastrsc_server::persist::staff_index::Entry {
                        id: get::long(&rs, 1)?,
                        username: get::string(&rs, 2)?,
                        group_id: get::int(&rs, 3)?,
                        banned: get::long(&rs, 4)?,
                        login_ip: get::opt_string(&rs, 5)?,
                        creation_ip: get::opt_string(&rs, 6)?,
                        login_date: get::long(&rs, 7)?,
                        total_level: get::int(&rs, 8)?,
                        mute_expires: get::opt_long(&rs, 9)?,
                        global_mute: get::opt_long(&rs, 10)?,
                    });
                }
                Ok(out)
            })
        })
    }

    /// The world's game log rows, a batch in one transaction, each tagged with this world's number.
    fn game_logs(&self) -> Option<Arc<dyn fastrsc_server::persist::game_log_writer::Sink>> {
        Some(Arc::new(LogSink { line: self.shared.log_line.clone(), world: self.shared.node.number }))
    }

    fn login_history(&self) -> Option<Arc<dyn fastrsc_server::persist::login_history::Sink>> {
        Some(Arc::new(HistorySink(self.shared.clone())))
    }

    /// Lets the lanes go once every call already asked for has run.
    fn close(&self) {
        self.shared.close();
    }
}

/// The login history's batches, each in a transaction on the history's own connection; a batch refused for what a
/// row holds written again a row at a time, a row refused alone dropped and logged (PgCharacterStore.java:1465-1492).
struct HistorySink(Arc<Shared>);

impl fastrsc_server::persist::login_history::Sink for HistorySink {
    fn write(&self, rows: &[fastrsc_server::persist::login_history::Row]) -> Result<(), String> {
        use super::login_history_rows as history;
        let s = &self.0;
        let (world, realm, instance) = (s.node.number, s.realm_id, s.node.instance);
        let mut line = s.history_line.lock();
        let mut refused = false;
        let all = line.tx(|c| {
            history::write(c, world, realm, instance, rows).inspect_err(|e| {
                refused = matches!(e, Failure::Sql(e) if history::refused_row(e));
            })
        });
        let Err(e) = all else { return Ok(()) };
        if !refused {
            return Err(e.to_string());
        }
        for r in rows {
            let mut one_refused = false;
            let one = line.tx(|c| {
                history::write(c, world, realm, instance, std::slice::from_ref(r)).inspect_err(|e| {
                    one_refused = matches!(e, Failure::Sql(e) if history::refused_row(e));
                })
            });
            if let Err(one) = one {
                if !one_refused {
                    return Err(one.to_string());
                }
                s.node.log_line(&format!(
                    "login history: a row refused, dropped: {}: {}",
                    history::java_string(r),
                    one.message()
                ));
            }
        }
        Ok(())
    }
}

struct LogSink {
    line: Arc<Line>,
    world: i32,
}

impl fastrsc_server::persist::game_log_writer::Sink for LogSink {
    fn write(&self, rows: &[fastrsc_server::persist::game_log_row::GameLogRow]) -> Result<(), String> {
        let mut line = self.line.lock();
        line.tx(|c| super::game_logs::write(c, self.world, rows)).map_err(|e| e.to_string())
    }
}
