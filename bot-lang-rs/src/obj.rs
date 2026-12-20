//! Objects with a home: a list once a script changes it or keeps it, and every Set and Map. A list a tick makes lives
//! in the tick's heap (value.rs) until then, and its record there points to its home after, so that every value of it
//! is the one object still. An object is the same object from the tick it is made to the last that reaches it.
//!
//! An object is kept while a kept place holds it: a top-level variable or a kept object (`Obj::refs` counts them). What
//! a kept object holds is kept too: its text and commands are its own, out of the tick's heap (`Keep::homed`), and what
//! it takes counts in the bot's `MAX_KEPT` (`Obj::bytes`), from the line that keeps it: `Keep::adopt` as it becomes
//! kept, `Keep::release` as no kept place holds it any more, and each change to a kept one by what it adds or takes
//! away. Objects that hold each other in a ring keep each other's counts up once no variable reaches them; they still
//! count against `MAX_KEPT`, until a recount from the variables (run.rs's `recount`) finds them unreached.

use crate::api::{COMMAND_BYTES, ITEM_BYTES, KEEP_LIST, STEP, UNIT_BYTES};
use crate::coll::CollData;
use crate::program::Program;
use crate::text::utf16_len;
use crate::value::{CmdRec, Heap, Over, Stack, Value, const_value, frames_of, spend, str_of, text_cost};
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;

/// No place in a bot's registry.
pub(crate) const NOWHERE: u32 = u32::MAX;

pub struct Obj<P> {
    pub(crate) serial: u32,
    /// The kept places holding it: the bot's variables and kept objects.
    pub(crate) refs: Cell<u32>,
    /// The places of `bot.memory` holding it: its keys and objects held there (mem.rs).
    pub(crate) mrefs: Cell<u32>,
    /// Its id in the bot's saved memory (`BotImage`); 0 while it has none.
    pub(crate) pid: Cell<u32>,
    /// The run it last changed in, held in `bot.memory`: to be saved again once that run is over.
    pub(crate) saved: Cell<u32>,
    /// What it takes, as api.rs's `MAX_KEPT` counts it: its items, and the text and commands they are (`extra`).
    pub(crate) bytes: Cell<u64>,
    /// Made in the tick running: a tick undone leaves it unreached, so its changes need no undoing.
    pub(crate) fresh: Cell<bool>,
    /// The for…of loops going through it: a Set's or Map's entries keep their places while one is.
    pub(crate) iters: Cell<u32>,
    /// Its place in its bot's registry (`Bot::objs`); `NOWHERE` outside it.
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
            mrefs: Cell::new(0),
            pid: Cell::new(0),
            saved: Cell::new(0),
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

    /// Whether it is a Map (true) or a Set (false); None for a list.
    #[inline]
    pub(crate) fn is_map(&self) -> Option<bool> {
        match &*self.data.borrow() {
            Data::Coll(c) => Some(c.map),
            Data::List(_) => None,
        }
    }

    #[inline]
    pub(crate) fn kept(&self) -> bool {
        self.refs.get() > 0 || self.mrefs.get() > 0
    }

    /// Whether `bot.memory` holds it.
    #[inline]
    pub(crate) fn in_memory(&self) -> bool {
        self.mrefs.get() > 0
    }

    #[inline]
    pub(crate) fn add_bytes(&self, n: i64) {
        self.bytes.set((self.bytes.get() as i64 + n) as u64);
    }
}

/// What a value an object holds takes beyond its item, as api.rs's `MAX_KEPT` counts it: a text its UTF-16 units, a
/// command its record and words.
pub(crate) fn extra<P>(prog: &Program, heap: &Heap<P>, v: &Value<P>) -> u64 {
    match v {
        Value::Lit(_) | Value::Text { .. } | Value::Kept(_) => {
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
    /// A Set's or Map's entry added at slot `at`, which held `was`.
    Unput { o: Rc<Obj<P>>, at: u32, was: u64 },
    /// A Map's entry `i` given another value.
    Val { o: Rc<Obj<P>>, i: u32, before: Value<P> },
    /// Entry `i` deleted from slot `at`: its key, value and hash, boxed to keep the journal's entries small.
    Undelete { o: Rc<Obj<P>>, i: u32, at: u32, gone: Box<(Value<P>, Value<P>, u64)> },
    /// A Set or Map as it was before its index was made again or it was cleared.
    Whole { o: Rc<Obj<P>>, data: Box<CollData<P>> },
    /// What an object took before it changed.
    Bytes { o: Rc<Obj<P>>, before: u64 },
    /// A key of `memory.world` changed: what it held.
    World { key: String, before: Option<Rc<[u8]>> },
    /// `memory.world` cleared: what it held.
    WorldAll(Box<crate::mem::Kv>),
}

/// What keeps values for a bot: the tick's work to charge, the bot's kept bytes, and the objects let go of this tick.
/// With `mem`, for `bot.memory`: its places counted (`Obj::mrefs`) and its bytes, not the variables'.
pub(crate) struct Keep<'a, P> {
    pub prog: &'a Program,
    pub heap: &'a mut Heap<P>,
    pub work: &'a mut u32,
    pub kept: &'a mut u64,
    pub released: &'a mut Vec<Rc<Obj<P>>>,
    pub mem: Option<MemKeep<'a, P>>,
}

/// What keeping in `bot.memory` notes for its save: the objects to save, the ids of those gone, and the run.
pub(crate) struct MemKeep<'a, P> {
    pub dirty: &'a mut Vec<Rc<Obj<P>>>,
    pub gone: &'a mut Vec<u32>,
    pub run: u32,
}

/// Why a value was not kept.
pub(crate) enum Halt {
    /// The tick's work ran out.
    Over,
    /// `bot.memory` cannot hold it (mem.rs `refused`).
    Refused(&'static str),
}

impl From<Over> for Halt {
    fn from(_: Over) -> Self {
        Halt::Over
    }
}

impl<P: Clone> Keep<'_, P> {
    /// The value as an object may hold it past the tick: its text and commands its own, a list of the tick's heap its
    /// home (`home`). Text costs its length (TEXT_SHIFT), as a kept variable's does.
    pub(crate) fn homed(&mut self, v: &Value<P>) -> Result<Value<P>, Over> {
        Ok(match v {
            Value::Lit(_) | Value::Kept(_) => {
                spend(self.work, text_cost(str_of(self.prog, self.heap, v).expect("text")))?;
                v.clone()
            }
            Value::Text { .. } => {
                let s = str_of(self.prog, self.heap, v).expect("text");
                spend(self.work, text_cost(s))?;
                Value::Kept(Rc::new(s.to_owned()))
            }
            Value::Cmd(i) => {
                let c = &self.heap.cmds[*i as usize];
                let why = c.why.clone();
                let why = self.homed(&why)?;
                let c = &self.heap.cmds[*i as usize];
                let stack = match &c.stack {
                    Stack::Frame(f) => {
                        let mut out = Vec::new();
                        frames_of(&self.heap.frames, *f, &mut out);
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
            Value::List(i) => Value::Obj(home(self.prog, self.heap, *i)),
            v => v.clone(),
        })
    }

    /// One kept place more holds `v`: an object kept for the first time is charged `KEEP_LIST` and a unit an item, its
    /// items made its own (`homed`) and kept in turn, and what it takes counted kept.
    pub(crate) fn adopt(&mut self, v: &Value<P>) -> Result<(), Halt> {
        let Value::Obj(o) = v else { return Ok(()) };
        let in_mem = self.mem.is_some();
        let mut todo = Vec::new();
        held(o, &mut todo, in_mem);
        while let Some(o) = todo.pop() {
            spend(self.work, KEEP_LIST)?;
            *self.kept += o.bytes.get();
            if let Some(m) = &mut self.mem
                && o.saved.get() != m.run
            {
                o.saved.set(m.run);
                m.dirty.push(o.clone());
            }
            let mut data = o.data.borrow_mut();
            let items: Box<dyn Iterator<Item = &mut Value<P>>> = match &mut *data {
                Data::List(items) => Box::new(items.iter_mut()),
                Data::Coll(c) => Box::new(c.keys.iter_mut().chain(c.vals.iter_mut())),
            };
            for x in items {
                spend(self.work, STEP)?;
                if in_mem && let Some(why) = crate::mem::refused(x) {
                    return Err(Halt::Refused(why));
                }
                if matches!(x, Value::Text { .. } | Value::Cmd(_) | Value::List(_)) {
                    *x = self.homed(x)?;
                }
                if let Value::Obj(c) = x {
                    held(c, &mut todo, in_mem);
                }
            }
        }
        Ok(())
    }

    /// One kept place fewer holds `v`: an object no kept place holds any more is no longer counted kept, nor what it
    /// alone held; each is let go of (`released`), to be emptied at the tick's end if nothing holds it then.
    pub(crate) fn release(&mut self, v: &Value<P>) {
        let Value::Obj(o) = v else { return };
        let in_mem = self.mem.is_some();
        let mut todo = Vec::new();
        let_go(o, &mut todo, in_mem);
        while let Some(o) = todo.pop() {
            *self.kept -= o.bytes.get();
            if let Some(m) = &mut self.mem
                && o.pid.get() != 0
            {
                m.gone.push(o.pid.replace(0));
            }
            match &*o.data.borrow() {
                Data::List(items) => items.iter().for_each(|x| {
                    if let Value::Obj(c) = x {
                        let_go(c, &mut todo, in_mem)
                    }
                }),
                Data::Coll(c) => c.keys.iter().chain(&c.vals).for_each(|x| {
                    if let Value::Obj(c) = x {
                        let_go(c, &mut todo, in_mem)
                    }
                }),
            }
            self.released.push(o);
        }
    }
}

/// A kept place more holds `o`, of `bot.memory` where `mem`: to go through where it was kept by none such.
fn held<P>(o: &Rc<Obj<P>>, todo: &mut Vec<Rc<Obj<P>>>, mem: bool) {
    let refs = if mem { &o.mrefs } else { &o.refs };
    refs.set(refs.get() + 1);
    if refs.get() == 1 {
        todo.push(o.clone());
    }
}

/// A kept place fewer holds `o`, of `bot.memory` where `mem`: to go through where none such does now.
fn let_go<P>(o: &Rc<Obj<P>>, todo: &mut Vec<Rc<Obj<P>>>, mem: bool) {
    let refs = if mem { &o.mrefs } else { &o.refs };
    refs.set(refs.get() - 1);
    if refs.get() == 0 {
        todo.push(o.clone());
    }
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
    let bytes = items.iter().map(|x| item_bytes(prog, heap, x)).sum();
    let o = Obj::new(r.serial, Data::List(items), bytes);
    heap.recs[i as usize].home = Some(o.clone());
    heap.born.push(o.clone());
    o
}
