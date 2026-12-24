//! `fastrsc.backbone.admin.StaffEditBell`: the website's side of the staff edits' doorbell (`fastrsc_staff_edits`,
//! V28__staff_edits.sql): an edit's outcome wakes whoever waits for it; a session that moved while an edit of its
//! account is open has that account's edits picked again at once; and at its start and every [`SWEEP_MS`] the open
//! edits due a look are picked again ([`StaffEdits::sweep`]) and the staff channel is posted what it is owed. The
//! auction house's staff requests ring it too (V29__staff_auction.sql), and are looked at again with the edits
//! ([`StaffAuctions::sweep`]). A lost connection is listened on again; a waiter reads the row again when its wait
//! runs out, so a ring missed costs only time.

use crate::accounts::Error;
use crate::staff_actor::StaffActor;
use crate::staff_auctions::{self, StaffAuctions};
use crate::staff_edits::{self, Posted, StaffEdits};
use fastrsc_backbone::database::Database;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const CHANNEL: &str = "fastrsc_staff_edits";
pub const SWEEP_MS: i64 = 2_000;

/// The staff channel's post of an outcome it is owed.
pub type Post = Arc<dyn Fn(&Posted) -> Result<(), Error> + Send + Sync>;
/// A line to the log.
pub type Log = Arc<dyn Fn(&str) + Send + Sync>;

/// A waiter's `CompletableFuture<Void>`: completed once.
#[derive(Default)]
struct Rung {
    done: Mutex<bool>,
    rang: Condvar,
}

impl Rung {
    fn complete(&self) {
        *self.done.lock().unwrap_or_else(PoisonError::into_inner) = true;
        self.rang.notify_all();
    }

    /// `get(wait)`: whether it was completed within `wait`.
    fn get(&self, wait: Duration) -> bool {
        let done = self.done.lock().unwrap_or_else(PoisonError::into_inner);
        let (done, _) = self.rang.wait_timeout_while(done, wait, |d| !*d).unwrap_or_else(PoisonError::into_inner);
        *done
    }
}

struct Shared {
    edits: Arc<StaffEdits>,
    auctions: Arc<StaffAuctions>,
    db: Database,
    post: Post,
    log: Log,
    waiting: Mutex<HashMap<String, Vec<Arc<Rung>>>>,
    closed: AtomicBool,
    /// The thread's sleeps, cut short by [`StaffEditBell::close`] as an interrupt cuts them.
    woken: (Mutex<()>, Condvar),
}

pub struct StaffEditBell {
    shared: Arc<Shared>,
    thread: Mutex<Option<JoinHandle<()>>>,
}

impl StaffEditBell {
    pub fn new(edits: Arc<StaffEdits>, auctions: Arc<StaffAuctions>, post: Post, log: Log) -> StaffEditBell {
        let db = edits.database().clone();
        StaffEditBell {
            shared: Arc::new(Shared {
                edits,
                auctions,
                db,
                post,
                log,
                waiting: Mutex::new(HashMap::new()),
                closed: AtomicBool::new(false),
                woken: (Mutex::new(()), Condvar::new()),
            }),
            thread: Mutex::new(None),
        }
    }

    pub fn start(self) -> StaffEditBell {
        let shared = self.shared.clone();
        let handle = std::thread::Builder::new()
            .name("staff edits".to_string())
            .spawn(move || shared.run())
            .expect("a thread for the staff edits' bell");
        *self.thread.lock().unwrap_or_else(PoisonError::into_inner) = Some(handle);
        self
    }

    /// The edit `request_id` once it is made or refused, or as it stands after `max`.
    pub fn await_edit(
        &self,
        staff: &StaffActor,
        request_id: Option<&str>,
        max: Duration,
    ) -> Result<Option<staff_edits::Outcome>, Error> {
        self.shared.wait(request_id, max, |id| self.shared.edits.outcome(staff, Some(id)), staff_edits::Outcome::done)
    }

    /// The auction house request `request_id` once it is made or refused, or as it stands after `max`.
    pub fn await_auction(
        &self,
        staff: &StaffActor,
        request_id: Option<&str>,
        max: Duration,
    ) -> Result<Option<staff_auctions::Outcome>, Error> {
        self.shared.wait(
            request_id,
            max,
            |id| self.shared.auctions.outcome(staff, Some(id)),
            staff_auctions::Outcome::done,
        )
    }

    pub fn close(&self) {
        self.shared.closed.store(true, Ordering::SeqCst);
        let _guard = self.shared.woken.0.lock().unwrap_or_else(PoisonError::into_inner);
        self.shared.woken.1.notify_all();
    }
}

impl Drop for StaffEditBell {
    fn drop(&mut self) {
        self.close();
    }
}

fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

/// `Database.connectionLost`: the connection failing rather than the work, never a pool's timeout.
fn connection_lost(e: &Error) -> bool {
    match e {
        Error::Sql(s) => s.connection_lost(),
        Error::Store(s) => fastrsc_backbone::database::connection_lost(s),
        _ => false,
    }
}

impl Shared {
    /// The row `read` reads of `request_id` once it is `done`, or as it stands after `max`.
    fn wait<T>(
        &self,
        request_id: Option<&str>,
        max: Duration,
        read: impl Fn(&str) -> Result<Option<T>, Error>,
        done: impl Fn(&T) -> bool,
    ) -> Result<Option<T>, Error> {
        let id = staff_edits::uuid(request_id)?;
        let deadline = Instant::now() + max;
        loop {
            let rung = Arc::new(Rung::default());
            self.waiting
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .entry(id.clone())
                .or_default()
                .push(rung.clone());
            let result = (|| -> Result<Option<Option<T>>, Error> {
                let o = read(&id)?;
                let left = deadline.saturating_duration_since(Instant::now());
                if o.as_ref().is_none_or(&done) || left.is_zero() {
                    return Ok(Some(o));
                }
                // Read again on a timeout: a ring may have come while no connection listened.
                let _ = rung.get(left.min(Duration::from_millis(500)));
                Ok(None)
            })();
            {
                let mut waiting = self.waiting.lock().unwrap_or_else(PoisonError::into_inner);
                if let Some(l) = waiting.get_mut(&id) {
                    l.retain(|r| !Arc::ptr_eq(r, &rung));
                    if l.is_empty() {
                        waiting.remove(&id);
                    }
                }
            }
            if let Some(o) = result? {
                return Ok(o);
            }
        }
    }

    fn closed(&self) -> bool {
        self.closed.load(Ordering::SeqCst)
    }

    fn run(&self) {
        let mut backoff: u64 = 100;
        let mut next_sweep: i64 = 0;
        while !self.closed() {
            let listened = (|| -> Result<(), Error> {
                let mut c = self.db.dedicated("staff edits")?;
                c.update(&format!("LISTEN {CHANNEL}"), &[])?;
                backoff = 100;
                while !self.closed() {
                    let now = now_ms();
                    if now >= next_sweep {
                        self.sweep(None)?;
                        next_sweep = now + SWEEP_MS;
                    }
                    let wait = (next_sweep - now_ms()).max(1) as u64;
                    for n in c.notifications(Duration::from_millis(wait))? {
                        let p = n.payload;
                        if let Some(id) = p.strip_prefix("r:") {
                            if let Some(l) = self.waiting.lock().unwrap_or_else(PoisonError::into_inner).get(id) {
                                l.iter().for_each(|f| f.complete());
                            }
                        } else if let Some(account) = p.strip_prefix("s:") {
                            let account = fastrsc_java::number::parse_long(account, 10).map_err(|_| {
                                fastrsc_server::fault::Fault::new(
                                    fastrsc_server::fault::Kind::Runtime,
                                    "java.lang.NumberFormatException",
                                    Some(fastrsc_java::number::parse_message(account, 10)),
                                )
                            })?;
                            self.sweep(Some(account))?;
                        }
                    }
                }
                Ok(())
            })();
            match listened {
                Ok(()) => {}
                Err(e) if staff_edits::runtime(&e) => {
                    if self.closed() {
                        return;
                    }
                    (self.log)(&format!("staff edits: listening again after {}", staff_edits::java_string(&e)));
                    let guard = self.woken.0.lock().unwrap_or_else(PoisonError::into_inner);
                    let _ = self
                        .woken
                        .1
                        .wait_timeout_while(guard, Duration::from_millis(backoff), |_| !self.closed())
                        .unwrap_or_else(PoisonError::into_inner);
                    if self.closed() {
                        return;
                    }
                    backoff = (backoff * 2).min(5_000);
                }
                Err(e) => panic!("staff edits: {}", staff_edits::java_string(&e)),
            }
        }
    }

    /// The open edits due a look picked again, of `account` or all, each on its own ([`StaffEdits::sweep`]); then,
    /// whatever became of those, the staff channel's lines. A lost connection is thrown once both have been tried, to
    /// be listened on again.
    fn sweep(&self, account: Option<i64>) -> Result<(), Error> {
        let log = |line: &str| (self.log)(line);
        let mut lost: Option<Error> = None;
        let mut keep = |e: Error, what: &str| -> Result<(), Error> {
            if !staff_edits::runtime(&e) {
                return Err(e);
            }
            if connection_lost(&e) {
                lost.get_or_insert(e);
            } else {
                (self.log)(&format!("{what}{}", staff_edits::java_string(&e)));
            }
            Ok(())
        };
        if let Err(e) = self.edits.sweep(account, &log) {
            keep(e, "staff edits: a sweep failed: ")?;
        }
        if account.is_none()
            && let Err(e) = self.auctions.sweep(&log)
        {
            keep(e, "staff auction: a sweep failed: ")?;
        }
        match self.edits.owed() {
            Ok(owed) => {
                for p in &owed {
                    match (self.post)(p) {
                        Ok(()) => {}
                        Err(e) if staff_edits::runtime(&e) => (self.log)(&format!(
                            "staff edits: a line to the staff channel failed: {}",
                            staff_edits::java_string(&e)
                        )),
                        Err(e) => return Err(e),
                    }
                }
            }
            Err(e) => keep(e, "staff edits: the staff channel's lines failed: ")?,
        }
        match lost {
            Some(e) => Err(e),
            None => Ok(()),
        }
    }
}
