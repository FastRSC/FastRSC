//! Objects with a home: a list once a script changes it or keeps it, and every Set, Map and script object. A list a
//! tick makes lives in the tick's heap (value.rs) until then, and its record there points to its object after, so that
//! every value of it is the one object still. An object is the same object from the tick it is made to the last that
//! reaches it.
//!
//! A kept object is in one graph: a bot's (its top-level variables and the objects they keep, counted in its
//! `MAX_KEPT`, `Obj::owner`), or a store's (`bot.memory`, `bot.worldMemory`: its root and the objects it holds, counted
//! in the store's cap, `Obj::home`). A bot's graph may hold an object of another graph for free: the bot is one of its
//! holders (store.rs). What an object holds is kept with it: its text and commands its own, out of the tick's heap
//! (`homed`).

use crate::api::{COMMAND_BYTES, ITEM_BYTES, OBJ_BYTES, UNIT_BYTES};
use crate::coll::CollData;
use crate::program::Program;
use crate::text::utf16_len;
use crate::value::{CmdRec, Heap, Over, Stack, Value, const_value, frames_of, spend, str_of, text_cost};
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;

/// No place, no store and no bot.
pub(crate) const NOWHERE: u32 = u32::MAX;

pub struct Obj<P> {
    pub(crate) serial: u32,
    /// The places of its owner's graph holding it: the bot's variables and its objects. 0 unless it has an owner.
    pub(crate) refs: Cell<u32>,
    /// The places of its home store holding it: the store's root, and its objects. 0 unless it has a home.
    pub(crate) srefs: Cell<u32>,
    /// The store it is in (store.rs `Store::id`); NOWHERE for none.
    pub(crate) home: Cell<u32>,
    /// The bot whose graph keeps it (store.rs `Acct::id`), an object with no home; NOWHERE for none.
    pub(crate) owner: Cell<u32>,
    /// The other bots whose graphs hold it, by their `Acct::id` in order, with the places each holds it in.
    pub(crate) holders: RefCell<Vec<(u32, u32)>>,
    /// The tick (store.rs `Table::epoch`) whose journal holds its keeping as the tick found it.
    pub(crate) noted: Cell<u32>,
    /// Its id in its store's save (`mem::Image`); 0 while it has none.
    pub(crate) pid: Cell<u32>,
    /// The tick whose save it is in: changed, or new to its store.
    pub(crate) saved: Cell<u32>,
    /// The tick that last logged a change of it, a list of a store, to save (run.rs `list_saved`).
    pub(crate) logged: Cell<u32>,
    /// What it takes, as api.rs's `MAX_KEPT` counts it: its items, and the text and commands they are (`extra`).
    pub(crate) bytes: Cell<u64>,
    /// Made in the tick running: a tick undone leaves it unreached, so its changes need no undoing.
    pub(crate) fresh: Cell<bool>,
    /// The for…of loops going through it: a Set's or Map's entries keep their places while one is.
    pub(crate) iters: Cell<u32>,
    /// Its place in the registry of its owner or its home (`Acct::objs`, `Store::objs`); NOWHERE outside one.
    pub(crate) slot: Cell<u32>,
    pub(crate) data: RefCell<Data<P>>,
}

pub enum Data<P> {
    List(VecDeque<Value<P>>),
    Coll(CollData<P>),
}

impl<P> Obj<P> {
    pub(crate) fn new(serial: u32, data: Data<P>, bytes: u64) -> Rc<Self> {
        Rc::new(Obj {
            serial,
            refs: Cell::new(0),
            srefs: Cell::new(0),
            home: Cell::new(NOWHERE),
            owner: Cell::new(NOWHERE),
            holders: RefCell::new(Vec::new()),
            noted: Cell::new(0),
            pid: Cell::new(0),
            saved: Cell::new(0),
            logged: Cell::new(0),
            bytes: Cell::new(bytes),
            fresh: Cell::new(true),
            iters: Cell::new(0),
            slot: Cell::new(NOWHERE),
            data: RefCell::new(data),
        })
    }

    #[inline]
    pub(crate) fn is_list(&self) -> bool {
        matches!(*self.data.borrow(), Data::List(_))
    }

    /// Whether it is a Map (true) or a Set (false); None for a list or a script's object.
    #[inline]
    pub(crate) fn is_map(&self) -> Option<bool> {
        match &*self.data.borrow() {
            Data::Coll(c) if !c.obj => Some(c.map),
            _ => None,
        }
    }

    /// Whether it is a script's object (`{a: 1}`).
    #[inline]
    pub(crate) fn is_object(&self) -> bool {
        matches!(&*self.data.borrow(), Data::Coll(c) if c.obj)
    }

    /// Whether a graph keeps it: a bot's or a store's.
    #[inline]
    pub(crate) fn kept(&self) -> bool {
        self.owner.get() != NOWHERE || self.home.get() != NOWHERE
    }

    #[inline]
    pub(crate) fn add_bytes(&self, n: i64) {
        self.bytes.set((self.bytes.get() as i64 + n) as u64);
    }

    /// The places bot `acct`'s graph holds it in, as a holder.
    pub(crate) fn held_by(&self, acct: u32) -> u32 {
        let h = self.holders.borrow();
        h.binary_search_by_key(&acct, |e| e.0).map_or(0, |i| h[i].1)
    }

    /// Its values, each once: a list's items, a Set's keys, a Map's or an object's keys and values.
    pub(crate) fn each(&self, mut f: impl FnMut(&Value<P>)) {
        match &*self.data.borrow() {
            Data::List(items) => items.iter().for_each(f),
            Data::Coll(c) => {
                for i in 0..c.keys.len() {
                    f(&c.keys[i]);
                    if c.map {
                        f(&c.vals[i]);
                    }
                }
            }
        }
    }

    /// The objects it holds, in order, a place each.
    pub(crate) fn children(&self, out: &mut Vec<Rc<Obj<P>>>) {
        self.each(|x| {
            if let Value::Obj(c) = x {
                out.push(c.clone());
            }
        });
    }
}

/// What a value an object holds takes beyond its item, as api.rs's `MAX_KEPT` counts it: a text its UTF-16 units, a
/// command its record and words.
pub(crate) fn extra<P>(prog: &Program, heap: &Heap<P>, v: &Value<P>) -> u64 {
    match v {
        Value::Lit(s) => UNIT_BYTES as u64 * prog.str_units(*s) as u64,
        Value::Sym { set, id } => UNIT_BYTES as u64 * set.units(*id) as u64,
        Value::Text { .. } | Value::Kept(_) => {
            UNIT_BYTES as u64 * utf16_len(str_of(prog, heap, v).expect("text")) as u64
        }
        Value::Cmd(_) | Value::KeptCmd(_) => {
            let why = crate::value::cmd_of(heap, v).expect("a command").why.clone();
            COMMAND_BYTES as u64 + extra(prog, heap, &why)
        }
        Value::Req(r) => r.holds as u64,
        _ => 0,
    }
}

/// What an item takes in a list: its own and `extra`.
#[inline]
pub(crate) fn item_bytes<P>(prog: &Program, heap: &Heap<P>, v: &Value<P>) -> u64 {
    ITEM_BYTES as u64 + extra(prog, heap, v)
}

/// How an object was kept as a tick first changed that: what `Machine::undo` puts back.
pub(crate) struct Kept {
    pub refs: u32,
    pub srefs: u32,
    pub home: u32,
    pub owner: u32,
    pub pid: u32,
    pub holders: Vec<(u32, u32)>,
}

impl Kept {
    pub(crate) fn of<P>(o: &Obj<P>) -> Box<Self> {
        Box::new(Kept {
            refs: o.refs.get(),
            srefs: o.srefs.get(),
            home: o.home.get(),
            owner: o.owner.get(),
            pid: o.pid.get(),
            holders: o.holders.borrow().clone(),
        })
    }
}

/// A change to an object made before the tick, and how to take it back (`Machine::undo`), newest last.
pub(crate) enum Undo<P> {
    /// Top-level variable `i` written: what it held, and what that kept.
    Global { i: u32, before: Value<P>, size: u32 },
    /// Item `i` of a list written.
    Item { o: Rc<Obj<P>>, i: u32, before: Value<P> },
    /// Items added at its end: back to `len`.
    Truncate { o: Rc<Obj<P>>, len: u32 },
    /// Items added at its start: `n` of them.
    DropFront { o: Rc<Obj<P>>, n: u32 },
    /// Its last item taken (`pop`).
    PushBack { o: Rc<Obj<P>>, v: Value<P> },
    /// Its first item taken (`shift`).
    PushFront { o: Rc<Obj<P>>, v: Value<P> },
    /// Its items from `at` on changed (`splice`, `sort`, `length = n`): back to `tail` from `at`.
    Tail { o: Rc<Obj<P>>, at: u32, tail: Box<[Value<P>]> },
    /// Its items reversed (`reverse`): reversed again.
    Reverse { o: Rc<Obj<P>> },
    /// A Set's or Map's entry added at slot `at`, which held `was`.
    Unput { o: Rc<Obj<P>>, at: u32, was: u64 },
    /// A Map's entry `i` given another value.
    Val { o: Rc<Obj<P>>, i: u32, before: Value<P> },
    /// Entry `i` deleted from slot `at`: its key, value and hash, boxed to keep the journal's entries small.
    Undelete { o: Rc<Obj<P>>, i: u32, at: u32, gone: Box<(Value<P>, Value<P>, u64)> },
    /// A Set or Map as it was before its index was made again or it was cleared.
    Whole { o: Rc<Obj<P>>, data: Box<CollData<P>> },
    /// An object's field added by its shape: taken back, the object of shape `was` again.
    Unfield { o: Rc<Obj<P>>, was: Rc<crate::shape::Shape> },
    /// An object's shape given up for an index: shape `was` again.
    Reshape { o: Rc<Obj<P>>, was: Rc<crate::shape::Shape> },
    /// What an object took before it changed.
    Bytes { o: Rc<Obj<P>>, before: u64 },
    /// How an object was kept before the tick changed that.
    Kept { o: Rc<Obj<P>>, was: Box<Kept> },
    /// What a bot's graph took, and the objects of other graphs it held, before the tick changed that.
    Acct { id: u32, kept: u64, foreign: u32, holding: u32 },
    /// What a store took, and its next save's state, before the tick changed it.
    Store { id: u32, kept: u64, next_pid: u32, dirty: u32, gone: u32, ops: u32, lists: u32 },
}

/// A value as an object may hold it past the tick: its text and commands its own, a list of the tick's heap its object
/// (`home`). Text costs its length (TEXT_SHIFT), as a kept variable's does. In a store (`shared`), a text of the
/// program's is its own too: a store's objects are read by bots of other programs.
pub(crate) fn homed<P: Clone>(
    prog: &Program,
    heap: &mut Heap<P>,
    work: &mut u32,
    v: &Value<P>,
    shared: bool,
) -> Result<Value<P>, Over> {
    Ok(match v {
        Value::Lit(_) | Value::Sym { .. } if shared => {
            let s = str_of(prog, heap, v).expect("text");
            spend(work, text_cost(s))?;
            Value::Kept(Rc::new(s.to_owned()))
        }
        Value::Lit(_) | Value::Sym { .. } | Value::Kept(_) => {
            spend(work, text_cost(str_of(prog, heap, v).expect("text")))?;
            v.clone()
        }
        Value::Text { .. } => {
            let s = str_of(prog, heap, v).expect("text");
            spend(work, text_cost(s))?;
            Value::Kept(Rc::new(s.to_owned()))
        }
        Value::Cmd(i) => {
            let c = &heap.cmds[*i as usize];
            let why = c.why.clone();
            let why = homed(prog, heap, work, &why, shared)?;
            let c = &heap.cmds[*i as usize];
            let stack = match &c.stack {
                Stack::Frame(f) => {
                    let mut out = Vec::new();
                    frames_of(&heap.frames, *f, &mut out);
                    out.into_boxed_slice()
                }
                Stack::Kept(s) => s.clone(),
                Stack::Carried(_) => unreachable!("a tick's command's stack"),
            };
            Value::KeptCmd(Rc::new(CmdRec {
                serial: c.serial,
                cmd: c.cmd,
                idle: c.idle,
                packet: c.packet.clone(),
                why,
                site: c.site,
                stack: Stack::Kept(stack),
            }))
        }
        Value::List(i) => Value::Obj(home(prog, heap, *i)),
        v => v.clone(),
    })
}

/// The home of the tick's list `i`: made, its items copied from the heap or the program, if it has none yet. The
/// list's every value is this object from now on.
pub(crate) fn home<P: Clone>(prog: &Program, heap: &mut Heap<P>, i: u32) -> Rc<Obj<P>> {
    let r = &heap.recs[i as usize];
    if let Some(o) = &r.home {
        return o.clone();
    }
    let (off, len) = (r.off as usize, r.len as usize);
    let items: VecDeque<Value<P>> = if r.pool {
        prog.pool[off..off + len].iter().map(|c| const_value(*c)).collect()
    } else {
        heap.lists[off..off + len].iter().cloned().collect()
    };
    let bytes = OBJ_BYTES as u64 + items.iter().map(|x| item_bytes(prog, heap, x)).sum::<u64>();
    let o = Obj::new(r.serial, Data::List(items), bytes);
    heap.recs[i as usize].home = Some(o.clone());
    heap.born.push(o.clone());
    o
}

/// An object emptied: what it held let go of, so that objects holding each other in a ring are freed.
pub(crate) fn empty<P>(o: &Obj<P>) {
    let gone = match &mut *o.data.borrow_mut() {
        Data::List(items) => std::mem::take(items),
        Data::Coll(c) => {
            let mut keys = std::mem::take(&mut c.keys);
            keys.append(&mut c.vals);
            keys.into()
        }
    };
    drop(gone);
}

#[cfg(test)]
mod tests {
    use super::Obj;
    use crate::api::{ITEM_BYTES, OBJ_BYTES};

    /// An empty object, the smallest a bot can keep many of, holds at most four times what it counts with the item
    /// that holds it: its record and the two counts its `Rc` keeps beside it.
    #[test]
    fn an_empty_object_holds_at_most_four_times_its_count() {
        let held = std::mem::size_of::<Obj<u32>>() + 2 * std::mem::size_of::<usize>();
        assert!(held <= 4 * (OBJ_BYTES + ITEM_BYTES) as usize, "an object holds {held} bytes of its own");
    }
}
