//! `fastrsc.server.net.HostedUsers`: each user's `bot.userMemory` and `bot.worldMemory` on each world as the hub's
//! worlds hold them (docs/hosted-engine.md §10): one across them, so a user's next bot on any world gets the memory
//! their last one sent, whether or not the save that writes it has committed. A user is held from the first of their
//! seats whose memory was read until none of their seats stands and every save of what they sent is stored; then
//! freed, once every read asked before has come back, so a read that may have run before the last of those commits
//! finds them still held. Locked inside a world's lock, before any [`Held`]'s.
//! A deliberate deviation (design §2, D-hosted-engine).

use crate::persist::hosted_memory::{Kept, Loaded, User as KeptUser};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// A store of a bot's memory as its engine sent it (`EngineWorld.Held`): its base and its log, what it takes against
/// its cap, and how many changes came, against how many were written as of the last save stored.
#[derive(Debug, Default)]
pub struct Held {
    pub base: Vec<u8>,
    pub log: Vec<u8>,
    pub kept: i64,
    pub changes: i64,
    pub written: i64,
}

impl Held {
    pub fn load(&mut self, k: &Kept) {
        self.base = k.base.clone();
        self.log.clear();
        self.log.extend_from_slice(&k.log);
        self.kept = k.kept;
    }

    pub fn kept(&self) -> Kept {
        Kept { base: self.base.clone(), log: self.log.clone(), kept: self.kept }
    }
}

pub type HeldRef = Arc<Mutex<Held>>;

pub fn held(h: &HeldRef) -> MutexGuard<'_, Held> {
    h.lock().unwrap_or_else(PoisonError::into_inner)
}

struct UserEntry {
    user: KeptUser,
    written: i64,
    worlds: HashMap<i32, HeldRef>,
    seats: i32,
    /// The last read's mark when it last came to be free; reads of that mark or before hold it.
    free_after: i64,
    queued: bool,
}

impl UserEntry {
    fn new(read: KeptUser) -> UserEntry {
        let written = read.version;
        UserEntry { user: read, written, worlds: HashMap::new(), seats: 0, free_after: 0, queued: false }
    }

    fn free(&self) -> bool {
        if self.seats > 0 || self.user.version > self.written {
            return false;
        }
        self.worlds.values().all(|h| {
            let h = held(h);
            h.changes <= h.written
        })
    }
}

/// The hub's users, behind one lock ([`HostedUsers::lock`]).
#[derive(Default)]
pub struct HostedUsers {
    inner: Mutex<Users>,
}

impl HostedUsers {
    pub fn lock(&self) -> MutexGuard<'_, Users> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[derive(Default)]
pub struct Users {
    by_id: HashMap<i64, UserEntry>,
    /// The marks of the reads asked and not come back, each with its count.
    reading: BTreeMap<i64, i32>,
    marks: i64,
    /// The users that came to be free, oldest first, to free once the reads before them came back; each once.
    freeing: VecDeque<i64>,
    /// The users whose rows an edit is writing, each with its count (docs/hosted-engine.md §10.1).
    guarded: HashMap<i64, i32>,
    /// Each user's mark when their last guard ended, while a read of that mark or before is yet to come back.
    guard_ended: HashMap<i64, i64>,
}

impl Users {
    /// An edit of user `id`'s rows starts: a read of theirs that comes back before it ends is stale.
    pub fn guard(&mut self, id: i64) {
        *self.guarded.entry(id).or_insert(0) += 1;
    }

    /// An edit of user `id`'s rows ended, written or not: so is a read of theirs asked before now.
    pub fn unguard(&mut self, id: i64) {
        if let Some(n) = self.guarded.get_mut(&id) {
            if *n == 1 {
                self.guarded.remove(&id);
            } else {
                *n -= 1;
            }
        }
        if self.reading.keys().next().is_some_and(|&first| first <= self.marks) {
            self.guard_ended.insert(id, self.marks);
        }
    }

    /// Whether user `id`'s memory, or their world `world`'s where `world` is not 0, is held here with changes no save
    /// stored yet.
    pub fn unstored(&self, id: i64, world: i32) -> bool {
        let Some(u) = self.by_id.get(&id) else { return false };
        if world == 0 {
            return u.user.version > u.written;
        }
        u.worlds.get(&world).is_some_and(|h| {
            let h = held(h);
            h.changes > h.written
        })
    }

    /// Whether the read of `mark`, of user `id`, may have run before an edit of their rows committed.
    pub fn stale(&self, id: i64, mark: i64) -> bool {
        self.guarded.contains_key(&id) || mark != 0 && mark <= self.guard_ended.get(&id).copied().unwrap_or(0)
    }

    /// Whether user `id` is held: a seat of theirs stands, or a save of theirs is not stored.
    pub fn held(&self, id: i64) -> bool {
        self.by_id.contains_key(&id)
    }

    /// User `id`'s rows written by an edit, over a copy held with nothing unwritten: their memory now `user` where it
    /// is held, and their world `world`'s now `kept` where that is.
    pub fn replaced(&mut self, id: i64, world: i32, kept: Option<&Kept>, user: Option<KeptUser>) {
        let Some(u) = self.by_id.get_mut(&id) else { return };
        if let Some(user) = user
            && user.version > u.user.version
        {
            u.written = u.written.max(user.version);
            u.user = user;
        }
        if let Some(kept) = kept
            && let Some(h) = u.worlds.get(&world)
        {
            let mut h = held(h);
            h.load(kept);
            h.changes += 1;
            h.written = h.changes;
        }
    }

    /// User `id`'s memory, held for a seat of theirs let go of, edited to `now`, for that seat's next save to write:
    /// where it is still of version `was`, or where `live` (the engine changed it where it holds it) and `now` is past
    /// it. Whether it was taken; done either way where `live`.
    pub fn edited(&mut self, id: i64, was: i64, now: KeptUser, live: bool) -> bool {
        let Some(u) = self.by_id.get_mut(&id) else { return live };
        if if live { now.version > u.user.version } else { u.user.version == was } {
            u.user = now;
            return true;
        }
        live
    }

    /// A read of a seat's memory is asked: its mark, for [`Users::back`].
    pub fn asking(&mut self) -> i64 {
        self.marks += 1;
        *self.reading.entry(self.marks).or_insert(0) += 1;
        self.marks
    }

    /// The read of `mark` came back, or will not be heard of.
    pub fn back(&mut self, mark: i64) {
        if let Some(n) = self.reading.get_mut(&mark) {
            if *n == 1 {
                self.reading.remove(&mark);
            } else {
                *n -= 1;
            }
        }
        let first = self.reading.keys().next().copied().unwrap_or(i64::MAX);
        self.guard_ended.retain(|_, end| *end >= first);
        self.sweep();
    }

    /// A seat's memory read as `m`, of world `world`: held where none is, the user's the later of the two.
    pub fn seated(&mut self, m: &Loaded, world: i32) {
        let u = self.by_id.entry(m.user_id).or_insert_with(|| UserEntry::new(m.user.clone()));
        if m.user.version > u.user.version {
            u.user = m.user.clone();
            u.written = u.written.max(m.user.version);
        }
        u.worlds.entry(world).or_insert_with(|| {
            let mut h = Held::default();
            h.load(&m.world);
            Arc::new(Mutex::new(h))
        });
        u.seats += 1;
    }

    /// A seat of user `id`, [`Users::seated`] before, ended.
    pub fn unseated(&mut self, id: i64) {
        let u = self.by_id.get_mut(&id).expect("a user seated before");
        u.seats -= 1;
        self.maybe_free(id);
    }

    /// User `id`'s `bot.worldMemory` on world `world`; none where the user is not held.
    pub fn world(&self, id: i64, world: i32) -> Option<HeldRef> {
        self.by_id.get(&id).and_then(|u| u.worlds.get(&world).cloned())
    }

    /// User `id`'s memory held; a seat of theirs stands.
    pub fn of(&self, id: i64) -> KeptUser {
        self.by_id.get(&id).expect("a user held").user.clone()
    }

    /// `sent`, user `id`'s memory from their bot, a seat of theirs standing: held over an earlier version.
    pub fn sent(&mut self, id: i64, sent: KeptUser) {
        let u = self.by_id.get_mut(&id).expect("a user held");
        if sent.version > u.user.version {
            u.user = sent;
        }
    }

    /// User `id`'s memory held where no save stored it yet, for the next to write; none for none.
    pub fn unwritten(&self, id: i64) -> Option<KeptUser> {
        match self.by_id.get(&id) {
            Some(u) if u.user.version > u.written => Some(u.user.clone()),
            _ => None,
        }
    }

    /// A save of user `id` stored: their memory of `version`, and `world` of `world_changes`.
    pub fn written(&mut self, id: i64, version: i64, world: Option<&HeldRef>, world_changes: i64) {
        if let Some(w) = world {
            let mut w = held(w);
            w.written = w.written.max(world_changes);
        }
        let Some(u) = self.by_id.get_mut(&id) else { return };
        u.written = u.written.max(version);
        self.maybe_free(id);
    }

    /// The users held.
    pub fn size(&self) -> usize {
        self.by_id.len()
    }

    fn maybe_free(&mut self, id: i64) {
        let marks = self.marks;
        let u = self.by_id.get_mut(&id).expect("a user held");
        if !u.free() {
            return;
        }
        u.free_after = marks;
        if !u.queued {
            u.queued = true;
            self.freeing.push_back(id);
        }
        self.sweep();
    }

    fn sweep(&mut self) {
        let before = self.reading.keys().next().copied().unwrap_or(i64::MAX);
        while let Some(&id) = self.freeing.front() {
            let u = self.by_id.get_mut(&id).expect("a user freeing is held");
            if u.free() && u.free_after >= before {
                return;
            }
            self.freeing.pop_front();
            u.queued = false;
            if u.free() {
                self.by_id.remove(&id);
            }
        }
    }
}
