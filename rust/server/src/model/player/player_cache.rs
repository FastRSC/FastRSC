//! A player's cache.

use std::cmp::Ordering;
use std::collections::BTreeMap;

/// The key of the record a resumable crossing keeps while it runs (content-api's `ResumableCrossings`, the
/// register's D-resumable-crossings): fastrsc's alone, which upstream's cache never holds and no packet carries.
pub const RESUMABLE_CROSSING: &str = "resumable_crossing";

/// A cache value: an Integer, String, Boolean or Long; a null, which a `TreeMap` may hold; or another object, kept
/// as its `toString`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CacheValue {
    Int(i32),
    Str(String),
    Bool(bool),
    Long(i64),
    Null,
    Other(String),
}

/// A key in `String.compareTo`'s order, which a `TreeMap<String, _>` keeps: by UTF-16 unit, not by code point.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Key(String);

impl Ord for Key {
    fn cmp(&self, other: &Key) -> Ordering {
        fastrsc_java::string::compare_to(&self.0, &other.0).cmp(&0)
    }
}

impl PartialOrd for Key {
    fn partial_cmp(&self, other: &Key) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// A player's cache, its keys sorted, counting its writes: the world feed reads its flags again only when the count
/// has moved. Every mutator of the map counts, whether or not it changed anything; the reads hand out nothing that
/// writes.
#[derive(Clone, Debug, Default)]
pub struct PlayerCache {
    map: BTreeMap<Key, CacheValue>,
    writes: i64,
}

impl PlayerCache {
    pub fn new() -> PlayerCache {
        PlayerCache::default()
    }

    /// How many writes the map has taken; never negative.
    pub fn writes(&self) -> i64 {
        self.writes
    }

    pub fn get(&self, key: &str) -> Option<&CacheValue> {
        self.map.get(&Key(key.to_string()))
    }

    pub fn contains_key(&self, key: &str) -> bool {
        self.map.contains_key(&Key(key.to_string()))
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    pub fn put(&mut self, key: impl Into<String>, value: CacheValue) -> Option<CacheValue> {
        self.writes += 1;
        self.map.insert(Key(key.into()), value)
    }

    /// `putAll` of a map that is not sorted: one write, then each entry put, which counts its own.
    pub fn put_all(&mut self, entries: impl IntoIterator<Item = (String, CacheValue)>) {
        self.writes += 1;
        for (k, v) in entries {
            self.put(k, v);
        }
    }

    /// `putAll` of a `SortedMap` in the keys' natural order, `entries` in that order: `TreeMap.putAll` builds an
    /// empty map from it without a put, so that is one write; into a map that holds a key it is [`Self::put_all`].
    pub fn put_all_sorted(&mut self, entries: Vec<(String, CacheValue)>) {
        if self.map.is_empty() && !entries.is_empty() {
            self.writes += 1;
            for (k, v) in entries {
                self.map.insert(Key(k), v);
            }
        } else {
            self.put_all(entries);
        }
    }

    /// `putIfAbsent`: put where the key is absent or holds null; what it held before.
    pub fn put_if_absent(&mut self, key: impl Into<String>, value: CacheValue) -> Option<CacheValue> {
        self.writes += 1;
        let key = Key(key.into());
        match self.map.get(&key) {
            Some(v) if *v != CacheValue::Null => Some(v.clone()),
            _ => self.map.insert(key, value),
        }
    }

    pub fn remove(&mut self, key: &str) -> Option<CacheValue> {
        self.writes += 1;
        self.map.remove(&Key(key.to_string()))
    }

    /// `replace(key, value)`: only where the key is present.
    pub fn replace(&mut self, key: &str, value: CacheValue) -> Option<CacheValue> {
        self.writes += 1;
        self.map.get_mut(&Key(key.to_string())).map(|v| std::mem::replace(v, value))
    }

    pub fn clear(&mut self) {
        self.writes += 1;
        self.map.clear();
    }

    /// `keySet()`: the keys in `String.compareTo`'s order.
    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.map.keys().map(|k| k.0.as_str())
    }

    /// `entrySet()`, in key order.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &CacheValue)> {
        self.map.iter().map(|(k, v)| (k.0.as_str(), v))
    }

    /// `cache.get(key) instanceof Integer i ? i : otherwise`.
    pub fn int(&self, key: &str, otherwise: i32) -> i32 {
        match self.get(key) {
            Some(CacheValue::Int(i)) => *i,
            _ => otherwise,
        }
    }

    /// `cache.get(key) instanceof Boolean b ? b : otherwise`.
    pub fn bool(&self, key: &str, otherwise: bool) -> bool {
        match self.get(key) {
            Some(CacheValue::Bool(b)) => *b,
            _ => otherwise,
        }
    }
}
