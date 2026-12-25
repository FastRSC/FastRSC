//! `SlowRequests`: logs each request under [`PATTERNS`] that takes `slow` or more, with where its time went, one line:
//!
//! ```text
//! slow request: GET /api/worlds 200 in 5234 ms on http: cpu 3 ms, blocked - ms (-), waited - ms (-), db 0 ms (0),
//! gc 0 ms, in flight 12 then 13
//! ```
//!
//! The route is the handler's pattern, else the path, never the query. `cpu` is the thread's own CPU time; `blocked`
//! and `waited` the JVM's monitor contention counts, which a Rust process does not keep (a `-`, as the JVM writes a
//! count it does not keep); `db` the time in `Backend.call` and the calls; `gc` the process's collection time
//! meanwhile, none in a Rust process; `in flight` the requests under [`PATTERNS`] in progress as it started, itself
//! included, and as it ended. The wait for a connection's thread comes before the filter and is not in it:
//! `StallWatch` logs the process not running at all. Thread-safe.
//!
//! The request on this thread is kept for [`crate::backend`], which reads and counts it: its route
//! (`GET /api/site`) and its database time and calls.

use std::cell::RefCell;
use std::sync::atomic::{AtomicI32, Ordering};
use std::time::{Duration, Instant};

use crate::http::{Chain, Filter, Request, Response, Thrown};

/// A request in progress, and its database time, ns, and calls so far (`SlowRequests.InFlight`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InFlight {
    pub route: String,
    pub db_nanos: i64,
    pub db_calls: i64,
}

thread_local! {
    /// The request on this thread; none outside one.
    static CURRENT: RefCell<Option<InFlight>> = const { RefCell::new(None) };
}

/// The request `route` begun on this thread; the one it was within, which [`end`] puts back.
pub fn begin(route: String) -> Option<InFlight> {
    crate::http::site::on_matched(|req| set_route(route_of(req)));
    CURRENT.with(|c| c.replace(Some(InFlight { route, ..InFlight::default() })))
}

/// The request on this thread named by its route once the handler's pattern is known.
pub fn set_route(route: String) {
    CURRENT.with(|c| {
        if let Some(r) = c.borrow_mut().as_mut() {
            r.route = route;
        }
    });
}

/// The request on this thread ended, `outer` put back; the request as it ended.
pub fn end(outer: Option<InFlight>) -> Option<InFlight> {
    CURRENT.with(|c| c.replace(outer))
}

/// Counts `nanos` and a call to the database time of the request on this thread, if any.
pub fn database(nanos: i64) {
    CURRENT.with(|c| {
        if let Some(r) = c.borrow_mut().as_mut() {
            r.db_nanos += nanos;
            r.db_calls += 1;
        }
    });
}

/// The request on this thread as its line names it (`GET /api/site`); none outside one.
pub fn route() -> Option<String> {
    CURRENT.with(|c| c.borrow().as_ref().map(|r| r.route.clone()))
}

pub const PATTERNS: [&str; 1] = ["/api/*"];

pub struct SlowRequests {
    slow_nanos: i64,
    log: Box<dyn Fn(&str) + Send + Sync>,
    in_flight: AtomicI32,
}

impl SlowRequests {
    pub fn new(slow: Duration, log: impl Fn(&str) + Send + Sync + 'static) -> SlowRequests {
        SlowRequests { slow_nanos: slow.as_nanos() as i64, log: Box::new(log), in_flight: AtomicI32::new(0) }
    }
}

/// The request as its line names it: its method and the handler's pattern, else its path.
pub fn route_of(req: &Request) -> String {
    format!("{} {}", req.method(), req.best_pattern().unwrap_or(req.uri()))
}

/// The process's collection time so far, ms: a Rust process has no collector.
pub fn gc_millis() -> i64 {
    0
}

/// The thread's own CPU time, ns; -1 where it cannot be read.
fn cpu_nanos() -> i64 {
    let t = rustix::time::clock_gettime(rustix::time::ClockId::ThreadCPUTime);
    t.tv_sec * 1_000_000_000 + t.tv_nsec
}

#[allow(clippy::too_many_arguments)]
fn line(
    req: &Request,
    res: &Response,
    took_nanos: i64,
    cpu_nanos: i64,
    current: &InFlight,
    gc_ms: i64,
    at_start: i32,
    at_end: i32,
) -> String {
    let thread = std::thread::current().name().unwrap_or("").to_string();
    let cpu = if cpu_nanos < 0 { "-".to_string() } else { ms(cpu_nanos).to_string() };
    format!(
        "slow request: {} {} in {} ms on {thread}: cpu {cpu} ms, blocked - ms (-), waited - ms (-), db {} ms ({}), \
         gc {gc_ms} ms, in flight {at_start} then {at_end}",
        route_of(req),
        res.status(),
        ms(took_nanos),
        ms(current.db_nanos),
        current.db_calls,
    )
}

fn ms(nanos: i64) -> i64 {
    nanos / 1_000_000
}

impl Filter for SlowRequests {
    fn filter(&self, req: &mut Request, res: &mut Response, chain: Chain<'_>) -> Result<(), Thrown> {
        let outer = begin(route_of(req));
        let at_start = self.in_flight.fetch_add(1, Ordering::SeqCst) + 1;
        let cpu0 = cpu_nanos();
        let start = Instant::now();
        let r = chain.next(req, res);
        let took = start.elapsed().as_nanos() as i64;
        let at_end = self.in_flight.fetch_sub(1, Ordering::SeqCst);
        let current = end(outer).unwrap_or_default();
        if took >= self.slow_nanos {
            let cpu1 = cpu_nanos();
            let cpu = if cpu0 < 0 || cpu1 < 0 { -1 } else { cpu1 - cpu0 };
            (self.log)(&line(req, res, took, cpu, &current, gc_millis(), at_start, at_end));
        }
        r
    }
}
