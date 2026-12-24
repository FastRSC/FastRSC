//! Sets, Maps and a script's objects (`{a: 1}`): objects with a home (obj.rs), each equal only to itself. Its entries keep the order their keys were
//! first added in. Two keys are one where JavaScript's SameValueZero says so (`same` with `zero`): numbers by value,
//! NaN one key and the zeros one, texts by their content, defs by kind and id, Ticks by their tick, and lists, things
//! seen, commands, Sets and Maps each by itself.
//!
//! Its entries lie in order, its keys and, for a Map, their values beside them; a deleted one stays in its place, dead,
//! until the entries are packed again, which they are not while a for…of goes through them, so that one goes on where
//! it was as JavaScript's does. Beside them an index finds a key in steps that do not grow with how many there are: a
//! table of two slots or more an entry, a power of two, probed in order from where the key's hash points. A slot holds
//! an entry's place and the top half of its key's hash, so a key is compared whole only where its hash's top half is
//! the one sought; a deleted entry's slot is a tombstone. The hash is SipHash-1-3 keyed with the process's own key,
//! drawn from the system's randomness where there is one (`state`): a script can neither choose keys whose hashes
//! collide nor learn which did, since what it is charged and the order it reads entries in are the same whatever the
//! hashes.
//!
//! A script's object is a Map of text keys, its fields, while it has a shape (shape.rs) without the index: the shape
//! finds a field among its few. It takes the index, and has no shape from then on, once a field is deleted, added by a
//! computed key, or past `MAX_SHAPED` (`unshape`).

use crate::api::{ITEM_BYTES, SLOT_BYTES};
use crate::program::Program;
use crate::shape::Shape;
use crate::value::{Heap, Value, same, serial_of, str_of};
use std::hash::{BuildHasher, Hasher, RandomState};
use std::rc::Rc;
use std::sync::OnceLock;

/// A slot of an entry deleted: probed past, never the end of a probe.
const TOMB: u64 = u64::MAX;

/// The deleted places a Set or Map keeps, at most, beside as many as its entries (`wants_pack`).
const DEAD_MIN: usize = 8;

/// A Set's or Map's entries and index.
pub struct CollData<P> {
    pub(crate) map: bool,
    /// A script's object: a Map of text keys.
    pub(crate) obj: bool,
    /// An object's shape, while it has one: its fields' names in its keys' order, and no index.
    pub(crate) shape: Option<Rc<Shape>>,
    pub(crate) keys: Vec<Value<P>>,
    /// A Map's values, by their keys' places; none for a Set.
    pub(crate) vals: Vec<Value<P>>,
    /// Each entry's: deleted.
    pub(crate) dead: Vec<bool>,
    /// The entries not deleted.
    pub(crate) live: usize,
    pub(crate) table: Vec<u64>,
    /// The index's tombstones.
    pub(crate) tombs: usize,
}

impl<P: Clone> Clone for CollData<P> {
    fn clone(&self) -> Self {
        CollData {
            map: self.map,
            obj: self.obj,
            shape: self.shape.clone(),
            keys: self.keys.clone(),
            vals: self.vals.clone(),
            dead: self.dead.clone(),
            live: self.live,
            table: self.table.clone(),
            tombs: self.tombs,
        }
    }
}

/// The slots of an index for `n` entries: none for none, else a power of two at least twice `n`.
#[inline]
pub(crate) fn slots_for(n: usize) -> usize {
    if n == 0 { 0 } else { (2 * n).next_power_of_two() }
}

/// The keyed hash, its key drawn once a process from the system's randomness (std's `RandomState`; a page's
/// WebAssembly has none, and its key is then a constant: only its own scripts run there).
pub(crate) fn state() -> &'static RandomState {
    static STATE: OnceLock<RandomState> = OnceLock::new();
    STATE.get_or_init(RandomState::new)
}

/// A text key's hash (`hash`'s): a program's texts have theirs made once (`Program::str_hash`).
pub(crate) fn text_hash(s: &str) -> u64 {
    let mut h = state().build_hasher();
    h.write_u8(7);
    h.write(s.as_bytes());
    h.finish()
}

/// A key's hash: the same for two keys `same` with `zero` holds for.
pub(crate) fn hash<P>(prog: &Program, heap: &Heap<P>, v: &Value<P>) -> u64 {
    let mut h = state().build_hasher();
    match v {
        Value::Undef => h.write_u8(0),
        Value::Null => h.write_u8(1),
        Value::Bool(b) => h.write_u8(2 + *b as u8),
        // SameValueZero: -0 is 0, and every NaN one.
        Value::Num(n) | Value::Tick(n, _) => {
            h.write_u8(if matches!(v, Value::Num(_)) { 4 } else { 5 });
            let n = if *n == 0.0 {
                0.0
            } else if n.is_nan() {
                f64::NAN
            } else {
                *n
            };
            h.write_u64(n.to_bits());
        }
        Value::Def { kind, id } => {
            h.write_u8(6);
            h.write_u64(((*kind as u64) << 32) | *id as u32 as u64);
        }
        Value::Mem { kind, run, id } => {
            h.write_u8(9);
            h.write_u64(((*kind as u64) << 56) ^ ((*run as u64) << 24) ^ *id as u64);
        }
        Value::Req(r) => {
            h.write_u8(10);
            h.write_usize(std::rc::Rc::as_ptr(r) as usize);
        }
        Value::Lit(i) => return prog.str_hash(*i),
        Value::Sym { set, id } => return set.hash(*id),
        Value::Text { .. } | Value::Kept(_) => return text_hash(str_of(prog, heap, v).expect("text")),
        _ => {
            h.write_u8(8);
            h.write_u32(serial_of(heap, v).expect("an object"));
        }
    }
    h.finish()
}

/// The entry `is` holds for, Ok; else Err, the free slot where the key would go: the first tombstone met, else the
/// empty slot that ended the probe. The index is at most half full, tombstones and all, so the probe ends.
#[inline]
fn probe(table: &[u64], h: u64, mut is: impl FnMut(usize) -> bool) -> Result<usize, usize> {
    if table.is_empty() {
        return Err(0);
    }
    let mask = table.len() - 1;
    let tag = h >> 32;
    let mut at = h as usize & mask;
    let mut free = None;
    loop {
        let slot = table[at];
        if slot == 0 {
            return Err(free.unwrap_or(at));
        }
        if slot == TOMB {
            free.get_or_insert(at);
        } else if slot >> 32 == tag && is((slot as u32 - 1) as usize) {
            return Ok((slot as u32 - 1) as usize);
        }
        at = (at + 1) & mask;
    }
}

/// Where in the index entry `i`, of hash `h`, is.
fn slot_of(table: &[u64], h: u64, i: usize) -> usize {
    let mask = table.len() - 1;
    let want = (h >> 32 << 32) | (i as u64 + 1);
    let mut at = h as usize & mask;
    while table[at] != want {
        at = (at + 1) & mask;
    }
    at
}

impl<P: Clone> CollData<P> {
    pub(crate) fn new(map: bool) -> Self {
        CollData {
            map,
            obj: false,
            shape: None,
            keys: Vec::new(),
            vals: Vec::new(),
            dead: Vec::new(),
            live: 0,
            table: Vec::new(),
            tombs: 0,
        }
    }

    /// A script's object of no fields, of the empty shape.
    pub(crate) fn new_obj() -> Self {
        CollData { obj: true, shape: Some(Shape::empty()), ..CollData::new(true) }
    }

    /// An object of no fields with room for `n`.
    pub(crate) fn new_obj_for(n: usize) -> Self {
        let mut c = CollData::new_obj();
        c.keys.reserve_exact(n);
        c.vals.reserve_exact(n);
        c.dead.reserve_exact(n);
        c
    }

    /// Field `key`, of hash `h`, added after the others, its object's shape `next`, which is its shape's with it.
    pub(crate) fn push_field(&mut self, key: Value<P>, val: Value<P>, next: Rc<Shape>) -> usize {
        self.shape = Some(next);
        self.keys.push(key);
        self.vals.push(val);
        self.dead.push(false);
        self.live += 1;
        self.keys.len() - 1
    }

    /// The last field, added by `push_field`, taken back: the object of shape `was` again.
    pub(crate) fn pop_field(&mut self, was: Rc<Shape>) {
        self.shape = Some(was);
        self.keys.pop();
        self.vals.pop();
        self.dead.pop();
        self.live -= 1;
    }

    /// The object without its shape, found by its index from now on: the shape it had.
    pub(crate) fn unshape(&mut self, prog: &Program, heap: &Heap<P>) -> Rc<Shape> {
        let was = self.shape.take().expect("a shape");
        self.rebuild(prog, heap, false);
        was
    }

    /// The object of shape `was` again, its index dropped: as it was before `unshape`.
    pub(crate) fn reshape(&mut self, was: Rc<Shape>) {
        self.shape = Some(was);
        self.table = Vec::new();
        self.tombs = 0;
    }

    /// The entries' places, dead ones too: what a for…of goes through.
    #[inline]
    pub(crate) fn places(&self) -> usize {
        self.keys.len()
    }

    /// Where `key`, of hash `h`, is among the entries.
    #[inline]
    pub(crate) fn find(&self, prog: &Program, heap: &Heap<P>, key: &Value<P>, h: u64) -> Option<usize> {
        if let Some(s) = &self.shape {
            return s.find(h, |i| same(prog, heap, &self.keys[i], key, true));
        }
        probe(&self.table, h, |i| same(prog, heap, &self.keys[i], key, true)).ok()
    }

    /// Its deleted places have come to its entries' number: packed away (`rebuild`), so that what goes through its
    /// places goes through twice its entries at most, and the pack's work is spread over the deletes since the last.
    #[inline]
    pub(crate) fn wants_pack(&self) -> bool {
        let dead = self.keys.len() - self.live;
        dead >= DEAD_MIN && dead >= self.live
    }

    /// The index has no room for one entry more: at most half its slots hold an entry or a tombstone.
    pub(crate) fn grows(&self) -> bool {
        2 * (self.live + self.tombs + 1) > self.table.len()
    }

    /// The index made again for the entries, with room for half as many again: it is made again only once as many
    /// more are added, so that what making it costs is spread over them. Dead entries packed away where `pack`.
    pub(crate) fn rebuild(&mut self, prog: &Program, heap: &Heap<P>, pack: bool) {
        if pack && self.live < self.keys.len() {
            let mut k = 0;
            for i in 0..self.keys.len() {
                if !self.dead[i] {
                    self.keys.swap(k, i);
                    if self.map {
                        self.vals.swap(k, i);
                    }
                    k += 1;
                }
            }
            self.keys.truncate(k);
            if self.map {
                self.vals.truncate(k);
            }
            self.dead.clear();
            self.dead.resize(k, false);
        }
        self.table.clear();
        self.table.resize(slots_for(self.live + 1 + self.live / 2), 0);
        self.tombs = 0;
        for i in 0..self.keys.len() {
            if !self.dead[i] {
                let h = hash(prog, heap, &self.keys[i]);
                let at = probe(&self.table, h, |_| false).expect_err("a free slot");
                self.table[at] = (h >> 32 << 32) | (i as u64 + 1);
            }
        }
    }

    /// `key` added with `val` (a Set's none): Ok its place where it was there already, its value set; else Err the
    /// new entry's place and the slot it took and what that held. The index has room (`grows`).
    pub(crate) fn put(
        &mut self,
        prog: &Program,
        heap: &Heap<P>,
        key: Value<P>,
        val: Value<P>,
        h: u64,
    ) -> Result<usize, (usize, usize, u64)> {
        match probe(&self.table, h, |i| same(prog, heap, &self.keys[i], &key, true)) {
            Ok(i) => {
                if self.map {
                    self.vals[i] = val;
                }
                Ok(i)
            }
            Err(at) => {
                let i = self.keys.len();
                let was = self.table[at];
                if was == TOMB {
                    self.tombs -= 1;
                }
                self.table[at] = (h >> 32 << 32) | (i as u64 + 1);
                // -0 is kept as 0, as JavaScript's Set and Map keep it.
                self.keys.push(match key {
                    Value::Num(0.0) => Value::Num(0.0),
                    k => k,
                });
                if self.map {
                    self.vals.push(val);
                }
                self.dead.push(false);
                self.live += 1;
                Err((i, at, was))
            }
        }
    }

    /// The last entry, added by `put` at slot `at` that held `was`, taken back.
    pub(crate) fn unput(&mut self, at: usize, was: u64) {
        self.keys.pop();
        if self.map {
            self.vals.pop();
        }
        self.dead.pop();
        self.live -= 1;
        self.table[at] = was;
        if was == TOMB {
            self.tombs += 1;
        }
    }

    /// Entry `i`, of hash `h`, deleted: its key and value as they were, and the slot it had.
    pub(crate) fn delete(&mut self, i: usize, h: u64) -> (Value<P>, Value<P>, usize) {
        let at = slot_of(&self.table, h, i);
        self.table[at] = TOMB;
        self.tombs += 1;
        self.dead[i] = true;
        self.live -= 1;
        let k = std::mem::replace(&mut self.keys[i], Value::Undef);
        let v = if self.map { std::mem::replace(&mut self.vals[i], Value::Undef) } else { Value::Undef };
        (k, v, at)
    }

    /// Entry `i`, deleted from slot `at`, as it was.
    pub(crate) fn undelete(&mut self, i: usize, at: usize, key: Value<P>, val: Value<P>, h: u64) {
        self.table[at] = (h >> 32 << 32) | (i as u64 + 1);
        self.tombs -= 1;
        self.dead[i] = false;
        self.live += 1;
        self.keys[i] = key;
        if self.map {
            self.vals[i] = val;
        }
    }

    /// What it takes beyond its entries' own (`obj::extra`), as api.rs's `MAX_MADE` and `MAX_KEPT` count it: its
    /// keys, a Map's values, and its index.
    pub(crate) fn bytes(&self) -> u64 {
        let items = if self.map { 2 * self.keys.len() } else { self.keys.len() };
        ITEM_BYTES as u64 * items as u64 + SLOT_BYTES as u64 * self.table.len() as u64
    }
}
