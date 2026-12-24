//! `LongLongMap.java`: a map from `i64` keys, all but `i64::MIN`, to `i64` values: open addressing with linear
//! probing, iterated by slot in an order its insertions decide (which reaches the frames: [`crate::scoped_pool`]).

const EMPTY: i64 = i64::MIN;

#[derive(Clone, Debug)]
pub struct LongLongMap {
    /// Each slot's key, then its value; [`EMPTY`] keys a free slot.
    table: Vec<i64>,
    size: usize,
    mask: usize,
}

impl Default for LongLongMap {
    fn default() -> Self {
        LongLongMap::new()
    }
}

fn empty(slots: usize) -> Vec<i64> {
    let mut t = vec![0; slots * 2];
    for i in (0..t.len()).step_by(2) {
        t[i] = EMPTY;
    }
    t
}

impl LongLongMap {
    pub fn new() -> LongLongMap {
        LongLongMap { table: empty(8), size: 0, mask: 7 }
    }

    pub fn size(&self) -> usize {
        self.size
    }

    pub fn is_empty(&self) -> bool {
        self.size == 0
    }

    fn slot(&self, key: i64) -> usize {
        let h = key.wrapping_mul(0x9E3779B97F4A7C15u64 as i64);
        ((h ^ ((h as u64) >> 32) as i64) as i32 as usize) & self.mask
    }

    fn find(&self, key: i64) -> Option<usize> {
        let mut i = self.slot(key);
        loop {
            let k = self.table[i * 2];
            if k == key {
                return Some(i);
            }
            if k == EMPTY {
                return None;
            }
            i = (i + 1) & self.mask;
        }
    }

    pub fn contains_key(&self, key: i64) -> bool {
        self.size > 0 && self.find(key).is_some()
    }

    /// The value at `key`, or `absent` for none.
    pub fn get(&self, key: i64, absent: i64) -> i64 {
        if self.size == 0 {
            return absent;
        }
        self.find(key).map_or(absent, |i| self.table[i * 2 + 1])
    }

    /// Adds `by` to the value at `key`, 0 for none, and returns the sum; a sum of 0 removes the key.
    pub fn add(&mut self, key: i64, by: i64) -> i64 {
        assert!(key != EMPTY, "the key {key}");
        let mut i = self.slot(key);
        loop {
            let k = self.table[i * 2];
            if k == key {
                let now = self.table[i * 2 + 1].wrapping_add(by);
                if now == 0 {
                    self.remove_at(i);
                } else {
                    self.table[i * 2 + 1] = now;
                }
                return now;
            }
            if k == EMPTY {
                if by != 0 {
                    self.put_at(i, key, by);
                }
                return by;
            }
            i = (i + 1) & self.mask;
        }
    }

    /// Maps `key` to `value`.
    pub fn put(&mut self, key: i64, value: i64) {
        assert!(key != EMPTY, "the key {key}");
        let mut i = self.slot(key);
        loop {
            let k = self.table[i * 2];
            if k == key {
                self.table[i * 2 + 1] = value;
                return;
            }
            if k == EMPTY {
                self.put_at(i, key, value);
                return;
            }
            i = (i + 1) & self.mask;
        }
    }

    /// Removes `key` when it is here, returning true; else puts it with `value`, returning false.
    pub fn toggle(&mut self, key: i64, value: i64) -> bool {
        assert!(key != EMPTY, "the key {key}");
        let mut i = self.slot(key);
        loop {
            let k = self.table[i * 2];
            if k == key {
                self.remove_at(i);
                return true;
            }
            if k == EMPTY {
                self.put_at(i, key, value);
                return false;
            }
            i = (i + 1) & self.mask;
        }
    }

    /// Removes `key`; the value it had, or `absent` for none.
    pub fn remove(&mut self, key: i64, absent: i64) -> i64 {
        let found = if self.size == 0 { None } else { self.find(key) };
        match found {
            None => absent,
            Some(i) => {
                let was = self.table[i * 2 + 1];
                self.remove_at(i);
                was
            }
        }
    }

    fn put_at(&mut self, i: usize, key: i64, value: i64) {
        self.table[i * 2] = key;
        self.table[i * 2 + 1] = value;
        self.size += 1;
        if self.size * 2 > self.mask + 1 {
            self.grow();
        }
    }

    fn remove_at(&mut self, mut i: usize) {
        // Backward-shift deletion: every entry after the hole that probed past it moves into it.
        let mut j = (i + 1) & self.mask;
        while self.table[j * 2] != EMPTY {
            let home = self.slot(self.table[j * 2]);
            if (j.wrapping_sub(home) & self.mask) >= (j.wrapping_sub(i) & self.mask) {
                self.table[i * 2] = self.table[j * 2];
                self.table[i * 2 + 1] = self.table[j * 2 + 1];
                i = j;
            }
            j = (j + 1) & self.mask;
        }
        self.table[i * 2] = EMPTY;
        self.size -= 1;
    }

    pub fn clear(&mut self) {
        if self.size > 0 {
            for i in (0..self.table.len()).step_by(2) {
                self.table[i] = EMPTY;
            }
            self.size = 0;
        }
    }

    /// The slots to iterate, each [`used`](Self::used) or not.
    pub fn slots(&self) -> usize {
        self.mask + 1
    }

    pub fn used(&self, slot: usize) -> bool {
        self.table[slot * 2] != EMPTY
    }

    pub fn key_at(&self, slot: usize) -> i64 {
        self.table[slot * 2]
    }

    pub fn value_at(&self, slot: usize) -> i64 {
        self.table[slot * 2 + 1]
    }

    fn grow(&mut self) {
        let was = std::mem::replace(&mut self.table, empty((self.mask + 1) * 2));
        self.mask = self.mask * 2 + 1;
        for i in (0..was.len()).step_by(2) {
            if was[i] != EMPTY {
                let mut j = self.slot(was[i]);
                loop {
                    if self.table[j * 2] == EMPTY {
                        self.table[j * 2] = was[i];
                        self.table[j * 2 + 1] = was[i + 1];
                        break;
                    }
                    j = (j + 1) & self.mask;
                }
            }
        }
    }
}
