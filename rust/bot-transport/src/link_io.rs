//! The links' I/O work, done by a few threads for the whole process (`link io N`, one a processor, at least two and
//! at most eight), never a thread a link: each link's reading of what its connection took, its batches' compression
//! and their hand-off to the connection, its timers. A link is one job at a time, queued when there is work for it,
//! so a world's flush point that has a thousand links to write queues a thousand jobs for the few threads, rather
//! than waking a thousand threads at once. What may block (a store's answer) runs on [`blocking`]'s threads, made as
//! they are needed and let go when idle.

use crate::Locked;
use crate::bot_transport::nanos;
use fastrsc_botlink::wire::{self, Frame, ReadError};
use std::collections::{BinaryHeap, VecDeque};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU8, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock, Weak};
use std::time::Duration;

type Task = Box<dyn FnOnce() + Send>;

/// Something the I/O threads serve: one of them at a time, as often as it is [`schedule`]d.
pub trait Served: Send + Sync + 'static {
    fn sched(&self) -> &Sched;

    /// Does what there is to do now. Never blocks.
    fn serve(self: Arc<Self>);
}

const IDLE: u8 = 0;
const QUEUED: u8 = 1;
const RUNNING: u8 = 2;
/// Running, and scheduled again since it began: served again once it ends.
const AGAIN: u8 = 3;
const UNARMED: i64 = i64::MAX;

/// A served thing's place in the queue and its timer.
pub struct Sched {
    state: AtomicU8,
    /// When its timer is due, [`UNARMED`] for none.
    armed: AtomicI64,
}

impl Default for Sched {
    fn default() -> Sched {
        Sched { state: AtomicU8::new(IDLE), armed: AtomicI64::new(UNARMED) }
    }
}

enum Job {
    Serve(Arc<dyn Served>),
    Task(Task),
}

enum Timed {
    Serve(Weak<dyn Served>),
    Task(Task),
}

struct Timer {
    at: i64,
    order: u64,
    what: Timed,
}

impl PartialEq for Timer {
    fn eq(&self, other: &Timer) -> bool {
        self.at == other.at && self.order == other.order
    }
}

impl Eq for Timer {}

impl PartialOrd for Timer {
    fn partial_cmp(&self, other: &Timer) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Timer {
    /// The soonest first out of a max-heap; of two due at once, the one armed first.
    fn cmp(&self, other: &Timer) -> std::cmp::Ordering {
        other.at.cmp(&self.at).then(other.order.cmp(&self.order))
    }
}

#[derive(Default)]
struct State {
    ready: VecDeque<Job>,
    timers: BinaryHeap<Timer>,
    armed: u64,
    idle: usize,
    /// Of the idle, how many were woken and have yet to take the lock again: a push wakes one only past them, so a
    /// flush point's thousand pushes make a system call for each idle thread, not for each push.
    woken: usize,
}

impl State {
    /// Whether an idle thread is to be woken: one that no wake has reached yet.
    fn wake_one(&mut self) -> bool {
        let wake = self.idle > self.woken;
        if wake {
            self.woken += 1;
        }
        wake
    }
}

struct Pool {
    state: Mutex<State>,
    more: Condvar,
}

/// How many I/O threads there are.
pub fn threads() -> usize {
    static COUNT: OnceLock<usize> = OnceLock::new();
    *COUNT.get_or_init(|| std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1).clamp(2, 8))
}

fn pool() -> &'static Pool {
    static POOL: OnceLock<&'static Pool> = OnceLock::new();
    POOL.get_or_init(|| {
        let pool: &'static Pool = Box::leak(Box::new(Pool { state: Mutex::default(), more: Condvar::new() }));
        for i in 0..threads() {
            std::thread::Builder::new()
                .name(format!("link io {i}"))
                .spawn(move || pool.run())
                .expect("an I/O thread of the links");
        }
        pool
    })
}

impl Pool {
    fn push(&self, job: Job) {
        let mut s = self.state.locked();
        s.ready.push_back(job);
        if s.wake_one() {
            self.more.notify_one();
        }
    }

    fn at(&self, at: i64, what: Timed) {
        let mut s = self.state.locked();
        let sooner = s.timers.peek().is_none_or(|t| at < t.at);
        s.armed += 1;
        let order = s.armed;
        s.timers.push(Timer { at, order, what });
        if sooner && s.wake_one() {
            self.more.notify_one();
        }
    }

    fn run(&self) {
        loop {
            let job = {
                let mut s = self.state.locked();
                loop {
                    let now = nanos();
                    while s.timers.peek().is_some_and(|t| t.at <= now) {
                        let t = s.timers.pop().expect("peeked");
                        match t.what {
                            Timed::Task(task) => s.ready.push_back(Job::Task(task)),
                            Timed::Serve(w) => {
                                if let Some(x) = w.upgrade()
                                    && x.sched()
                                        .armed
                                        .compare_exchange(t.at, UNARMED, Ordering::SeqCst, Ordering::SeqCst)
                                        .is_ok()
                                    && queue(&x)
                                {
                                    s.ready.push_back(Job::Serve(x));
                                }
                            }
                        }
                    }
                    if let Some(job) = s.ready.pop_front() {
                        if !s.ready.is_empty() && s.wake_one() {
                            self.more.notify_one();
                        }
                        break job;
                    }
                    s.idle += 1;
                    s = match s.timers.peek().map(|t| t.at - now) {
                        Some(wait) => {
                            let wait = Duration::from_nanos(wait.max(0) as u64);
                            self.more.wait_timeout(s, wait).unwrap_or_else(std::sync::PoisonError::into_inner).0
                        }
                        None => self.more.wait(s).unwrap_or_else(std::sync::PoisonError::into_inner),
                    };
                    s.idle -= 1;
                    // Woken by a push or by its time: either way one fewer of the idle is still to wake.
                    s.woken = s.woken.saturating_sub(1);
                }
            };
            match job {
                Job::Task(task) => quietly(task),
                Job::Serve(x) => {
                    x.sched().state.store(RUNNING, Ordering::SeqCst);
                    let served = x.clone();
                    quietly(Box::new(move || served.serve()));
                    let s = &x.sched().state;
                    if s.compare_exchange(RUNNING, IDLE, Ordering::SeqCst, Ordering::SeqCst).is_err() {
                        s.store(QUEUED, Ordering::SeqCst);
                        self.push(Job::Serve(x));
                    }
                }
            }
        }
    }
}

/// `task` run, a panic in it ending it alone, as a thread of its own would have ended: the default hook has printed
/// it.
fn quietly(task: Task) {
    let _ = catch_unwind(AssertUnwindSafe(task));
}

/// Whether `x` is to be queued now: idle until now. Running, it is served again once it ends.
fn queue(x: &Arc<dyn Served>) -> bool {
    let s = &x.sched().state;
    loop {
        match s.load(Ordering::SeqCst) {
            IDLE => {
                if s.compare_exchange(IDLE, QUEUED, Ordering::SeqCst, Ordering::SeqCst).is_ok() {
                    return true;
                }
            }
            RUNNING => {
                if s.compare_exchange(RUNNING, AGAIN, Ordering::SeqCst, Ordering::SeqCst).is_ok() {
                    return false;
                }
            }
            _ => return false,
        }
    }
}

/// `x` served soon, once more after now; any thread.
pub fn schedule<S: Served>(x: &Arc<S>) {
    let x: Arc<dyn Served> = x.clone();
    if queue(&x) {
        pool().push(Job::Serve(x));
    }
}

/// `x` served at `at` ([`nanos`]), unless its timer is due sooner already; any thread.
pub fn arm<S: Served>(x: &Arc<S>, at: i64) {
    let armed = &x.sched().armed;
    let mut current = armed.load(Ordering::SeqCst);
    loop {
        if at >= current {
            return;
        }
        match armed.compare_exchange(current, at, Ordering::SeqCst, Ordering::SeqCst) {
            Ok(_) => break,
            Err(now) => current = now,
        }
    }
    let x: Arc<dyn Served> = x.clone();
    pool().at(at, Timed::Serve(Arc::downgrade(&x)));
}

/// `task` on an I/O thread soon. It must not block.
pub fn execute(task: impl FnOnce() + Send + 'static) {
    pool().push(Job::Task(Box::new(task)));
}

/// `task` on an I/O thread once `after` has passed. It must not block: [`blocking`] for one that may.
pub fn after(after: Duration, task: impl FnOnce() + Send + 'static) {
    pool().at(nanos().saturating_add(after.as_nanos().min(i64::MAX as u128) as i64), Timed::Task(Box::new(task)));
}

// ---- blocking work ----

/// The most threads [`blocking`] holds at once; past them its tasks wait their turn.
const MAX_BLOCKING: usize = 256;
/// How long a blocking thread with nothing to do stays.
const BLOCKING_IDLE: Duration = Duration::from_secs(30);

#[derive(Default)]
struct Blocking {
    queue: VecDeque<Task>,
    idle: usize,
    threads: usize,
}

struct Blockers {
    state: Mutex<Blocking>,
    more: Condvar,
}

fn blockers() -> &'static Blockers {
    static B: OnceLock<Blockers> = OnceLock::new();
    B.get_or_init(|| Blockers { state: Mutex::default(), more: Condvar::new() })
}

thread_local! {
    static BLOCKER: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Whether this thread is one of [`blocking`]'s.
pub fn on_blocking_thread() -> bool {
    BLOCKER.with(|b| b.get())
}

/// `task` on a thread that may block, as a store's answer is waited for: one idle, else one made for it, at most
/// [`MAX_BLOCKING`] at once.
pub fn blocking(task: impl FnOnce() + Send + 'static) {
    let b = blockers();
    let mut s = b.state.locked();
    s.queue.push_back(Box::new(task));
    if s.idle > 0 {
        b.more.notify_one();
        return;
    }
    if s.threads >= MAX_BLOCKING {
        return;
    }
    let made = std::thread::Builder::new().name("link io blocking".into()).spawn(move || {
        BLOCKER.with(|x| x.set(true));
        let b = blockers();
        loop {
            let task = {
                let mut s = b.state.locked();
                loop {
                    if let Some(t) = s.queue.pop_front() {
                        break t;
                    }
                    s.idle += 1;
                    let (next, waited) =
                        b.more.wait_timeout(s, BLOCKING_IDLE).unwrap_or_else(std::sync::PoisonError::into_inner);
                    s = next;
                    s.idle -= 1;
                    if waited.timed_out() && s.queue.is_empty() {
                        s.threads -= 1;
                        return;
                    }
                }
            };
            quietly(task);
        }
    });
    if made.is_ok() {
        s.threads += 1;
    }
}

// ---- reading ----

/// The most a link's client may have sent that its link has not read: past it the link reads no more, as a reader
/// that stopped reading would leave the client's bytes in its socket.
pub const MAX_UNREAD: usize = 8 << 20;
/// The most of its stream a link reads at one serving: past it the link is served again after those queued, so a
/// client that sends without pause holds an I/O thread no longer than any other link.
const READ_BUDGET: usize = 256 << 10;

/// What a link's stream gives its reader, in order: its preamble, then its frames, then its end.
pub enum Read {
    /// The stream's first five bytes.
    Preamble([u8; 5]),
    /// The stream ended within its preamble.
    Short,
    Frame(Frame),
    /// The stream ended between two frames.
    End,
    /// A frame that is not one, or the stream ended within one.
    Broken(ReadError),
}

/// A link whose stream an [`Inlet`] reads.
pub trait Reads: Served {
    fn inlet(&self) -> &Inlet;

    /// What was read; false once the link reads no more. Every [`Read`] but a preamble or a frame is its last.
    fn read(&self, r: Read) -> bool;

    /// Whether reading `f` may block: read on a [`blocking`] thread, the link's reading waiting for it.
    fn blocks(&self, f: &Frame) -> bool;
}

#[derive(Default)]
struct Unread {
    chunks: VecDeque<Vec<u8>>,
    /// The bytes given and not yet read, those taken into a part-read frame among them.
    bytes: usize,
    ended: bool,
    /// What comes is let go as it comes, the connection reading on: a link with no reader.
    discarding: bool,
}

#[derive(Default)]
struct Parse {
    buf: Vec<u8>,
    at: usize,
    preamble_read: bool,
    /// The frame read on a blocking thread, until it takes it.
    held: Option<Frame>,
    /// Its reader reads no more: what comes is let go.
    done: bool,
}

/// What a link's client sent, waiting to be read as the link's frames: read where the link is served, on an I/O
/// thread, a frame that may block on a [`blocking`] one.
#[derive(Default)]
pub struct Inlet {
    unread: Mutex<Unread>,
    parse: Mutex<Parse>,
    /// A frame is being read on a blocking thread: nothing more is read until it is.
    away: AtomicBool,
}

/// The size of the frame at the head of `b`, when it can be told without reading it whole and the frame is well
/// formed: [`wire::read`] reads it then, whatever its end, with the bytes it would wait for.
fn frame_size(b: &[u8], max_frame: usize) -> Option<usize> {
    fn varint(b: &[u8], mut at: usize) -> Option<(u64, usize)> {
        let first = *b.get(at)?;
        at += 1;
        let mut v = u64::from(first & 0x7F);
        let mut c = first;
        let mut shift = 7;
        while c & 0x80 != 0 {
            if shift >= 64 {
                return None;
            }
            c = *b.get(at)?;
            at += 1;
            v |= u64::from(c & 0x7F) << shift;
            shift += 7;
        }
        Some((v, at))
    }
    let (head, at) = varint(b, 0)?;
    let (length, at) = varint(b, at)?;
    let length = length as i64;
    if length > max_frame as i64 || head as i64 > i64::from(i32::MAX) || (length as i32) < 0 {
        return None;
    }
    Some(at + length as i32 as usize)
}

/// Whether the head of `b` holds less than a frame and of a frame that is well formed, a stream that has not ended
/// giving more of it: read again once more has come.
fn short(b: &[u8], max_frame: usize) -> bool {
    match frame_size(b, max_frame) {
        Some(size) => b.len() < size,
        None => {
            // A head or a length cut short is read once more has come; one malformed is read at once.
            let mut input = b;
            matches!(wire::read(&mut input, max_frame), Err(ReadError::Eof))
        }
    }
}

impl Inlet {
    /// More of the stream, `n` bytes; false once the link reads no more of it. Then the link is to be served.
    pub fn push(&self, b: &[u8]) -> bool {
        let mut u = self.unread.locked();
        if u.discarding && !u.ended {
            return true;
        }
        if u.ended || u.bytes + b.len() > MAX_UNREAD {
            return false;
        }
        u.bytes += b.len();
        u.chunks.push_back(b.to_vec());
        true
    }

    /// The stream has ended. Then the link is to be served.
    pub fn end(&self) {
        self.unread.locked().ended = true;
    }

    /// What came and comes from now let go unread, the connection reading on: a link refused before it is read.
    pub fn discard(&self) {
        {
            let mut u = self.unread.locked();
            u.discarding = true;
            u.chunks.clear();
            u.bytes = 0;
        }
        self.parse.locked().done = true;
    }

    /// Whether all that was given is read, for a test.
    pub fn idle(&self) -> bool {
        !self.away.load(Ordering::SeqCst) && self.unread.locked().chunks.is_empty() && self.parse.try_lock().is_ok()
    }

    /// Whether the link reads no more.
    pub fn done(&self) -> bool {
        self.parse.locked().done
    }

    /// Reads what has come, as far as it goes; where `r` is served.
    pub fn pump<R: Reads>(r: &Arc<R>, max_frame: usize) {
        let me = r.inlet();
        if me.away.load(Ordering::SeqCst) {
            return;
        }
        let mut p = me.parse.locked();
        let mut budget = READ_BUDGET;
        loop {
            let (more, ended) = {
                let mut u = me.unread.locked();
                (std::mem::take(&mut u.chunks), u.ended)
            };
            if p.done {
                // Let go unread, still counted: past MAX_UNREAD the connection ends, as one nobody reads does.
                return;
            }
            if more.is_empty() && !ended {
                return;
            }
            for c in more {
                if p.buf.len() == p.at {
                    p.buf.clear();
                    p.at = 0;
                }
                if p.buf.is_empty() {
                    p.buf = c;
                } else {
                    p.buf.extend_from_slice(&c);
                }
            }
            let before = p.at;
            let away = me.frames(r, &mut p, ended, max_frame, budget);
            let read = p.at - before;
            me.unread.locked().bytes -= read;
            if p.at > 0 && (p.at == p.buf.len() || p.at > 64 * 1024) {
                let at = p.at;
                p.buf.drain(..at);
                p.at = 0;
                if p.buf.is_empty() && p.buf.capacity() > 64 * 1024 {
                    p.buf = Vec::new();
                }
            }
            if away {
                let r = r.clone();
                drop(p);
                blocking(move || Inlet::away(&r));
                return;
            }
            if p.done {
                return;
            }
            if read >= budget {
                drop(p);
                schedule(r);
                return;
            }
            if ended {
                return;
            }
            budget -= read;
        }
    }

    /// Reads whole frames from `p`, until `budget` bytes are read; whether the next is to be read on a blocking
    /// thread, held in `p`.
    fn frames<R: Reads>(&self, r: &Arc<R>, p: &mut Parse, ended: bool, max_frame: usize, budget: usize) -> bool {
        let from = p.at;
        loop {
            if p.at - from >= budget {
                return false;
            }
            let b = &p.buf[p.at..];
            if !p.preamble_read {
                if b.len() >= 5 {
                    let mut pre = [0u8; 5];
                    pre.copy_from_slice(&b[..5]);
                    p.at += 5;
                    p.preamble_read = true;
                    if !r.read(Read::Preamble(pre)) {
                        p.done = true;
                        return false;
                    }
                    continue;
                }
                if ended {
                    p.at += b.len();
                    p.done = true;
                    r.read(Read::Short);
                }
                return false;
            }
            if b.is_empty() {
                if ended {
                    p.done = true;
                    r.read(Read::End);
                }
                return false;
            }
            if !ended && short(b, max_frame) {
                return false;
            }
            let mut input = b;
            let got = wire::read(&mut input, max_frame);
            let used = b.len() - input.len();
            p.at += used;
            match got {
                Ok(Some(f)) => {
                    if r.blocks(&f) && !on_blocking_thread() {
                        p.held = Some(f);
                        self.away.store(true, Ordering::SeqCst);
                        return true;
                    }
                    if !r.read(Read::Frame(f)) {
                        p.done = true;
                        return false;
                    }
                }
                Ok(None) => {
                    p.done = true;
                    r.read(Read::End);
                    return false;
                }
                Err(e) => {
                    p.done = true;
                    r.read(Read::Broken(e));
                    return false;
                }
            }
        }
    }

    /// The held frame read on this blocking thread; then the link served again for what came since.
    fn away<R: Reads>(r: &Arc<R>) {
        let me = r.inlet();
        {
            let mut p = me.parse.locked();
            if let Some(f) = p.held.take()
                && !r.read(Read::Frame(f))
            {
                p.done = true;
            }
        }
        me.away.store(false, Ordering::SeqCst);
        schedule(r);
    }
}

#[cfg(test)]
mod tests {
    use super::{MAX_UNREAD, frame_size, short};
    use fastrsc_botlink::wire::{self, Out};

    fn frame(len: usize) -> Vec<u8> {
        let mut o = Out::with_capacity(len + 8);
        o.data(3, &vec![7; len]);
        o.array().to_vec()
    }

    /// A frame is read once all of it has come and not before, however its bytes are cut; a malformed head at once.
    #[test]
    fn a_frame_waits_for_its_bytes_and_a_bad_head_does_not() {
        let f = frame(300);
        assert_eq!(Some(f.len()), frame_size(&f, wire::MAX_FRAME));
        for cut in 0..f.len() {
            assert!(short(&f[..cut], wire::MAX_FRAME) || cut == 0, "{cut} bytes of {}", f.len());
        }
        assert!(!short(&f, wire::MAX_FRAME));
        let too_long = frame(wire::MAX_FRAME + 1);
        assert!(!short(&too_long[..8], wire::MAX_FRAME), "a frame past the bound is refused at its head");
        let past_64_bits = [0xFFu8; 11];
        assert!(!short(&past_64_bits, wire::MAX_FRAME));
        const { assert!(MAX_UNREAD > wire::MAX_FRAME) };
    }
}
