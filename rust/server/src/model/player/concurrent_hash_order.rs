//! A `ConcurrentHashMap`'s key order.

use crate::fault::Fault;
use crate::not_built;

/// `TREEIFY_THRESHOLD`: a bin this long would become a tree, or presize the table.
const TREEIFY_THRESHOLD: usize = 8;

/// The iteration order of a `new ConcurrentHashMap<Integer, V>()` that is only ever put into, as JDK 8's
/// (java/util/concurrent/ConcurrentHashMap.java): 16 bins to start, a new key appended to its bin, the table doubled
/// once the count reaches three quarters of it, each bin split by `transfer`, whose nodes before the last run of one
/// side are taken in reverse. Iteration runs the bins in index order.
#[derive(Clone, Debug)]
pub struct ConcurrentHashOrder {
    bins: Vec<Vec<i32>>,
    /// `sizeCtl` after `initTable`: `n - (n >>> 2)`.
    size_ctl: usize,
    count: usize,
}

impl Default for ConcurrentHashOrder {
    fn default() -> ConcurrentHashOrder {
        ConcurrentHashOrder { bins: new_table(16), size_ctl: 12, count: 0 }
    }
}

fn new_table(n: usize) -> Vec<Vec<i32>> {
    (0..n).map(|_| Vec::with_capacity(2)).collect()
}

/// `ConcurrentHashMap.spread` of `Integer.hashCode`.
fn spread(h: i32) -> usize {
    let h = h as u32;
    ((h ^ (h >> 16)) & 0x7fff_ffff) as usize
}

impl ConcurrentHashOrder {
    pub fn new() -> ConcurrentHashOrder {
        ConcurrentHashOrder::default()
    }

    /// `putVal` of a key not yet in the map, then `addCount`'s resize.
    pub fn put_new(&mut self, key: i32) -> Result<(), Fault> {
        let at = spread(key) & (self.bins.len() - 1);
        self.bins[at].push(key);
        if self.bins[at].len() >= TREEIFY_THRESHOLD {
            return Err(not_built::unreachable(
                "quest ids are small distinct ints and the table doubles at three quarters full, so no bin holds eight (treeifyBin)",
            ));
        }
        self.count += 1;
        while self.count >= self.size_ctl {
            self.transfer();
        }
        Ok(())
    }

    /// `transfer` into a table twice the size; `sizeCtl` becomes `(n << 1) - (n >>> 1)`.
    fn transfer(&mut self) {
        let n = self.bins.len();
        let mut next = new_table(n << 1);
        for i in 0..n {
            let f = &self.bins[i];
            if f.is_empty() {
                continue;
            }
            let mut run_bit = spread(f[0]) & n;
            let mut last_run = 0;
            for (p, key) in f.iter().enumerate().skip(1) {
                let b = spread(*key) & n;
                if b != run_bit {
                    run_bit = b;
                    last_run = p;
                }
            }
            let mut ln: Vec<i32> = Vec::new();
            let mut hn: Vec<i32> = Vec::new();
            let run = &f[last_run..];
            if run_bit == 0 {
                ln.extend_from_slice(run);
            } else {
                hn.extend_from_slice(run);
            }
            for key in &f[..last_run] {
                if spread(*key) & n == 0 {
                    ln.insert(0, *key);
                } else {
                    hn.insert(0, *key);
                }
            }
            next[i] = ln;
            next[i + n] = hn;
        }
        self.bins = next;
        self.size_ctl = (n << 1) - (n >> 1);
    }

    /// The keys as the map's iterators give them.
    pub fn order(&self) -> Vec<i32> {
        let mut out = Vec::with_capacity(self.count);
        for bin in &self.bins {
            out.extend_from_slice(bin);
        }
        out
    }

    pub fn size(&self) -> usize {
        self.count
    }
}
