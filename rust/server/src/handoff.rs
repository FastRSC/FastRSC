//! How work off the game thread (the store, bcrypt, RSA) comes back to it (design §5, §7).

use crate::fault::{Fault, Kind};
use std::sync::{Arc, Condvar, Mutex};

type Then<T> = Box<dyn FnOnce(Result<T, Fault>) + Send>;

enum Slot<T> {
    Empty,
    Done(Result<T, Fault>),
    Waited(Then<T>),
    Taken,
}

struct Cell<T> {
    slot: Mutex<Slot<T>>,
    done: Condvar,
}

/// Work under way or done: its value or its failure, once. A `CompletableFuture`'s part here.
pub struct Pending<T>(Arc<Cell<T>>);

/// The other end of a [`Pending`]: where the work's value or failure is put. Dropped without completing (its work
/// panicked), it fails the work, so nothing waits for ever.
pub struct Completer<T: Send + 'static>(Option<Arc<Cell<T>>>);

/// What a work whose completer was dropped unanswered fails with.
pub const UNANSWERED: &str = "the work off the game thread ended unanswered";

impl<T: Send + 'static> Pending<T> {
    /// Work not yet done, and where its end is put.
    pub fn new() -> (Pending<T>, Completer<T>) {
        let cell = Arc::new(Cell { slot: Mutex::new(Slot::Empty), done: Condvar::new() });
        (Pending(cell.clone()), Completer(Some(cell)))
    }

    /// Work already done.
    pub fn done(result: Result<T, Fault>) -> Pending<T> {
        Pending(Arc::new(Cell { slot: Mutex::new(Slot::Done(result)), done: Condvar::new() }))
    }

    /// Waits for the work's end.
    pub fn join(self) -> Result<T, Fault> {
        let mut slot = self.0.slot.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        loop {
            match std::mem::replace(&mut *slot, Slot::Taken) {
                Slot::Done(r) => return r,
                other => {
                    *slot = other;
                    slot = self.0.done.wait(slot).unwrap_or_else(std::sync::PoisonError::into_inner);
                }
            }
        }
    }

    /// Runs `then` with the work's end: here and now when it is done, else on the thread that completes it.
    pub fn when_complete(self, then: impl FnOnce(Result<T, Fault>) + Send + 'static) {
        let mut slot = self.0.slot.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        match std::mem::replace(&mut *slot, Slot::Taken) {
            Slot::Done(r) => {
                drop(slot);
                then(r);
            }
            _ => *slot = Slot::Waited(Box::new(then)),
        }
    }
}

impl<T: Send + 'static> Completer<T> {
    pub fn complete(mut self, result: Result<T, Fault>) {
        if let Some(cell) = self.0.take() {
            finish(&cell, result);
        }
    }
}

impl<T: Send + 'static> Drop for Completer<T> {
    fn drop(&mut self) {
        if let Some(cell) = self.0.take() {
            finish(&cell, Err(Fault::illegal_state(UNANSWERED)));
        }
    }
}

fn finish<T>(cell: &Cell<T>, result: Result<T, Fault>) {
    let mut slot = cell.slot.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    match std::mem::replace(&mut *slot, Slot::Taken) {
        Slot::Waited(then) => {
            drop(slot);
            then(result);
        }
        _ => {
            *slot = Slot::Done(result);
            cell.done.notify_all();
        }
    }
}

/// A completion for the game thread, which owns `W`.
pub type Completion<W> = Box<dyn FnOnce(&mut W) + Send>;

/// Where a completion is handed for the game thread to run.
pub type Queue<W> = Arc<dyn Fn(Completion<W>) + Send + Sync>;

/// Runs work on a worker thread.
pub type Workers = Arc<dyn Fn(Box<dyn FnOnce() + Send>) + Send + Sync>;

/// How work off the game thread comes back to it. In lockstep and test mode the game thread waits for it where it
/// asked, so a load or a save lands at the tick boundary it was asked at. Live, the work runs on worker threads and
/// its completion goes through the world's inbound queue, which the game thread drains between ticks. Either way a
/// failure reaches the completion as its value would, the same failure in both, so a store's or a login's failure is
/// answered as live answers it; waiting, a not-built refusal is first contained, which in stop mode stops the tick
/// there.
pub enum Handoff<W> {
    /// The game thread waits: every completion is in place before the call that asked for it returns. `contain` is
    /// the world's `NotBuilt.contain` of a refusal, who it failed for and what failed.
    Waiting { contain: fn(&mut W, Fault, &str, &str) -> Result<(), Fault> },
    /// Live: `workers` compute, and each completion is handed to `inbox` for the game thread to run.
    Queued { inbox: Queue<W>, workers: Workers },
}

impl<W> Clone for Handoff<W> {
    fn clone(&self) -> Handoff<W> {
        match self {
            Handoff::Waiting { contain } => Handoff::Waiting { contain: *contain },
            Handoff::Queued { inbox, workers } => Handoff::Queued { inbox: inbox.clone(), workers: workers.clone() },
        }
    }
}

impl<W: 'static> Handoff<W> {
    /// Runs `then` on the game thread once `work` is done, with its value or its failure. The game thread calls it,
    /// with the world it owns.
    pub fn then<T: Send + 'static>(
        &self,
        w: &mut W,
        work: Pending<T>,
        then: impl FnOnce(&mut W, Result<T, Fault>) + Send + 'static,
    ) -> Result<(), Fault> {
        match self {
            Handoff::Waiting { contain } => {
                let done = work.join();
                if let Err(e) = &done
                    && e.kind == Kind::Unsupported
                {
                    contain(w, e.clone(), "the world", "work off the game thread")?;
                }
                then(w, done);
            }
            Handoff::Queued { inbox, .. } => {
                let inbox = inbox.clone();
                work.when_complete(move |done| inbox(Box::new(move |w: &mut W| then(w, done))));
            }
        }
        Ok(())
    }

    /// Starts CPU work: on a worker thread, or here and now when the game thread waits for its work.
    pub fn compute<T: Send + 'static>(&self, work: impl FnOnce() -> Result<T, Fault> + Send + 'static) -> Pending<T> {
        match self {
            Handoff::Waiting { .. } => Pending::done(work()),
            Handoff::Queued { workers, .. } => {
                let (pending, completer) = Pending::new();
                workers(Box::new(move || completer.complete(work())));
                pending
            }
        }
    }

    /// Whether the game thread waits for its work where it asked (lockstep, test mode).
    pub fn waits(&self) -> bool {
        matches!(self, Handoff::Waiting { .. })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_completer_dropped_unanswered_fails_its_work() {
        let (pending, completer) = Pending::<i32>::new();
        let worker = std::thread::spawn(move || {
            let _held = completer;
            panic!("a programming bug in the work");
        });
        assert!(worker.join().is_err());
        let failed = pending.join().expect_err("the work failed");
        assert_eq!(Some(UNANSWERED), failed.message.as_deref());
    }

    #[test]
    fn a_completer_dropped_after_its_waiter_hands_it_the_failure() {
        let (pending, completer) = Pending::<i32>::new();
        let (to, seen) = std::sync::mpsc::channel();
        pending.when_complete(move |done| to.send(done.map_err(|e| e.message)).expect("the test waits"));
        drop(completer);
        assert_eq!(Ok(Err(Some(UNANSWERED.to_string()))), seen.recv());
    }

    #[test]
    fn a_completed_work_keeps_its_value() {
        let (pending, completer) = Pending::new();
        completer.complete(Ok(7));
        assert_eq!(Ok(7), pending.join());
    }
}
