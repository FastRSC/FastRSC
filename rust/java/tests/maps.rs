//! The hash collections' iteration order against scripts run on the JDK's own classes.

mod common;
use std::cmp::Ordering;

use common::*;
use fastrsc_java::{ConcurrentHashMap, ConcurrentHashSet, HashMap, HashSet, JavaHash, LinkedHashMap, LinkedHashSet};

/// `Vectors.K` and `Vectors.CK`: equal by id, hashed as told, ordered by id when Comparable.
#[derive(Clone, Debug)]
struct Key {
    id: i32,
    hash: i32,
    comparable: bool,
}

impl PartialEq for Key {
    fn eq(&self, other: &Key) -> bool {
        self.id == other.id
    }
}

impl Eq for Key {}

impl JavaHash for Key {
    fn java_hash(&self) -> i32 {
        self.hash
    }

    fn java_compare(&self, other: &Key) -> Option<Ordering> {
        self.comparable.then(|| self.id.cmp(&other.id))
    }
}

enum Subject {
    Map(HashMap<Key, i32>),
    Linked(LinkedHashMap<Key, i32>),
    Set(HashSet<Key>),
    LinkedSet(LinkedHashSet<Key>),
    Concurrent(ConcurrentHashMap<Key, i32>),
    ConcurrentSet(ConcurrentHashSet<Key>),
}

fn subject(kind: &str, ctor: &str) -> Subject {
    let expected = ctor.strip_prefix('n').map(int::<i32>);
    if ctor == "copy" {
        // The first operation hands the collection over.
        return match kind {
            "hashset" => Subject::Set(HashSet::new()),
            "linkedhashset" => Subject::LinkedSet(LinkedHashSet::new()),
            other => panic!("a copy of {other}"),
        };
    }
    let (capacity, load) = match ctor.split_once('/') {
        _ if ctor == "-" || expected.is_some() => (None, None),
        Some((c, f)) => (Some(int::<i32>(c)), Some(int::<f32>(f))),
        None => (Some(int::<i32>(ctor)), None),
    };
    macro_rules! make {
        ($t:ident) => {
            match (expected, capacity, load) {
                (Some(n), _, _) => $t::with_expected_size(n),
                (_, None, _) => $t::new(),
                (_, Some(c), None) => $t::with_capacity(c),
                (_, Some(c), Some(f)) => $t::with_capacity_and_load_factor(c, f),
            }
        };
    }
    match kind {
        "hashmap" => Subject::Map(make!(HashMap)),
        "linkedhashmap" => Subject::Linked(make!(LinkedHashMap)),
        "accessmap" => Subject::Linked(LinkedHashMap::with_access_order(
            capacity.expect("a capacity"),
            load.expect("a load factor"),
        )),
        "hashset" => Subject::Set(make!(HashSet)),
        "linkedhashset" => Subject::LinkedSet(make!(LinkedHashSet)),
        "chm" => Subject::Concurrent(match (capacity, load) {
            (None, _) => ConcurrentHashMap::new(),
            (Some(c), None) => ConcurrentHashMap::with_capacity(c),
            (Some(c), Some(f)) => ConcurrentHashMap::with_capacity_and_load_factor(c, f),
        }),
        "chset" => Subject::ConcurrentSet(ConcurrentHashSet::new()),
        other => panic!("kind {other}"),
    }
}

fn entries<'a>(it: impl Iterator<Item = (&'a Key, &'a i32)>) -> String {
    it.map(|(k, v)| format!("{}={}", k.id, v)).collect::<Vec<_>>().join(",")
}

fn ids<'a>(it: impl Iterator<Item = &'a Key>) -> String {
    it.map(|k| k.id.to_string()).collect::<Vec<_>>().join(",")
}

impl Subject {
    fn snapshot(&self) -> String {
        match self {
            Subject::Map(m) => {
                assert_eq!(m.iter().count(), m.len());
                entries(m.iter())
            }
            Subject::Linked(m) => entries(m.iter()),
            Subject::Set(s) => ids(s.iter()),
            Subject::LinkedSet(s) => ids(s.iter()),
            Subject::Concurrent(m) => {
                assert_eq!(m.iter().count(), m.len());
                entries(m.iter())
            }
            Subject::ConcurrentSet(s) => ids(s.iter()),
        }
    }

    fn apply(&mut self, op: char, key: Key, value: i32) {
        match (self, op) {
            (Subject::Map(m), 'p') => drop(m.put(key, value)),
            (Subject::Map(m), 'a') => drop(m.put_if_absent(key, value)),
            (Subject::Map(m), 'c') => drop(m.compute_if_absent(key, |_| value)),
            (Subject::Map(m), 'm') => m.merge(key, value, |a, b| Some(a + b)),
            (Subject::Map(m), 'r') => drop(m.remove(&key)),
            (Subject::Map(m), 'g') => drop(m.get(&key)),
            (Subject::Linked(m), 'p') => drop(m.put(key, value)),
            (Subject::Linked(m), 'a') => drop(m.put_if_absent(key, value)),
            (Subject::Linked(m), 'c') => drop(m.compute_if_absent(key, |_| value)),
            (Subject::Linked(m), 'm') => m.merge(key, value, |a, b| Some(a + b)),
            (Subject::Linked(m), 'r') => drop(m.remove(&key)),
            (Subject::Linked(m), 'g') => drop(m.get(&key)),
            (Subject::Set(s), 'p') => drop(s.add(key)),
            (Subject::Set(s), 'r') => drop(s.remove(&key)),
            (Subject::Set(s), 'g') => drop(s.contains(&key)),
            (Subject::LinkedSet(s), 'p') => drop(s.add(key)),
            (Subject::LinkedSet(s), 'r') => drop(s.remove(&key)),
            (Subject::LinkedSet(s), 'g') => drop(s.contains(&key)),
            (Subject::Concurrent(m), 'p') => drop(m.put(key, value)),
            (Subject::Concurrent(m), 'a') => drop(m.put_if_absent(key, value)),
            (Subject::Concurrent(m), 'c') => drop(m.compute_if_absent(key, |_| value)),
            (Subject::Concurrent(m), 'r') => drop(m.remove(&key)),
            (Subject::Concurrent(m), 'g') => drop(m.get(&key)),
            (Subject::ConcurrentSet(s), 'p') => drop(s.add(key)),
            (Subject::ConcurrentSet(s), 'r') => drop(s.remove(&key)),
            (Subject::ConcurrentSet(s), 'g') => drop(s.contains(&key)),
            (_, other) => panic!("operation {other}"),
        }
    }

    fn clear(&mut self) {
        match self {
            Subject::Map(m) => m.clear(),
            Subject::Linked(m) => m.clear(),
            Subject::Set(s) => s.clear(),
            Subject::LinkedSet(s) => s.clear(),
            Subject::Concurrent(m) => m.clear(),
            Subject::ConcurrentSet(s) => s.clear(),
        }
    }

    fn remove_if(&mut self, m: i32, rem: i32) {
        match self {
            Subject::Map(map) => map.retain(|k, _| k.id % m != rem),
            Subject::Linked(map) => map.retain(|k, _| k.id % m != rem),
            Subject::Set(s) => s.retain(|k| k.id % m != rem),
            Subject::LinkedSet(s) => s.retain(|k| k.id % m != rem),
            Subject::Concurrent(map) => map.retain(|k, _| k.id % m != rem),
            Subject::ConcurrentSet(s) => s.retain(|k| k.id % m != rem),
        }
    }

    /// `putAll` of a map of the keys, which holds each once, and `addAll` of the keys as listed.
    fn put_all(&mut self, keys: Vec<Key>, value: i32) {
        let mut distinct: Vec<(Key, i32)> = Vec::new();
        for k in &keys {
            if !distinct.iter().any(|(d, _)| d == k) {
                distinct.push((k.clone(), value));
            }
        }
        match self {
            Subject::Map(m) => m.put_all(distinct),
            Subject::Linked(m) => m.put_all(distinct),
            Subject::Set(s) => s.add_all(keys),
            Subject::LinkedSet(s) => s.add_all(keys),
            Subject::Concurrent(m) => m.put_all(distinct),
            Subject::ConcurrentSet(s) => keys.into_iter().for_each(|k| {
                s.add(k);
            }),
        }
    }
}

fn key(token: &str, comparable: bool) -> Key {
    let (id, hash) = token.split_once(':').expect("id:hash");
    Key { id: int(id), hash: int(hash), comparable }
}

fn run(file: &str, kinds: &[&str]) -> usize {
    let mut cases = 0;
    for (n, l) in lines(file).iter().enumerate() {
        if !kinds.contains(&l[0].as_str()) {
            continue;
        }
        let comparable = l[2] == "c";
        let mut subject = subject(&l[0], &l[1]);
        let mut snapshots = l[4].split(';');
        let name = |op: usize| format!("{file} line {} ({} {} {}), operation {op}", n + 1, l[0], l[1], l[2]);
        for (i, token) in l[3].split(' ').enumerate() {
            let (op, rest) = (token.as_bytes()[0] as char, &token[1..]);
            match op {
                '?' => assert_eq!(subject.snapshot(), snapshots.next().expect("a snapshot"), "{}", name(i)),
                'x' => subject.clear(),
                'i' => {
                    let a = ints::<i32>(rest);
                    subject.remove_if(a[0], a[1]);
                }
                'P' if l[1] == "copy" => {
                    let keys = rest.split('/').map(|t| key(t, comparable));
                    subject = match subject {
                        Subject::Set(_) => Subject::Set(HashSet::from_collection(keys.collect::<Vec<_>>())),
                        _ => Subject::LinkedSet(LinkedHashSet::from_collection(keys.collect::<Vec<_>>())),
                    };
                }
                'P' => subject.put_all(rest.split('/').map(|t| key(t, comparable)).collect(), i as i32),
                _ => subject.apply(op, key(rest, comparable), i as i32),
            }
        }
        assert_eq!(subject.snapshot(), snapshots.next().expect("the last snapshot"), "{}", name(usize::MAX));
        assert_eq!(snapshots.next(), None);
        cases += 1;
    }
    cases
}

#[test]
fn hash_map_iterates_in_javas_order() {
    assert_eq!(run("maps.txt", &["hashmap"]), 429);
}

#[test]
fn hash_set_iterates_in_javas_order() {
    assert_eq!(run("maps.txt", &["hashset"]), 70);
}

#[test]
fn linked_collections_iterate_in_javas_order() {
    assert_eq!(run("maps.txt", &["linkedhashmap", "accessmap", "linkedhashset"]), 201);
}

#[test]
fn concurrent_hash_map_iterates_in_javas_order() {
    assert_eq!(run("concurrent.txt", &["chm", "chset"]), 300);
}

#[test]
fn concurrent_hash_map_of_integers_iterates_in_javas_order() {
    for l in of_kind("concurrent.txt", "ints") {
        let mut map = ConcurrentHashMap::new();
        for k in ints::<i32>(&l[0]) {
            map.put(k, 0);
        }
        assert_eq!(map.keys().copied().collect::<Vec<_>>(), ints::<i32>(&l[1]));
    }
}

/// The registry's use: entries of drawn hashes in a `HashSet` of capacity 3.
#[test]
fn a_set_of_capacity_three_starts_at_four_bins() {
    let mut set = HashSet::with_capacity(3);
    for id in [7, 4, 1, 2] {
        set.add(id);
    }
    assert_eq!(set.iter().copied().collect::<Vec<i32>>(), [1, 2, 4, 7]);
}
