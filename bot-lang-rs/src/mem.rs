//! Memory that outlives a bot's run, and its one format.
//!
//! `bot.memory` is the bot's own: a Map of text keys whose values are kept objects as a variable's are (obj.rs), saved
//! by object (`BotImage`): each object a record of its items, an object among them by its id (`Obj::pid`), so that
//! objects that hold each other, or the same one, do so again once loaded. `memory.world` (the user's, on one world)
//! and `memory.user` (the user's, on every world) hold values copied in and out (`Kv`), each a graph of its own
//! (`encode`): an object met again is a reference back to its first place. Other bots read a bot's memory as its last
//! world tick left it (`MemoryStore`).
use crate::api::{MAX_SHARED, MAX_SHARED_VALUE};
use crate::coll::{self, CollData};
use crate::obj::{Data, Obj, extra, item_bytes};
use crate::program::Program;
use crate::value::{Heap, Items, Value, items_of, str_of};
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::rc::Rc;

const UNDEF: u8 = 0;
const NULL: u8 = 1;
const FALSE: u8 = 2;
const TRUE: u8 = 3;
const NUM: u8 = 4;
const TEXT: u8 = 5;
const DEF: u8 = 6;
const LIST: u8 = 7;
const SET: u8 = 8;
const MAP: u8 = 9;
const REF: u8 = 10;

/// Why `v` cannot be in memory: a moment, something seen, a command, memory itself or a request; None when it can.
pub(crate) fn refused<P>(v: &Value<P>) -> Option<&'static str> {
    match v {
        Value::Tick(..) => Some("A Tick cannot be kept in memory: keep a number of ticks."),
        Value::Handle { .. } => Some("Something seen cannot be kept in memory: keep its id or its place."),
        Value::Cmd(_) | Value::KeptCmd(_) => Some("An action cannot be kept in memory."),
        Value::Mem { .. } | Value::Req(_) => Some("Memory cannot hold memory or a request."),
        _ => None,
    }
}

fn put_var(out: &mut Vec<u8>, mut n: u64) {
    while n >= 0x80 {
        out.push(n as u8 | 0x80);
        n >>= 7;
    }
    out.push(n as u8);
}

fn get_var(b: &[u8], at: &mut usize) -> Option<u64> {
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
        Value::Lit(_) | Value::Text { .. } | Value::Kept(_) => {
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
fn get_scalar<P>(b: &[u8], at: &mut usize) -> Option<Option<Value<P>>> {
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
enum Key {
    Rec(u32),
    Obj(usize),
}

fn key_of<P>(heap: &Heap<P>, v: &Value<P>) -> Option<Key> {
    match v {
        Value::List(i) => match &heap.recs[*i as usize].home {
            Some(o) => Some(Key::Obj(Rc::as_ptr(o) as usize)),
            None => Some(Key::Rec(*i)),
        },
        Value::Obj(o) => Some(Key::Obj(Rc::as_ptr(o) as usize)),
        _ => None,
    }
}

/// An object's tag and its items, a Map's as key, value, key, value.
fn items<P: Clone>(prog: &Program, heap: &Heap<P>, v: &Value<P>) -> (u8, Vec<Value<P>>) {
    if let Value::Obj(o) = v
        && let Data::Coll(c) = &*o.data.borrow()
    {
        let live = c.keys.iter().enumerate().filter(|(i, _)| !c.dead[*i]);
        return if c.map {
            (MAP, live.flat_map(|(i, k)| [k.clone(), c.vals[i].clone()]).collect())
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
        self.texts += matches!(v, Value::Lit(_) | Value::Text { .. } | Value::Kept(_)) as u32;
    }
}

/// Why a value was not encoded.
pub(crate) enum Unwritten {
    /// It holds what memory cannot (`refused`).
    Refused(&'static str),
    /// It is longer than the limit given.
    TooBig,
}

/// A value written whole: each object at its first place, a `REF` to its number (in order of first places) after.
/// The values it holds gone through in steps of their own, however deep; `limit` bytes at most. With what it went
/// through.
pub(crate) fn encode<P: Clone>(
    prog: &Program,
    heap: &Heap<P>,
    v: &Value<P>,
    limit: usize,
) -> Result<(Vec<u8>, Copied), Unwritten> {
    let mut out = Vec::new();
    let mut seen: HashMap<Key, u64> = HashMap::new();
    let mut todo = vec![v.clone()];
    let mut copied = Copied::default();
    while let Some(x) = todo.pop() {
        copied.value(&x);
        if let Some(why) = refused(&x) {
            return Err(Unwritten::Refused(why));
        }
        if !put_scalar(&mut out, prog, heap, &x) {
            let k = key_of(heap, &x).expect("an object");
            if let Some(n) = seen.get(&k) {
                out.push(REF);
                put_var(&mut out, *n);
            } else {
                seen.insert(k, seen.len() as u64);
                let (tag, xs) = items(prog, heap, &x);
                out.push(tag);
                put_var(&mut out, if tag == MAP { xs.len() / 2 } else { xs.len() } as u64);
                todo.extend(xs.into_iter().rev());
            }
        }
        if out.len() > limit {
            return Err(Unwritten::TooBig);
        }
    }
    copied.objects = seen.len() as u32;
    copied.bytes = out.len();
    Ok((out, copied))
}

/// An object being read: how many values it still takes, and a Map's key read before its value.
struct Open<P> {
    o: Rc<Obj<P>>,
    left: u64,
    key: Option<Value<P>>,
}

/// `v` put in the object being read as its next value: a list's item, a Set's key, a Map's key or value.
fn add<P: Clone>(prog: &Program, heap: &Heap<P>, top: &mut Open<P>, v: Value<P>) {
    top.left -= 1;
    let mut data = top.o.data.borrow_mut();
    match &mut *data {
        Data::List(items) => items.push_back(v),
        Data::Coll(c) => {
            let (key, val) = if c.map {
                match top.key.take() {
                    None => {
                        top.key = Some(v);
                        return;
                    }
                    Some(k) => (k, v),
                }
            } else {
                (v, Value::Undef)
            };
            if c.grows() {
                c.rebuild(prog, heap, true);
            }
            let h = coll::hash(prog, heap, &key);
            let _ = c.put(prog, heap, key, val, h);
        }
    }
}

/// What object `o` takes, as obj.rs counts it, once read.
pub(crate) fn count<P: Clone>(prog: &Program, heap: &Heap<P>, o: &Obj<P>) {
    let bytes = match &*o.data.borrow() {
        Data::List(items) => items.iter().map(|x| item_bytes(prog, heap, x)).sum(),
        Data::Coll(c) => c.bytes() + c.keys.iter().chain(&c.vals).map(|x| extra(prog, heap, x)).sum::<u64>(),
    };
    o.bytes.set(bytes);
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
        let left = if tag == MAP { n.checked_mul(2)? } else { n };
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
        let data = match tag {
            LIST => Data::List(VecDeque::new()),
            SET => Data::Coll(CollData::new(false)),
            MAP => Data::Coll(CollData::new(true)),
            _ => return None,
        };
        let o = Obj::new(heap.next_serial(), data, 0);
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
            add(prog, heap, &mut self.open[k], v);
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

/// The values the user's bots share on a world, or across worlds: copies, by text key.
#[derive(Clone, Default, Debug)]
pub struct Kv {
    map: BTreeMap<String, Rc<[u8]>>,
    bytes: usize,
    /// Counts its changes.
    version: u64,
}

impl Kv {
    pub fn get(&self, key: &str) -> Option<&Rc<[u8]>> {
        self.map.get(key)
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    /// What it takes: each key's bytes and its value's.
    pub fn bytes(&self) -> usize {
        self.bytes
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &Rc<[u8]>)> {
        self.map.iter().map(|(k, v)| (k.as_str(), v))
    }

    /// Its keys that start with `prefix`, in order.
    pub fn keys_from<'a>(&'a self, prefix: &'a str) -> impl Iterator<Item = &'a str> {
        keys_from(&self.map, prefix)
    }

    /// `key` given `v`, None to delete it: what it held.
    pub fn put(&mut self, key: &str, v: Option<Rc<[u8]>>) -> Option<Rc<[u8]>> {
        self.version += 1;
        let before = match v {
            Some(v) => {
                self.bytes += key.len() + v.len();
                self.map.insert(key.to_owned(), v)
            }
            None => self.map.remove(key),
        };
        if let Some(b) = &before {
            self.bytes -= key.len() + b.len();
        }
        before
    }

    pub fn clear(&mut self) {
        self.version += 1;
        self.map.clear();
        self.bytes = 0;
    }

    /// Whether `key` given `v` stays within `MAX_SHARED`.
    pub fn fits(&self, key: &str, v: &[u8]) -> bool {
        let was = self.map.get(key).map_or(0, |b| key.len() + b.len());
        self.bytes - was + key.len() + v.len() <= MAX_SHARED as usize
    }
}

/// A change of a key of shared memory, as `memory.world` makes it at once and `memory.user` asks for it.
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
    Bytes(Option<Rc<[u8]>>),
    Bool(bool),
    Num(f64),
}

/// The number `b` holds, 0 for none; None for a value that is not a number.
fn num_of(b: Option<&Rc<[u8]>>) -> Option<f64> {
    match b {
        None => Some(0.0),
        Some(b) if b.len() == 9 && b[0] == NUM => Some(f64::from_le_bytes(b[1..].try_into().ok()?)),
        Some(_) => None,
    }
}

pub(crate) fn num_bytes(n: f64) -> Rc<[u8]> {
    let mut out = [NUM; 9];
    out[1..].copy_from_slice(&n.to_le_bytes());
    Rc::from(&out[..])
}

/// An add to a value that is not a number.
#[derive(Debug)]
pub struct NotANumber;

/// What `op` of `key` with `args` (encoded values; a number to add) does to `kv`: Ok what it answers and whether it
/// took.
pub fn apply(kv: &mut Kv, op: Op, key: &str, args: &[Rc<[u8]>]) -> Result<(bool, Answer), NotANumber> {
    let arg = |i: usize| args.get(i).cloned();
    let fits = |kv: &Kv, v: &[u8]| kv.fits(key, v);
    Ok(match op {
        Op::Set => {
            let v = arg(0).expect("a value");
            if !fits(kv, &v) {
                return Ok((false, Answer::Bool(false)));
            }
            kv.put(key, Some(v));
            (true, Answer::Bool(true))
        }
        Op::Delete => {
            let had = kv.put(key, None).is_some();
            (true, Answer::Bool(had))
        }
        Op::Clear => {
            kv.clear();
            (true, Answer::Bool(true))
        }
        Op::GetAndSet => {
            let v = arg(0).expect("a value");
            if !fits(kv, &v) {
                return Ok((false, Answer::Bytes(kv.get(key).cloned())));
            }
            (true, Answer::Bytes(kv.put(key, Some(v))))
        }
        Op::CompareAndSet => {
            let (expected, v) = (arg(0).expect("a value"), arg(1).expect("a value"));
            let now = kv.get(key);
            let same = match now {
                Some(b) => **b == *expected,
                None => *expected == [UNDEF],
            };
            if !same {
                return Ok((true, Answer::Bool(false)));
            }
            if !fits(kv, &v) {
                return Ok((false, Answer::Bool(false)));
            }
            kv.put(key, Some(v));
            (true, Answer::Bool(true))
        }
        Op::GetAndAdd | Op::AddAndGet => {
            let n = num_of(arg(0).as_ref()).ok_or(NotANumber)?;
            let was = num_of(kv.get(key)).ok_or(NotANumber)?;
            let v = num_bytes(was + n);
            if !fits(kv, &v) {
                return Ok((false, Answer::Num(was)));
            }
            kv.put(key, Some(v));
            (true, Answer::Num(if op == Op::GetAndAdd { was } else { was + n }))
        }
        Op::SetIfAbsent => {
            if kv.get(key).is_some() {
                return Ok((true, Answer::Bool(false)));
            }
            let v = arg(0).expect("a value");
            if !fits(kv, &v) {
                return Ok((false, Answer::Bool(false)));
            }
            kv.put(key, Some(v));
            (true, Answer::Bool(true))
        }
    })
}

/// A request a tick made of `memory.user`: sent at its end where it is not undone, done at the user's in the order
/// sent, and answered in `cell`.
pub struct UserRequest {
    pub op: Op,
    pub key: String,
    pub args: Vec<Rc<[u8]>>,
    pub cell: Rc<ReqCell>,
}

/// What a script holds of a request to `memory.user`: its answer once done.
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

/// A bot's memory as saved: each key's value, an object by its id, and each object's record.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct BotImage {
    pub roots: BTreeMap<String, Rc<[u8]>>,
    pub objs: BTreeMap<u32, Rc<[u8]>>,
}

impl BotImage {
    /// The changes of a tick's save made.
    pub fn apply(&mut self, save: BotSave) {
        for (k, v) in save.roots {
            match v {
                Some(v) => self.roots.insert(k, v),
                None => self.roots.remove(&k),
            };
        }
        for (id, v) in save.objs {
            match v {
                Some(v) => self.objs.insert(id, v),
                None => self.objs.remove(&id),
            };
        }
    }

    /// What it takes saved.
    pub fn bytes(&self) -> usize {
        self.roots.iter().map(|(k, v)| k.len() + v.len()).sum::<usize>()
            + self.objs.values().map(|v| 4 + v.len()).sum::<usize>()
    }
}

/// What changed of a bot's memory since its last save: keys and objects, None for one gone.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct BotSave {
    pub roots: Vec<(String, Option<Rc<[u8]>>)>,
    pub objs: Vec<(u32, Option<Rc<[u8]>>)>,
}

impl BotSave {
    pub fn is_empty(&self) -> bool {
        self.roots.is_empty() && self.objs.is_empty()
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

/// Object `o` of `bot.memory` as its record: what it is and its items, each a slot (`put_slot`).
pub(crate) fn record<P: Clone>(
    prog: &Program,
    heap: &Heap<P>,
    o: &Rc<Obj<P>>,
    pid: &mut impl FnMut(&Rc<Obj<P>>) -> u32,
) -> Vec<u8> {
    let (tag, xs) = items(prog, heap, &Value::Obj(o.clone()));
    // A number's slot takes 9 bytes: the record grows past that only for text.
    let mut out = Vec::with_capacity(6 + 9 * xs.len());
    out.push(tag);
    put_var(&mut out, if tag == MAP { xs.len() / 2 } else { xs.len() } as u64);
    for x in &xs {
        put_slot(&mut out, prog, heap, x, pid);
    }
    out
}

/// The ids of the objects a slot or a record's items name.
fn refs_in(b: &[u8], mut at: usize, out: &mut Vec<u32>) -> Option<()> {
    while at < b.len() {
        if get_scalar::<()>(b, &mut at)?.is_none() {
            let tag = b[at];
            at += 1;
            let n = get_var(b, &mut at)?;
            if tag != REF {
                continue;
            }
            out.push(u32::try_from(n).ok()?);
        }
    }
    Some(())
}

/// Objects of a saved memory made from their records, with those they name, however many: `made` by id. New, of the
/// tick (`Heap::born`). With the bytes read.
pub(crate) fn build<P: Clone>(
    prog: &Program,
    heap: &mut Heap<P>,
    objs: &BTreeMap<u32, Rc<[u8]>>,
    from: Vec<u32>,
    made: &mut HashMap<u32, Rc<Obj<P>>>,
) -> Option<Copied> {
    let mut todo = from;
    let mut new = Vec::new();
    let mut copied = Copied::default();
    while let Some(pid) = todo.pop() {
        if made.contains_key(&pid) {
            continue;
        }
        let rec = objs.get(&pid)?;
        copied.bytes += rec.len();
        let mut r = Reading { made: Vec::new(), open: Vec::new(), copied: Copied::default() };
        let o = r.made_of(heap, *rec.first()?)?;
        o.pid.set(pid);
        made.insert(pid, o.clone());
        new.push((pid, o));
        let mut at = 1;
        get_var(rec, &mut at)?;
        refs_in(rec, at, &mut todo)?;
    }
    for (pid, o) in &new {
        let rec = &objs[pid];
        let mut at = 1;
        let n = get_var(rec, &mut at)?;
        let map = o.is_map() == Some(true);
        let left = if map { n.checked_mul(2)? } else { n };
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
            copied.value(&v);
            add(prog, heap, &mut open, v);
        }
        if at != rec.len() {
            return None;
        }
        count(prog, heap, o);
    }
    copied.objects = new.len() as u32;
    Some(copied)
}

/// A slot read back: an object by its id from `made` (`build`).
pub(crate) fn slot_value<P>(b: &[u8], made: &HashMap<u32, Rc<Obj<P>>>) -> Option<Value<P>> {
    let mut at = 0;
    let v = match get_scalar(b, &mut at)? {
        Some(v) => v,
        None => {
            if b[at] != REF {
                return None;
            }
            at += 1;
            Value::Obj(made.get(&u32::try_from(get_var(b, &mut at)?).ok()?)?.clone())
        }
    };
    (at == b.len()).then_some(v)
}

/// The ids a slot names.
pub(crate) fn slot_refs(b: &[u8]) -> Vec<u32> {
    let mut out = Vec::new();
    let _ = refs_in(b, 0, &mut out);
    out
}

/// The user's shared memory a host gives a tick: `memory.world`, which the tick changes at once (undone with it), and
/// `memory.user` as the tick began. None where the host has none.
#[derive(Clone, Default)]
pub struct Shared {
    pub world: Option<Rc<RefCell<Kv>>>,
    pub user: Option<Rc<Kv>>,
}

/// Where bots' memory lives between ticks: a host's, for a user's bots on one world. A world tick runs each bot in
/// turn, then `end_tick`.
pub trait MemoryStore {
    /// `bot`'s memory as saved, for `Machine::start_from`; None for none.
    fn load_bot(&mut self, bot: &str) -> Option<BotImage>;

    /// What a tick of `bot` changed of its memory (`Bot::take_save`), once the tick stands.
    fn save_bot(&mut self, bot: &str, save: BotSave);

    /// `bot`'s memory as the last world tick left it, for `Host::peer_memory`.
    fn peer(&self, bot: &str) -> Option<Rc<BotImage>>;

    /// `memory.world` and `memory.user` as a tick of the world tick under way reads them, for `Host::shared`.
    fn shared(&self) -> Shared;

    /// The requests a tick of `bot` made (`Machine::take_requests`), in order, once the tick stands.
    fn send(&mut self, bot: &str, requests: Vec<UserRequest>);

    /// The world tick is over: the requests sent done in the order sent, each answered; a tick from now reads
    /// `memory.user` and other bots' memory as they are now.
    fn end_tick(&mut self);
}

/// A `MemoryStore` in memory, for one user on one world: the lab's and the ruler's.
#[derive(Default)]
pub struct MemStore {
    bots: BTreeMap<String, BotImage>,
    /// What other bots read of each, as the last world tick left it.
    published: HashMap<String, Rc<BotImage>>,
    /// Bots saved since the last world tick.
    saved: Vec<String>,
    world: Rc<RefCell<Kv>>,
    user: Kv,
    /// `memory.user` as the world tick began.
    snapshot: Rc<Kv>,
    queue: Vec<UserRequest>,
    /// What changed since the last `take_changed`, for the host to keep.
    changed: Changed,
    /// The world's memory's version then.
    world_seen: u64,
}

/// What of a store changed: bots by name, the world's memory, the user's.
#[derive(Default, Debug, Clone, PartialEq)]
pub struct Changed {
    pub bots: Vec<String>,
    pub world: bool,
    pub user: bool,
}

impl MemoryStore for MemStore {
    fn load_bot(&mut self, bot: &str) -> Option<BotImage> {
        self.bots.get(bot).cloned()
    }

    fn save_bot(&mut self, bot: &str, save: BotSave) {
        if save.is_empty() {
            return;
        }
        self.bots.entry(bot.to_owned()).or_default().apply(save);
        self.saved.push(bot.to_owned());
        self.changed.bots.push(bot.to_owned());
    }

    fn peer(&self, bot: &str) -> Option<Rc<BotImage>> {
        self.published.get(bot).cloned()
    }

    fn shared(&self) -> Shared {
        Shared { world: Some(self.world.clone()), user: Some(self.snapshot.clone()) }
    }

    fn send(&mut self, _: &str, requests: Vec<UserRequest>) {
        self.queue.extend(requests);
    }

    fn end_tick(&mut self) {
        let mut user = false;
        for r in self.queue.drain(..) {
            let (ok, a) = apply(&mut self.user, r.op, &r.key, &r.args).unwrap_or((false, Answer::Bytes(None)));
            user |= ok;
            r.cell.answer(ok, a);
        }
        if user {
            self.snapshot = Rc::new(self.user.clone());
            self.changed.user = true;
        }
        for b in self.saved.drain(..) {
            if let Some(img) = self.bots.get(&b) {
                self.published.insert(b, Rc::new(img.clone()));
            }
        }
    }
}

impl MemStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// What changed since this was last asked: bots by name, each once, and whether the world's or the user's memory.
    pub fn take_changed(&mut self) -> Changed {
        let mut c = std::mem::take(&mut self.changed);
        c.bots.sort();
        c.bots.dedup();
        let v = self.world.borrow().version;
        c.world = v != std::mem::replace(&mut self.world_seen, v);
        c
    }

    pub fn bot(&self, bot: &str) -> Option<&BotImage> {
        self.bots.get(bot)
    }

    pub fn world(&self) -> std::cell::Ref<'_, Kv> {
        self.world.borrow()
    }

    pub fn user(&self) -> &Kv {
        &self.user
    }

    /// `bot`'s memory as `image`, others reading it so at once.
    pub fn set_bot(&mut self, bot: &str, image: BotImage) {
        self.published.insert(bot.to_owned(), Rc::new(image.clone()));
        self.bots.insert(bot.to_owned(), image);
    }

    pub fn remove_bot(&mut self, bot: &str) {
        self.published.remove(bot);
        self.bots.remove(bot);
    }

    pub fn set_world(&mut self, mut kv: Kv) {
        let mut w = self.world.borrow_mut();
        kv.version = w.version + 1;
        *w = kv;
    }

    pub fn set_user(&mut self, kv: Kv) {
        self.snapshot = Rc::new(kv.clone());
        self.user = kv;
    }

    /// `bot`'s memory emptied, told changed (`take_changed`).
    pub fn clear_bot(&mut self, bot: &str) {
        self.set_bot(bot, BotImage::default());
        self.changed.bots.push(bot.to_owned());
    }

    pub fn clear_world(&mut self) {
        self.set_world(Kv::default());
    }

    pub fn clear_user(&mut self) {
        self.set_user(Kv::default());
        self.changed.user = true;
    }
}

impl Kv {
    /// As `from_bytes` reads it: the count of keys, then each key and its value, each a length and its bytes.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.bytes + 8 * self.map.len() + 4);
        put_var(&mut out, self.map.len() as u64);
        for (k, v) in &self.map {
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
            kv.put(k, Some(v.into()));
        }
        (at == b.len()).then_some(kv)
    }
}

impl BotImage {
    /// As `from_bytes` reads it: its keys as `Kv::to_bytes` writes them, then the count of objects and each one's id
    /// and record.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.bytes() + 8 * (self.roots.len() + self.objs.len()) + 8);
        put_var(&mut out, self.roots.len() as u64);
        for (k, v) in &self.roots {
            put_bytes(&mut out, k.as_bytes());
            put_bytes(&mut out, v);
        }
        put_var(&mut out, self.objs.len() as u64);
        for (id, v) in &self.objs {
            put_var(&mut out, *id as u64);
            put_bytes(&mut out, v);
        }
        out
    }

    /// `to_bytes`' written back; None for bytes that are not that. Its records are read when it is loaded.
    pub fn from_bytes(b: &[u8]) -> Option<BotImage> {
        let mut at = 0;
        let mut img = BotImage::default();
        for _ in 0..get_var(b, &mut at)? {
            let k = std::str::from_utf8(get_bytes(b, &mut at)?).ok()?.to_owned();
            img.roots.insert(k, get_bytes(b, &mut at)?.into());
        }
        for _ in 0..get_var(b, &mut at)? {
            let id = u32::try_from(get_var(b, &mut at)?).ok()?;
            img.objs.insert(id, get_bytes(b, &mut at)?.into());
        }
        (at == b.len()).then_some(img)
    }

    /// Key `key`'s value as `show` writes one: an object met again inside itself as `[Circular]`.
    pub fn show_key(&self, key: &str) -> Option<String> {
        let mut out = String::new();
        let mut open = Vec::new();
        self.show_slot(self.roots.get(key)?, &mut out, &mut open, 0)?;
        Some(out)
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
        for i in 0..if tag == MAP { n.checked_mul(2)? } else { n } {
            show_between(tag, i, out);
            r += self.show_slot(&rec[r..], out, open, deep + 1)?;
        }
        show_close(tag, out);
        open.pop();
        Some(at)
    }
}

fn put_bytes(out: &mut Vec<u8>, b: &[u8]) {
    put_var(out, b.len() as u64);
    out.extend_from_slice(b);
}

fn get_bytes<'b>(b: &'b [u8], at: &mut usize) -> Option<&'b [u8]> {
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
        match get_scalar::<()>(b, &mut at)? {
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
                        left: if tag == MAP { n.checked_mul(2)? } else { n },
                        done: 0,
                        number: objects,
                    });
                    objects += 1;
                    if !matches!(tag, LIST | SET | MAP) {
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
        _ => "[",
    });
}

fn show_close(tag: u8, out: &mut String) {
    out.push(if tag == LIST { ']' } else { '}' });
}

/// Before item `i` of an object: a comma, or a Map's arrow between a key and its value.
fn show_between(tag: u8, i: u64, out: &mut String) {
    if tag == MAP && i % 2 == 1 {
        out.push_str(" => ");
    } else if i > 0 {
        out.push_str(", ");
    }
}

/// The keys of `map` that start with `prefix`, in order: found from the first, not gone through.
pub(crate) fn keys_from<'a, V>(map: &'a BTreeMap<String, V>, prefix: &'a str) -> impl Iterator<Item = &'a str> {
    map.range::<str, _>((std::ops::Bound::Included(prefix), std::ops::Bound::Unbounded))
        .map(|(k, _)| k.as_str())
        .take_while(move |k| k.starts_with(prefix))
}
