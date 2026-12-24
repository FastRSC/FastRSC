//! `fastrsc.server.ops.Histogram`: durations in fixed buckets, recorded in nanoseconds and exposed in seconds. Any
//! thread may record.

use super::exposition::Exposition;
use std::sync::atomic::{AtomicI64, Ordering};

pub struct Histogram {
    bounds: Vec<f64>,
    bound_nanos: Vec<i64>,
    counts: Vec<AtomicI64>,
    sum_nanos: AtomicI64,
}

impl Histogram {
    /// `bounds`: each bucket's upper bound in seconds, ascending.
    pub fn new(bounds: &[f64]) -> Histogram {
        Histogram {
            bounds: bounds.to_vec(),
            bound_nanos: bounds.iter().map(|b| fastrsc_java::number::round(b * 1e9)).collect(),
            counts: (0..=bounds.len()).map(|_| AtomicI64::new(0)).collect(),
            sum_nanos: AtomicI64::new(0),
        }
    }

    pub fn record(&self, nanos: i64) {
        let mut i = 0;
        while i < self.bound_nanos.len() && nanos > self.bound_nanos[i] {
            i += 1;
        }
        self.counts[i].fetch_add(1, Ordering::Relaxed);
        self.sum_nanos.fetch_add(nanos, Ordering::Relaxed);
    }

    pub fn count(&self) -> i64 {
        self.counts.iter().map(|c| c.load(Ordering::Relaxed)).sum()
    }

    pub fn write(&self, out: &mut Exposition, name: &str, help: &str, labels: &[&str]) {
        let c: Vec<i64> = self.counts.iter().map(|c| c.load(Ordering::Relaxed)).collect();
        out.histogram(name, help, labels, &self.bounds, &c, self.sum_nanos.load(Ordering::Relaxed) as f64 / 1e9);
    }
}
