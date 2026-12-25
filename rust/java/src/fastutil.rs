//! fastutil 8.5.15's `IntOpenHashSet`, with its iteration order: `0` first where held, then the table from its last
//! index down, as linear probing and each rehash leave it. Removal is not ported.

use crate::hash::JavaHash;

/// `HashCommon.INT_PHI`.
const INT_PHI: i32 = 0x9E37_79B9_u32 as i32;

/// `Hash.DEFAULT_INITIAL_SIZE`.
const DEFAULT_INITIAL_SIZE: i32 = 16;

/// `Hash.DEFAULT_LOAD_FACTOR`.
const DEFAULT_LOAD_FACTOR: f32 = 0.75;

/// `HashCommon.mix(int)`.
pub fn mix(x: i32) -> i32 {
    let h = x.wrapping_mul(INT_PHI);
    h ^ ((h as u32) >> 16) as i32
}

/// `HashCommon.nextPowerOfTwo(long)`: `1L << (64 - numberOfLeadingZeros(x - 1))`, Java's shift taken mod 64.
fn next_power_of_two(x: i64) -> i64 {
    1i64.wrapping_shl(64 - (x.wrapping_sub(1)).leading_zeros())
}

/// `HashCommon.arraySize(int, float)`.
fn array_size(expected: i32, f: f32) -> usize {
    let s = 2.max(next_power_of_two((expected as f32 / f).ceil() as i64));
    assert!(s <= 1 << 30, "too large ({expected} expected elements with load factor {f})");
    s as usize
}

/// `HashCommon.maxFill(int, float)`.
fn max_fill(n: usize, f: f32) -> usize {
    ((n as f32 * f).ceil() as usize).min(n - 1)
}

/// `it.unimi.dsi.fastutil.ints.IntOpenHashSet`.
#[derive(Clone, Debug)]
pub struct IntOpenHashSet {
    /// `n + 1` slots; `0` marks a free one, and the last holds the null key.
    key: Vec<i32>,
    contains_null: bool,
    n: usize,
    mask: usize,
    max_fill: usize,
    size: usize,
    f: f32,
}

impl Default for IntOpenHashSet {
    fn default() -> Self {
        IntOpenHashSet::new()
    }
}

impl IntOpenHashSet {
    /// `new IntOpenHashSet()`.
    pub fn new() -> IntOpenHashSet {
        IntOpenHashSet::with_expected(DEFAULT_INITIAL_SIZE)
    }

    /// `new IntOpenHashSet(expected)`.
    pub fn with_expected(expected: i32) -> IntOpenHashSet {
        IntOpenHashSet::with_expected_and_load_factor(expected, DEFAULT_LOAD_FACTOR)
    }

    /// `new IntOpenHashSet(expected, f)`.
    pub fn with_expected_and_load_factor(expected: i32, f: f32) -> IntOpenHashSet {
        assert!(f > 0.0 && f < 1.0, "load factor must be greater than 0 and smaller than 1");
        assert!(expected >= 0, "the expected number of elements must be nonnegative");
        let n = array_size(expected, f);
        IntOpenHashSet {
            key: vec![0; n + 1],
            contains_null: false,
            n,
            mask: n - 1,
            max_fill: max_fill(n, f),
            size: 0,
            f,
        }
    }

    /// `new IntOpenHashSet(c)` over a collection of `size` elements, iterated in its order.
    pub fn of_collection(size: usize, elements: impl IntoIterator<Item = i32>) -> IntOpenHashSet {
        let mut s = IntOpenHashSet::with_expected(size as i32);
        s.add_all(size, elements);
        s
    }

    /// `addAll(c)` over a collection of `size` elements, iterated in its order: sized for both first.
    pub fn add_all(&mut self, size: usize, elements: impl IntoIterator<Item = i32>) -> bool {
        if self.f <= 0.5 {
            self.ensure_capacity(size as i32);
        } else {
            self.try_capacity(self.size as i64 + size as i64);
        }
        let mut changed = false;
        for k in elements {
            changed |= self.add(k);
        }
        changed
    }

    fn ensure_capacity(&mut self, capacity: i32) {
        let needed = array_size(capacity, self.f);
        if needed > self.n {
            self.rehash(needed);
        }
    }

    fn try_capacity(&mut self, capacity: i64) {
        let needed = (1i64 << 30).min(2.max(next_power_of_two((capacity as f32 / self.f).ceil() as i64))) as usize;
        if needed > self.n {
            self.rehash(needed);
        }
    }

    pub fn len(&self) -> usize {
        self.size
    }

    pub fn is_empty(&self) -> bool {
        self.size == 0
    }

    pub fn add(&mut self, k: i32) -> bool {
        if k == 0 {
            if self.contains_null {
                return false;
            }
            self.contains_null = true;
        } else {
            let mut pos = mix(k) as usize & self.mask;
            let mut curr = self.key[pos];
            if curr != 0 {
                if curr == k {
                    return false;
                }
                loop {
                    pos = (pos + 1) & self.mask;
                    curr = self.key[pos];
                    if curr == 0 {
                        break;
                    }
                    if curr == k {
                        return false;
                    }
                }
            }
            self.key[pos] = k;
        }
        let was = self.size;
        self.size += 1;
        if was >= self.max_fill {
            self.rehash(array_size(self.size as i32 + 1, self.f));
        }
        true
    }

    pub fn contains(&self, k: i32) -> bool {
        if k == 0 {
            return self.contains_null;
        }
        let mut pos = mix(k) as usize & self.mask;
        loop {
            let curr = self.key[pos];
            if curr == 0 {
                return false;
            }
            if curr == k {
                return true;
            }
            pos = (pos + 1) & self.mask;
        }
    }

    fn real_size(&self) -> usize {
        if self.contains_null { self.size - 1 } else { self.size }
    }

    fn rehash(&mut self, new_n: usize) {
        let mask = new_n - 1;
        let mut new_key = vec![0; new_n + 1];
        let mut i = self.n;
        for _ in 0..self.real_size() {
            loop {
                i -= 1;
                if self.key[i] != 0 {
                    break;
                }
            }
            let mut pos = mix(self.key[i]) as usize & mask;
            while new_key[pos] != 0 {
                pos = (pos + 1) & mask;
            }
            new_key[pos] = self.key[i];
        }
        new_key[new_n] = self.key[self.n];
        self.n = new_n;
        self.mask = mask;
        self.max_fill = max_fill(new_n, self.f);
        self.key = new_key;
    }

    /// The elements in the set's iteration order.
    pub fn iter(&self) -> impl Iterator<Item = i32> + '_ {
        let null = self.contains_null.then_some(0);
        null.into_iter().chain((0..self.n).rev().map(|i| self.key[i]).filter(|&k| k != 0))
    }
}

/// `AbstractIntSet.equals`: the same elements.
impl PartialEq for IntOpenHashSet {
    fn eq(&self, other: &Self) -> bool {
        self.size == other.size && self.iter().all(|k| other.contains(k))
    }
}

impl Eq for IntOpenHashSet {}

/// `AbstractIntSet.hashCode`: the sum of the elements.
impl std::hash::Hash for IntOpenHashSet {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        state.write_i32(self.java_hash());
    }
}

impl JavaHash for IntOpenHashSet {
    fn java_hash(&self) -> i32 {
        self.iter().fold(0i32, |h, k| h.wrapping_add(k))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn order(s: &IntOpenHashSet) -> Vec<i32> {
        s.iter().collect()
    }

    /// Iteration orders printed by fastutil-core 8.5.15 on JDK 27.
    #[test]
    fn orders_match_fastutil() {
        let mut a = IntOpenHashSet::new();
        for k in [5, 3, 9, 1, 0, 200, 1043] {
            a.add(k);
        }
        assert_eq!(order(&a), [0, 200, 9, 1, 3, 5, 1043]);
        let mut b = IntOpenHashSet::new();
        for k in 812..=821 {
            b.add(k);
        }
        assert_eq!(order(&b), [814, 812, 815, 813, 820, 821, 816, 817, 819, 818]);
        let mut big = IntOpenHashSet::new();
        for k in 0..60 {
            big.add(k * 37 + 11);
        }
        let big_order = [
            1047, 973, 899, 825, 1121, 2194, 1269, 529, 603, 1195, 1824, 1491, 2120, 307, 196, 1787, 1713, 122, 1898,
            455, 48, 1565, 2046, 1306, 1380, 381, 714, 1639, 1972, 936, 1010, 1084, 788, 640, 1454, 2157, 1232, 2083,
            1158, 1528, 862, 566, 270, 233, 1676, 1750, 1861, 492, 1602, 344, 159, 11, 1417, 2009, 751, 677, 1935, 418,
            85, 1343,
        ];
        assert_eq!(order(&big), big_order);
        let copy = IntOpenHashSet::of_collection(big.len(), big.iter());
        let copy_order = [
            1047, 973, 899, 825, 1121, 1269, 2194, 529, 603, 1195, 1824, 1491, 2120, 1787, 196, 307, 1713, 122, 1565,
            48, 455, 1898, 2046, 1380, 1306, 381, 1639, 714, 1972, 936, 1010, 1084, 788, 640, 1454, 1232, 2157, 2083,
            1528, 1158, 862, 566, 1750, 1676, 233, 270, 1861, 1417, 1602, 159, 344, 11, 492, 2009, 677, 751, 85, 418,
            1935, 1343,
        ];
        assert_eq!(order(&copy), copy_order);
        let mut small = IntOpenHashSet::new();
        small.add(7);
        small.add(1100);
        let mut grown = IntOpenHashSet::of_collection(small.len(), small.iter());
        grown.add(42);
        grown.add(3);
        assert_eq!(order(&grown), [7, 3, 42, 1100]);
        let linked = IntOpenHashSet::of_collection(4, [546, 10, 999, 33]);
        assert_eq!(order(&linked), [33, 999, 546, 10]);
        assert_eq!(copy, big);
    }
}
