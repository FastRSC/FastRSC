//! The bound on the bcrypt checks and hashes of the process: at most [`MOST`] waiting or running at once, whatever
//! its worlds, so that a storm holds a bounded queue and the rest are answered at once.

use crate::fault::{Fault, Kind};
use std::sync::atomic::{AtomicUsize, Ordering};

/// The checks and hashes of the process waiting or running at most.
pub const MOST: usize = 128;

/// What fails a check or hash refused for the bound.
pub const BUSY: &str = "fastrsc.server.login.Hashing$Busy";

/// At most `most` pieces of work held at once.
pub struct Bound {
    most: usize,
    held: AtomicUsize,
}

/// A piece of work's place in its bound, given back as it drops.
pub struct Held(&'static Bound);

/// The process's bound.
pub static PROCESS: Bound = Bound::new(MOST);

impl Bound {
    pub const fn new(most: usize) -> Bound {
        Bound { most, held: AtomicUsize::new(0) }
    }

    /// A place for one more, none while `most` are held. The bcrypt threads have [`MOST`] checks and hashes
    /// waiting or running: a login is answered `LOGINSERVER_OFFLINE`, to try again, and any other request fails as
    /// for a store's failure. A deliberate deviation (design §2, D-bcrypt-queue).
    pub fn take(&'static self) -> Option<Held> {
        if self.held.fetch_add(1, Ordering::SeqCst) >= self.most {
            self.held.fetch_sub(1, Ordering::SeqCst);
            return None;
        }
        Some(Held(self))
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
        let bound: &'static Bound = Box::leak(Box::new(Bound::new(2)));
        let a = bound.take().expect("a first");
        let _b = bound.take().expect("a second");
        assert!(bound.take().is_none());
        assert_eq!(2, bound.held());
        drop(a);
        assert!(bound.take().is_some());
        assert_eq!(1, bound.held());
    }
}
