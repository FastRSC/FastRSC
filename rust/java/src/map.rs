//! `java.util.HashMap`, `HashSet`, `LinkedHashMap` and `LinkedHashSet`, with the JDK's iteration order.
//!
//! A map has no null key and no null value.

use std::ops::{Deref, DerefMut};

use crate::hash::JavaHash;
use crate::node::{
    Arena, MAXIMUM_CAPACITY, MIN_TREEIFY_CAPACITY, NIL, TREEIFY_THRESHOLD, UNTREEIFY_THRESHOLD, table_size_for,
};

const DEFAULT_INITIAL_CAPACITY: i32 = 16;
const DEFAULT_LOAD_FACTOR: f32 = 0.75;

fn spread(h: i32) -> i32 {
    h ^ ((h as u32) >> 16) as i32
}

/// `LinkedHashMap`'s list.
struct Order {
    head: u32,
    tail: u32,
    access: bool,
}

/// `java.util.HashMap`: iteration runs the table's bins in index order and each bin's list in link
/// order, which insertion, resizing, removal and tree bins leave as the JDK's do.
pub struct HashMap<K, V> {
    arena: Arena<K, V>,
    /// Empty until the first insertion, as the JDK's null table.
    table: Vec<u32>,
    size: i32,
    threshold: i32,
    load_factor: f32,
    order: Option<Order>,
}

impl<K: JavaHash, V> Default for HashMap<K, V> {
    fn default() -> Self {
        HashMap::new()
    }
}

impl<K: JavaHash, V> HashMap<K, V> {
    /// `new HashMap<>()`.
    pub fn new() -> HashMap<K, V> {
        HashMap {
            arena: Arena::new(),
            table: Vec::new(),
            size: 0,
            threshold: 0,
            load_factor: DEFAULT_LOAD_FACTOR,
            order: None,
        }
    }

    /// `new HashMap<>(initialCapacity)`.
    pub fn with_capacity(initial_capacity: i32) -> HashMap<K, V> {
        HashMap::with_capacity_and_load_factor(initial_capacity, DEFAULT_LOAD_FACTOR)
    }

    /// `new HashMap<>(initialCapacity, loadFactor)`: the table's first size waits in the threshold.
    pub fn with_capacity_and_load_factor(initial_capacity: i32, load_factor: f32) -> HashMap<K, V> {
        assert!(initial_capacity >= 0, "Illegal initial capacity: {initial_capacity}");
        assert!(load_factor > 0.0, "Illegal load factor: {load_factor}");
        let mut map = HashMap::new();
        map.load_factor = load_factor;
        map.threshold = table_size_for(initial_capacity.min(MAXIMUM_CAPACITY));
        map
    }

    /// `HashMap.newHashMap(numMappings)`.
    pub fn with_expected_size(mappings: i32) -> HashMap<K, V> {
        HashMap::with_capacity(expected_size_capacity(mappings))
    }

    pub fn len(&self) -> usize {
        self.size as usize
    }

    pub fn is_empty(&self) -> bool {
        self.size == 0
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

    /// `put`: the value it replaces. A new key goes to the end of its bin.
    pub fn put(&mut self, key: K, value: V) -> Option<V> {
        let hash = spread(key.java_hash());
        if let Some(e) = self.find(hash, &key) {
            let old = std::mem::replace(&mut self.arena[e].value, value);
            self.after_access(e);
            return Some(old);
        }
        self.insert_new(hash, key, value);
        None
    }

    /// `putIfAbsent`: the value already there, which stays.
    pub fn put_if_absent(&mut self, key: K, value: V) -> Option<&V> {
        let hash = spread(key.java_hash());
        if let Some(e) = self.find(hash, &key) {
            self.after_access(e);
            return Some(&self.arena[e].value);
        }
        self.insert_new(hash, key, value);
        None
    }

    /// `putAll` and `new HashMap<>(map)`: the table is sized for the entries before the first goes in.
    pub fn put_all<I>(&mut self, entries: I)
    where
        I: IntoIterator<Item = (K, V)>,
        I::IntoIter: ExactSizeIterator,
    {
        let entries = entries.into_iter();
        let s = i32::try_from(entries.len()).expect("more entries than a Java map holds");
        if s == 0 {
            return;
        }
        if self.table.is_empty() {
            let dt = (s as f64 / self.load_factor as f64).ceil();
            let t = if dt < MAXIMUM_CAPACITY as f64 { dt as i32 } else { MAXIMUM_CAPACITY };
            if t > self.threshold {
                self.threshold = table_size_for(t);
            }
        } else {
            while s > self.threshold && self.table.len() < MAXIMUM_CAPACITY as usize {
                self.resize();
            }
        }
        for (k, v) in entries {
            self.put(k, v);
        }
    }

    /// `computeIfAbsent`: unlike `put`, a new key goes to the front of its bin, and the table grows
    /// before the insertion that finds it over its threshold, not after the one that takes it there.
    pub fn compute_if_absent(&mut self, key: K, value: impl FnOnce(&K) -> V) -> &mut V {
        let hash = spread(key.java_hash());
        self.grow_before_compute();
        let at = self.locate(hash, &key);
        let e = match at.old {
            Some(e) => {
                self.after_access(e);
                e
            }
            None => {
                let v = value(&key);
                self.insert_computed(hash, key, v, at)
            }
        };
        &mut self.arena[e].value
    }

    /// `merge`: `value` for a new key, placed as `compute_if_absent` places one, else what `remap`
    /// makes of the old value and `value`, the mapping removed when that is `None`.
    pub fn merge(&mut self, key: K, value: V, remap: impl FnOnce(&V, V) -> Option<V>) {
        let hash = spread(key.java_hash());
        self.grow_before_compute();
        let at = self.locate(hash, &key);
        match at.old {
            Some(e) => match remap(&self.arena[e].value, value) {
                Some(v) => {
                    self.arena[e].value = v;
                    self.after_access(e);
                }
                None => {
                    self.remove_at(e, true);
                }
            },
            None => {
                self.insert_computed(hash, key, value, at);
            }
        }
    }

    /// `compute`: a new key is placed as `compute_if_absent` places one.
    pub fn compute(&mut self, key: K, remap: impl FnOnce(&K, Option<&V>) -> Option<V>) {
        let hash = spread(key.java_hash());
        self.grow_before_compute();
        let at = self.locate(hash, &key);
        let v = remap(&key, at.old.map(|e| &self.arena[e].value));
        match (at.old, v) {
            (Some(e), Some(v)) => {
                self.arena[e].value = v;
                self.after_access(e);
            }
            (Some(e), None) => {
                self.remove_at(e, true);
            }
            (None, Some(v)) => {
                self.insert_computed(hash, key, v, at);
            }
            (None, None) => {}
        }
    }

    pub fn remove(&mut self, key: &K) -> Option<V> {
        let e = self.find(spread(key.java_hash()), key)?;
        Some(self.remove_at(e, true).1)
    }

    /// `clear`: the table keeps its size.
    pub fn clear(&mut self) {
        if self.size > 0 {
            self.size = 0;
            self.table.fill(NIL);
        }
        self.arena.clear();
        if let Some(o) = &mut self.order {
            o.head = NIL;
            o.tail = NIL;
        }
    }

    /// Removal through the iterator (`removeIf` on a view, `Iterator.remove`): the entries `keep`
    /// refuses, met in iteration order. It leaves a tree bin's root where it is and never turns the bin
    /// back into a list, which `remove` does.
    pub fn retain(&mut self, mut keep: impl FnMut(&K, &mut V) -> bool) {
        let nodes: Vec<u32> = self.nodes().collect();
        for e in nodes {
            let n = &mut self.arena[e];
            if !keep(&n.key, &mut n.value) {
                self.remove_at(e, false);
            }
        }
    }

    pub fn iter(&self) -> Iter<'_, K, V> {
        Iter { map: self, nodes: self.nodes() }
    }

    pub fn keys(&self) -> impl Iterator<Item = &K> {
        self.iter().map(|(k, _)| k)
    }

    pub fn values(&self) -> impl Iterator<Item = &V> {
        self.iter().map(|(_, v)| v)
    }

    fn nodes(&self) -> Nodes<'_, K, V> {
        match &self.order {
            Some(o) => Nodes { map: self, bin: self.table.len(), node: o.head, linked: true },
            None => {
                let mut nodes = Nodes { map: self, bin: 0, node: NIL, linked: false };
                nodes.next_bin();
                nodes
            }
        }
    }

    fn mask(&self, hash: i32) -> usize {
        (self.table.len() - 1) & hash as u32 as usize
    }

    /// `getNode`.
    fn find(&self, hash: i32, key: &K) -> Option<u32> {
        if self.table.is_empty() {
            return None;
        }
        let first = self.table[self.mask(hash)];
        if first == NIL {
            return None;
        }
        let f = &self.arena[first];
        if f.hash == hash && f.key == *key {
            return Some(first);
        }
        if f.tree {
            let root = if f.parent != NIL { self.arena.root(first) } else { first };
            let e = self.arena.find(root, hash, key);
            return (e != NIL).then_some(e);
        }
        let mut e = f.next;
        while e != NIL {
            let n = &self.arena[e];
            if n.hash == hash && n.key == *key {
                return Some(e);
            }
            e = n.next;
        }
        None
    }

    fn new_node(&mut self, hash: i32, key: K, value: V) -> u32 {
        let e = self.arena.alloc(hash, key, value);
        self.link_last(e);
        e
    }

    /// `putVal` for a key the map does not hold.
    fn insert_new(&mut self, hash: i32, key: K, value: V) {
        if self.table.is_empty() {
            self.resize();
        }
        let i = self.mask(hash);
        let x = self.new_node(hash, key, value);
        let mut p = self.table[i];
        if p == NIL {
            self.table[i] = x;
        } else if self.arena[p].tree {
            self.put_tree_val(p, x);
        } else {
            let mut bin_count = 0;
            loop {
                let e = self.arena[p].next;
                if e == NIL {
                    self.arena[p].next = x;
                    if bin_count >= TREEIFY_THRESHOLD - 1 {
                        self.treeify_bin(hash);
                    }
                    break;
                }
                p = e;
                bin_count += 1;
            }
        }
        self.size += 1;
        if self.size > self.threshold {
            self.resize();
        }
    }

    fn grow_before_compute(&mut self) {
        if self.size > self.threshold || self.table.is_empty() {
            self.resize();
        }
    }

    fn locate(&self, hash: i32, key: &K) -> Located {
        let first = self.table[self.mask(hash)];
        let mut at = Located { old: None, bin_count: 0, tree: NIL };
        if first == NIL {
            return at;
        }
        if self.arena[first].tree {
            at.tree = first;
            let root = if self.arena[first].parent != NIL { self.arena.root(first) } else { first };
            let e = self.arena.find(root, hash, key);
            at.old = (e != NIL).then_some(e);
            return at;
        }
        let mut e = first;
        while e != NIL {
            let n = &self.arena[e];
            if n.hash == hash && n.key == *key {
                at.old = Some(e);
                break;
            }
            at.bin_count += 1;
            e = n.next;
        }
        at
    }

    fn insert_computed(&mut self, hash: i32, key: K, value: V, at: Located) -> u32 {
        let x = self.new_node(hash, key, value);
        if at.tree != NIL {
            self.put_tree_val(at.tree, x);
        } else {
            let i = self.mask(hash);
            self.arena[x].next = self.table[i];
            self.table[i] = x;
            if at.bin_count >= TREEIFY_THRESHOLD - 1 {
                self.treeify_bin(hash);
            }
        }
        self.size += 1;
        x
    }

    fn resize(&mut self) {
        let old_cap = self.table.len() as i32;
        let old_thr = self.threshold;
        let new_cap;
        let mut new_thr = 0;
        if old_cap > 0 {
            if old_cap >= MAXIMUM_CAPACITY {
                self.threshold = i32::MAX;
                return;
            }
            new_cap = old_cap << 1;
            if new_cap < MAXIMUM_CAPACITY && old_cap >= DEFAULT_INITIAL_CAPACITY {
                new_thr = old_thr.wrapping_shl(1);
            }
        } else if old_thr > 0 {
            new_cap = old_thr;
        } else {
            new_cap = DEFAULT_INITIAL_CAPACITY;
            new_thr = (DEFAULT_LOAD_FACTOR * DEFAULT_INITIAL_CAPACITY as f32) as i32;
        }
        if new_thr == 0 {
            let ft = new_cap as f32 * self.load_factor;
            new_thr = if new_cap < MAXIMUM_CAPACITY && ft < MAXIMUM_CAPACITY as f32 { ft as i32 } else { i32::MAX };
        }
        self.threshold = new_thr;
        let old_tab = std::mem::replace(&mut self.table, vec![NIL; new_cap as usize]);
        for (j, &head) in old_tab.iter().enumerate() {
            let mut e = head;
            if e == NIL {
                continue;
            }
            if self.arena[e].next == NIL {
                let i = self.mask(self.arena[e].hash);
                self.table[i] = e;
            } else if self.arena[e].tree {
                self.split(e, j, old_cap);
            } else {
                let (mut lo_head, mut lo_tail, mut hi_head, mut hi_tail) = (NIL, NIL, NIL, NIL);
                while e != NIL {
                    let next = self.arena[e].next;
                    if self.arena[e].hash & old_cap == 0 {
                        if lo_tail == NIL {
                            lo_head = e;
                        } else {
                            self.arena[lo_tail].next = e;
                        }
                        lo_tail = e;
                    } else {
                        if hi_tail == NIL {
                            hi_head = e;
                        } else {
                            self.arena[hi_tail].next = e;
                        }
                        hi_tail = e;
                    }
                    e = next;
                }
                if lo_tail != NIL {
                    self.arena[lo_tail].next = NIL;
                    self.table[j] = lo_head;
                }
                if hi_tail != NIL {
                    self.arena[hi_tail].next = NIL;
                    self.table[j + old_cap as usize] = hi_head;
                }
            }
        }
    }

    /// `TreeNode.split`: each half keeps the list's order; a half of six or fewer becomes a list, and a
    /// larger one is built again as a tree unless the other half is empty.
    fn split(&mut self, b: u32, index: usize, bit: i32) {
        let (mut lo_head, mut lo_tail, mut hi_head, mut hi_tail) = (NIL, NIL, NIL, NIL);
        let (mut lc, mut hc) = (0, 0);
        let mut e = b;
        while e != NIL {
            let next = self.arena[e].next;
            self.arena[e].next = NIL;
            if self.arena[e].hash & bit == 0 {
                self.arena[e].prev = lo_tail;
                if lo_tail == NIL {
                    lo_head = e;
                } else {
                    self.arena[lo_tail].next = e;
                }
                lo_tail = e;
                lc += 1;
            } else {
                self.arena[e].prev = hi_tail;
                if hi_tail == NIL {
                    hi_head = e;
                } else {
                    self.arena[hi_tail].next = e;
                }
                hi_tail = e;
                hc += 1;
            }
            e = next;
        }
        if lo_head != NIL {
            self.table[index] = lo_head;
            if lc <= UNTREEIFY_THRESHOLD {
                self.arena.untreeify(lo_head);
            } else if hi_head != NIL {
                self.treeify(lo_head);
            }
        }
        if hi_head != NIL {
            self.table[index + bit as usize] = hi_head;
            if hc <= UNTREEIFY_THRESHOLD {
                self.arena.untreeify(hi_head);
            } else if lo_head != NIL {
                self.treeify(hi_head);
            }
        }
    }

    /// `treeifyBin`: a table under 64 bins grows instead.
    fn treeify_bin(&mut self, hash: i32) {
        if self.table.len() < MIN_TREEIFY_CAPACITY {
            self.resize();
            return;
        }
        let hd = self.table[self.mask(hash)];
        if hd == NIL {
            return;
        }
        let mut tl = NIL;
        let mut e = hd;
        while e != NIL {
            self.arena[e].prev = tl;
            tl = e;
            e = self.arena[e].next;
        }
        self.treeify(hd);
    }

    fn treeify(&mut self, first: u32) {
        let root = self.arena.build_tree(first);
        self.move_root_to_front(root);
    }

    /// `moveRootToFront`: the root leaves its place in the bin's list for the front, which is where
    /// iteration then meets it.
    fn move_root_to_front(&mut self, root: u32) {
        if root == NIL || self.table.is_empty() {
            return;
        }
        let index = self.mask(self.arena[root].hash);
        let first = self.table[index];
        if root != first {
            self.table[index] = root;
            let rp = self.arena[root].prev;
            let rn = self.arena[root].next;
            if rn != NIL {
                self.arena[rn].prev = rp;
            }
            if rp != NIL {
                self.arena[rp].next = rn;
            }
            if first != NIL {
                self.arena[first].prev = root;
            }
            self.arena[root].next = first;
            self.arena[root].prev = NIL;
        }
    }

    /// `putTreeVal` for a key the tree does not hold: the new node follows its tree parent in the list.
    fn put_tree_val(&mut self, first: u32, x: u32) {
        let root = if self.arena[first].parent != NIL { self.arena.root(first) } else { first };
        let (xp, left) = self.arena.leaf_for(root, x);
        let xpn = self.arena[xp].next;
        self.arena[x].next = xpn;
        self.arena[x].tree = true;
        if left {
            self.arena[xp].left = x;
        } else {
            self.arena[xp].right = x;
        }
        self.arena[xp].next = x;
        self.arena[x].parent = xp;
        self.arena[x].prev = xp;
        if xpn != NIL {
            self.arena[xpn].prev = x;
        }
        let r = self.arena.balance_insertion(root, x);
        self.move_root_to_front(r);
    }

    fn remove_tree_node(&mut self, p: u32, movable: bool) {
        let index = self.mask(self.arena[p].hash);
        let mut first = self.table[index];
        let mut root = first;
        let succ = self.arena[p].next;
        let pred = self.arena[p].prev;
        if pred == NIL {
            first = succ;
            self.table[index] = first;
        } else {
            self.arena[pred].next = succ;
        }
        if succ != NIL {
            self.arena[succ].prev = pred;
        }
        if first == NIL {
            return;
        }
        if self.arena[root].parent != NIL {
            root = self.arena.root(root);
        }
        if movable {
            let rl = self.arena[root].left;
            if self.arena[root].right == NIL || rl == NIL || self.arena[rl].left == NIL {
                self.arena.untreeify(first);
                return;
            }
        }
        let r = self.arena.unlink_from_tree(root, p, true);
        if movable {
            self.move_root_to_front(r);
        }
    }

    /// `removeNode` of a node found.
    fn remove_at(&mut self, node: u32, movable: bool) -> (K, V) {
        let index = self.mask(self.arena[node].hash);
        if self.arena[node].tree {
            self.remove_tree_node(node, movable);
        } else {
            let mut p = self.table[index];
            if p == node {
                self.table[index] = self.arena[node].next;
            } else {
                while self.arena[p].next != node {
                    p = self.arena[p].next;
                }
                self.arena[p].next = self.arena[node].next;
            }
        }
        self.size -= 1;
        self.unlink(node);
        let n = self.arena.release(node);
        (n.key, n.value)
    }

    fn link_last(&mut self, e: u32) {
        if let Some(o) = &mut self.order {
            let last = o.tail;
            o.tail = e;
            if last == NIL {
                o.head = e;
            } else {
                self.arena[e].before = last;
                self.arena[last].after = e;
            }
        }
    }

    fn unlink(&mut self, e: u32) {
        if let Some(o) = &mut self.order {
            let (b, a) = (self.arena[e].before, self.arena[e].after);
            self.arena[e].before = NIL;
            self.arena[e].after = NIL;
            if b == NIL {
                o.head = a;
            } else {
                self.arena[b].after = a;
            }
            if a == NIL {
                o.tail = b;
            } else {
                self.arena[a].before = b;
            }
        }
    }

    /// `afterNodeAccess`: an access-ordered map moves the entry to the end.
    fn after_access(&mut self, e: u32) {
        if self.order.as_ref().is_some_and(|o| o.access && o.tail != e) {
            self.unlink(e);
            self.link_last(e);
        }
    }
}

struct Located {
    old: Option<u32>,
    bin_count: i32,
    /// The bin's first node when the bin is a tree.
    tree: u32,
}

/// `HashMap.calculateHashMapCapacity`.
fn expected_size_capacity(mappings: i32) -> i32 {
    assert!(mappings >= 0, "Negative number of mappings: {mappings}");
    (mappings as f64 / DEFAULT_LOAD_FACTOR as f64).ceil() as i32
}

struct Nodes<'a, K, V> {
    map: &'a HashMap<K, V>,
    bin: usize,
    node: u32,
    linked: bool,
}

impl<K, V> Nodes<'_, K, V> {
    fn next_bin(&mut self) {
        while self.node == NIL && self.bin < self.map.table.len() {
            self.node = self.map.table[self.bin];
            self.bin += 1;
        }
    }
}

impl<K, V> Iterator for Nodes<'_, K, V> {
    type Item = u32;

    fn next(&mut self) -> Option<u32> {
        let e = self.node;
        if e == NIL {
            return None;
        }
        if self.linked {
            self.node = self.map.arena[e].after;
        } else {
            self.node = self.map.arena[e].next;
            self.next_bin();
        }
        Some(e)
    }
}

/// The entries in the JDK's iteration order.
pub struct Iter<'a, K, V> {
    map: &'a HashMap<K, V>,
    nodes: Nodes<'a, K, V>,
}

impl<'a, K, V> Iterator for Iter<'a, K, V> {
    type Item = (&'a K, &'a V);

    fn next(&mut self) -> Option<(&'a K, &'a V)> {
        let n = &self.map.arena[self.nodes.next()?];
        Some((&n.key, &n.value))
    }
}

impl<'a, K: JavaHash, V> IntoIterator for &'a HashMap<K, V> {
    type Item = (&'a K, &'a V);
    type IntoIter = Iter<'a, K, V>;

    fn into_iter(self) -> Iter<'a, K, V> {
        self.iter()
    }
}

/// `java.util.LinkedHashMap`: a `HashMap` whose iteration follows insertion order, or access order.
pub struct LinkedHashMap<K, V>(HashMap<K, V>);

impl<K: JavaHash, V> Default for LinkedHashMap<K, V> {
    fn default() -> Self {
        LinkedHashMap::new()
    }
}

impl<K: JavaHash, V> LinkedHashMap<K, V> {
    fn linked(mut map: HashMap<K, V>, access: bool) -> LinkedHashMap<K, V> {
        map.order = Some(Order { head: NIL, tail: NIL, access });
        LinkedHashMap(map)
    }

    pub fn new() -> LinkedHashMap<K, V> {
        LinkedHashMap::linked(HashMap::new(), false)
    }

    pub fn with_capacity(initial_capacity: i32) -> LinkedHashMap<K, V> {
        LinkedHashMap::linked(HashMap::with_capacity(initial_capacity), false)
    }

    pub fn with_capacity_and_load_factor(initial_capacity: i32, load_factor: f32) -> LinkedHashMap<K, V> {
        LinkedHashMap::linked(HashMap::with_capacity_and_load_factor(initial_capacity, load_factor), false)
    }

    /// `new LinkedHashMap<>(initialCapacity, loadFactor, true)`: `get`, and `put` and the compute
    /// methods on a key present, move the entry to the end.
    pub fn with_access_order(initial_capacity: i32, load_factor: f32) -> LinkedHashMap<K, V> {
        LinkedHashMap::linked(HashMap::with_capacity_and_load_factor(initial_capacity, load_factor), true)
    }

    /// `LinkedHashMap.newLinkedHashMap(numMappings)`.
    pub fn with_expected_size(mappings: i32) -> LinkedHashMap<K, V> {
        LinkedHashMap::with_capacity(expected_size_capacity(mappings))
    }

    /// `get`, which in an access-ordered map moves the entry to the end.
    pub fn get(&mut self, key: &K) -> Option<&V> {
        let e = self.0.find(spread(key.java_hash()), key)?;
        self.0.after_access(e);
        Some(&self.0.arena[e].value)
    }

    /// The value without the access.
    pub fn peek(&self, key: &K) -> Option<&V> {
        self.0.get(key)
    }
}

impl<K, V> Deref for LinkedHashMap<K, V> {
    type Target = HashMap<K, V>;

    fn deref(&self) -> &HashMap<K, V> {
        &self.0
    }
}

impl<K, V> DerefMut for LinkedHashMap<K, V> {
    fn deref_mut(&mut self) -> &mut HashMap<K, V> {
        &mut self.0
    }
}

/// `java.util.HashSet`: the keys of a `HashMap`.
pub struct HashSet<K> {
    map: HashMap<K, ()>,
}

impl<K: JavaHash> Default for HashSet<K> {
    fn default() -> Self {
        HashSet::new()
    }
}

impl<K: JavaHash> HashSet<K> {
    pub fn new() -> HashSet<K> {
        HashSet { map: HashMap::new() }
    }

    pub fn with_capacity(initial_capacity: i32) -> HashSet<K> {
        HashSet { map: HashMap::with_capacity(initial_capacity) }
    }

    pub fn with_capacity_and_load_factor(initial_capacity: i32, load_factor: f32) -> HashSet<K> {
        HashSet { map: HashMap::with_capacity_and_load_factor(initial_capacity, load_factor) }
    }

    /// `HashSet.newHashSet(numElements)`.
    pub fn with_expected_size(elements: i32) -> HashSet<K> {
        HashSet { map: HashMap::with_expected_size(elements) }
    }

    /// `new HashSet<>(collection)`: sized as `newHashSet` for the collection's size, 12 at least, then
    /// each element added.
    pub fn from_collection<I>(elements: I) -> HashSet<K>
    where
        I: IntoIterator<Item = K>,
        I::IntoIter: ExactSizeIterator,
    {
        let elements = elements.into_iter();
        let size = i32::try_from(elements.len()).expect("more elements than a Java set holds");
        let mut set = HashSet::with_expected_size(size.max(12));
        set.add_all(elements);
        set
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
        self.map.put(key, ()).is_none()
    }

    /// `addAll`: each element added in turn, with no sizing ahead.
    pub fn add_all(&mut self, elements: impl IntoIterator<Item = K>) {
        for k in elements {
            self.add(k);
        }
    }

    pub fn remove(&mut self, key: &K) -> bool {
        self.map.remove(key).is_some()
    }

    pub fn clear(&mut self) {
        self.map.clear();
    }

    /// `removeIf` and `Iterator.remove` (`HashMap::retain`).
    pub fn retain(&mut self, mut keep: impl FnMut(&K) -> bool) {
        self.map.retain(|k, _| keep(k));
    }

    pub fn iter(&self) -> impl Iterator<Item = &K> {
        self.map.keys()
    }
}

/// `java.util.LinkedHashSet`: a `HashSet` in insertion order.
pub struct LinkedHashSet<K>(HashSet<K>);

impl<K: JavaHash> Default for LinkedHashSet<K> {
    fn default() -> Self {
        LinkedHashSet::new()
    }
}

impl<K: JavaHash> LinkedHashSet<K> {
    fn linked(map: LinkedHashMap<K, ()>) -> LinkedHashSet<K> {
        LinkedHashSet(HashSet { map: map.0 })
    }

    pub fn new() -> LinkedHashSet<K> {
        LinkedHashSet::with_capacity(16)
    }

    pub fn with_capacity(initial_capacity: i32) -> LinkedHashSet<K> {
        LinkedHashSet::linked(LinkedHashMap::with_capacity(initial_capacity))
    }

    pub fn with_capacity_and_load_factor(initial_capacity: i32, load_factor: f32) -> LinkedHashSet<K> {
        LinkedHashSet::linked(LinkedHashMap::with_capacity_and_load_factor(initial_capacity, load_factor))
    }

    /// `LinkedHashSet.newLinkedHashSet(numElements)`.
    pub fn with_expected_size(elements: i32) -> LinkedHashSet<K> {
        LinkedHashSet::linked(LinkedHashMap::with_expected_size(elements))
    }

    /// `new LinkedHashSet<>(collection)`: sized as `HashSet::from_collection` sizes its set.
    pub fn from_collection<I>(elements: I) -> LinkedHashSet<K>
    where
        I: IntoIterator<Item = K>,
        I::IntoIter: ExactSizeIterator,
    {
        let elements = elements.into_iter();
        let size = i32::try_from(elements.len()).expect("more elements than a Java set holds");
        let mut set = LinkedHashSet::with_expected_size(size.max(12));
        set.add_all(elements);
        set
    }
}

impl<K> Deref for LinkedHashSet<K> {
    type Target = HashSet<K>;

    fn deref(&self) -> &HashSet<K> {
        &self.0
    }
}

impl<K> DerefMut for LinkedHashSet<K> {
    fn deref_mut(&mut self) -> &mut HashSet<K> {
        &mut self.0
    }
}
