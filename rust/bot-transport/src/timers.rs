//! The transport's one timer thread (`bot-transport-timers`): tasks run after a delay, in the order they fall due.

use crate::Locked;
use std::cmp::Ordering;
use std::collections::BinaryHeap;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

type Task = Box<dyn FnOnce() + Send>;

struct Due {
    at: Instant,
    order: u64,
    task: Task,
}

impl PartialEq for Due {
    fn eq(&self, other: &Due) -> bool {
        self.at == other.at && self.order == other.order
    }
}

impl Eq for Due {}

impl PartialOrd for Due {
    fn partial_cmp(&self, other: &Due) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Due {
    /// The soonest first out of a max-heap; of two due at once, the one asked for first.
    fn cmp(&self, other: &Due) -> Ordering {
        other.at.cmp(&self.at).then(other.order.cmp(&self.order))
    }
}

#[derive(Default)]
struct Queue {
    due: BinaryHeap<Due>,
    asked: u64,
    shut: bool,
}

#[derive(Default)]
struct Inner {
    queue: Mutex<Queue>,
    wake: Condvar,
}

/// Cloned freely: each clone schedules onto the one thread.
#[derive(Clone)]
pub(crate) struct Timers {
    inner: Arc<Inner>,
}

impl Timers {
    pub(crate) fn start() -> Timers {
        let inner = Arc::new(Inner::default());
        let run = inner.clone();
        std::thread::Builder::new()
            .name("bot-transport-timers".into())
            .spawn(move || run.run())
            .expect("the bot transport's timer thread");
        Timers { inner }
    }

    /// `task` once `after` has passed. One asked for after [`Timers::shutdown`] is dropped.
    pub(crate) fn schedule(&self, after: Duration, task: impl FnOnce() + Send + 'static) {
        self.at(Instant::now() + after, Box::new(task));
    }

    fn at(&self, at: Instant, task: Task) {
        let mut q = self.inner.queue.locked();
        if q.shut {
            return;
        }
        q.asked += 1;
        let order = q.asked;
        q.due.push(Due { at, order, task });
        self.inner.wake.notify_one();
    }

    /// `task` every `every`, the first after one `every`, each due that long after the last was, until it says to
    /// stop or the timers shut down.
    pub(crate) fn every(&self, every: Duration, task: impl FnMut() -> bool + Send + 'static) {
        self.again(Instant::now() + every, every, Box::new(task));
    }

    fn again(&self, at: Instant, every: Duration, mut task: Box<dyn FnMut() -> bool + Send>) {
        let timers = self.clone();
        self.at(
            at,
            Box::new(move || {
                if !timers.inner.queue.locked().shut && task() {
                    timers.again(at + every, every, task);
                }
            }),
        );
    }

    /// No task is taken from now on; those waiting still run when due, then the thread ends.
    pub(crate) fn shutdown(&self) {
        self.inner.queue.locked().shut = true;
        self.inner.wake.notify_one();
    }
}

impl Inner {
    fn run(&self) {
        loop {
            let task = {
                let mut q = self.queue.locked();
                loop {
                    let now = Instant::now();
                    match q.due.peek().map(|d| d.at) {
                        Some(at) if at <= now => break q.due.pop().map(|d| d.task),
                        Some(at) => {
                            q = self.wake.wait_timeout(q, at - now).unwrap_or_else(std::sync::PoisonError::into_inner).0
                        }
                        None if q.shut => break None,
                        None => q = self.wake.wait(q).unwrap_or_else(std::sync::PoisonError::into_inner),
                    }
                }
            };
            match task {
                Some(task) => task(),
                None => return,
            }
        }
    }
}
