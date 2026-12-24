//! `fastrsc.server.ops.Metrics`: what this process's metrics endpoint shows: every source registered (each world
//! booted here, and what its host adds), then the realms' totals; the host adds the process's own figures after them
//! (`host::metrics_endpoint`), where Java's adds the JVM's. A scrape reads what the sources keep; it never reaches a
//! game thread or the database.

use super::exposition::Exposition;
use std::sync::{Arc, Mutex, PoisonError};

/// Something that writes samples at each scrape.
pub trait Source: Send + Sync {
    fn write(&self, out: &mut Exposition);
}

static SOURCES: Mutex<Vec<Arc<dyn Source>>> = Mutex::new(Vec::new());

pub fn add(s: Arc<dyn Source>) {
    let mut all = SOURCES.lock().unwrap_or_else(PoisonError::into_inner);
    if !all.iter().any(|x| same(x, &s)) {
        all.push(s);
    }
}

pub fn remove(s: &Arc<dyn Source>) {
    SOURCES.lock().unwrap_or_else(PoisonError::into_inner).retain(|x| !same(x, s));
}

fn same(a: &Arc<dyn Source>, b: &Arc<dyn Source>) -> bool {
    std::ptr::addr_eq(Arc::as_ptr(a), Arc::as_ptr(b))
}

/// Every source's samples, then each realm's players (Metrics.java:37-46, before the JVM's).
pub fn scrape_into(out: &mut Exposition) {
    let sources: Vec<Arc<dyn Source>> = SOURCES.lock().unwrap_or_else(PoisonError::into_inner).clone();
    for s in sources {
        s.write(out);
    }
    super::world_metrics::write_realms(out);
}
