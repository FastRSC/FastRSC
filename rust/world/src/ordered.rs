//! A Java collection once it is frozen: what a `HashMap`, `HashSet` or `LinkedHashMap` holds, in the order Java
//! iterates it, which is the order the loaders hand to callers that walk it.

use std::collections::BTreeMap;

use fastrsc_java::JavaHash;

use crate::shape::Dump;

/// An unmodifiable map, iterated in the order of the Java map it was made from.
#[derive(Clone, Debug, PartialEq)]
pub struct OrderedMap<K, V> {
    entries: Vec<(K, V)>,
    index: BTreeMap<K, usize>,
}

impl<K, V> Default for OrderedMap<K, V> {
    fn default() -> Self {
        OrderedMap { entries: Vec::new(), index: BTreeMap::new() }
    }
}

impl<K: Ord + Clone, V> OrderedMap<K, V> {
    /// Entries of distinct keys, in iteration order.
    pub fn from_entries(entries: Vec<(K, V)>) -> OrderedMap<K, V> {
        let index: BTreeMap<K, usize> = entries.iter().enumerate().map(|(i, (k, _))| (k.clone(), i)).collect();
        assert_eq!(index.len(), entries.len(), "a key twice");
        OrderedMap { entries, index }
    }

    pub fn get(&self, key: &K) -> Option<&V> {
        self.index.get(key).map(|&i| &self.entries[i].1)
    }

    pub fn contains_key(&self, key: &K) -> bool {
        self.index.contains_key(key)
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = (&K, &V)> {
        self.entries.iter().map(|(k, v)| (k, v))
    }

    pub fn keys(&self) -> impl Iterator<Item = &K> {
        self.entries.iter().map(|(k, _)| k)
    }

    pub fn values(&self) -> impl Iterator<Item = &V> {
        self.entries.iter().map(|(_, v)| v)
    }
}

impl<K: Ord + Clone + JavaHash, V> OrderedMap<K, V> {
    /// `new LinkedHashMap<>(hashed)`: the map's entries in its iteration order.
    pub fn from_hash_map(hashed: fastrsc_java::HashMap<K, V>) -> OrderedMap<K, V>
    where
        V: Clone,
    {
        OrderedMap::from_entries(hashed.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
    }
}

/// An unmodifiable set, iterated in the order of the Java set it was made from.
#[derive(Clone, Debug, PartialEq)]
pub struct OrderedSet<K> {
    map: OrderedMap<K, ()>,
}

impl<K> Default for OrderedSet<K> {
    fn default() -> Self {
        OrderedSet { map: OrderedMap::default() }
    }
}

impl<K: Ord + Clone> OrderedSet<K> {
    /// Distinct elements, in iteration order.
    pub fn from_elements(elements: impl IntoIterator<Item = K>) -> OrderedSet<K> {
        OrderedSet { map: OrderedMap::from_entries(elements.into_iter().map(|k| (k, ())).collect()) }
    }

    pub fn contains(&self, key: &K) -> bool {
        self.map.contains_key(key)
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = &K> {
        self.map.keys()
    }
}

impl<K: Ord + Clone + JavaHash> OrderedSet<K> {
    pub fn from_hash_set(hashed: &fastrsc_java::HashSet<K>) -> OrderedSet<K> {
        OrderedSet::from_elements(hashed.iter().cloned())
    }
}

impl<K: Dump + Ord + Clone, V: Dump> Dump for OrderedMap<K, V> {
    fn dump(&self, out: &mut String) {
        out.push('{');
        for (i, (k, v)) in self.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            k.dump(out);
            out.push(':');
            v.dump(out);
        }
        out.push('}');
    }

    fn dump_lines(&self, path: &str, out: &mut String) {
        out.push_str(&format!("{path}.size={}\n", self.len()));
        for (k, v) in self.iter() {
            out.push_str(path);
            out.push('{');
            k.dump(out);
            out.push_str("}=");
            v.dump(out);
            out.push('\n');
        }
    }
}

impl<K: Dump + Ord + Clone> Dump for OrderedSet<K> {
    fn dump(&self, out: &mut String) {
        crate::shape::dump_sequence(self.iter(), out);
    }

    fn dump_lines(&self, path: &str, out: &mut String) {
        crate::shape::dump_sequence_lines(self.len(), self.iter(), path, out);
    }
}
