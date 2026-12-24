//! The IO shards: a few threads, each a current-thread runtime, shared by every transport in the process. A connection
//! is read and written by the one task it is given to on one shard, and by nothing else, as a Java selector shard owns
//! its connections. A shard is woken at most once while it is not yet awake; the game thread hands a tick's bytes over
//! under [`hold_wakes`], so a tick of frames costs each shard a wakeup every [`WAKE_EVERY`] connections, not one a
//! connection. The shards run while a transport holds them: once the last lets go they end what they still have and
//! stop.

use crate::Locked;
use std::cell::RefCell;
use std::future::Future;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::task::Waker;
use tokio::sync::Notify;

/// The most shards there are.
const MAX: usize = 4;

/// How many shards there are: one a processor, to four.
pub fn count() -> usize {
    static COUNT: OnceLock<usize> = OnceLock::new();
    *COUNT.get_or_init(|| std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1).clamp(1, MAX))
}

/// What wakes one connection's task: on its shard through the shard's list, so that many cost the shard one wakeup.
#[derive(Default)]
pub struct Wake {
    /// Whether it waits in its shard's list of connections to see to.
    listed: AtomicBool,
    waker: Mutex<Option<Waker>>,
}

impl Wake {
    /// The task to wake from now on. The task's own, as it is polled.
    pub(crate) fn register(&self, waker: &Waker) {
        let mut w = self.waker.locked();
        if !w.as_ref().is_some_and(|old| old.will_wake(waker)) {
            *w = Some(waker.clone());
        }
    }

    pub(crate) fn wake(&self) {
        if let Some(w) = self.waker.locked().as_ref() {
            w.wake_by_ref();
        }
    }
}

struct Shards {
    all: Vec<Option<Arc<Shard>>>,
    holders: usize,
    dealt: usize,
}

fn shards() -> &'static Mutex<Shards> {
    static S: OnceLock<Mutex<Shards>> = OnceLock::new();
    S.get_or_init(|| Mutex::new(Shards { all: Vec::new(), holders: 0, dealt: 0 }))
}

/// A transport holds the shards from now until its [`release`].
pub fn hold() {
    shards().locked().holders += 1;
}

/// A transport lets the shards go: with the last, they end what they still have and stop.
pub fn release() {
    let stopped = {
        let mut s = shards().locked();
        s.holders -= 1;
        if s.holders == 0 { std::mem::take(&mut s.all) } else { Vec::new() }
    };
    for shard in stopped.into_iter().flatten() {
        shard.stopping.store(true, Ordering::SeqCst);
        shard.notify.notify_one();
    }
}

/// How many transports hold the shards.
pub fn holders() -> usize {
    shards().locked().holders
}

/// The next shard in turn, made on first use; only while a transport holds the shards.
pub fn next() -> std::io::Result<Arc<Shard>> {
    let mut s = shards().locked();
    if s.holders == 0 {
        return Err(std::io::Error::other("the transport has closed"));
    }
    if s.all.is_empty() {
        s.all = vec![None; count()];
    }
    let i = s.dealt % count();
    s.dealt += 1;
    if s.all[i].is_none() {
        s.all[i] = Some(Shard::start(i)?);
    }
    Ok(s.all[i].clone().expect("made above"))
}

pub struct Shard {
    pub index: usize,
    handle: tokio::runtime::Handle,
    stopping: AtomicBool,
    listed: Mutex<Vec<Arc<Wake>>>,
    woken: AtomicBool,
    notify: Notify,
}

impl Shard {
    fn start(index: usize) -> std::io::Result<Arc<Shard>> {
        let runtime = tokio::runtime::Builder::new_current_thread().enable_io().enable_time().build()?;
        let shard = Arc::new(Shard {
            index,
            handle: runtime.handle().clone(),
            stopping: AtomicBool::new(false),
            listed: Mutex::new(Vec::new()),
            woken: AtomicBool::new(false),
            notify: Notify::new(),
        });
        let s = shard.clone();
        std::thread::Builder::new().name(format!("tcp shard {index}")).spawn(move || {
            runtime.block_on(async {
                while !s.stopping.load(Ordering::SeqCst) {
                    s.notify.notified().await;
                    s.woken.store(false, Ordering::SeqCst);
                    let listed = std::mem::take(&mut *s.listed.locked());
                    for w in listed {
                        w.listed.store(false, Ordering::SeqCst);
                        w.wake();
                    }
                }
            });
            // Every transport has closed, and aborted what it had open: the tasks still here end as they are dropped.
            drop(runtime);
        })?;
        Ok(shard)
    }

    /// Runs `task` on this shard's thread. Once the shards have stopped it is dropped unrun, which ends what it holds.
    pub fn spawn<F>(&self, task: F) -> tokio::task::JoinHandle<()>
    where
        F: Future<Output = ()> + Send + 'static,
    {
        self.handle.spawn(task)
    }

    /// `wake`'s connection has bytes handed over, a close asked for, or has been aborted. Any thread.
    pub(crate) fn see(self: &Arc<Shard>, wake: &Arc<Wake>) {
        if wake.listed.swap(true, Ordering::SeqCst) {
            return;
        }
        self.listed.locked().push(wake.clone());
        let now = HELD.with(|h| {
            let mut h = h.borrow_mut();
            if !h.on {
                return Some(self.clone());
            }
            let i = self.index;
            match h.shards[i].take() {
                // Another generation of shards since the hold began: the old one's wake is owed now.
                Some(old) if !Arc::ptr_eq(&old, self) => {
                    h.shards[i] = Some(self.clone());
                    h.pending[i] = 1;
                    Some(old)
                }
                _ => {
                    h.pending[i] += 1;
                    if h.pending[i] >= WAKE_EVERY {
                        h.pending[i] = 0;
                        Some(self.clone())
                    } else {
                        h.shards[i] = Some(self.clone());
                        None
                    }
                }
            }
        });
        if let Some(shard) = now {
            shard.wake();
        }
    }

    fn wake(&self) {
        if !self.woken.swap(true, Ordering::SeqCst) {
            self.notify.notify_one();
        }
    }
}

/// Connections a shard is handed under [`hold_wakes`] between two wakes, at most.
pub const WAKE_EVERY: u32 = 16;

/// A thread's held wakes: by shard index, the connections handed since that shard's last wake, and the shard.
#[derive(Default)]
struct Held {
    on: bool,
    pending: [u32; MAX],
    shards: [Option<Arc<Shard>>; MAX],
}

thread_local! {
    static HELD: RefCell<Held> = RefCell::new(Held::default());
}

/// From now until [`wake_held`] on this thread, bytes and closes it hands over wake their shard only once every
/// [`WAKE_EVERY`] connections handed to that shard, not at each: a game thread's update phase hands one connection
/// after another, and a shard drains its list sooner than the next comes, so each would wake it. What is handed waits
/// at most for the next wake or the shard's own next turn; nothing handed is reordered or held past `wake_held`.
pub fn hold_wakes() {
    HELD.with(|h| h.borrow_mut().on = true);
}

/// Ends [`hold_wakes`]: each shard handed a connection since its last wake is woken now.
pub fn wake_held() {
    let owed: Vec<Arc<Shard>> = HELD.with(|h| {
        let mut h = h.borrow_mut();
        h.on = false;
        h.pending = [0; MAX];
        h.shards.iter_mut().filter_map(Option::take).collect()
    });
    for shard in owed {
        shard.wake();
    }
}
