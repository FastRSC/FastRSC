//! `Executors.newSingleThreadScheduledExecutor`: one named thread running tasks at their times, a periodic one again
//! its delay after each run ends (`scheduleWithFixedDelay`), a delayed one once (`schedule`).

use std::collections::BTreeMap;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

type Task = Arc<dyn Fn() + Send + Sync>;

struct Queue {
    /// By due time, then by the order scheduled.
    due: BTreeMap<(Instant, u64), (Task, Option<Duration>)>,
    seq: u64,
    shut: bool,
}

pub struct Scheduler {
    queue: Arc<(Mutex<Queue>, Condvar)>,
}

impl Scheduler {
    /// Starts the executor's thread, named `name`.
    pub fn new(name: &str) -> Scheduler {
        let queue = Arc::new((Mutex::new(Queue { due: BTreeMap::new(), seq: 0, shut: false }), Condvar::new()));
        let q = Arc::clone(&queue);
        std::thread::Builder::new().name(name.to_string()).spawn(move || run(&q)).expect("a scheduler thread");
        Scheduler { queue }
    }

    /// `scheduleWithFixedDelay`.
    pub fn with_fixed_delay(&self, initial: Duration, delay: Duration, task: impl Fn() + Send + Sync + 'static) {
        self.add(initial, Arc::new(task), Some(delay));
    }

    /// `schedule`.
    pub fn schedule(&self, delay: Duration, task: impl Fn() + Send + Sync + 'static) {
        self.add(delay, Arc::new(task), None);
    }

    /// `shutdownNow`: nothing more runs; a task running finishes.
    pub fn shutdown_now(&self) {
        let (m, c) = &*self.queue;
        let mut q = m.lock().unwrap();
        q.shut = true;
        q.due.clear();
        c.notify_all();
    }

    fn add(&self, delay: Duration, task: Task, every: Option<Duration>) {
        let (m, c) = &*self.queue;
        let mut q = m.lock().unwrap();
        if q.shut {
            return;
        }
        q.seq += 1;
        let seq = q.seq;
        q.due.insert((Instant::now() + delay, seq), (task, every));
        c.notify_all();
    }
}

fn run(queue: &(Mutex<Queue>, Condvar)) {
    let (m, c) = queue;
    let mut q = m.lock().unwrap();
    loop {
        if q.shut {
            return;
        }
        let Some((&(at, seq), _)) = q.due.iter().next() else {
            q = c.wait(q).unwrap();
            continue;
        };
        let now = Instant::now();
        if at > now {
            q = c.wait_timeout(q, at - now).unwrap().0;
            continue;
        }
        let (task, every) = q.due.remove(&(at, seq)).expect("the task due");
        drop(q);
        task();
        q = m.lock().unwrap();
        if let Some(delay) = every
            && !q.shut
        {
            q.seq += 1;
            let seq = q.seq;
            q.due.insert((Instant::now() + delay, seq), (task, Some(delay)));
        }
    }
}
