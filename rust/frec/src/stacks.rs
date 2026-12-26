//! Every thread's stack, from inside the process, without stopping it: each thread is sent a signal whose handler
//! walks its frame pointers (the deployment's build keeps them, `-C force-frame-pointers=yes`) from the interrupted
//! registers into a slot of its own, within the stack mapping its stack pointer is in, so a broken chain ends the walk
//! and never faults. Only the asking thread symbolizes. The same walk, on a timer of each thread's own CPU time, is the
//! CPU sampler ([`sample`]).

use std::sync::atomic::{AtomicI32, AtomicPtr, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

/// Frames a stack keeps at most.
pub const DEPTH: usize = 128;
const SLOTS: usize = 1024;
const MAPS: usize = 4096;

struct Slot {
    tid: AtomicI32,
    seq: AtomicU32,
    len: AtomicU32,
    frames: [AtomicU64; DEPTH],
    samples: AtomicPtr<Samples>,
}

/// A thread's samples while the sampler runs: its handler writes, the collector reads.
struct Samples {
    words: Box<[AtomicU64]>,
    head: AtomicU64,
    tail: AtomicU64,
}

#[allow(clippy::declare_interior_mutable_const)]
const SLOT: Slot = Slot {
    tid: AtomicI32::new(0),
    seq: AtomicU32::new(0),
    len: AtomicU32::new(0),
    frames: [const { AtomicU64::new(0) }; DEPTH],
    samples: AtomicPtr::new(std::ptr::null_mut()),
};
static TABLE: [Slot; SLOTS] = [SLOT; SLOTS];
/// The process's writable mappings, `lo, hi` pairs in order, which bound each walk.
static MAPPINGS: [AtomicU64; 2 * MAPS] = [const { AtomicU64::new(0) }; 2 * MAPS];
static MAPPINGS_LEN: AtomicUsize = AtomicUsize::new(0);
/// One dump or sampling at a time: they share the slots.
static ONE: Mutex<()> = Mutex::new(());
static INSTALLED: std::sync::Once = std::sync::Once::new();

fn stack_signal() -> libc::c_int {
    libc::SIGRTMIN() + 4
}

fn sample_signal() -> libc::c_int {
    libc::SIGRTMIN() + 5
}

/// The handlers installed: once a process, before any dump.
pub fn install() {
    INSTALLED.call_once(|| {
        for sig in [stack_signal(), sample_signal()] {
            // SAFETY: a zeroed sigaction with our handler; the handler is async-signal-safe (atomics and reads of the
            // interrupted thread's own stack within its mapping).
            unsafe {
                let mut sa: libc::sigaction = std::mem::zeroed();
                sa.sa_sigaction = handler as *const () as usize;
                sa.sa_flags = libc::SA_SIGINFO | libc::SA_RESTART | libc::SA_ONSTACK;
                libc::sigemptyset(&mut sa.sa_mask);
                libc::sigaction(sig, &sa, std::ptr::null_mut());
            }
        }
    });
}

/// The interrupted thread's instruction, frame and stack pointers.
///
/// # Safety
/// `ctx` must be the handler's ucontext.
#[cfg(target_arch = "x86_64")]
unsafe fn registers(ctx: *mut libc::c_void) -> (u64, u64, u64) {
    // SAFETY: the caller's.
    let uc = unsafe { &*ctx.cast::<libc::ucontext_t>() };
    let g = &uc.uc_mcontext.gregs;
    (g[libc::REG_RIP as usize] as u64, g[libc::REG_RBP as usize] as u64, g[libc::REG_RSP as usize] as u64)
}

#[cfg(not(target_arch = "x86_64"))]
unsafe fn registers(_ctx: *mut libc::c_void) -> (u64, u64, u64) {
    (0, 0, 0)
}

/// The writable mapping that holds `sp`, from the table the asking thread filled.
fn mapping_of(sp: u64) -> Option<(u64, u64)> {
    let n = MAPPINGS_LEN.load(Ordering::Acquire);
    let (mut lo, mut hi) = (0usize, n);
    while lo < hi {
        let mid = (lo + hi) / 2;
        let a = MAPPINGS[2 * mid].load(Ordering::Relaxed);
        let b = MAPPINGS[2 * mid + 1].load(Ordering::Relaxed);
        if sp < a {
            hi = mid;
        } else if sp >= b {
            lo = mid + 1;
        } else {
            return Some((a, b));
        }
    }
    None
}

/// The frame-pointer chain from (`ip`, `fp`) into `out`, every frame address within `[lo, hi)`; how many it wrote.
///
/// # Safety
/// `[lo, hi)` must be mapped and readable.
pub unsafe fn walk(ip: u64, mut fp: u64, lo: u64, hi: u64, out: &mut [u64]) -> usize {
    if out.is_empty() {
        return 0;
    }
    out[0] = ip;
    let mut n = 1;
    while n < out.len() {
        if fp < lo || fp.saturating_add(16) > hi || !fp.is_multiple_of(8) {
            break;
        }
        // SAFETY: fp and fp + 8 are within the mapping, by the check above.
        let (next, ret) = unsafe { (*(fp as *const u64), *((fp + 8) as *const u64)) };
        if ret == 0 {
            break;
        }
        out[n] = ret;
        n += 1;
        if next <= fp {
            break;
        }
        fp = next;
    }
    n
}

unsafe extern "C" {
    fn _Unwind_Backtrace(
        trace: extern "C" fn(ctx: *mut libc::c_void, arg: *mut libc::c_void) -> libc::c_int,
        arg: *mut libc::c_void,
    ) -> libc::c_int;
    fn _Unwind_GetIP(ctx: *mut libc::c_void) -> usize;
}

/// `_URC_NO_REASON` and `_URC_END_OF_STACK`.
const UNWIND_ON: libc::c_int = 0;
const UNWIND_DONE: libc::c_int = 5;

extern "C" fn unwound(ctx: *mut libc::c_void, arg: *mut libc::c_void) -> libc::c_int {
    // SAFETY: `arg` is the `Vec` [`here`] handed over, alive for the walk, and `ctx` the unwinder's own.
    let (out, ip) = unsafe { (&mut *arg.cast::<Vec<u64>>(), _Unwind_GetIP(ctx)) };
    if ip == 0 || out.len() == DEPTH {
        return UNWIND_DONE;
    }
    out.push(ip as u64);
    UNWIND_ON
}

/// The calling thread's stack, innermost first, at most [`DEPTH`] frames: unwound by the binary's unwind tables, so
/// it needs no frame pointers, and named later by a [`crate::symbols::Symbolizer`] of the asking thread's, which goes
/// with what it read.
pub fn here() -> Vec<u64> {
    let mut out: Vec<u64> = Vec::with_capacity(DEPTH);
    // SAFETY: the callback only pushes into `out`, which outlives the call.
    unsafe { _Unwind_Backtrace(unwound, (&raw mut out).cast()) };
    out
}

extern "C" fn handler(sig: libc::c_int, _info: *mut libc::siginfo_t, ctx: *mut libc::c_void) {
    // SAFETY: gettid has no preconditions.
    let tid = unsafe { libc::gettid() };
    let Some(slot) = TABLE.iter().find(|s| s.tid.load(Ordering::Acquire) == tid) else { return };
    // SAFETY: ctx is the kernel's ucontext for this handler.
    let (ip, fp, sp) = unsafe { registers(ctx) };
    let mut frames = [0u64; DEPTH];
    let n = match mapping_of(sp) {
        // SAFETY: the mapping was readable when the asking thread listed it, and a thread's stack outlives it.
        Some((lo, hi)) => unsafe { walk(ip, fp, sp.max(lo), hi, &mut frames) },
        None => {
            frames[0] = ip;
            1
        }
    };
    if sig == stack_signal() {
        for (i, f) in frames[..n].iter().enumerate() {
            slot.frames[i].store(*f, Ordering::Relaxed);
        }
        slot.len.store(n as u32, Ordering::Relaxed);
        slot.seq.fetch_add(1, Ordering::Release);
        return;
    }
    let s = slot.samples.load(Ordering::Acquire);
    if s.is_null() {
        return;
    }
    // SAFETY: the sampler frees a buffer only after its timers are deleted and the slot's pointer cleared.
    let s = unsafe { &*s };
    let cap = s.words.len() as u64;
    let h = s.head.load(Ordering::Relaxed);
    if h + 1 + n as u64 - s.tail.load(Ordering::Acquire) > cap {
        return;
    }
    s.words[(h % cap) as usize].store(n as u64, Ordering::Relaxed);
    for (i, f) in frames[..n].iter().enumerate() {
        s.words[((h + 1 + i as u64) % cap) as usize].store(*f, Ordering::Relaxed);
    }
    s.head.store(h + 1 + n as u64, Ordering::Release);
}

/// The process's writable mappings listed for the handlers to bound their walks by.
fn list_mappings() {
    let text = std::fs::read_to_string("/proc/self/maps").unwrap_or_default();
    let mut n = 0;
    for line in text.lines() {
        let mut f = line.split_ascii_whitespace();
        let (Some(range), Some(perms)) = (f.next(), f.next()) else { continue };
        if !perms.starts_with("rw") {
            continue;
        }
        let Some((a, b)) = range.split_once('-') else { continue };
        let (Ok(a), Ok(b)) = (u64::from_str_radix(a, 16), u64::from_str_radix(b, 16)) else { continue };
        if n == MAPS {
            break;
        }
        MAPPINGS[2 * n].store(a, Ordering::Relaxed);
        MAPPINGS[2 * n + 1].store(b, Ordering::Relaxed);
        n += 1;
    }
    MAPPINGS_LEN.store(n, Ordering::Release);
}

/// The process's threads now.
pub fn tids() -> Vec<i32> {
    let mut out: Vec<i32> = std::fs::read_dir("/proc/self/task")
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().to_string_lossy().parse().ok())
        .collect();
    out.sort_unstable();
    out
}

/// A thread as `/proc` describes it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Described {
    pub tid: i32,
    pub name: String,
    /// `R`, `S`, `D` and the rest, as `ps` shows them.
    pub state: String,
    /// User and system CPU, nanoseconds.
    pub cpu_ns: i64,
}

pub fn describe(tid: i32) -> Described {
    let name = std::fs::read_to_string(format!("/proc/self/task/{tid}/comm")).unwrap_or_default().trim().to_string();
    let stat = std::fs::read_to_string(format!("/proc/self/task/{tid}/stat")).unwrap_or_default();
    // After the name's closing parenthesis: state, then fields 4 on; utime and stime are fields 14 and 15.
    let rest: Vec<&str> = stat.rsplit_once(')').map_or(vec![], |(_, r)| r.split_ascii_whitespace().collect());
    // SAFETY: sysconf has no preconditions.
    let hz = unsafe { libc::sysconf(libc::_SC_CLK_TCK) }.max(1);
    let ticks = |i: usize| rest.get(i).and_then(|v| v.parse::<i64>().ok()).unwrap_or(0);
    Described {
        tid,
        name,
        state: rest.first().map_or("?", |s| s).to_string(),
        cpu_ns: (ticks(11) + ticks(12)) * 1_000_000_000 / hz,
    }
}

/// A thread's stack: return addresses, the interrupted instruction first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stack {
    pub thread: Described,
    /// None where the thread did not answer in time (it ended, or blocks the signal).
    pub frames: Option<Vec<u64>>,
}

fn lock() -> std::sync::MutexGuard<'static, ()> {
    ONE.lock().unwrap_or_else(PoisonError::into_inner)
}

fn tgkill(tid: i32, sig: libc::c_int) -> bool {
    // SAFETY: a signal to a thread of this process.
    unsafe { libc::syscall(libc::SYS_tgkill, libc::getpid(), tid, sig) == 0 }
}

/// Every thread's stack, each waited for up to `wait` in all.
pub fn capture(wait: Duration) -> Vec<Stack> {
    install();
    let _one = lock();
    list_mappings();
    let tids = tids();
    let mut asked: Vec<(i32, usize, u32)> = Vec::new();
    for (i, &tid) in tids.iter().enumerate().take(SLOTS) {
        let slot = &TABLE[i];
        let seq = slot.seq.load(Ordering::Acquire);
        slot.tid.store(tid, Ordering::Release);
        if tgkill(tid, stack_signal()) {
            asked.push((tid, i, seq));
        }
    }
    let until = Instant::now() + wait;
    while Instant::now() < until && asked.iter().any(|&(_, i, seq)| TABLE[i].seq.load(Ordering::Acquire) == seq) {
        std::thread::sleep(Duration::from_millis(2));
    }
    let mut out = Vec::new();
    for (tid, i, seq) in asked {
        let slot = &TABLE[i];
        let frames = (slot.seq.load(Ordering::Acquire) != seq).then(|| {
            let n = slot.len.load(Ordering::Relaxed) as usize;
            (0..n).map(|k| slot.frames[k].load(Ordering::Relaxed)).collect()
        });
        slot.tid.store(0, Ordering::Release);
        out.push(Stack { thread: describe(tid), frames });
    }
    out
}

/// Every thread's stack as text, `jcmd Thread.print`'s: each thread's name, id, state and CPU, then its frames.
pub fn print(stacks: &[Stack], symbols: &mut crate::symbols::Symbolizer) -> String {
    let mut out = String::new();
    for s in stacks {
        let t = &s.thread;
        let registered = crate::recorder::registered_name(t.tid).filter(|n| *n != t.name);
        let also = registered.map_or_else(String::new, |n| format!(" ({n})"));
        out.push_str(&format!(
            "\"{}\"{also} tid={} state={} cpu={:.3}s\n",
            t.name,
            t.tid,
            t.state,
            t.cpu_ns as f64 / 1e9
        ));
        match &s.frames {
            Some(f) => {
                for l in symbols.stack_lines(f) {
                    out.push_str(&l);
                    out.push('\n');
                }
            }
            None => out.push_str("  (no answer)\n"),
        }
        out.push('\n');
    }
    out
}

/// Each sampled stack, by thread: what [`sample`] gathers.
#[derive(Clone, Debug, Default)]
pub struct Sampled {
    pub threads: Vec<Described>,
    /// Thread id, return addresses.
    pub stacks: Vec<(i32, Vec<u64>)>,
    pub seconds: f64,
}

/// The thread CPU clock of `tid` (Linux's `MAKE_THREAD_CPUCLOCK(tid, CPUCLOCK_SCHED)`).
fn thread_clock(tid: i32) -> libc::clockid_t {
    ((!(tid as libc::clockid_t)) << 3) | 6
}

/// Every thread sampled at `hz` of its own CPU time for `seconds`: a thread that does not run costs nothing. Each
/// sample is also recorded ([`crate::schema::SAMPLE`]) where the recorder runs.
pub fn sample(seconds: f64, hz: u32) -> Sampled {
    install();
    let _one = lock();
    list_mappings();
    let tids = tids();
    let period = 1_000_000_000i64 / i64::from(hz.max(1));
    let mut timers: Vec<(usize, libc::timer_t)> = Vec::new();
    for (i, &tid) in tids.iter().enumerate().take(SLOTS) {
        let slot = &TABLE[i];
        let buf = Box::into_raw(Box::new(Samples {
            words: (0..32 * 1024).map(|_| AtomicU64::new(0)).collect(),
            head: AtomicU64::new(0),
            tail: AtomicU64::new(0),
        }));
        slot.samples.store(buf, Ordering::Release);
        slot.tid.store(tid, Ordering::Release);
        // SAFETY: a zeroed sigevent filled for a thread-directed signal; the timer is deleted below.
        unsafe {
            let mut ev: libc::sigevent = std::mem::zeroed();
            ev.sigev_notify = libc::SIGEV_THREAD_ID;
            ev.sigev_signo = sample_signal();
            ev.sigev_notify_thread_id = tid;
            let mut timer: libc::timer_t = std::ptr::null_mut();
            if libc::timer_create(thread_clock(tid), &mut ev, &mut timer) == 0 {
                let spec = libc::itimerspec {
                    it_interval: libc::timespec { tv_sec: 0, tv_nsec: period },
                    it_value: libc::timespec { tv_sec: 0, tv_nsec: period },
                };
                libc::timer_settime(timer, 0, &spec, std::ptr::null_mut());
                timers.push((i, timer));
            }
        }
    }
    crate::recorder::mark(crate::schema::Mark::Sampling, 0, i64::from(hz), 0);
    let started = Instant::now();
    let mut out = Sampled::default();
    let drain = |out: &mut Sampled| {
        for &(i, _) in &timers {
            let slot = &TABLE[i];
            let tid = slot.tid.load(Ordering::Acquire);
            let s = slot.samples.load(Ordering::Acquire);
            if s.is_null() {
                continue;
            }
            // SAFETY: freed only below, after the timers are gone.
            let s = unsafe { &*s };
            let cap = s.words.len() as u64;
            let (mut t, h) = (s.tail.load(Ordering::Relaxed), s.head.load(Ordering::Acquire));
            while t < h {
                let n = s.words[(t % cap) as usize].load(Ordering::Relaxed) as usize;
                let frames: Vec<u64> =
                    (0..n).map(|k| s.words[((t + 1 + k as u64) % cap) as usize].load(Ordering::Relaxed)).collect();
                t += 1 + n as u64;
                let mut fields = vec![i64::from(tid)];
                fields.extend(frames.iter().map(|&f| f as i64));
                crate::recorder::event(crate::schema::SAMPLE, &fields);
                out.stacks.push((tid, frames));
            }
            s.tail.store(t, Ordering::Release);
        }
    };
    while started.elapsed().as_secs_f64() < seconds {
        std::thread::sleep(Duration::from_millis(50));
        drain(&mut out);
    }
    for &(_, timer) in &timers {
        // SAFETY: a timer made above.
        unsafe { libc::timer_delete(timer) };
    }
    // A signal already on its way is handled within this.
    std::thread::sleep(Duration::from_millis(20));
    drain(&mut out);
    for &(i, _) in &timers {
        let slot = &TABLE[i];
        let tid = slot.tid.swap(0, Ordering::AcqRel);
        out.threads.push(describe(tid));
        let s = slot.samples.swap(std::ptr::null_mut(), Ordering::AcqRel);
        if !s.is_null() {
            // SAFETY: made by Box::into_raw above; no handler can reach it now its slot names no thread.
            drop(unsafe { Box::from_raw(s) });
        }
    }
    crate::recorder::mark(crate::schema::Mark::Sampling, 0, 0, out.stacks.len() as i64);
    out.seconds = started.elapsed().as_secs_f64();
    out
}

/// Samples as folded stacks, `thread;outermost;…;innermost count`, a line each, for flame graphs.
pub fn folded(s: &Sampled, symbols: &mut crate::symbols::Symbolizer) -> String {
    let names: std::collections::HashMap<i32, String> = s.threads.iter().map(|t| (t.tid, t.name.clone())).collect();
    let mut counts: std::collections::BTreeMap<String, u64> = std::collections::BTreeMap::new();
    for (tid, frames) in &s.stacks {
        let mut line = names.get(tid).cloned().unwrap_or_else(|| tid.to_string());
        for n in symbols.names_outermost_first(frames) {
            line.push(';');
            line.push_str(&n.replace(';', ":"));
        }
        *counts.entry(line).or_default() += 1;
    }
    counts.into_iter().map(|(l, c)| format!("{l} {c}\n")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Nearly all its time in its own instructions, which a walk without frame pointers (a test build) still names.
    #[inline(never)]
    fn spin(until: Instant) -> u64 {
        let mut x = 0u64;
        while Instant::now() < until {
            let mut i = 0u32;
            while i < 10_000_000 {
                x = x.wrapping_mul(6364136223846793005).wrapping_add(1);
                i += 1;
            }
        }
        std::hint::black_box(x)
    }

    #[test]
    fn a_dump_names_every_thread_and_walks_a_busy_one() {
        let until = Instant::now() + Duration::from_secs(3);
        let busy = std::thread::Builder::new().name("busy one".into()).spawn(move || spin(until)).unwrap();
        std::thread::sleep(Duration::from_millis(100));
        let stacks = capture(Duration::from_secs(2));
        let b = stacks.iter().find(|s| s.thread.name == "busy one").expect("the busy thread listed");
        let frames = b.frames.as_ref().expect("it answered");
        assert!(frames.len() >= 2, "{frames:?}");
        let mut sym = crate::symbols::Symbolizer::of_process();
        let text = print(&stacks, &mut sym);
        assert!(text.contains("\"busy one\""), "{text}");
        assert!(text.contains("spin"), "the walk reached the spinning function: {text}");
        busy.join().unwrap();
    }

    #[test]
    fn the_sampler_finds_where_a_thread_spends_its_cpu() {
        let until = Instant::now() + Duration::from_millis(1500);
        let busy = std::thread::Builder::new().name("sampled".into()).spawn(move || spin(until)).unwrap();
        let s = sample(1.0, 99);
        busy.join().unwrap();
        let tid = s.threads.iter().find(|t| t.name == "sampled").expect("sampled").tid;
        let mine: Vec<_> = s.stacks.iter().filter(|(t, _)| *t == tid).collect();
        assert!(mine.len() >= 20, "about 99 samples of a busy second: {}", mine.len());
        let mut sym = crate::symbols::Symbolizer::of_process();
        let f = folded(&s, &mut sym);
        assert!(f.lines().any(|l| l.starts_with("sampled;") && l.contains("spin")), "{f}");
    }
}
