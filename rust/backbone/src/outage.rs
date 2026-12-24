//! `fastrsc.backbone.Outage`: how work of the deployment's that runs off the game thread (the bus's writer and reader,
//! the clan writer, the heartbeat) meets a failure. The database out of reach is an outage, waited out: logged as it
//! starts, once a minute while it lasts and as it ends. Any other failure is the work's own, which trying again would
//! only repeat: it is never retried, but settled by the caller and logged once. Nothing fails silently.

use crate::bus::endpoint::Log;
use fastrsc_server::persist::StoreError;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const REMIND: Duration = Duration::from_secs(60);

struct Count {
    failures: i32,
    remind_at: Instant,
}

pub struct Outage {
    what: String,
    log: Mutex<Log>,
    count: Mutex<Count>,
}

impl Outage {
    /// `what`: the work, as its log lines name it.
    pub fn new(what: &str, log: Log) -> Outage {
        Outage {
            what: what.to_string(),
            log: Mutex::new(log),
            count: Mutex::new(Count { failures: 0, remind_at: Instant::now() }),
        }
    }

    /// Standard error, until the world has a log.
    pub fn stderr(what: &str) -> Outage {
        Outage::new(what, Arc::new(|line| eprintln!("{line}")))
    }

    /// Where the lines go: the world's log once it has one.
    pub fn log(&self, log: Log) {
        *self.log.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = log;
    }

    pub fn line(&self, text: &str) {
        let log = self.log.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
        log(&format!("{}: {text}", self.what));
    }

    /// Whether `e` is the database out of reach (`Unreachable.is`): the connection failing (SQL state class 08, or
    /// none), the server shutting down or not yet taking connections (57P01 to 57P03), an idle session timed out
    /// (57P05), or out of resources (class 53); not a dropped database (57P04).
    pub fn out_of_reach(e: &StoreError) -> bool {
        e.out_of_reach()
    }

    /// `e` met: true when it is an outage to wait out, logged as it starts and once a minute after; false for any
    /// other failure, which is the caller's to settle.
    #[must_use = "a failure that is no outage is the caller's to settle"]
    pub fn wait_out(&self, e: &StoreError) -> bool {
        if !Outage::out_of_reach(e) {
            return false;
        }
        let now = Instant::now();
        let mut c = self.count.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        c.failures += 1;
        if c.failures == 1 {
            drop(c);
            self.line(&format!("the database is out of reach, waiting: {e}"));
            self.count.lock().unwrap_or_else(std::sync::PoisonError::into_inner).remind_at = now + REMIND;
        } else if now >= c.remind_at {
            let failures = c.failures;
            c.remind_at = now + REMIND;
            drop(c);
            self.line(&format!("the database is still out of reach after {failures} tries: {e}"));
        }
        true
    }

    /// The work went through: an outage it waited out is logged as over.
    pub fn reached(&self) {
        let mut c = self.count.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if c.failures > 0 {
            let failures = c.failures;
            c.failures = 0;
            drop(c);
            self.line(&format!("the database is reached again, after {failures} failed tries"));
        }
    }
}
