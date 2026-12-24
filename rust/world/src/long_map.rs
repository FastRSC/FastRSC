/// A map from `i64` keys to values, open addressing with linear probing, no boxing. Iterated only by slot
/// ([`LongMap::slots`], [`LongMap::at`]), in an order its insertions decide, which the game's code never does, so
/// there its layout decides nothing. One thread.
#[derive(Clone, Debug)]
pub struct LongMap<V> {
    keys: Vec<i64>,
    values: Vec<Option<V>>,
    size: usize,
    mask: usize,
}

impl<V> Default for LongMap<V> {
    fn default() -> Self {
        LongMap::new()
    }
}

impl<V> LongMap<V> {
    pub fn new() -> LongMap<V> {
        LongMap::with_expected(16)
    }

    pub fn with_expected(expected: i32) -> LongMap<V> {
        let capacity = (highest_one_bit(4.max(expected.wrapping_mul(2).wrapping_sub(1))) << 1) as usize;
        LongMap { keys: vec![0; capacity], values: empty(capacity), size: 0, mask: capacity - 1 }
    }

    pub fn size(&self) -> usize {
        self.size
    }

    fn slot(&self, key: i64) -> usize {
        let h = key.wrapping_mul(0x9E37_79B9_7F4A_7C15_u64 as i64);
        ((h ^ ((h as u64) >> 32) as i64) as i32) as usize & self.mask
    }

    pub fn get(&self, key: i64) -> Option<&V> {
        let mut i = self.slot(key);
        loop {
            let v = self.values[i].as_ref()?;
            if self.keys[i] == key {
                return Some(v);
            }
            i = (i + 1) & self.mask;
        }
    }

    /// Maps `key` to `value`; the value it replaced, or `None`.
    pub fn put(&mut self, key: i64, value: V) -> Option<V> {
        let mut i = self.slot(key);
        loop {
            if self.values[i].is_none() {
                self.keys[i] = key;
                self.values[i] = Some(value);
                self.size += 1;
                if self.size * 2 > self.keys.len() {
                    self.grow();
                }
                return None;
            }
            if self.keys[i] == key {
                return self.values[i].replace(value);
            }
            i = (i + 1) & self.mask;
        }
    }

    /// Removes `key`; the value it had, or `None`.
    pub fn remove(&mut self, key: i64) -> Option<V> {
        let mut i = self.slot(key);
        loop {
            self.values[i].as_ref()?;
            if self.keys[i] == key {
                break;
            }
            i = (i + 1) & self.mask;
        }
        let was = self.values[i].take();
        // Backward-shift deletion: every entry after the hole that probed past it moves into it.
        let mut j = (i + 1) & self.mask;
        while self.values[j].is_some() {
            let home = self.slot(self.keys[j]);
            if (j.wrapping_sub(home) & self.mask) >= (j.wrapping_sub(i) & self.mask) {
                self.keys[i] = self.keys[j];
                self.values[i] = self.values[j].take();
                i = j;
            }
            j = (j + 1) & self.mask;
        }
        self.size -= 1;
        was
    }

    /// The slots to iterate.
    pub fn slots(&self) -> usize {
        self.values.len()
    }

    /// The value in `slot`; `None` for an empty one.
    pub fn at(&self, slot: usize) -> Option<&V> {
        self.values[slot].as_ref()
    }

    /// The key in `slot`, of a slot that holds a value.
    pub fn key_at(&self, slot: usize) -> i64 {
        self.keys[slot]
    }

    pub fn clear(&mut self) {
        self.values.iter_mut().for_each(|v| *v = None);
        self.size = 0;
    }

    fn grow(&mut self) {
        let k = std::mem::replace(&mut self.keys, vec![0; (self.mask + 1) << 1]);
        let v = std::mem::replace(&mut self.values, empty(k.len() * 2));
        self.mask = self.keys.len() - 1;
        for (key, value) in k.into_iter().zip(v) {
            if value.is_some() {
                let mut j = self.slot(key);
                while self.values[j].is_some() {
                    j = (j + 1) & self.mask;
                }
                self.keys[j] = key;
                self.values[j] = value;
            }
        }
    }
}

fn empty<V>(capacity: usize) -> Vec<Option<V>> {
    std::iter::repeat_with(|| None).take(capacity).collect()
}

/// `Integer.highestOneBit`.
fn highest_one_bit(i: i32) -> i32 {
    if i == 0 { 0 } else { ((1u32 << 31) >> (i as u32).leading_zeros()) as i32 }
}

#[cfg(test)]
mod tests {
    use super::LongMap;

    #[test]
    fn puts_gets_removes_and_grows() {
        let mut m: LongMap<i32> = LongMap::with_expected(2);
        assert_eq!(8, m.slots());
        for k in 0..100i64 {
            assert_eq!(None, m.put(k * 0x1_0000_0001, k as i32));
        }
        assert_eq!(100, m.size());
        assert_eq!(256, m.slots());
        assert_eq!(Some(7), m.put(7 * 0x1_0000_0001, 70));
        assert_eq!(Some(&70), m.get(7 * 0x1_0000_0001));
        for k in (0..100i64).step_by(2) {
            assert!(m.remove(k * 0x1_0000_0001).is_some());
        }
        assert_eq!(50, m.size());
        for k in 0..100i64 {
            assert_eq!(k % 2 == 1, m.get(k * 0x1_0000_0001).is_some());
        }
        let held = (0..m.slots()).filter(|&s| m.at(s).is_some()).count();
        assert_eq!(50, held);
        m.clear();
        assert_eq!(0, m.size());
        assert_eq!(None, m.get(1));
    }
}
