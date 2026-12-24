//! The game thread's inbox.

use std::collections::VecDeque;
use std::sync::{Condvar, Mutex};

/// The game thread's inbox: what other threads hand it, taken in the order handed. An item [`Inbox::add`]ed wakes
/// the game thread; one [`Inbox::add_quietly`] added does not, and waits for the next item added, which it still
/// comes before. Many threads add; only the game thread takes.
pub struct Inbox<T> {
    items: Mutex<VecDeque<T>>,
    added: Condvar,
}

impl<T> Default for Inbox<T> {
    fn default() -> Inbox<T> {
        Inbox { items: Mutex::new(VecDeque::new()), added: Condvar::new() }
    }
}

impl<T> Inbox<T> {
    pub fn new() -> Inbox<T> {
        Inbox::default()
    }

    fn items(&self) -> std::sync::MutexGuard<'_, VecDeque<T>> {
        self.items.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Adds `item` and wakes the game thread. Any thread.
    pub fn add(&self, item: T) {
        self.items().push_back(item);
        self.added.notify_one();
    }

    /// Adds `item`, to be taken with or before the next item [`Inbox::add`]ed. Any thread.
    pub fn add_quietly(&self, item: T) {
        self.items().push_back(item);
    }

    /// The next item, waiting for one added; the game thread.
    pub fn take(&self) -> T {
        let mut items = self.items();
        loop {
            if let Some(item) = items.pop_front() {
                return item;
            }
            items = self.added.wait(items).unwrap_or_else(std::sync::PoisonError::into_inner);
        }
    }

    /// The next item, or none; the game thread.
    pub fn poll(&self) -> Option<T> {
        self.items().pop_front()
    }
}
