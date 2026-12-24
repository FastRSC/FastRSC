//! `hashCode` as the JDK's classes define it.

use std::cmp::Ordering;

/// A key of a Java hash collection: its `hashCode`, and its order where its class is `Comparable`.
pub trait JavaHash: Eq {
    fn java_hash(&self) -> i32;

    /// `compareTo` for a class that `HashMap.comparableClassFor` accepts (`class C implements
    /// Comparable<C>`), which orders keys of one hash in a tree bin; `None` for any other class.
    ///
    /// The JDK orders the keys this leaves tied by `System.identityHashCode`, which nothing
    /// reproducible can depend on: here a new key tied with one in the tree goes to its left.
    fn java_compare(&self, _other: &Self) -> Option<Ordering> {
        None
    }
}

/// `String.hashCode`: `31 * h + unit` over the UTF-16 units.
pub fn utf16_hash(units: impl IntoIterator<Item = u16>) -> i32 {
    units.into_iter().fold(0i32, |h, u| h.wrapping_mul(31).wrapping_add(u as i32))
}

pub fn string_hash(s: &str) -> i32 {
    utf16_hash(s.encode_utf16())
}

pub fn long_hash(v: i64) -> i32 {
    (v ^ ((v as u64) >> 32) as i64) as i32
}

pub fn boolean_hash(v: bool) -> i32 {
    if v { 1231 } else { 1237 }
}

/// `Double.hashCode`: of `doubleToLongBits`, which gives every NaN one pattern.
pub fn double_hash(v: f64) -> i32 {
    long_hash(if v.is_nan() { 0x7ff8000000000000 } else { v.to_bits() as i64 })
}

/// `Float.hashCode`: `floatToIntBits`, which gives every NaN one pattern.
pub fn float_hash(v: f32) -> i32 {
    if v.is_nan() { 0x7fc00000 } else { v.to_bits() as i32 }
}

/// `AbstractMap.SimpleEntry.hashCode` and every `Map.Entry`'s.
pub fn entry_hash(key_hash: i32, value_hash: i32) -> i32 {
    key_hash ^ value_hash
}

/// `List.hashCode`, `Arrays.hashCode` and `Objects.hash` over the elements' hashes; a null element's is 0.
pub fn list_hash(hashes: impl IntoIterator<Item = i32>) -> i32 {
    hashes.into_iter().fold(1i32, |h, e| h.wrapping_mul(31).wrapping_add(e))
}

/// `Set.hashCode`: the sum of the elements' hashes.
pub fn set_hash(hashes: impl IntoIterator<Item = i32>) -> i32 {
    hashes.into_iter().fold(0i32, |h, e| h.wrapping_add(e))
}

/// A record's `hashCode` (`ObjectMethods`): `31 * h + component` from 0, each primitive component
/// hashed as its wrapper.
pub fn record_hash(hashes: impl IntoIterator<Item = i32>) -> i32 {
    hashes.into_iter().fold(0i32, |h, e| h.wrapping_mul(31).wrapping_add(e))
}

pub fn uuid_hash(most: i64, least: i64) -> i32 {
    long_hash(most ^ least)
}

macro_rules! integer_keys {
    ($($t:ty),*) => {$(
        impl JavaHash for $t {
            fn java_hash(&self) -> i32 {
                *self as i32
            }

            fn java_compare(&self, other: &Self) -> Option<Ordering> {
                Some(self.cmp(other))
            }
        }
    )*};
}

// Byte, Short, Integer, and Character as its UTF-16 unit.
integer_keys!(i8, i16, i32, u16);

impl JavaHash for i64 {
    fn java_hash(&self) -> i32 {
        long_hash(*self)
    }

    fn java_compare(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl JavaHash for bool {
    fn java_hash(&self) -> i32 {
        boolean_hash(*self)
    }

    fn java_compare(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl JavaHash for String {
    fn java_hash(&self) -> i32 {
        string_hash(self)
    }

    fn java_compare(&self, other: &Self) -> Option<Ordering> {
        Some(crate::string::compare_to(self, other).cmp(&0))
    }
}

impl JavaHash for &str {
    fn java_hash(&self) -> i32 {
        string_hash(self)
    }

    fn java_compare(&self, other: &Self) -> Option<Ordering> {
        Some(crate::string::compare_to(self, other).cmp(&0))
    }
}
