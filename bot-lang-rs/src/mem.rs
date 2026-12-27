//! Memory that outlives a bot's run, and its one format.
//!
//! `bot.memory` and `bot.worldMemory` are stores of live objects (store.rs), saved by object (`Image`): each object a
//! record of its items, an object among them by its id (`Obj::pid`), so that objects that hold each other, or the same
//! one, do so again once loaded; the root's id is `ROOT_PID`. `bot.userMemory` (the user's, on every world) holds
//! values copied in and out (`Kv`), each a graph of its own (`encode`): an object met again is a reference back to its
//! first place.
use crate::api::{MAX_SHARED, MAX_SHARED_VALUE};
use crate::coll::{self, CollData};
use crate::obj::{Data, Obj, extra, item_bytes};
use crate::program::Program;
use crate::store::{ROOT_PID, Store, Table, WORLD};
use crate::value::{Heap, Items, Value, items_of, str_of};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::rc::Rc;

pub(crate) const UNDEF: u8 = 0;
pub(crate) const NULL: u8 = 1;
pub(crate) const FALSE: u8 = 2;
pub(crate) const TRUE: u8 = 3;
pub(crate) const NUM: u8 = 4;
pub(crate) const TEXT: u8 = 5;
pub(crate) const DEF: u8 = 6;
pub(crate) const LIST: u8 = 7;
pub(crate) const SET: u8 = 8;
pub(crate) const MAP: u8 = 9;
pub(crate) const REF: u8 = 10;
/// A script's object with a shape (coll.rs): its fields, key and value, in the order they were added.
pub(crate) const OBJ: u8 = 11;
/// A script's object found by its index.
pub(crate) const OBJ_TABLE: u8 = 12;

/// Whether an object of `tag` holds its items in pairs: key, value.
#[inline]
pub(crate) fn paired(tag: u8) -> bool {
    matches!(tag, MAP | OBJ | OBJ_TABLE)
}

/// Why `v` cannot be in memory: a moment, something seen, a command, memory itself or a request; None when it can.
pub(crate) fn refused<P>(v: &Value<P>) -> Option<&'static str> {
    match v {
        Value::Tick(..) => Some("A Tick cannot be kept in memory: keep a number of ticks."),
        Value::Handle { .. } => Some("Something seen cannot be kept in memory: keep its id or its place."),
        Value::Cmd(_) | Value::KeptCmd(_) => Some("An action cannot be kept in memory."),
        Value::Mem { .. } | Value::Req(_) => Some("Memory cannot hold bot.userMemory or a request."),
        _ => None,
    }
}

pub(crate) fn put_var(out: &mut Vec<u8>, mut n: u64) {
    while n >= 0x80 {
        out.push(n as u8 | 0x80);
        n >>= 7;
    }
    out.push(n as u8);
}

pub(crate) fn get_var(b: &[u8], at: &mut usize) -> Option<u64> {
    let mut n = 0u64;
    for shift in (0..64).step_by(7) {
        let x = *b.get(*at)?;
        *at += 1;
        n |= ((x & 0x7f) as u64) << shift;
        if x < 0x80 {
            return Some(n);
        }
    }
    None
}

/// A value's scalar, as both formats write it: false for an object.
fn put_scalar<P>(out: &mut Vec<u8>, prog: &Program, heap: &Heap<P>, v: &Value<P>) -> bool {
    match v {
        Value::Undef => out.push(UNDEF),
        Value::Null => out.push(NULL),
        Value::Bool(false) => out.push(FALSE),
        Value::Bool(true) => out.push(TRUE),
        Value::Num(n) => {
            out.push(NUM);
            out.extend_from_slice(&n.to_le_bytes());
        }
        Value::Def { kind, id } => {
            out.push(DEF);
            out.push(*kind);
            put_var(out, *id as i64 as u64);
        }
        Value::Lit(_) | Value::Sym { .. } | Value::Text { .. } | Value::Kept(_) => {
            let s = str_of(prog, heap, v).expect("text");
            out.push(TEXT);
            put_var(out, s.len() as u64);
            out.extend_from_slice(s.as_bytes());
        }
        _ => return false,
    }
    true
}

/// A scalar read back from `b` at `at`, past it; None for an object's tag or bytes that are not the format.
pub(crate) fn get_scalar<P>(b: &[u8], at: &mut usize) -> Option<Option<Value<P>>> {
    let tag = *b.get(*at)?;
    *at += 1;
    Some(Some(match tag {
        UNDEF => Value::Undef,
        NULL => Value::Null,
        FALSE => Value::Bool(false),
        TRUE => Value::Bool(true),
        NUM => {
            let n = f64::from_le_bytes(b.get(*at..*at + 8)?.try_into().ok()?);
            *at += 8;
            Value::Num(n)
        }
        DEF => {
            let kind = *b.get(*at)?;
            *at += 1;
            Value::Def { kind, id: get_var(b, at)? as i64 as i32 }
        }
        TEXT => {
            let n = get_var(b, at)? as usize;
            let s = std::str::from_utf8(b.get(*at..at.checked_add(n)?)?).ok()?;
            *at += n;
            Value::Kept(Rc::new(s.to_owned()))
        }
        _ => {
            *at -= 1;
            return Some(None);
        }
    }))
}

/// An object as the formats tell it apart: a list of the tick's heap without a home yet, or an object with one.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum ObjKey {
    Rec(u32),
    Obj(usize),
}

fn key_of<P>(heap: &Heap<P>, v: &Value<P>) -> Option<ObjKey> {
    match v {
        Value::List(i) => match &heap.recs[*i as usize].home {
            Some(o) => Some(ObjKey::Obj(Rc::as_ptr(o) as usize)),
            None => Some(ObjKey::Rec(*i)),
        },
        Value::Obj(o) => Some(ObjKey::Obj(Rc::as_ptr(o) as usize)),
        _ => None,
    }
}

/// A Set's, a Map's or a script's object's tag.
pub(crate) fn coll_tag<P>(c: &CollData<P>) -> u8 {
    match (c.obj, c.shape.is_some(), c.map) {
        (true, true, _) => OBJ,
        (true, false, _) => OBJ_TABLE,
        (false, _, true) => MAP,
        (false, _, false) => SET,
    }
}

/// An object's tag and its items, a Map's as key, value, key, value.
fn items<P: Clone>(prog: &Program, heap: &Heap<P>, v: &Value<P>) -> (u8, Vec<Value<P>>) {
    if let Value::Obj(o) = v
        && let Data::Coll(c) = &*o.data.borrow()
    {
        let live = c.keys.iter().enumerate().filter(|(i, _)| !c.dead[*i]);
        return if c.map {
            (coll_tag(c), live.flat_map(|(i, k)| [k.clone(), c.vals[i].clone()]).collect())
        } else {
            (SET, live.map(|(_, k)| k.clone()).collect())
        };
    }
    let Some(list) = items_of(prog, heap, v) else { unreachable!("an object") };
    let mut out = Vec::with_capacity(list.len());
    match list {
        Items::Heap(xs) => out.extend(xs.iter().cloned()),
        l => l.onto(&mut out),
    }
    (LIST, out)
}

/// What a copy into or out of memory went through: its values, of them its texts and its objects, and its bytes as
/// saved. What it costs (`memrun.rs`).
#[derive(Clone, Copy, Default, Debug)]
pub(crate) struct Copied {
    pub values: u32,
    pub texts: u32,
    pub objects: u32,
    pub bytes: usize,
}

impl Copied {
    fn value<P>(&mut self, v: &Value<P>) {
        self.values += 1;
        self.texts += matches!(v, Value::Lit(_) | Value::Sym { .. } | Value::Text { .. } | Value::Kept(_)) as u32;
    }
}

/// Why a value was not encoded.
pub(crate) enum Unwritten {
    /// It holds what memory cannot (`refused`).
    Refused(&'static str),
    /// It is longer than the limit given.
    TooBig,
}

/// A value written whole, into `out` in place of what it held: each object at its first place, a `REF` to its number
/// (in order of first places) after.
/// The values it holds gone through in steps of their own, however deep; `limit` bytes at most. With what it went
/// through.
pub(crate) fn encode<P: Clone>(
    out: &mut Vec<u8>,
    prog: &Program,
    heap: &Heap<P>,
    v: &Value<P>,
    limit: usize,
) -> Result<Copied, Unwritten> {
    out.clear();
    let mut copied = Copied::default();
    if put_scalar(out, prog, heap, v) {
        copied.value(v);
        copied.bytes = out.len();
        return if out.len() > limit { Err(Unwritten::TooBig) } else { Ok(copied) };
    }
    let mut seen: HashMap<ObjKey, u64> = HashMap::new();
    let mut todo = vec![v.clone()];
    while let Some(x) = todo.pop() {
        copied.value(&x);
        if let Some(why) = refused(&x) {
            return Err(Unwritten::Refused(why));
        }
        if !put_scalar(out, prog, heap, &x) {
            let k = key_of(heap, &x).expect("an object");
            if let Some(n) = seen.get(&k) {
                out.push(REF);
                put_var(out, *n);
            } else {
                seen.insert(k, seen.len() as u64);
                let (tag, xs) = items(prog, heap, &x);
                out.push(tag);
                put_var(out, if paired(tag) { xs.len() / 2 } else { xs.len() } as u64);
                todo.extend(xs.into_iter().rev());
            }
        }
        if out.len() > limit {
            return Err(Unwritten::TooBig);
        }
    }
    copied.objects = seen.len() as u32;
    copied.bytes = out.len();
    Ok(copied)
}

/// An object being read: how many values it still takes, and a Map's key read before its value.
struct Open<P> {
    o: Rc<Obj<P>>,
    left: u64,
    key: Option<Value<P>>,
}

/// `v` put in the object being read as its next value: a list's item, a Set's key, a Map's or an object's key or
/// value. None for an object's key that is no text.
fn add<P: Clone>(prog: &Program, heap: &Heap<P>, top: &mut Open<P>, v: Value<P>) -> Option<()> {
    top.left -= 1;
    let mut data = top.o.data.borrow_mut();
    match &mut *data {
        Data::List(items) => items.push_back(v),
        Data::Coll(c) => {
            let (key, val) = if c.map {
                match top.key.take() {
                    None => {
                        top.key = Some(v);
                        return Some(());
                    }
                    Some(k) => (k, v),
                }
            } else {
                (v, Value::Undef)
            };
            let h = coll::hash(prog, heap, &key);
            if c.obj {
                let text = str_of(prog, heap, &key)?;
                if c.find(prog, heap, &key, h).is_some() {
                    return None;
                }
                if let Some(s) = &c.shape {
                    match s.with(text, h) {
                        Some(next) => {
                            c.push_field(key, val, next);
                            return Some(());
                        }
                        None => {
                            c.unshape(prog, heap);
                        }
                    }
                }
            }
            if c.grows() {
                c.rebuild(prog, heap, true);
            }
            let _ = c.put(prog, heap, key, val, h);
        }
    }
    Some(())
}

/// An empty object of record tag `tag`; None for a tag of no object.
fn empty_of<P: Clone>(tag: u8) -> Option<Data<P>> {
    Some(match tag {
        LIST => Data::List(VecDeque::new()),
        SET => Data::Coll(CollData::new(false)),
        MAP => Data::Coll(CollData::new(true)),
        OBJ => Data::Coll(CollData::new_obj()),
        OBJ_TABLE => Data::Coll(CollData { shape: None, ..CollData::new_obj() }),
        _ => return None,
    })
}

/// An object of record tag `tag` holding `items` (a Map's and an object's key, value, key, value), made as a load
/// makes it (`build`), and what it takes as `count` counts it. None where a load would refuse it: an object's key that
/// is no text, a key twice.
pub(crate) fn data_of<P: Clone>(
    prog: &Program,
    heap: &Heap<P>,
    tag: u8,
    items: Vec<Value<P>>,
) -> Option<(Data<P>, u64)> {
    let o = Obj::new(0, empty_of(tag)?, 0);
    let mut open = Open { o: o.clone(), left: items.len() as u64, key: None };
    for v in items {
        add(prog, heap, &mut open, v)?;
    }
    if open.key.is_some() {
        return None;
    }
    count(prog, heap, &o);
    let data = std::mem::replace(&mut *o.data.borrow_mut(), Data::List(VecDeque::new()));
    Some((data, o.bytes.get()))
}

/// What object `o` takes, as obj.rs counts it, once read.
pub(crate) fn count<P: Clone>(prog: &Program, heap: &Heap<P>, o: &Obj<P>) {
    let bytes = match &*o.data.borrow() {
        Data::List(items) => items.iter().map(|x| item_bytes(prog, heap, x)).sum(),
        Data::Coll(c) => c.bytes() + c.keys.iter().chain(&c.vals).map(|x| extra(prog, heap, x)).sum::<u64>(),
    };
    o.bytes.set(crate::api::OBJ_BYTES as u64 + bytes);
}

/// The objects a read made, by their number, and those still open, innermost last.
struct Reading<P> {
    made: Vec<Rc<Obj<P>>>,
    open: Vec<Open<P>>,
    copied: Copied,
}

impl<P: Clone> Reading<P> {
    /// The value at `at` in `b`, past it: an object's header makes it, opened for its items; a `REF` is `refer`'s.
    fn read(
        &mut self,
        heap: &mut Heap<P>,
        b: &[u8],
        at: &mut usize,
        refer: &mut impl FnMut(&mut Heap<P>, u64, &[Rc<Obj<P>>]) -> Option<Rc<Obj<P>>>,
    ) -> Option<Value<P>> {
        if let Some(v) = get_scalar(b, at)? {
            self.copied.value(&v);
            return Some(v);
        }
        self.copied.values += 1;
        let tag = b[*at];
        *at += 1;
        let n = get_var(b, at)?;
        if tag == REF {
            return Some(Value::Obj(refer(heap, n, &self.made)?));
        }
        let o = self.made_of(heap, tag)?;
        let left = if paired(tag) { n.checked_mul(2)? } else { n };
        if tag == LIST {
            // Its items are in the bytes left, one or more each.
            let Data::List(items) = &mut *o.data.borrow_mut() else { unreachable!("a list") };
            items.reserve(left.min((b.len() - *at) as u64) as usize);
        }
        if left > 0 {
            self.open.push(Open { o: o.clone(), left, key: None });
        }
        Some(Value::Obj(o))
    }

    fn made_of(&mut self, heap: &mut Heap<P>, tag: u8) -> Option<Rc<Obj<P>>> {
        let o = Obj::new(heap.next_serial(), empty_of(tag)?, 0);
        heap.born.push(o.clone());
        self.made.push(o.clone());
        Some(o)
    }

    /// Values read into the open objects until none is open.
    fn fill(
        &mut self,
        prog: &Program,
        heap: &mut Heap<P>,
        b: &[u8],
        at: &mut usize,
        refer: &mut impl FnMut(&mut Heap<P>, u64, &[Rc<Obj<P>>]) -> Option<Rc<Obj<P>>>,
    ) -> Option<()> {
        while let Some(k) = self.open.len().checked_sub(1) {
            let v = self.read(heap, b, at, refer)?;
            // An object just opened is the value of the one open before it; its own items come next.
            add(prog, heap, &mut self.open[k], v)?;
            if self.open[k].left == 0 {
                self.open.remove(k);
            }
        }
        Some(())
    }
}

/// A value read back from `encode`'s bytes: its objects new, of the tick (`Heap::born`), each made once however many
/// places hold it, in steps of their own however deep. None for bytes that are not the format.
pub(crate) fn decode<P: Clone>(prog: &Program, heap: &mut Heap<P>, b: &[u8]) -> Option<(Value<P>, Copied)> {
    let mut r = Reading { made: Vec::new(), open: Vec::new(), copied: Copied::default() };
    let mut at = 0;
    let mut refer = |_: &mut Heap<P>, n: u64, made: &[Rc<Obj<P>>]| made.get(n as usize).cloned();
    let first = r.read(heap, b, &mut at, &mut refer)?;
    r.fill(prog, heap, b, &mut at, &mut refer)?;
    if at != b.len() {
        return None;
    }
    for o in &r.made {
        count(prog, heap, o);
    }
    r.copied.objects = r.made.len() as u32;
    r.copied.bytes = b.len();
    Some((first, r.copied))
}

/// A key of memory: its text, shared by the places that hold it (the memory, its order, a tick's journal, a list of
/// keys made for a script) and with a script's own kept text where it came from one. Equal, hashed and ordered as its
/// text.
#[derive(Clone, Debug)]
pub struct Key(pub(crate) Rc<String>);

impl Key {
    pub fn new(s: &str) -> Self {
        Key(Rc::new(s.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl PartialEq for Key {
    fn eq(&self, o: &Self) -> bool {
        self.as_str() == o.as_str()
    }
}

impl Eq for Key {}

impl PartialOrd for Key {
    fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(o))
    }
}

impl Ord for Key {
    fn cmp(&self, o: &Self) -> std::cmp::Ordering {
        self.as_str().cmp(o.as_str())
    }
}

impl std::hash::Hash for Key {
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
        self.as_str().hash(h)
    }
}

impl std::borrow::Borrow<str> for Key {
    fn borrow(&self) -> &str {
        self.as_str()
    }
}

impl std::ops::Deref for Key {
    type Target = str;

    fn deref(&self) -> &str {
        self.as_str()
    }
}

/// A value of shared memory, as a key holds it: a short one in place, a longer one shared.
#[derive(Clone)]
pub enum Val {
    Short(u8, [u8; SHORT]),
    Long(Rc<[u8]>),
}

/// The longest value held in place.
const SHORT: usize = 22;

impl Val {
    pub fn of(b: &[u8]) -> Val {
        if b.len() <= SHORT {
            let mut v = [0; SHORT];
            v[..b.len()].copy_from_slice(b);
            Val::Short(b.len() as u8, v)
        } else {
            Val::Long(Rc::from(b))
        }
    }
}

impl std::ops::Deref for Val {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        match self {
            Val::Short(n, v) => &v[..*n as usize],
            Val::Long(v) => v,
        }
    }
}

impl PartialEq for Val {
    fn eq(&self, o: &Self) -> bool {
        **self == **o
    }
}

impl std::fmt::Debug for Val {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        (**self).fmt(f)
    }
}

/// A key's hash, as coll.rs's of a text key.
fn hash_of(key: &str) -> u64 {
    coll::text_hash(key)
}

/// A key's value, with the key's hash.
#[derive(Clone, Debug)]
struct Entry {
    key: Key,
    h: u64,
    v: Val,
}

/// The values the user's bots share across worlds: copies, by text key, in the order the keys were added. A key is
/// found by its hash (SipHash keyed with the process's own key, as coll.rs's), so a script can choose no keys that
/// collide.
#[derive(Clone, Debug, Default)]
pub struct Kv {
    /// Each key's place in `entries`, by its hash.
    map: hashbrown::HashTable<u32>,
    /// The entries in the order added; None for one deleted.
    entries: Vec<Option<Entry>>,
    len: usize,
    bytes: usize,
}

impl Kv {
    pub fn get(&self, key: &str) -> Option<&[u8]> {
        self.find(key, hash_of(key)).map(|e| &e.v[..])
    }

    /// `get`, of a key of hash `h` (coll.rs `hash`).
    pub(crate) fn get_hashed(&self, key: &str, h: u64) -> Option<&Val> {
        self.find(key, h).map(|e| &e.v)
    }

    fn at(&self, key: &str, h: u64) -> Option<usize> {
        let entries = &self.entries;
        self.map
            .find(h, |&i| entries[i as usize].as_ref().is_some_and(|e| e.h == h && e.key.as_str() == key))
            .map(|&i| i as usize)
    }

    fn find(&self, key: &str, h: u64) -> Option<&Entry> {
        self.at(key, h).and_then(|i| self.entries[i].as_ref())
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// What it takes: each key's bytes and its value's.
    pub fn bytes(&self) -> usize {
        self.bytes
    }

    /// Its keys and values, in the order the keys were added.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &[u8])> {
        self.entries.iter().flatten().map(|e| (e.key.as_str(), &e.v[..]))
    }

    /// Its keys, in the order added.
    pub fn keys(&self) -> impl Iterator<Item = &Key> {
        self.entries.iter().flatten().map(|e| &e.key)
    }

    /// `key` given `v`, None to delete it: what it held.
    pub fn put(&mut self, key: &str, v: Option<&[u8]>) -> Option<Val> {
        let h = hash_of(key);
        match v {
            Some(v) => {
                let v = Val::of(v);
                self.bytes += key.len() + v.len();
                if let Some(i) = self.at(key, h) {
                    let e = self.entries[i].as_mut().expect("there");
                    let before = std::mem::replace(&mut e.v, v);
                    self.bytes -= key.len() + before.len();
                    return Some(before);
                }
                self.add(Key::new(key), h, v);
                None
            }
            None => self.remove(key, h).map(|e| e.v),
        }
    }

    /// A key it does not hold, of hash `h`, with its value, last.
    fn add(&mut self, key: Key, h: u64, v: Val) {
        let i = self.entries.len() as u32;
        self.entries.push(Some(Entry { key, h, v }));
        let entries = &self.entries;
        self.map.insert_unique(h, i, |&j| entries[j as usize].as_ref().expect("live").h);
        self.len += 1;
    }

    /// Key `key` of hash `h` taken out, where it holds it: its entries packed once half are gone.
    fn remove(&mut self, key: &str, h: u64) -> Option<Entry> {
        let i = self.at(key, h)?;
        let entries = &self.entries;
        let Ok(found) = self.map.find_entry(h, |&j| j as usize == i) else { unreachable!("indexed") };
        found.remove();
        let _ = entries;
        let e = self.entries[i].take().expect("there");
        self.bytes -= key.len() + e.v.len();
        self.len -= 1;
        if self.entries.len() > 8 && self.len * 2 < self.entries.len() {
            let live: Vec<Entry> = self.entries.drain(..).flatten().collect();
            self.map.clear();
            self.len = 0;
            for e in live {
                self.add(e.key, e.h, e.v);
            }
        }
        Some(e)
    }

    pub fn clear(&mut self) {
        *self = Kv::default();
    }

    /// What `op` of `key` with `args` (encoded values; a number to add) does: Ok what it answers and whether it took.
    pub(crate) fn change(
        &mut self,
        op: Op,
        (key, h): (&str, u64),
        args: &[&[u8]],
    ) -> Result<(bool, Answer), NotANumber> {
        if op == Op::Clear {
            self.clear();
            return Ok((true, Answer::Bool(true)));
        }
        debug_assert_eq!(h, hash_of(key));
        let at = self.at(key, h);
        let now = at.map(|i| &self.entries[i].as_ref().expect("live").v[..]);
        let mut num = [NUM; 9];
        let (mut was, mut sum) = (0.0, 0.0);
        let new: &[u8] = match op {
            Op::Delete => return Ok((true, Answer::Bool(self.remove(key, h).is_some()))),
            Op::Clear => unreachable!("cleared"),
            Op::Set | Op::GetAndSet => args[0],
            Op::CompareAndSet => {
                let same = match now {
                    Some(b) => b == args[0],
                    None => args[0] == [UNDEF],
                };
                if !same {
                    return Ok((true, Answer::Bool(false)));
                }
                args[1]
            }
            Op::GetAndAdd | Op::AddAndGet => {
                let n = num_of(Some(args[0])).ok_or(NotANumber)?;
                was = num_of(now).ok_or(NotANumber)?;
                sum = was + n;
                num[1..].copy_from_slice(&sum.to_le_bytes());
                &num
            }
            Op::SetIfAbsent => {
                if now.is_some() {
                    return Ok((true, Answer::Bool(false)));
                }
                args[0]
            }
        };
        let held = now.map_or(0, |v| key.len() + v.len());
        if self.bytes - held + key.len() + new.len() > MAX_SHARED as usize {
            let answer = match op {
                Op::GetAndSet => Answer::Bytes(now.map(Val::of)),
                Op::GetAndAdd | Op::AddAndGet => Answer::Num(was),
                _ => Answer::Bool(false),
            };
            return Ok((false, answer));
        }
        let before = self.put(key, Some(new));
        Ok((
            true,
            match op {
                Op::GetAndSet => Answer::Bytes(before),
                Op::GetAndAdd => Answer::Num(was),
                Op::AddAndGet => Answer::Num(sum),
                _ => Answer::Bool(true),
            },
        ))
    }
}

/// A change of a key of `bot.userMemory`, as a request asks for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Set,
    Delete,
    Clear,
    GetAndSet,
    CompareAndSet,
    GetAndAdd,
    AddAndGet,
    SetIfAbsent,
}

/// An `Op` done: whether it took effect (false only for a change past `MAX_SHARED`), and what it answers: the value
/// before, a number after, or whether it took.
#[derive(Clone, Debug, PartialEq)]
pub enum Answer {
    Bytes(Option<Val>),
    Bool(bool),
    Num(f64),
}

/// The number `b` holds, 0 for none; None for a value that is not a number.
fn num_of(b: Option<&[u8]>) -> Option<f64> {
    match b {
        None => Some(0.0),
        Some(b) if b.len() == 9 && b[0] == NUM => Some(f64::from_le_bytes(b[1..].try_into().ok()?)),
        Some(_) => None,
    }
}

/// Number `n` as memory's format writes it.
pub fn num_bytes(n: f64) -> [u8; 9] {
    let mut out = [NUM; 9];
    out[1..].copy_from_slice(&n.to_le_bytes());
    out
}

/// An add to a value that is not a number.
#[derive(Debug)]
pub struct NotANumber;

/// What `op` of `key` with `args` (encoded values; a number to add) does to `kv`: Ok what it answers and whether it
/// took.
pub fn apply(kv: &mut Kv, op: Op, key: &str, args: &[&[u8]]) -> Result<(bool, Answer), NotANumber> {
    kv.change(op, (key, hash_of(key)), args)
}

/// A request a tick made of `bot.userMemory`: sent at its end where it is not undone, done at the user's in the order
/// sent, and answered in `cell`.
pub struct UserRequest {
    pub op: Op,
    pub key: String,
    pub args: Vec<Rc<[u8]>>,
    pub cell: Rc<ReqCell>,
}

/// What a script holds of a request to `bot.userMemory`: its answer once done.
#[derive(Debug)]
pub struct ReqCell {
    pub(crate) answer: RefCell<Option<(bool, Answer)>>,
    /// What its answer may take, kept: a value of `MAX_SHARED_VALUE` at most for one that answers a value.
    pub(crate) holds: u32,
}

impl ReqCell {
    pub(crate) fn new(op: Op) -> Self {
        let holds = if op == Op::GetAndSet { MAX_SHARED_VALUE } else { 0 };
        ReqCell { answer: RefCell::new(None), holds }
    }

    /// The request done: whether it took, and what it answers.
    pub fn answer(&self, ok: bool, a: Answer) {
        *self.answer.borrow_mut() = Some((ok, a));
    }

    pub fn done(&self) -> bool {
        self.answer.borrow().is_some()
    }
}

/// A store as saved: each object's record by its id, the root's `ROOT_PID`, and the changes of its entries since its
/// record was written (`Change::Entries`), applied as it is read and folded into its record once they take as much.
#[derive(Clone, Default, Debug)]
pub struct Image {
    pub objs: BTreeMap<u32, Rc<[u8]>>,
    logs: BTreeMap<u32, Vec<u8>>,
}

/// An entry set, its key's slot and a Map's or object's value's after it.
const ENTRY_SET: u8 = 0;
/// An entry deleted, its key's slot after it.
const ENTRY_DELETE: u8 = 1;
/// A list's items changed (`put_list_edit`).
const LIST_EDIT: u8 = 2;

impl PartialEq for Image {
    fn eq(&self, o: &Self) -> bool {
        self.compacted().objs == o.compacted().objs
    }
}

/// A change of an object of a store's save.
#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    /// Its record, written whole.
    Whole(Rc<[u8]>),
    /// Gone from the store.
    Gone,
    /// Entries set and deleted, in order (`ENTRY_SET`, `ENTRY_DELETE`); a list's items changed (`LIST_EDIT`).
    Entries(Vec<u8>),
}

impl Image {
    /// The changes of a save made.
    pub fn apply(&mut self, save: Save) {
        for (id, c) in save.objs {
            match c {
                Change::Whole(v) => {
                    self.objs.insert(id, v);
                    self.logs.remove(&id);
                }
                Change::Gone => {
                    self.objs.remove(&id);
                    self.logs.remove(&id);
                }
                Change::Entries(ops) => {
                    let log = self.logs.entry(id).or_default();
                    log.extend_from_slice(&ops);
                    let base = self.objs.get(&id).map_or(0, |b| b.len());
                    if log.len() >= base.max(64) {
                        self.fold(id);
                    }
                }
            }
        }
    }

    /// Object `id`'s entry changes folded into its record.
    fn fold(&mut self, id: u32) {
        let Some(log) = self.logs.remove(&id) else { return };
        if let Some(rec) = self.objs.get(&id).and_then(|base| with_entries(base, &log)) {
            self.objs.insert(id, rec.into());
        }
    }

    /// Itself with every object's entry changes folded into its record.
    pub fn compacted(&self) -> std::borrow::Cow<'_, Image> {
        if self.logs.is_empty() {
            return std::borrow::Cow::Borrowed(self);
        }
        let mut img = self.clone();
        let ids: Vec<u32> = img.logs.keys().copied().collect();
        for id in ids {
            img.fold(id);
        }
        std::borrow::Cow::Owned(img)
    }

    /// What it takes saved.
    pub fn bytes(&self) -> usize {
        self.objs.values().map(|v| 4 + v.len()).sum::<usize>() + self.logs.values().map(Vec::len).sum::<usize>()
    }
}

/// Record `base` with the entry changes `log` applied: a key set again keeps its place, a new one goes last; a list's
/// edits in order. None for bytes that are not the format.
fn with_entries(base: &[u8], log: &[u8]) -> Option<Vec<u8>> {
    let tag = *base.first()?;
    if tag == LIST {
        return with_list_edits(base, log);
    }
    let pair = paired(tag);
    let mut at = 1;
    let n = get_var(base, &mut at)?;
    let mut entries: Vec<Option<(&[u8], &[u8])>> = Vec::new();
    let mut index: HashMap<&[u8], usize> = HashMap::new();
    for _ in 0..n {
        let k = slot(base, &mut at)?;
        let v = if pair { slot(base, &mut at)? } else { &[][..] };
        index.insert(k, entries.len());
        entries.push(Some((k, v)));
    }
    let mut at = 0;
    while at < log.len() {
        let op = log[at];
        at += 1;
        let k = slot(log, &mut at)?;
        match op {
            ENTRY_SET => {
                let v = if pair { slot(log, &mut at)? } else { &[][..] };
                match index.get(k) {
                    Some(&i) => entries[i] = Some((k, v)),
                    None => {
                        index.insert(k, entries.len());
                        entries.push(Some((k, v)));
                    }
                }
            }
            ENTRY_DELETE => {
                if let Some(i) = index.remove(k) {
                    entries[i] = None;
                }
            }
            _ => return None,
        }
    }
    let live: Vec<(&[u8], &[u8])> = entries.into_iter().flatten().collect();
    let mut out = vec![tag];
    put_var(&mut out, live.len() as u64);
    for (k, v) in live {
        out.extend_from_slice(k);
        out.extend_from_slice(v);
    }
    Some(out)
}

/// List record `base` with the edits `log` applied (`put_list_edit`). None for bytes that are not the format.
fn with_list_edits(base: &[u8], log: &[u8]) -> Option<Vec<u8>> {
    let mut at = 1;
    let n = get_var(base, &mut at)?;
    let mut items: std::collections::VecDeque<&[u8]> = std::collections::VecDeque::new();
    for _ in 0..n {
        items.push_back(slot(base, &mut at)?);
    }
    if at != base.len() {
        return None;
    }
    let mut at = 0;
    let count = |at: &mut usize| get_var(log, at).and_then(|n| usize::try_from(n).ok());
    while at < log.len() {
        if log[at] != LIST_EDIT {
            return None;
        }
        at += 1;
        let (lo, hi) = (count(&mut at)?, count(&mut at)?);
        if lo.checked_add(hi)? > items.len() {
            return None;
        }
        items.drain(..lo);
        items.truncate(items.len() - hi);
        for _ in 0..count(&mut at)? {
            let i = count(&mut at)?;
            *items.get_mut(i)? = slot(log, &mut at)?;
        }
        let front = count(&mut at)?;
        let mut new = Vec::new();
        for _ in 0..front {
            new.push(slot(log, &mut at)?);
        }
        for x in new.into_iter().rev() {
            items.push_front(x);
        }
        for _ in 0..count(&mut at)? {
            items.push_back(slot(log, &mut at)?);
        }
    }
    let mut out = vec![LIST];
    put_var(&mut out, items.len() as u64);
    for x in items {
        out.extend_from_slice(x);
    }
    Some(out)
}

/// The bytes of the slot at `at`, and `at` past it.
fn slot<'a>(b: &'a [u8], at: &mut usize) -> Option<&'a [u8]> {
    let from = *at;
    if get_scalar::<()>(b, at)?.is_none() {
        if *b.get(*at)? != REF {
            return None;
        }
        *at += 1;
        get_var(b, at)?;
    }
    Some(&b[from..*at])
}

/// Entry changes of a Set, Map or object, as `Change::Entries` holds them: key `k` set to `v` (none for a Set's).
pub(crate) fn put_entry<P: Clone>(
    out: &mut Vec<u8>,
    prog: &Program,
    heap: &Heap<P>,
    k: &Value<P>,
    v: Option<&Value<P>>,
    pid: &mut impl FnMut(&Rc<Obj<P>>) -> u32,
) {
    out.push(ENTRY_SET);
    put_slot(out, prog, heap, k, pid);
    if let Some(v) = v {
        put_slot(out, prog, heap, v, pid);
    }
}

/// A list's items changed, as `Change::Entries` holds it: `drop` the items taken off its start and its end, `sets`
/// those of the rest written (each its index among them, and its value), then `ends`, the items added at its start and
/// at its end, in order.
pub(crate) fn put_list_edit<'v, P: Clone + 'v>(
    out: &mut Vec<u8>,
    prog: &Program,
    heap: &Heap<P>,
    drop: (u32, u32),
    sets: impl ExactSizeIterator<Item = (u32, &'v Value<P>)>,
    ends: (impl ExactSizeIterator<Item = &'v Value<P>>, impl ExactSizeIterator<Item = &'v Value<P>>),
    pid: &mut impl FnMut(&Rc<Obj<P>>) -> u32,
) {
    out.push(LIST_EDIT);
    put_var(out, drop.0 as u64);
    put_var(out, drop.1 as u64);
    put_var(out, sets.len() as u64);
    for (i, v) in sets {
        put_var(out, i as u64);
        put_slot(out, prog, heap, v, pid);
    }
    put_var(out, ends.0.len() as u64);
    for v in ends.0 {
        put_slot(out, prog, heap, v, pid);
    }
    put_var(out, ends.1.len() as u64);
    for v in ends.1 {
        put_slot(out, prog, heap, v, pid);
    }
}

/// Entry change: key `k` deleted.
pub(crate) fn put_delete<P: Clone>(
    out: &mut Vec<u8>,
    prog: &Program,
    heap: &Heap<P>,
    k: &Value<P>,
    pid: &mut impl FnMut(&Rc<Obj<P>>) -> u32,
) {
    out.push(ENTRY_DELETE);
    put_slot(out, prog, heap, k, pid);
}

/// What changed of a store since its last save, by object id.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Save {
    pub objs: Vec<(u32, Change)>,
}

impl Save {
    pub fn is_empty(&self) -> bool {
        self.objs.is_empty()
    }

    /// Appended to `out` as `Image::from_parts` reads a log: the count of objects changed, then each one's id and its
    /// change, whole (0, its record), gone (1) or its entries' (2, their bytes).
    pub fn put(&self, out: &mut Vec<u8>) {
        put_var(out, self.objs.len() as u64);
        for (id, c) in &self.objs {
            put_var(out, *id as u64);
            match c {
                Change::Whole(v) => {
                    out.push(0);
                    put_bytes(out, v);
                }
                Change::Gone => out.push(1),
                Change::Entries(e) => {
                    out.push(2);
                    put_bytes(out, e);
                }
            }
        }
    }
}

/// A store's saves as a host keeps them elsewhere (the hosted engine's server): a base, `Image::to_bytes`' of it, and
/// the saves made since, `Save::put`'s one after another, its log. Each save goes as the log's next part while the log
/// stays shorter than its base (64 bytes at least), else as a new base, the store whole: what is kept is never more
/// than twice the store, and what is sent is never more than the store each time.
#[derive(Clone, Copy, Debug, Default)]
pub struct Streamed {
    /// Nothing sent yet: the first save goes whole.
    known: bool,
    base: usize,
    log: usize,
}

/// What to send of a save (`Streamed::next`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Piece {
    /// A new base: the store whole, its log emptied.
    Whole(Vec<u8>),
    /// The log's next part.
    Log(Vec<u8>),
}

impl Streamed {
    /// What is kept elsewhere is a base of `base` bytes, none for no store sent yet, and a log of `log`.
    pub fn at(base: usize, log: usize) -> Streamed {
        Streamed { known: base > 0, base, log }
    }

    /// The saves `save` made, whose store is now `img`.
    pub fn next(&mut self, img: &Image, save: Vec<u8>) -> Piece {
        if self.known && self.log + save.len() < self.base.max(64) {
            self.log += save.len();
            return Piece::Log(save);
        }
        Piece::Whole(self.whole(img))
    }

    /// The store, now `img`, sent whole as a new base whatever came before: its bytes.
    pub fn whole(&mut self, img: &Image) -> Vec<u8> {
        let whole = img.to_bytes();
        *self = Streamed { known: true, base: whole.len(), log: 0 };
        whole
    }
}

/// A value of `bot.memory` as a record holds it: a scalar, or an object by its id (`pid`).
pub(crate) fn put_slot<P>(
    out: &mut Vec<u8>,
    prog: &Program,
    heap: &Heap<P>,
    v: &Value<P>,
    pid: &mut impl FnMut(&Rc<Obj<P>>) -> u32,
) {
    if !put_scalar(out, prog, heap, v) {
        let Value::Obj(o) = v else { unreachable!("a kept object") };
        out.push(REF);
        put_var(out, pid(o) as u64);
    }
}

/// The bytes `put_slot` writes of `v`: an object's id at its longest.
pub(crate) fn slot_bytes<P>(prog: &Program, heap: &Heap<P>, v: &Value<P>) -> u64 {
    let var = |n: u64| (64 - (n | 1).leading_zeros()).div_ceil(7) as u64;
    match v {
        Value::Undef | Value::Null | Value::Bool(_) => 1,
        Value::Num(_) => 9,
        Value::Def { id, .. } => 2 + var(*id as i64 as u64),
        Value::Lit(_) | Value::Sym { .. } | Value::Text { .. } | Value::Kept(_) => {
            let n = str_of(prog, heap, v).map_or(0, str::len) as u64;
            1 + var(n) + n
        }
        _ => 1 + var(u32::MAX as u64),
    }
}

/// Object `o` of `bot.memory` as its record, in `out` in place of what it held: what it is and its items, each a slot
/// (`put_slot`).
pub(crate) fn record_into<P: Clone>(
    out: &mut Vec<u8>,
    prog: &Program,
    heap: &Heap<P>,
    o: &Rc<Obj<P>>,
    pid: &mut impl FnMut(&Rc<Obj<P>>) -> u32,
) {
    out.clear();
    match &*o.data.borrow() {
        Data::List(items) => {
            out.push(LIST);
            put_var(out, items.len() as u64);
            for x in items {
                put_slot(out, prog, heap, x, pid);
            }
        }
        Data::Coll(c) => {
            out.push(coll_tag(c));
            put_var(out, c.live as u64);
            for i in (0..c.keys.len()).filter(|&i| !c.dead[i]) {
                put_slot(out, prog, heap, &c.keys[i], pid);
                if c.map {
                    put_slot(out, prog, heap, &c.vals[i], pid);
                }
            }
        }
    }
}

/// The objects of a saved store made from their records: by id, the root's record read into `root`. New, of the
/// heap (`Heap::born`), the root aside. None for records that are not the format, or a root that is not an object.
pub(crate) fn build<P: Clone>(
    prog: &Program,
    heap: &mut Heap<P>,
    objs: &BTreeMap<u32, Rc<[u8]>>,
    root: &Rc<Obj<P>>,
) -> Option<HashMap<u32, Rc<Obj<P>>>> {
    let mut made = HashMap::new();
    let mut r = Reading { made: Vec::new(), open: Vec::new(), copied: Copied::default() };
    for (&pid, rec) in objs {
        let tag = *rec.first()?;
        let o = if pid == ROOT_PID {
            let data = match tag {
                OBJ => Data::Coll(CollData::new_obj()),
                OBJ_TABLE => Data::Coll(CollData { shape: None, ..CollData::new_obj() }),
                _ => return None,
            };
            *root.data.borrow_mut() = data;
            root.clone()
        } else {
            r.made_of(heap, tag)?
        };
        o.pid.set(pid);
        made.insert(pid, o);
    }
    if !made.contains_key(&ROOT_PID) {
        return None;
    }
    for (pid, rec) in objs {
        let o = &made[pid];
        let mut at = 1;
        let n = get_var(rec, &mut at)?;
        let left = if paired(rec[0]) { n.checked_mul(2)? } else { n };
        let mut open = Open { o: o.clone(), left, key: None };
        while open.left > 0 {
            let v = match get_scalar(rec, &mut at)? {
                Some(v) => v,
                None => {
                    if rec[at] != REF {
                        return None;
                    }
                    at += 1;
                    let id = u32::try_from(get_var(rec, &mut at)?).ok()?;
                    Value::Obj(made.get(&id)?.clone())
                }
            };
            add(prog, heap, &mut open, v)?;
        }
        if at != rec.len() {
            return None;
        }
        count(prog, heap, o);
    }
    for o in made.values() {
        o.fresh.set(false);
    }
    Some(made)
}

/// A store's saves since they were last taken (`MemStore::take_saves`): `Save::put`'s one after another, and what the
/// store takes against its cap after the last (`MemStore::kept`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Saves {
    pub bytes: Vec<u8>,
    pub kept: u64,
}

/// The memory of one user's bots on one world, the lab's and the ruler's and a hosted world's: the live stores
/// (store.rs `Table`), their saves, and `bot.userMemory`. A world tick runs each bot in turn, each tick's changes
/// saved once it stands (`save`), then `end_tick`.
pub struct MemStore<P> {
    table: Rc<Table<P>>,
    bots: BTreeMap<String, Image>,
    world: Image,
    user: Kv,
    queue: Vec<UserRequest>,
    /// What changed since the last `take_changed`, for the host to keep: the bots by name, each once, so that a host
    /// that never asks (a hosted world, which streams its saves) holds no more than a name a bot.
    changed_bots: BTreeSet<String>,
    changed_world: bool,
    changed_user: bool,
    /// The saves since the last `take_saves`, by store (a bot's name, None the world's), for a host that keeps them
    /// elsewhere (`keep_saves`).
    saves: Option<BTreeMap<Option<String>, Saves>>,
}

/// What of a store changed: bots by name, the world's memory, the user's.
#[derive(Default, Debug, Clone, PartialEq)]
pub struct Changed {
    pub bots: Vec<String>,
    pub world: bool,
    pub user: bool,
}

impl<P: Clone> Default for MemStore<P> {
    fn default() -> Self {
        Self::new()
    }
}

impl<P: Clone> MemStore<P> {
    pub fn new() -> Self {
        MemStore {
            table: Table::new(),
            bots: BTreeMap::new(),
            world: Image::default(),
            user: Kv::default(),
            queue: Vec::new(),
            changed_bots: BTreeSet::new(),
            changed_world: false,
            changed_user: false,
            saves: None,
        }
    }

    /// Each save is kept, as `Save::put` writes it, for `take_saves`.
    pub fn keep_saves(&mut self) {
        self.saves.get_or_insert_default();
    }

    /// The saves since the last asked, each store's one after another: the store a bot's name, None for the world's.
    pub fn take_saves(&mut self) -> Vec<(Option<String>, Saves)> {
        self.saves.as_mut().map(|s| std::mem::take(s).into_iter().collect()).unwrap_or_default()
    }

    pub fn table(&self) -> &Rc<Table<P>> {
        &self.table
    }

    /// Bot `name`'s store, for a bot starting (`Machine::start_from`): open already, or opened as it was saved. With
    /// whether its save read: a store whose save is not the format is opened empty.
    pub fn open(&mut self, name: &str) -> (Rc<Store<P>>, bool) {
        if let Some(s) = self.table.named(name) {
            return (s, true);
        }
        self.table.open(name, self.bots.get(name))
    }

    /// Bot `name`'s store closed, its bot stopped: saved, then what other bots hold of it theirs.
    pub fn close(&mut self, name: &str) {
        self.save();
        if let Some(s) = self.table.named(name) {
            self.table.close(s.id);
        }
    }

    /// What each store changed, saved: once a bot's tick stands, undone or not.
    pub fn save(&mut self) {
        let ids = std::mem::take(&mut *self.table.changed.borrow_mut());
        for id in ids {
            let Some(s) = self.table.stores.borrow()[id as usize].clone() else { continue };
            s.listed.set(false);
            let save = self.table.take_save(&s);
            if save.is_empty() {
                continue;
            }
            if let Some(saves) = &mut self.saves {
                let saves = saves.entry((id != WORLD).then(|| s.name.to_string())).or_default();
                save.put(&mut saves.bytes);
                saves.kept = s.kept.get();
            }
            if id == WORLD {
                self.world.apply(save);
                self.changed_world = true;
            } else {
                self.bots.entry(s.name.to_string()).or_default().apply(save);
                self.bot_changed(&s.name);
            }
        }
    }

    /// The requests a tick made of `bot.userMemory` (`Machine::take_requests`), in order, once the tick stands.
    pub fn send(&mut self, requests: Vec<UserRequest>) {
        self.queue.extend(requests);
    }

    /// The world tick is over: the requests sent done in the order sent, each answered; a tick from now reads
    /// `bot.userMemory` as it is now.
    pub fn end_tick(&mut self) {
        self.save();
        let mut user = false;
        for r in self.queue.drain(..) {
            let args: Vec<&[u8]> = r.args.iter().map(|a| &a[..]).collect();
            let (ok, a) = apply(&mut self.user, r.op, &r.key, &args).unwrap_or((false, Answer::Bytes(None)));
            user |= ok;
            r.cell.answer(ok, a);
        }
        if user {
            *self.table.user.borrow_mut() = Rc::new(self.user.clone());
            self.changed_user = true;
        }
    }

    fn bot_changed(&mut self, bot: &str) {
        if !self.changed_bots.contains(bot) {
            self.changed_bots.insert(bot.to_owned());
        }
    }

    /// The world tick is over, `bot.userMemory` kept by another than this store (a process's, shared by its worlds): the
    /// requests sent, in the order sent, for the keeper to do and answer; `set_user` then gives what it holds.
    pub fn take_requests(&mut self) -> Vec<UserRequest> {
        self.save();
        std::mem::take(&mut self.queue)
    }

    /// What store `bot` (None the world's) takes as its cap counts it, and its cap: None where its store is not open.
    pub fn kept(&self, bot: Option<&str>) -> Option<(u64, u64)> {
        let s = match bot {
            Some(b) => self.table.named(b)?,
            None => self.table.world(),
        };
        Some((s.kept.get(), s.cap))
    }

    /// What changed since this was last asked: bots by name, each once, and whether the world's or the user's memory.
    pub fn take_changed(&mut self) -> Changed {
        Changed {
            bots: std::mem::take(&mut self.changed_bots).into_iter().collect(),
            world: std::mem::take(&mut self.changed_world),
            user: std::mem::take(&mut self.changed_user),
        }
    }

    /// Bot `bot`'s memory, None for the world's, recorded whole as it is now: None where its store is not open.
    pub fn live(&self, bot: Option<&str>) -> Option<Image> {
        let s = match bot {
            Some(b) => self.table.named(b)?,
            None => self.table.world(),
        };
        Some(self.table.snapshot(&s))
    }

    /// Whether bot `bot`'s memory, None for the world's, holds more than its cap: not saved until it holds less.
    pub fn over(&self, bot: Option<&str>) -> bool {
        let s = match bot {
            Some(b) => self.table.named(b),
            None => Some(self.table.world()),
        };
        s.is_some_and(|s| s.kept.get() > s.cap)
    }

    pub fn bot(&self, bot: &str) -> Option<&Image> {
        self.bots.get(bot)
    }

    pub fn world(&self) -> &Image {
        &self.world
    }

    pub fn user(&self) -> &Kv {
        &self.user
    }

    /// `bot`'s memory as `image`, its store too where its bot runs. False for an image that is not the format, the
    /// store then empty.
    pub fn set_bot(&mut self, bot: &str, image: Image) -> bool {
        let read = match self.table.named(bot) {
            Some(s) => self.table.reset(&s, &image),
            None => true,
        };
        self.bots.insert(bot.to_owned(), image);
        read
    }

    pub fn remove_bot(&mut self, bot: &str) {
        self.set_bot(bot, Image::default());
        self.bots.remove(bot);
    }

    /// The world's memory as `image`, its store too. False for an image that is not the format, the store then empty.
    pub fn set_world(&mut self, image: Image) -> bool {
        let read = self.table.reset(&self.table.world(), &image);
        self.world = image;
        read
    }

    /// `edits` (JSON, docs/hosted-engine.md §10.1) made by the store's owner to bot `bot`'s store, None the world's,
    /// between ticks: in place, so that what its bots hold of it sees them, and saved as a script's changes are (`save`).
    /// A bot's store not open is opened for it and closed after. Err why it was refused, nothing changed; None for a
    /// store that does not read.
    pub fn edit(&mut self, bot: Option<&str>, edits: &[u8]) -> Option<Result<(), String>> {
        let opened = match bot {
            Some(b) if self.table.named(b).is_none() => {
                if !self.open(b).1 {
                    self.close(b);
                    return None;
                }
                true
            }
            _ => false,
        };
        let s = match bot {
            Some(b) => self.table.named(b).expect("an open store"),
            None => self.table.world(),
        };
        let r = crate::memtree::edit_live(&self.table, &s, edits);
        self.save();
        if let (true, Some(b)) = (opened, bot) {
            self.close(b);
        }
        r
    }

    pub fn set_user(&mut self, kv: Kv) {
        *self.table.user.borrow_mut() = Rc::new(kv.clone());
        self.user = kv;
    }

    /// `bot`'s memory emptied, told changed (`take_changed`).
    pub fn clear_bot(&mut self, bot: &str) {
        self.set_bot(bot, Image::default());
        self.bot_changed(bot);
    }

    pub fn clear_world(&mut self) {
        self.set_world(Image::default());
        self.changed_world = true;
    }

    pub fn clear_user(&mut self) {
        self.set_user(Kv::default());
        self.changed_user = true;
    }
}

impl Kv {
    /// As `from_bytes` reads it: the count of keys, then each key and its value, each a length and its bytes.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.bytes + 8 * self.map.len() + 4);
        put_var(&mut out, self.map.len() as u64);
        for (k, v) in self.iter() {
            put_bytes(&mut out, k.as_bytes());
            put_bytes(&mut out, v);
        }
        out
    }

    /// `to_bytes`' written back; None for bytes that are not that, or values that are not memory's format.
    pub fn from_bytes(b: &[u8]) -> Option<Kv> {
        let mut at = 0;
        let mut kv = Kv::default();
        for _ in 0..get_var(b, &mut at)? {
            let k = std::str::from_utf8(get_bytes(b, &mut at)?).ok()?;
            let v = get_bytes(b, &mut at)?;
            show(v)?;
            kv.put(k, Some(v));
        }
        (at == b.len()).then_some(kv)
    }
}

impl Image {
    /// As `from_bytes` reads it: the count of objects, then each one's id and record.
    pub fn to_bytes(&self) -> Vec<u8> {
        let img = self.compacted();
        let mut out = Vec::with_capacity(img.bytes() + 8 * img.objs.len() + 8);
        put_var(&mut out, img.objs.len() as u64);
        for (id, v) in &img.objs {
            put_var(&mut out, *id as u64);
            put_bytes(&mut out, v);
        }
        out
    }

    /// A store as kept elsewhere (`Streamed`): its base, `to_bytes`' (none for an empty store), then each save of its
    /// log applied in order. None for bytes that are not that.
    pub fn from_parts(base: &[u8], log: &[u8]) -> Option<Image> {
        let mut img = if base.is_empty() { Image::default() } else { Image::from_bytes(base)? };
        let mut at = 0;
        while at < log.len() {
            let mut save = Save::default();
            for _ in 0..get_var(log, &mut at)? {
                let id = u32::try_from(get_var(log, &mut at)?).ok()?;
                let kind = *log.get(at)?;
                at += 1;
                save.objs.push((
                    id,
                    match kind {
                        0 => Change::Whole(get_bytes(log, &mut at)?.into()),
                        1 => Change::Gone,
                        2 => Change::Entries(get_bytes(log, &mut at)?.to_vec()),
                        _ => return None,
                    },
                ));
            }
            img.apply(save);
        }
        Some(img)
    }

    /// `to_bytes`' written back; None for bytes that are not that. Its records are read when it is loaded.
    pub fn from_bytes(b: &[u8]) -> Option<Image> {
        let mut at = 0;
        let mut img = Image::default();
        for _ in 0..get_var(b, &mut at)? {
            let id = u32::try_from(get_var(b, &mut at)?).ok()?;
            img.objs.insert(id, get_bytes(b, &mut at)?.into());
        }
        (at == b.len()).then_some(img)
    }

    /// Its root's fields, each with its value as `show` writes one: an object met again inside itself as
    /// `[Circular]`. Empty for a root that is not the format.
    pub fn entries(&self) -> Vec<(String, String)> {
        self.compacted().root_entries()
    }

    fn root_entries(&self) -> Vec<(String, String)> {
        let mut out = Vec::new();
        let Some(rec) = self.objs.get(&ROOT_PID) else { return out };
        let mut at = 1;
        let Some(n) = get_var(rec, &mut at) else { return out };
        for _ in 0..n {
            let Some(Some(Value::Kept(k))) = get_scalar::<()>(rec, &mut at) else { return Vec::new() };
            let mut shown = String::new();
            let mut open = vec![ROOT_PID];
            let Some(used) = self.show_slot(&rec[at..], &mut shown, &mut open, 1) else { return Vec::new() };
            at += used;
            out.push((k.to_string(), shown));
        }
        out
    }

    /// Field `key` of its root as `entries` shows it.
    pub fn show_key(&self, key: &str) -> Option<String> {
        self.entries().into_iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    fn show_slot(&self, b: &[u8], out: &mut String, open: &mut Vec<u32>, deep: u8) -> Option<usize> {
        let mut at = 0;
        if let Some(v) = get_scalar::<()>(b, &mut at)? {
            show_scalar(&v, out);
            return Some(at);
        }
        if b[at] != REF {
            return None;
        }
        at += 1;
        let id = u32::try_from(get_var(b, &mut at)?).ok()?;
        if open.contains(&id) {
            out.push_str("[Circular]");
            return Some(at);
        }
        if deep >= crate::api::MAX_DEPTH {
            out.push('…');
            return Some(at);
        }
        let rec = self.objs.get(&id)?;
        open.push(id);
        let mut r = 1;
        let n = get_var(rec, &mut r)?;
        let tag = rec[0];
        show_open(tag, out);
        for i in 0..if paired(tag) { n.checked_mul(2)? } else { n } {
            show_between(tag, i, out);
            if tag >= OBJ && i % 2 == 0 {
                let mut k = r;
                if let Some(Value::Kept(s)) = get_scalar::<()>(rec, &mut k)? {
                    show_key(&s, out);
                    r = k;
                    continue;
                }
                return None;
            }
            r += self.show_slot(&rec[r..], out, open, deep + 1)?;
        }
        show_close(tag, out);
        open.pop();
        Some(at)
    }
}

pub(crate) fn put_bytes(out: &mut Vec<u8>, b: &[u8]) {
    put_var(out, b.len() as u64);
    out.extend_from_slice(b);
}

pub(crate) fn get_bytes<'b>(b: &'b [u8], at: &mut usize) -> Option<&'b [u8]> {
    let n = usize::try_from(get_var(b, at)?).ok()?;
    let s = b.get(*at..at.checked_add(n)?)?;
    *at += n;
    Some(s)
}

/// A value `encode` wrote, as the lab shows one: a text quoted, a list `[a, b]`, a Set `Set {a, b}`, a Map
/// `Map {k => v}`, a def `[item 1]`, an object met again `[Circular]` inside itself, `[Object]` elsewhere. None for
/// bytes that are not the format.
pub fn show(b: &[u8]) -> Option<String> {
    struct Open {
        tag: u8,
        left: u64,
        done: u64,
        number: usize,
    }
    let mut out = String::new();
    let mut at = 0;
    let mut open: Vec<Open> = Vec::new();
    let mut objects = 0;
    loop {
        if let Some(top) = open.last_mut() {
            if top.left == 0 {
                show_close(top.tag, &mut out);
                open.pop();
                if open.is_empty() {
                    break;
                }
                continue;
            }
            show_between(top.tag, top.done, &mut out);
            top.left -= 1;
            top.done += 1;
        }
        let key = open.last().is_some_and(|o| o.tag >= OBJ && o.done % 2 == 1);
        match get_scalar::<()>(b, &mut at)? {
            Some(Value::Kept(s)) if key => show_key(&s, &mut out),
            Some(_) if key => return None,
            Some(v) => show_scalar(&v, &mut out),
            None => {
                let tag = b[at];
                at += 1;
                let n = get_var(b, &mut at)?;
                if tag == REF {
                    let circular = open.iter().any(|o| o.number as u64 == n);
                    out.push_str(if circular { "[Circular]" } else { "[Object]" });
                } else {
                    show_open(tag, &mut out);
                    open.push(Open {
                        tag,
                        left: if paired(tag) { n.checked_mul(2)? } else { n },
                        done: 0,
                        number: objects,
                    });
                    objects += 1;
                    if !matches!(tag, LIST | SET | MAP | OBJ | OBJ_TABLE) {
                        return None;
                    }
                }
            }
        }
        if open.is_empty() {
            break;
        }
    }
    (at == b.len()).then_some(out)
}

fn show_scalar(v: &Value<()>, out: &mut String) {
    match v {
        Value::Undef => out.push_str("undefined"),
        Value::Null => out.push_str("null"),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Num(n) => crate::text::js_num(out, *n),
        Value::Def { kind, id } => {
            out.push('[');
            out.push_str(crate::api::DEF_KINDS.get(*kind as usize).copied().unwrap_or("def"));
            out.push(' ');
            out.push_str(&id.to_string());
            out.push(']');
        }
        Value::Kept(s) => crate::text::json_str(out, s),
        _ => {}
    }
}

fn show_open(tag: u8, out: &mut String) {
    out.push_str(match tag {
        SET => "Set {",
        MAP => "Map {",
        OBJ | OBJ_TABLE => "{",
        _ => "[",
    });
}

/// An object's field's name, as JavaScript writes it: bare where it is a name, else quoted.
pub(crate) fn show_key(s: &str, out: &mut String) {
    let name = s.chars().next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_' || c == '$')
        && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$');
    if name || crate::shape::index_of(s).is_some() {
        out.push_str(s);
    } else {
        crate::text::json_str(out, s);
    }
}

fn show_close(tag: u8, out: &mut String) {
    out.push(if tag == LIST { ']' } else { '}' });
}

/// Before item `i` of an object: a comma, or a Map's arrow between a key and its value.
fn show_between(tag: u8, i: u64, out: &mut String) {
    if tag == MAP && i % 2 == 1 {
        out.push_str(" => ");
    } else if tag >= OBJ && i % 2 == 1 {
        out.push_str(": ");
    } else if i > 0 {
        out.push_str(", ");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slot_bytes_are_what_a_slot_writes() {
        let (prog, heap) = (Program::default(), Heap::<()>::default());
        let texts = ["", "a", "é", &"x".repeat(127), &"x".repeat(128), &"é".repeat(9000)];
        let mut vals: Vec<Value<()>> = vec![Value::Undef, Value::Null, Value::Bool(true), Value::Num(-0.5)];
        vals.extend([0, 1, 127, 128, -1, i32::MAX].map(|id| Value::Def { kind: 1, id }));
        vals.extend(texts.iter().map(|t| Value::Kept(Rc::new(t.to_string()))));
        for v in &vals {
            let mut out = Vec::new();
            put_slot(&mut out, &prog, &heap, v, &mut |_| unreachable!("a scalar"));
            assert_eq!(slot_bytes(&prog, &heap, v), out.len() as u64, "{v:?}");
        }
        let o = Obj::new(1, Data::List(Default::default()), 0);
        let mut out = Vec::new();
        put_slot(&mut out, &prog, &heap, &Value::Obj(o.clone()), &mut |_| u32::MAX);
        assert_eq!(slot_bytes(&prog, &heap, &Value::Obj(o)), out.len() as u64, "an object's id at its longest");
    }

    /// Keys short and long, the same in their first bytes, with a zero byte, beyond ASCII.
    const KEYS: &[&str] = &[
        "",
        "a",
        "a\0",
        "a\0\0",
        "ab",
        "abcdefgh",
        "abcdefghi",
        "abcdefgh\0",
        "abcdefgha",
        "abcdefgz",
        "abcdefg",
        "k1",
        "k10",
        "k2",
        "z",
        "é",
        "éé",
        "zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz",
        "zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzy",
    ];

    fn next(seed: &mut u64) -> u64 {
        *seed ^= *seed << 13;
        *seed ^= *seed >> 7;
        *seed ^= *seed << 17;
        *seed
    }

    /// A map in the order its keys were added.
    #[derive(Clone, Default, PartialEq, Debug)]
    struct Model(Vec<(String, Vec<u8>)>);

    impl Model {
        fn get(&self, key: &str) -> Option<&Vec<u8>> {
            self.0.iter().find(|(k, _)| k == key).map(|(_, v)| v)
        }

        fn insert(&mut self, key: String, v: Vec<u8>) {
            match self.0.iter_mut().find(|(k, _)| *k == key) {
                Some(e) => e.1 = v,
                None => self.0.push((key, v)),
            }
        }

        fn remove(&mut self, key: &str) -> Option<Vec<u8>> {
            let i = self.0.iter().position(|(k, _)| k == key)?;
            Some(self.0.remove(i).1)
        }

        fn clear(&mut self) {
            self.0.clear();
        }

        fn iter(&self) -> impl Iterator<Item = (&String, &Vec<u8>)> {
            self.0.iter().map(|(k, v)| (k, v))
        }
    }

    fn model_of(kv: &Kv) -> Model {
        Model(kv.iter().map(|(k, v)| (k.to_owned(), v.to_vec())).collect())
    }

    /// Each op as the old store did it: a map in text order, the same answers.
    fn apply_model(m: &mut Model, op: Op, key: &str, args: &[&[u8]]) -> (bool, Answer) {
        let bytes = |m: &Model| m.iter().map(|(k, v)| k.len() + v.len()).sum::<usize>();
        let fits = |m: &Model, v: &[u8]| {
            bytes(m) - m.get(key).map_or(0, |b| key.len() + b.len()) + key.len() + v.len() <= MAX_SHARED as usize
        };
        let now = m.get(key).cloned();
        let bytes_of = |b: Option<Vec<u8>>| Answer::Bytes(b.map(|b| Val::of(&b)));
        match op {
            Op::Clear => {
                m.clear();
                (true, Answer::Bool(true))
            }
            Op::Delete => (true, Answer::Bool(m.remove(key).is_some())),
            Op::Set | Op::GetAndSet => {
                if !fits(m, args[0]) {
                    return (false, if op == Op::Set { Answer::Bool(false) } else { bytes_of(now) });
                }
                m.insert(key.to_owned(), args[0].to_vec());
                (true, if op == Op::Set { Answer::Bool(true) } else { bytes_of(now) })
            }
            Op::CompareAndSet => {
                let same = now.as_deref().map_or(args[0] == [UNDEF], |b| b == args[0]);
                if !same {
                    return (true, Answer::Bool(false));
                }
                if !fits(m, args[1]) {
                    return (false, Answer::Bool(false));
                }
                m.insert(key.to_owned(), args[1].to_vec());
                (true, Answer::Bool(true))
            }
            Op::SetIfAbsent => {
                if now.is_some() {
                    return (true, Answer::Bool(false));
                }
                if !fits(m, args[0]) {
                    return (false, Answer::Bool(false));
                }
                m.insert(key.to_owned(), args[0].to_vec());
                (true, Answer::Bool(true))
            }
            Op::GetAndAdd | Op::AddAndGet => {
                let n = num_of(Some(args[0])).expect("a number");
                let Some(was) = num_of(now.as_deref()) else { return (false, Answer::Bool(false)) };
                let v = num_bytes(was + n);
                if !fits(m, &v) {
                    return (false, Answer::Num(was));
                }
                m.insert(key.to_owned(), v.to_vec());
                (true, Answer::Num(if op == Op::GetAndAdd { was } else { was + n }))
            }
        }
    }

    #[test]
    fn user_memory_answers_and_orders_as_a_map_in_the_order_keys_were_added() {
        let mut seed = 0x9e37_79b9_7f4a_7c15u64;
        let mut kv = Kv::default();
        let mut model = Model::default();
        let big: Vec<Vec<u8>> = [0usize, 1, 100, 9000, 30000]
            .iter()
            .map(|&n| {
                let mut out = vec![TEXT];
                put_var(&mut out, n as u64);
                out.resize(out.len() + n, b'y');
                out
            })
            .collect();
        for round in 0..400 {
            for _ in 0..(next(&mut seed) % 40) {
                let key = KEYS[(next(&mut seed) % KEYS.len() as u64) as usize];
                let r = next(&mut seed);
                let op = [
                    Op::Set,
                    Op::Delete,
                    Op::GetAndSet,
                    Op::CompareAndSet,
                    Op::GetAndAdd,
                    Op::AddAndGet,
                    Op::SetIfAbsent,
                    Op::Clear,
                ][(r % if r.is_multiple_of(97) { 8 } else { 7 }) as usize];
                let n = num_bytes((r >> 8) as f64 % 5.0);
                let text = [TEXT, 1, b'x'];
                let value: &[u8] = match (r >> 20) % 5 {
                    0 => &n,
                    1 => &text,
                    2 => &big[(r >> 30) as usize % big.len()],
                    3 => &[UNDEF],
                    _ => &[TRUE],
                };
                let now = if r.is_multiple_of(3) { vec![NULL] } else { model.get(key).cloned().unwrap_or(vec![UNDEF]) };
                let args: Vec<&[u8]> = match op {
                    Op::CompareAndSet => vec![&now, value],
                    Op::GetAndAdd | Op::AddAndGet => vec![&n],
                    _ => vec![value],
                };
                let want = apply_model(&mut model, op, key, &args);
                let got = kv.change(op, (key, hash_of(key)), &args);
                match got {
                    Ok((ok, a)) => assert_eq!((ok, a), want, "{op:?} {key:?} in round {round}"),
                    Err(NotANumber) => assert_eq!(want, (false, Answer::Bool(false)), "{op:?} {key:?}"),
                }
                assert_eq!(model_of(&kv), model, "after {op:?} {key:?}");
                assert_eq!(kv.bytes(), model.iter().map(|(k, v)| k.len() + v.len()).sum::<usize>());
                let keys: Vec<&str> = kv.keys().map(|k| k.as_str()).collect();
                let want: Vec<&str> = model.iter().map(|(k, _)| k.as_str()).collect();
                assert_eq!(keys, want, "keys in order");
            }
        }
        let back = Kv::from_bytes(&kv.to_bytes()).expect("its own format");
        assert_eq!(model_of(&back), model);
    }

    #[test]
    fn a_store_whose_changes_no_host_asks_for_holds_each_bot_once() {
        let mut s: MemStore<u32> = MemStore::new();
        for _ in 0..10_000 {
            s.clear_bot("b");
            s.clear_bot("a");
        }
        assert_eq!(s.changed_bots.len(), 2, "a hosted world never asks: its saves are streamed");
        assert_eq!(s.take_changed(), Changed { bots: vec!["a".into(), "b".into()], world: false, user: false });
        assert!(s.changed_bots.is_empty());
    }
}
