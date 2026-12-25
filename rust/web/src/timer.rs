//! `Executors.newSingleThreadScheduledExecutor`, as `WebMain` makes the website's timer: one thread running each task
//! scheduled at its time, those of one time in the order scheduled. [`Timer::shutdown_now`] drops the tasks not run
//! yet; a task scheduled after it is refused, as `RejectedExecutionException` refuses it. A running task is not
//! interrupted (Rust has no interrupt). Clones share the one thread.

use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant};

type Task = Box<dyn FnOnce() + Send>;

struct Scheduled {
    at: Instant,
    seq: u64,
    task: Task,
}

impl PartialEq for Scheduled {
    fn eq(&self, other: &Scheduled) -> bool {
        (self.at, self.seq) == (other.at, other.seq)
    }
}

impl Eq for Scheduled {}

impl PartialOrd for Scheduled {
    fn partial_cmp(&self, other: &Scheduled) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Scheduled {
    fn cmp(&self, other: &Scheduled) -> std::cmp::Ordering {
        (self.at, self.seq).cmp(&(other.at, other.seq))
    }
}

#[derive(Default)]
struct State {
    queue: BinaryHeap<Reverse<Scheduled>>,
    seq: u64,
    shut: bool,
}

#[derive(Default)]
struct Shared {
    state: Mutex<State>,
    changed: Condvar,
}

#[derive(Clone)]
pub struct Timer(Arc<Shared>);

impl Timer {
    /// The timer, its thread named `name`.
    pub fn new(name: &str) -> Timer {
        let shared = Arc::new(Shared::default());
        let runs = shared.clone();
        std::thread::Builder::new().name(name.to_string()).spawn(move || run(&runs)).expect("a thread for the timer");
        Timer(shared)
    }

    /// `schedule(task, delay)`: false, the task dropped, once the timer is shut down.
    pub fn schedule(&self, delay: Duration, task: impl FnOnce() + Send + 'static) -> bool {
        let mut s = self.0.state.lock().unwrap_or_else(PoisonError::into_inner);
        if s.shut {
            return false;
        }
        s.seq += 1;
        let seq = s.seq;
        s.queue.push(Reverse(Scheduled { at: Instant::now() + delay, seq, task: Box::new(task) }));
        self.0.changed.notify_all();
        true
    }

    pub fn shutdown_now(&self) {
        let mut s = self.0.state.lock().unwrap_or_else(PoisonError::into_inner);
        s.shut = true;
        s.queue.clear();
        self.0.changed.notify_all();
    }
}

fn run(shared: &Shared) {
    let mut s = shared.state.lock().unwrap_or_else(PoisonError::into_inner);
    loop {
        if s.shut {
            return;
        }
        let now = Instant::now();
        match s.queue.peek().map(|t| t.0.at) {
            Some(at) if at <= now => {
                let Some(Reverse(next)) = s.queue.pop() else { continue };
                drop(s);
                // A task that panics ends itself alone, as a task that throws does on the JDK's executor.
                let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(next.task));
                s = shared.state.lock().unwrap_or_else(PoisonError::into_inner);
            }
            Some(at) => {
                s = shared.changed.wait_timeout(s, at - now).unwrap_or_else(PoisonError::into_inner).0;
            }
            None => {
                s = shared.changed.wait(s).unwrap_or_else(PoisonError::into_inner);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    #[test]
    fn runs_tasks_in_time_order_and_none_after_shutdown() {
        let timer = Timer::new("test timer");
        let (tx, rx) = mpsc::channel();
        let (a, b) = (tx.clone(), tx.clone());
        timer.schedule(Duration::from_millis(60), move || a.send(2).unwrap());
        timer.schedule(Duration::from_millis(10), move || b.send(1).unwrap());
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)), Ok(1));
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)), Ok(2));
        timer.shutdown_now();
        assert!(!timer.schedule(Duration::ZERO, move || tx.send(3).unwrap()));
    }
}
