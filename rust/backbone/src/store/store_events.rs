//! `fastrsc.backbone.store.StoreEvents`: the store's calls for a flight recording: each begins when the call is made
//! and ends when its future completes, so its duration is what the caller waited, its lane's queue included. Nothing
//! in the store reads them.
//!
//! The JDK's flight recorder (`jdk.jfr.Event`) has no counterpart here: an event keeps its fields and the time from
//! its `begin` to its `commit`, and its commit records it nowhere.

use std::time::{Duration, Instant};

/// When an event began and ended, as `jdk.jfr.Event` keeps them.
#[derive(Clone, Copy, Debug, Default)]
pub struct Span {
    begun: Option<Instant>,
    took: Option<Duration>,
}

impl Span {
    fn begin(&mut self) {
        self.begun = Some(Instant::now());
    }

    fn commit(&mut self) {
        self.took = self.begun.map(|at| at.elapsed());
    }
}

/// One write of a held character: a save, a final save, or the maximum, login stamp or cache alone
/// (`fastrsc.StoreWrite`, "Store write").
#[derive(Clone, Debug, Default)]
pub struct Write {
    span: Span,
    /// "Kind".
    pub kind: String,
    /// "Batch": the writes committed in its transaction.
    pub batch: i32,
    /// "Queued": from the call to its transaction's start, in nanoseconds.
    pub queued: i64,
    /// "Lost": refused, this world no longer holds the session.
    pub lost: bool,
    /// "Failed".
    pub failed: bool,
}

/// One transaction of writes: how many it committed, for how many characters (`fastrsc.StoreBatch`, "Store batch").
#[derive(Clone, Debug, Default)]
pub struct Batch {
    span: Span,
    /// "Writes".
    pub writes: i32,
    /// "Characters".
    pub characters: i32,
    /// "Lost".
    pub lost: i32,
}

/// Any other call: a load, a login's read, a claim, a release, a registration, the security rows
/// (`fastrsc.StoreCall`, "Store call").
#[derive(Clone, Debug, Default)]
pub struct Call {
    span: Span,
    /// "Kind".
    pub kind: String,
    /// "Queued": from the call to its start on its lane, in nanoseconds.
    pub queued: i64,
}

macro_rules! event {
    ($event:ty) => {
        impl $event {
            pub fn begin(&mut self) {
                self.span.begin();
            }

            pub fn commit(&mut self) {
                self.span.commit();
            }

            /// From its begin to its commit; none before both.
            pub fn duration(&self) -> Option<Duration> {
                self.span.took
            }
        }
    };
}

event!(Write);
event!(Batch);
event!(Call);
