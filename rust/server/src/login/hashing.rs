//! The bound on the bcrypt checks and hashes of a realm: at most [`MOST`] waiting or running at once, whatever its
//! worlds, on [`THREADS`] threads of the realm's own, so that a storm holds a bounded queue, takes at most two cores
//! and leaves the game threads theirs, and the rest are answered at once. Java's JVM is one realm's
//! (Hashing.java:11-21); the threads are the host's ([`Hashing::threads`]).

use crate::fault::{Fault, Kind};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

/// The checks and hashes of a realm waiting or running at most (Hashing.java:20).
pub const MOST: usize = 128;

/// The bcrypt threads of a realm (Hashing.java:18).
pub const THREADS: usize = 2;

/// What fails a check or hash refused for the bound.
pub const BUSY: &str = "fastrsc.server.login.Hashing$Busy";

/// At most `most` pieces of work held at once.
pub struct Bound {
    most: usize,
    held: AtomicUsize,
}

/// A piece of work's place in its bound, given back as it drops.
pub struct Held(Arc<Bound>);

/// Where a live world's bcrypt checks and hashes run: its realm's threads, held to its realm's bound.
#[derive(Clone)]
pub struct Hashing {
    pub bound: Arc<Bound>,
    pub threads: crate::handoff::Workers,
}

impl Bound {
    pub fn new(most: usize) -> Arc<Bound> {
        Arc::new(Bound { most, held: AtomicUsize::new(0) })
    }

    /// A place for one more, none while `most` are held. The bcrypt threads have [`MOST`] checks and hashes
    /// waiting or running: a login is answered `LOGINSERVER_OFFLINE`, to try again, and any other request fails as
    /// for a store's failure. A deliberate deviation (design §2, D-bcrypt-queue).
    pub fn take(self: &Arc<Bound>) -> Option<Held> {
        if self.held.fetch_add(1, Ordering::SeqCst) >= self.most {
            self.held.fetch_sub(1, Ordering::SeqCst);
            return None;
        }
        Some(Held(self.clone()))
    }

    /// The pieces of work held.
    pub fn held(&self) -> usize {
        self.held.load(Ordering::SeqCst)
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        self.0.held.fetch_sub(1, Ordering::SeqCst);
    }
}

/// The fault of a check or hash refused for the bound.
pub fn busy() -> Fault {
    Fault::new(Kind::Runtime, BUSY, Some("the bcrypt threads are busy".into()))
}

/// Whether `e` is [`busy`]'s.
pub fn is_busy(e: &Fault) -> bool {
    e.exception == BUSY
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A deliberate deviation (design §2, D-bcrypt-queue).
    #[test]
    fn past_the_most_held_none_is_taken_until_one_is_given_back() {
        let bound = Bound::new(2);
        let a = bound.take().expect("a first");
        let _b = bound.take().expect("a second");
        assert!(bound.take().is_none());
        assert_eq!(2, bound.held());
        drop(a);
        assert!(bound.take().is_some());
        assert_eq!(1, bound.held());
    }
}
