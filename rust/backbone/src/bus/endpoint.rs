//! `fastrsc.backbone.bus.Endpoint`: one world's place on the bus, and `Endpoint.Bus`, a bus's transport for every world
//! it serves. Posts keep their order; deliveries come in the bus's order, which every world sees the same. The game
//! thread posts and takes what has arrived at its tick boundary; nothing here blocks it, except a post while the
//! bus is a bounded backlog behind it (`PgBus`), which waits for room.
//!
//! Live, writes and reads run in the background, a reader woken by a doorbell or a poll. Stepped (lockstep tests),
//! nothing moves until the host calls [`Endpoint::flush`] and [`Endpoint::catch_up`], so every world sees the same
//! messages at the same boundary on every run.

use super::message::Message;
use crate::sql::{Conn, SqlError};
use fastrsc_server::persist::{Completion, StoreError};
use std::sync::Arc;

/// Where a background writer, reader or heartbeat logs a line.
pub type Log = Arc<dyn Fn(&str) + Send + Sync>;

/// How a bus moves messages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// In the background, as soon as it can.
    Live,
    /// Only when the host calls flush and catch-up.
    Stepped,
}

/// What the bus kept at a moment, and the last id written by then.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snapshot {
    pub head: i64,
    pub state: Vec<Message>,
}

/// One thing that arrived.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Delivery {
    Received(Message),
    /// A world instance declared down: what it kept is gone from the bus, and its world's players are offline.
    WorldDown {
        world: i32,
        instance: i64,
    },
    /// Messages were lost to pruning while this endpoint was away: start over from this snapshot.
    Resync(Snapshot),
}

/// What a world does with a programming bug found off its game thread: its fail-fast.
pub type Bug = Arc<dyn Fn(String) + Send + Sync>;

/// One world's place on the bus.
pub trait Endpoint: Send + Sync {
    fn world(&self) -> i32;

    fn instance(&self) -> i64;

    /// Whether writes and reads run in the background, or only when the host steps them.
    fn mode(&self) -> Mode;

    /// What the bus kept when this endpoint joined, and the id it follows from.
    fn joined(&self) -> &Snapshot;

    /// Queues `m` to be written after everything posted before it, and after what is held. Any thread.
    fn post(&self, m: Message);

    /// Queues `m`, a keyed message that replaces what the bus keeps under its key at the epoch of the one before it
    /// (a presence sent again within its session), to be written after everything posted before it. Live, it is held
    /// until the next post or [`Endpoint::release`], and a later hold under the same key and epoch takes its place,
    /// keeping its turn: a world applying the two with nothing between them is left with the later alone. Stepped,
    /// it is posted as it is.
    fn hold(&self, m: Message) {
        self.post(m);
    }

    /// Queues `m` after everything posted before it but ahead of what is held: for a message whose receivers read
    /// nothing what is held changes.
    fn post_ahead_of_held(&self, m: Message) {
        self.post(m);
    }

    /// What is held, queued in the order it was held. The game thread, at the end of its tick.
    fn release(&self) {}

    /// The bytes posted and held that the bus has yet to write; 0 on a bus that writes at once.
    fn backlog(&self) -> usize {
        0
    }

    /// Writes `m` as part of the open transaction on `c`, when the bus lives in that database, so it is on the bus
    /// exactly when the transaction commits. False when it does not: the caller posts it after the commit.
    #[must_use = "a message the bus did not write is the caller's to post after the commit"]
    fn post_within(&self, c: &mut Conn, m: &Message) -> Result<bool, SqlError>;

    /// What has arrived since the last call, in the bus's order. Game thread, at a tick boundary.
    fn arrived(&self) -> Vec<Delivery>;

    /// Done once everything posted before the call is on the bus. Stepped: the write happens now.
    fn flush(&self) -> Completion<()>;

    /// Done once everything on the bus for this world when called has arrived. Stepped: the read happens now.
    fn catch_up(&self) -> Completion<()>;

    /// Whether the bus refused this endpoint's writes because its world instance is no longer up.
    fn fenced(&self) -> bool;

    /// Where the background writer and reader log their failures; a bus with neither logs nothing.
    fn log(&self, _log: Log) {}

    /// The world's fail-fast, for a panic in the background writer's work; a bus without one has none to report.
    fn fails_fast_by(&self, _bug: Bug) {}

    /// The id of the last message this endpoint has read off a bus in the database; -1 on a bus with none.
    fn read_through(&self) -> i64 {
        -1
    }

    /// How many reads of a bus in the database this endpoint has made; -1 on a bus with none.
    fn reads(&self) -> i64 {
        -1
    }

    /// When a live reader's last read of a bus in the database ended, on the bus's clock, 0 before its first; -1 on a
    /// bus with none.
    fn last_read(&self) -> i64 {
        -1
    }

    fn close(&self);
}

/// A bus's transport, for every world it serves.
pub trait Bus: Send + Sync {
    /// The endpoint for `world`'s instance `instance`, following from the bus's head now.
    fn join(&self, world: i32, instance: i64) -> Result<Arc<dyn Endpoint>, StoreError>;

    /// Writes `m` as no world's (world 0, which no world is: an import), as part of the open transaction on `c` when
    /// the bus lives in that database, so it is on the bus exactly when the transaction commits. False when it does
    /// not: the caller hands it to [`Bus::announce`] after the commit.
    #[must_use = "a message the bus did not write is the caller's to announce after the commit"]
    fn announce_within(&self, c: &mut Conn, m: &Message) -> Result<bool, SqlError>;

    /// `m` as no world's, after everything on the bus now.
    fn announce(&self, m: Message) -> Result<(), StoreError>;

    /// Whether the bus is the deployment's database (`bus instanceof PgBus`): a world-down is written in the
    /// transaction that marks the instance down, and the heartbeat prunes it and measures its readers' lag.
    fn in_database(&self) -> bool {
        false
    }

    /// Inside `c`'s transaction that marks `world`'s `instance` down: on a bus in the database, every world told.
    fn world_down_within(&self, _c: &mut Conn, _world: i32, _instance: i64) -> Result<(), SqlError> {
        Ok(())
    }

    /// Once that transaction has committed: on a bus outside the database, every world told.
    fn world_down_after_commit(&self, _world: i32, _instance: i64) {}

    fn close(&self);
}
