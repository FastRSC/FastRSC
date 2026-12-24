//! A `CompletableFuture` as the store's calls return one: completed once, off the game thread, with a value or a
//! failure. In lockstep and test mode the game thread waits for it where it asked ([`Completion::join`]), so a load
//! or a save lands at the tick boundary it was asked at; live, it is told when it is done
//! ([`Completion::when_done`]) and takes the value between ticks (`Handoff`, engine-skeleton.md).

use crate::persist::errors::StoreError;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};

type Wake = Box<dyn FnOnce() + Send>;

struct Slot<T> {
    value: Option<Result<T, StoreError>>,
    done: bool,
    wake: Vec<Wake>,
}

struct Cell<T> {
    slot: Mutex<Slot<T>>,
    done: Condvar,
}

impl<T> Cell<T> {
    fn lock(&self) -> MutexGuard<'_, Slot<T>> {
        self.slot.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// The reading side.
pub struct Completion<T> {
    cell: Arc<Cell<T>>,
}

/// The writing side: completes once. Dropped without completing, it fails the completion as a call a closing store
/// refused, so nothing waits for ever.
pub struct Completer<T> {
    cell: Option<Arc<Cell<T>>>,
}

impl<T> Completion<T> {
    pub fn pair() -> (Completer<T>, Completion<T>) {
        let cell = Arc::new(Cell {
            slot: Mutex::new(Slot { value: None, done: false, wake: Vec::new() }),
            done: Condvar::new(),
        });
        (Completer { cell: Some(cell.clone()) }, Completion { cell })
    }

    /// `CompletableFuture.completedFuture`.
    pub fn done(value: T) -> Completion<T> {
        let (c, f) = Completion::pair();
        c.complete(Ok(value));
        f
    }

    /// `CompletableFuture.failedFuture`.
    pub fn failed(e: StoreError) -> Completion<T> {
        let (c, f) = Completion::pair();
        c.complete(Err(e));
        f
    }

    pub fn is_done(&self) -> bool {
        self.cell.lock().done
    }

    /// Whether this is done with a failure `test` holds of, its failure left in place: `isCompletedExceptionally`
    /// and `exceptionNow`.
    pub fn failed_so(&self, test: impl FnOnce(&StoreError) -> bool) -> bool {
        matches!(&self.cell.lock().value, Some(Err(e)) if test(e))
    }

    /// Waits for the value or the failure.
    pub fn join(self) -> Result<T, StoreError> {
        let mut slot = self.cell.lock();
        loop {
            if let Some(v) = slot.value.take() {
                return v;
            }
            slot = self.cell.done.wait(slot).unwrap_or_else(|e| e.into_inner());
        }
    }

    /// The value or the failure once done, taken; none while pending.
    pub fn take(&mut self) -> Option<Result<T, StoreError>> {
        self.cell.lock().value.take()
    }

    /// Runs `wake` once this is done: now, here, when it already is, else on the thread that completes it. The
    /// value stays for [`Completion::take`].
    pub fn when_done(&self, wake: impl FnOnce() + Send + 'static) {
        let mut slot = self.cell.lock();
        if slot.done {
            drop(slot);
            wake();
        } else {
            slot.wake.push(Box::new(wake));
        }
    }

    /// `CompletableFuture.thenRun`: `then` once this is done with a value, its value left in place for whoever takes
    /// it; never for a failure.
    pub fn when_ok(&self, then: impl FnOnce() + Send + 'static)
    where
        T: Send + 'static,
    {
        let cell = self.cell.clone();
        self.when_done(move || {
            let ok = matches!(cell.lock().value, Some(Ok(_)));
            if ok {
                then();
            }
        });
    }

    /// `CompletableFuture.whenComplete`: `then` with the value or the failure once done: now, here, when it already
    /// is, else on the thread that completes it.
    pub fn when_complete(self, then: impl FnOnce(Result<T, StoreError>) + Send + 'static)
    where
        T: Send + 'static,
    {
        let cell = self.cell.clone();
        self.when_done(move || {
            let value = cell.lock().value.take();
            if let Some(value) = value {
                then(value);
            }
        });
    }
}

impl<T> Completer<T> {
    pub fn complete(mut self, value: Result<T, StoreError>) {
        if let Some(cell) = self.cell.take() {
            finish(&cell, value);
        }
    }
}

fn finish<T>(cell: &Cell<T>, value: Result<T, StoreError>) {
    let wake = {
        let mut slot = cell.lock();
        slot.value = Some(value);
        slot.done = true;
        std::mem::take(&mut slot.wake)
    };
    cell.done.notify_all();
    for w in wake {
        w();
    }
}

impl<T> Drop for Completer<T> {
    fn drop(&mut self) {
        if let Some(cell) = self.cell.take() {
            finish(&cell, Err(StoreError::Rejected("the store let the call go unanswered".to_string())));
        }
    }
}
