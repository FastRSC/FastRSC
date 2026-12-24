//! `java.util.concurrent.ConcurrentHashMap` as one thread sees it, with the JDK's iteration order.
//!
//! Its order is not `HashMap`'s: the spread clears the sign bit, the table is sized for half again the
//! capacity asked for, a resize reverses part of each bin, a bin of eight in a small table grows the
//! table several times over, and a tree bin lists its newest node first.

use crate::hash::JavaHash;
use crate::node::{
    Arena, MAXIMUM_CAPACITY, MIN_TREEIFY_CAPACITY, NIL, TREEIFY_THRESHOLD, UNTREEIFY_THRESHOLD, table_size_for,
};

const DEFAULT_CAPACITY: i32 = 16;

fn spread(h: i32) -> i32 {
    (h ^ ((h as u32) >> 16) as i32) & 0x7fffffff
}

#[derive(Clone, Copy, PartialEq)]
enum Bin {
    Empty,
    List(u32),
    /// `TreeBin`: the tree's root, and the first node of the list iteration follows.
    Tree {
        root: u32,
        first: u32,
    },
}

impl Bin {
    fn list(first: u32) -> Bin {
        if first == NIL { Bin::Empty } else { Bin::List(first) }
    }

    fn first(self) -> u32 {
        match self {
            Bin::Empty => NIL,
            Bin::List(first) | Bin::Tree { first, .. } => first,
        }
    }
}

/// `ConcurrentHashMap`, used from one thread: no null key, no null value.
pub struct ConcurrentHashMap<K, V> {
    arena: Arena<K, V>,
    table: Vec<Bin>,
    /// The first table's size before it is made, the count that starts a resize after.
    size_ctl: i32,
    count: i64,
}

impl<K: JavaHash, V> Default for ConcurrentHashMap<K, V> {
    fn default() -> Self {
        ConcurrentHashMap::new()
    }
}

impl<K: JavaHash, V> ConcurrentHashMap<K, V> {
    /// `new ConcurrentHashMap<>()`: 16 bins at the first insertion.
    pub fn new() -> ConcurrentHashMap<K, V> {
        ConcurrentHashMap { arena: Arena::new(), table: Vec::new(), size_ctl: 0, count: 0 }
    }

    /// `new ConcurrentHashMap<>(initialCapacity)`.
    pub fn with_capacity(initial_capacity: i32) -> ConcurrentHashMap<K, V> {
        ConcurrentHashMap::with_capacity_and_load_factor(initial_capacity, 0.75)
    }

    /// `new ConcurrentHashMap<>(initialCapacity, loadFactor)`: the load factor sizes the first table and
    /// nothing after it; every later table resizes at three quarters full.
    pub fn with_capacity_and_load_factor(initial_capacity: i32, load_factor: f32) -> ConcurrentHashMap<K, V> {
        assert!(load_factor > 0.0 && initial_capacity >= 0, "an illegal capacity or load factor");
        let size = (1.0 + (initial_capacity.max(1) as f32 / load_factor) as f64) as i64;
        let cap = if size >= MAXIMUM_CAPACITY as i64 { MAXIMUM_CAPACITY } else { table_size_for(size as i32) };
        let mut map = ConcurrentHashMap::new();
        map.size_ctl = cap;
        map
    }

    pub fn len(&self) -> usize {
        self.count.max(0) as usize
    }

    pub fn is_empty(&self) -> bool {
        self.count <= 0
    }

    pub fn get(&self, key: &K) -> Option<&V> {
        self.find(spread(key.java_hash()), key).map(|e| &self.arena[e].value)
    }

    pub fn get_mut(&mut self, key: &K) -> Option<&mut V> {
        self.find(spread(key.java_hash()), key).map(|e| &mut self.arena[e].value)
    }

    pub fn contains_key(&self, key: &K) -> bool {
        self.find(spread(key.java_hash()), key).is_some()
    }

    /// `put`: the value it replaces. `compute` and `merge` place a new key as `put` does.
    pub fn put(&mut self, key: K, value: V) -> Option<V> {
        self.put_val(key, value, false).1
    }

    /// `putIfAbsent`: whether the key was absent.
    pub fn put_if_absent(&mut self, key: K, value: V) -> bool {
        self.put_val(key, value, true).0
    }

    /// `putAll` and `new ConcurrentHashMap<>(map)` after `with_capacity(map.size())`: a table that
    /// exists is first grown for both sizes together.
    pub fn put_all<I>(&mut self, entries: I)
    where
        I: IntoIterator<Item = (K, V)>,
        I::IntoIter: ExactSizeIterator,
    {
        let entries = entries.into_iter();
        if !self.table.is_empty() {
            let size = (self.len() as i32)
                .wrapping_add(i32::try_from(entries.len()).expect("more entries than a Java map holds"));
            self.try_presize(size);
        }
        for (k, v) in entries {
            self.put(k, v);
        }
    }

    /// `computeIfAbsent`.
    pub fn compute_if_absent(&mut self, key: K, value: impl FnOnce(&K) -> V) -> &mut V {
        let h = spread(key.java_hash());
        if self.table.is_empty() {
            self.init_table();
        }
        let i = self.mask(h);
        let bin = self.table[i];
        if bin == Bin::Empty {
            let v = value(&key);
            let x = self.arena.alloc(h, key, v);
            self.table[i] = Bin::List(x);
            self.add_count(1, true);
            return &mut self.arena[x].value;
        }
        let f = bin.first();
        if matches!(bin, Bin::List(_)) && self.arena[f].hash == h && self.arena[f].key == key {
            return &mut self.arena[f].value;
        }
        let found;
        let mut added = NIL;
        let bin_count;
        match bin {
            Bin::Tree { root, .. } => {
                bin_count = 2;
                found = self.arena.find(root, h, &key);
                if found == NIL {
                    let v = value(&key);
                    added = self.arena.alloc(h, key, v);
                    self.put_tree_val(i, added);
                }
            }
            _ => {
                let (e, pred, count) = self.walk(f, h, &key);
                bin_count = count;
                found = e;
                if found == NIL {
                    let v = value(&key);
                    added = self.arena.alloc(h, key, v);
                    self.arena[pred].next = added;
                }
            }
        }
        if bin_count >= TREEIFY_THRESHOLD {
            self.treeify_bin(i);
        }
        if added == NIL {
            return &mut self.arena[found].value;
        }
        self.add_count(1, true);
        &mut self.arena[added].value
    }

    pub fn remove(&mut self, key: &K) -> Option<V> {
        let e = self.find(spread(key.java_hash()), key)?;
        Some(self.remove_at(e))
    }

    /// `replaceNode` of a node found, to nothing.
    fn remove_at(&mut self, e: u32) -> V {
        let i = self.mask(self.arena[e].hash);
        match self.table[i] {
            Bin::Tree { .. } => self.remove_tree_node(i, e),
            bin => {
                let next = self.arena[e].next;
                let mut p = bin.first();
                if p == e {
                    self.table[i] = Bin::list(next);
                } else {
                    while self.arena[p].next != e {
                        p = self.arena[p].next;
                    }
                    self.arena[p].next = next;
                }
            }
        }
        self.add_count(-1, false);
        self.arena.release(e).value
    }

    /// `clear`: the table keeps its size.
    pub fn clear(&mut self) {
        self.table.fill(Bin::Empty);
        self.arena.clear();
        self.count = 0;
    }

    /// Removal through the iterator and `removeIf` on a view: each a `remove` of its key.
    pub fn retain(&mut self, mut keep: impl FnMut(&K, &mut V) -> bool) {
        let nodes: Vec<u32> = self.nodes().collect();
        for e in nodes {
            let n = &mut self.arena[e];
            if !keep(&n.key, &mut n.value) {
                self.remove_at(e);
            }
        }
    }

    /// The entries in the JDK's iteration order: the bins in index order, each in list order.
    pub fn iter(&self) -> impl Iterator<Item = (&K, &V)> {
        self.nodes().map(|e| {
            let n = &self.arena[e];
            (&n.key, &n.value)
        })
    }

    pub fn keys(&self) -> impl Iterator<Item = &K> {
        self.iter().map(|(k, _)| k)
    }

    pub fn values(&self) -> impl Iterator<Item = &V> {
        self.iter().map(|(_, v)| v)
    }

    fn nodes(&self) -> impl Iterator<Item = u32> + '_ {
        self.table.iter().flat_map(move |bin| {
            let mut e = bin.first();
            std::iter::from_fn(move || {
                if e == NIL {
                    return None;
                }
                let at = e;
                e = self.arena[e].next;
                Some(at)
            })
        })
    }

    fn mask(&self, hash: i32) -> usize {
        (self.table.len() - 1) & hash as usize
    }

    fn find(&self, hash: i32, key: &K) -> Option<u32> {
        if self.table.is_empty() {
            return None;
        }
        let e = match self.table[self.mask(hash)] {
            Bin::Empty => NIL,
            Bin::List(f) => self.walk(f, hash, key).0,
            Bin::Tree { root, .. } => self.arena.find(root, hash, key),
        };
        (e != NIL).then_some(e)
    }

    /// A list bin searched from `f`: the node found or `NIL`, the node before it or the last, and the
    /// count `putVal` keeps, which is the nodes met.
    fn walk(&self, f: u32, hash: i32, key: &K) -> (u32, u32, i32) {
        let mut pred = NIL;
        let mut e = f;
        let mut bin_count = 1;
        loop {
            let n = &self.arena[e];
            if n.hash == hash && n.key == *key {
                return (e, pred, bin_count);
            }
            pred = e;
            e = n.next;
            if e == NIL {
                return (NIL, pred, bin_count);
            }
            bin_count += 1;
        }
    }

    fn init_table(&mut self) {
        let n = if self.size_ctl > 0 { self.size_ctl } else { DEFAULT_CAPACITY };
        self.table = vec![Bin::Empty; n as usize];
        self.size_ctl = n - (n >> 2);
    }

    /// `putVal`: whether the key was new, and the value replaced.
    fn put_val(&mut self, key: K, value: V, only_if_absent: bool) -> (bool, Option<V>) {
        let hash = spread(key.java_hash());
        if self.table.is_empty() {
            self.init_table();
        }
        let i = self.mask(hash);
        let bin = self.table[i];
        let bin_count;
        let found;
        match bin {
            Bin::Empty => {
                let x = self.arena.alloc(hash, key, value);
                self.table[i] = Bin::List(x);
                self.add_count(1, true);
                return (true, None);
            }
            Bin::List(f) => {
                if only_if_absent && self.arena[f].hash == hash && self.arena[f].key == key {
                    return (false, None);
                }
                let (e, pred, count) = self.walk(f, hash, &key);
                bin_count = count;
                found = e;
                if e == NIL {
                    let x = self.arena.alloc(hash, key, value);
                    self.arena[pred].next = x;
                    return self.after_put(i, bin_count, None);
                }
            }
            Bin::Tree { root, .. } => {
                bin_count = 2;
                found = self.arena.find(root, hash, &key);
                if found == NIL {
                    let x = self.arena.alloc(hash, key, value);
                    self.put_tree_val(i, x);
                    return self.after_put(i, bin_count, None);
                }
            }
        }
        let old = if only_if_absent { None } else { Some(std::mem::replace(&mut self.arena[found].value, value)) };
        let (_, old) = self.after_put(i, bin_count, Some(old));
        (false, old)
    }

    /// The end of `putVal`: a bin met at eight nodes or more is treeified, whether or not the key was
    /// new, and a new key is counted.
    fn after_put(&mut self, i: usize, bin_count: i32, existing: Option<Option<V>>) -> (bool, Option<V>) {
        if bin_count >= TREEIFY_THRESHOLD {
            self.treeify_bin(i);
        }
        match existing {
            Some(old) => (false, old),
            None => {
                self.add_count(1, true);
                (true, None)
            }
        }
    }

    /// `addCount`: with `check`, the table doubles while the count is at `sizeCtl` or over.
    fn add_count(&mut self, x: i64, check: bool) {
        self.count += x;
        if check {
            while self.count >= self.size_ctl as i64
                && !self.table.is_empty()
                && self.table.len() < MAXIMUM_CAPACITY as usize
            {
                self.transfer();
            }
        }
    }

    /// `tryPresize`: doubles until `sizeCtl` reaches the table size for `size` and half again.
    fn try_presize(&mut self, size: i32) {
        let c = if size >= MAXIMUM_CAPACITY >> 1 {
            MAXIMUM_CAPACITY
        } else {
            table_size_for(size.wrapping_add(size >> 1).wrapping_add(1))
        };
        loop {
            let sc = self.size_ctl;
            if sc < 0 {
                break;
            }
            if self.table.is_empty() {
                let n = sc.max(c);
                self.table = vec![Bin::Empty; n as usize];
                self.size_ctl = n - (n >> 2);
            } else if c <= sc || self.table.len() >= MAXIMUM_CAPACITY as usize {
                break;
            } else {
                self.transfer();
            }
        }
    }

    /// `transfer` into a table twice the size. In a list bin the last run of nodes bound for one side
    /// moves as it is, and the nodes before it are pushed onto the front of their side one by one, so
    /// they arrive reversed. A tree bin splits in order; a side of six or fewer becomes a list, and a
    /// larger one is built again as a tree unless the other side is empty.
    fn transfer(&mut self) {
        let n = self.table.len();
        let old = std::mem::replace(&mut self.table, vec![Bin::Empty; n << 1]);
        let bit = n as i32;
        for (i, bin) in old.into_iter().enumerate() {
            let (ln, hn) = match bin {
                Bin::Empty => continue,
                Bin::List(f) => {
                    let mut run_bit = self.arena[f].hash & bit;
                    let mut last_run = f;
                    let mut p = self.arena[f].next;
                    while p != NIL {
                        let b = self.arena[p].hash & bit;
                        if b != run_bit {
                            run_bit = b;
                            last_run = p;
                        }
                        p = self.arena[p].next;
                    }
                    let (mut ln, mut hn) = if run_bit == 0 { (last_run, NIL) } else { (NIL, last_run) };
                    let mut p = f;
                    while p != last_run {
                        let next = self.arena[p].next;
                        if self.arena[p].hash & bit == 0 {
                            self.arena[p].next = ln;
                            ln = p;
                        } else {
                            self.arena[p].next = hn;
                            hn = p;
                        }
                        p = next;
                    }
                    (Bin::list(ln), Bin::list(hn))
                }
                Bin::Tree { root, first } => {
                    let (mut lo, mut lo_tail, mut hi, mut hi_tail) = (NIL, NIL, NIL, NIL);
                    let (mut lc, mut hc) = (0, 0);
                    let mut e = first;
                    while e != NIL {
                        let next = self.arena[e].next;
                        self.arena[e].next = NIL;
                        if self.arena[e].hash & bit == 0 {
                            self.arena[e].prev = lo_tail;
                            if lo_tail == NIL {
                                lo = e;
                            } else {
                                self.arena[lo_tail].next = e;
                            }
                            lo_tail = e;
                            lc += 1;
                        } else {
                            self.arena[e].prev = hi_tail;
                            if hi_tail == NIL {
                                hi = e;
                            } else {
                                self.arena[hi_tail].next = e;
                            }
                            hi_tail = e;
                            hc += 1;
                        }
                        e = next;
                    }
                    let ln = self.half(lo, lc, hc, root);
                    let hn = self.half(hi, hc, lc, root);
                    (ln, hn)
                }
            };
            self.table[i] = ln;
            self.table[i + n] = hn;
        }
        self.size_ctl = ((n << 1) - (n >> 1)) as i32;
    }

    /// One side of a tree bin after a transfer: `count` nodes from `first`, the other side holding
    /// `other`.
    fn half(&mut self, first: u32, count: i32, other: i32, root: u32) -> Bin {
        if count <= UNTREEIFY_THRESHOLD {
            self.arena.untreeify(first);
            Bin::list(first)
        } else if other != 0 {
            Bin::Tree { root: self.arena.build_tree(first), first }
        } else {
            Bin::Tree { root, first }
        }
    }

    /// `treeifyBin`: a table under 64 bins is presized for twice its size instead, which doubles it
    /// until `sizeCtl` reaches four times the size it had.
    fn treeify_bin(&mut self, i: usize) {
        let n = self.table.len();
        if n < MIN_TREEIFY_CAPACITY {
            self.try_presize((n << 1) as i32);
        } else if let Bin::List(hd) = self.table[i] {
            let mut tl = NIL;
            let mut e = hd;
            while e != NIL {
                self.arena[e].prev = tl;
                tl = e;
                e = self.arena[e].next;
            }
            self.table[i] = Bin::Tree { root: self.arena.build_tree(hd), first: hd };
        }
    }

    /// `TreeBin.putTreeVal` for a key the tree does not hold: the new node becomes the first of the list.
    fn put_tree_val(&mut self, i: usize, x: u32) {
        let Bin::Tree { root, first } = self.table[i] else { unreachable!("putTreeVal on a list bin") };
        let (xp, left) = self.arena.leaf_for(root, x);
        self.arena[x].next = first;
        self.arena[x].parent = xp;
        self.arena[x].tree = true;
        if first != NIL {
            self.arena[first].prev = x;
        }
        if left {
            self.arena[xp].left = x;
        } else {
            self.arena[xp].right = x;
        }
        let root = self.arena.balance_insertion(root, x);
        self.table[i] = Bin::Tree { root, first: x };
    }

    /// `TreeBin.removeTreeNode`, and `untreeify` when it finds the tree too small.
    fn remove_tree_node(&mut self, i: usize, p: u32) {
        let Bin::Tree { root, mut first } = self.table[i] else { unreachable!("removeTreeNode on a list bin") };
        let next = self.arena[p].next;
        let pred = self.arena[p].prev;
        if pred == NIL {
            first = next;
        } else {
            self.arena[pred].next = next;
        }
        if next != NIL {
            self.arena[next].prev = pred;
        }
        if first == NIL {
            self.table[i] = Bin::Empty;
            return;
        }
        let rl = self.arena[root].left;
        if self.arena[root].right == NIL || rl == NIL || self.arena[rl].left == NIL {
            self.arena.untreeify(first);
            self.table[i] = Bin::List(first);
            return;
        }
        let root = self.arena.unlink_from_tree(root, p, false);
        self.table[i] = Bin::Tree { root, first };
    }
}

/// `ConcurrentHashMap.newKeySet()`.
pub struct ConcurrentHashSet<K> {
    map: ConcurrentHashMap<K, ()>,
}

impl<K: JavaHash> Default for ConcurrentHashSet<K> {
    fn default() -> Self {
        ConcurrentHashSet::new()
    }
}

impl<K: JavaHash> ConcurrentHashSet<K> {
    pub fn new() -> ConcurrentHashSet<K> {
        ConcurrentHashSet { map: ConcurrentHashMap::new() }
    }

    /// `ConcurrentHashMap.newKeySet(initialCapacity)`.
    pub fn with_capacity(initial_capacity: i32) -> ConcurrentHashSet<K> {
        ConcurrentHashSet { map: ConcurrentHashMap::with_capacity(initial_capacity) }
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    pub fn contains(&self, key: &K) -> bool {
        self.map.contains_key(key)
    }

    /// `add`: whether the set did not hold the element.
    pub fn add(&mut self, key: K) -> bool {
        self.map.put_if_absent(key, ())
    }

    pub fn remove(&mut self, key: &K) -> bool {
        self.map.remove(key).is_some()
    }

    pub fn clear(&mut self) {
        self.map.clear();
    }

    pub fn retain(&mut self, mut keep: impl FnMut(&K) -> bool) {
        self.map.retain(|k, _| keep(k));
    }

    pub fn iter(&self) -> impl Iterator<Item = &K> {
        self.map.keys()
    }
}
