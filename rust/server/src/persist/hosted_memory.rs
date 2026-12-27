//! `fastrsc.server.persist.HostedMemory`: a hosted bot's memory as the world keeps it (docs/hosted-engine.md §10): its
//! `bot.memory` by character, its user's `bot.worldMemory` by world and `bot.userMemory`, each as bytes the engine
//! alone reads. The engine sends each change as it is made; the world holds them and writes them in the transaction
//! of the character's periodic and final saves.
//! A deliberate deviation (design §2, D-hosted-engine).

/// A store of `bot.memory` or `bot.worldMemory`: its base, the store whole, and its log, the changes made since, one
/// after another (the engine's `mem::Streamed`), both empty for none; and what the store takes against its cap, as the
/// engine counts it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Kept {
    pub base: Vec<u8>,
    pub log: Vec<u8>,
    pub kept: i64,
}

impl Kept {
    pub const EMPTY: Kept = Kept { base: Vec::new(), log: Vec::new(), kept: 0 };

    pub fn is_empty(&self) -> bool {
        self.base.is_empty() && self.log.is_empty()
    }
}

/// `bot.userMemory` as kept: its version, which only grows, its bytes, and what it takes against its cap, as the engine
/// counts it; version 0 and none for a user whose memory never changed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct User {
    pub version: i64,
    pub bytes: Vec<u8>,
    pub kept: i64,
}

impl User {
    pub const NONE: User = User { version: 0, bytes: Vec::new(), kept: 0 };
}

/// What a hosted character's login reads: its user, its own memory, the user's on this world, the user's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Loaded {
    pub user_id: i64,
    pub bot: Kept,
    pub world: Kept,
    pub user: User,
}

/// What a save of a hosted character writes besides it: its user and this world, and each store changed since it was
/// last written, none for one unchanged.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Saved {
    pub user_id: i64,
    pub world: i32,
    pub bot: Option<Kept>,
    pub world_memory: Option<Kept>,
    pub user: Option<User>,
    /// Which take made it, where it holds a bot's or a world's memory: each take copies those anew, so two takes'
    /// are never the one save, however alike; 0 for one holding the user's memory alone. The store reads nothing of
    /// it.
    pub taken: u64,
}

impl Saved {
    pub fn is_empty(&self) -> bool {
        self.bot.is_none() && self.world_memory.is_none() && self.user.is_none()
    }
}

/// The memory of a hosted player, which its saves take: its seat's.
pub trait Source: Send + Sync {
    /// A save of the player is taken, of `kind` ([`PERIODIC`], [`DURABLE`], [`FINAL`]): what of its memory changed
    /// since last written, none for nothing, and always for a durable save. Game thread.
    fn take(&self, kind: i32) -> Option<Saved>;

    /// `s`, which [`take`](Source::take) gave, is committed.
    fn stored(&self, s: &Saved);
}

/// A save's kinds, as the engine's SAVE record tells them.
pub const PERIODIC: i32 = 1;
pub const DURABLE: i32 = 2;
pub const FINAL: i32 = 3;
