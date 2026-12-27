//! Live memory: the stores a user's bots on one world share, and the graphs of objects that keep what a bot keeps.
//!
//! A store is a root object and the objects it reaches: `bot.memory`, each running bot's own, and `bot.worldMemory`,
//! the user's on the world. Every object a store's root reaches is homed in that store (`Obj::home`), and no other:
//! stores' graphs are disjoint, and a store counts what its objects take against its cap. A bot's graph is its
//! top-level variables and the objects with no home they keep (`Obj::owner`), counted against its `MAX_KEPT`.
//!
//! A bot's graph may hold an object of another graph, a store's or another bot's, for free: it is one of the object's
//! holders, by its place in the run order (`Acct::id`), with the places it holds it in. An object written into a store
//! moves there with the objects without a home it reaches, or, where it reaches one of another store, is copied. An
//! object that leaves its graph, no longer reached there, while a holder holds it, is the first holder's: kept by that
//! bot from then on, counted in its `MAX_KEPT` even past it, though the bot did nothing to come to keep it (a write of
//! its that grows it then faults).
//!
//! Each count is kept as each place changes, and journalled as a tick first changes it, so that a tick undone puts
//! every graph back as the tick found it. Objects that hold each other in a ring that leaves its graph are found when
//! the graph is counted again from its roots, as it would go past its cap (`recount_bot`, `recount_store`).
//!
//! Everything here is on one thread: a user's bots on a world run one after another.

use crate::api::{HOLD, KEEP_LIST, MAX_MEMORY, MAX_SHARED, SAVE_SHIFT, STEP, STORE_OBJECT, STORE_REF};
use crate::coll;
use crate::coll::CollData;
use crate::mem::{self, Change, Image, Kv, Save};
use crate::obj::{Data, Kept, NOWHERE, Obj, Undo, empty, homed};
use crate::program::Program;
use crate::value::{Heap, Over, Value, spend, str_of, text_cost};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::{Rc, Weak};

/// The world's store's id: the first.
pub const WORLD: u32 = 0;

/// The memory of one user's bots on one world: its stores, by id, the world's the first, and its bots' graphs, by
/// their place in the run order.
pub struct Table<P> {
    /// The serials of every object its bots make: an object is equal to itself alone, whichever bot reads it.
    pub(crate) serial: Cell<u32>,
    /// Counts the ticks run: what an object's or a graph's journal entry (`Obj::noted`) is marked with.
    pub(crate) epoch: Cell<u32>,
    pub(crate) stores: RefCell<Vec<Option<Rc<Store<P>>>>>,
    /// Each running bot's store, by the bot's name.
    pub(crate) names: RefCell<HashMap<Box<str>, u32>>,
    pub(crate) accts: RefCell<Vec<Option<Rc<Acct<P>>>>>,
    /// `bot.userMemory` as the world tick began.
    pub(crate) user: RefCell<Rc<Kv>>,
    /// The stores changed since they were last saved, each once.
    pub(crate) changed: RefCell<Vec<u32>>,
}

/// A bot's graph: what it keeps, and the objects of other graphs it holds.
pub(crate) struct Acct<P> {
    pub id: u32,
    /// Its bot's own store.
    pub store: Cell<u32>,
    /// What it keeps, as `MAX_KEPT` counts it: its variables' own and its objects'.
    pub kept: Cell<u64>,
    /// The objects of another store or another bot it holds: what other bots may change.
    pub foreign: Cell<u32>,
    pub noted: Cell<u32>,
    /// Its objects, each at its `Obj::slot`.
    pub objs: RefCell<Vec<Rc<Obj<P>>>>,
    /// The objects it holds as a holder: each one once or more, and some it no longer holds.
    pub held: RefCell<Vec<Rc<Obj<P>>>>,
    /// The objects it holds as a holder.
    pub holding: Cell<u32>,
}

/// A store: a root object and the objects it reaches, and what changed of them since they were saved.
pub struct Store<P> {
    pub(crate) id: u32,
    /// Its bot's name; empty for the world's.
    pub(crate) name: Box<str>,
    /// Its bot's graph (`Acct::id`); NOWHERE for the world's.
    pub(crate) owner: Cell<u32>,
    pub(crate) cap: u64,
    pub(crate) root: RefCell<Rc<Obj<P>>>,
    /// What its objects take, as its cap counts them (`root_kept`).
    pub(crate) kept: Cell<u64>,
    pub(crate) noted: Cell<u32>,
    /// Its objects but its root, each at its `Obj::slot`.
    pub(crate) objs: RefCell<Vec<Rc<Obj<P>>>>,
    pub(crate) saving: RefCell<Saving<P>>,
    /// Written by a bot other than its own since its own last ran.
    pub(crate) poked: Cell<bool>,
    /// In `Table::changed`.
    pub(crate) listed: Cell<bool>,
    /// Open: a running bot's, or the world's.
    pub(crate) open: Cell<bool>,
    pub(crate) table: Weak<Table<P>>,
}

/// What changed of a store since it was last saved: objects to write again or for the first time, and the ids of
/// those it no longer holds.
pub(crate) struct Saving<P> {
    pub next_pid: u32,
    pub dirty: Vec<Rc<Obj<P>>>,
    pub gone: Vec<u32>,
    /// Entries of Sets, Maps and objects set or deleted, in order: each its object, its key, and whether deleted.
    pub ops: Vec<(Rc<Obj<P>>, Value<P>, bool)>,
    /// Changes of lists, in order: each its list and the change.
    pub lists: Vec<(Rc<Obj<P>>, ListOp)>,
}

/// A change of a list of a store, as its save is to say it: its items as they are once the tick is over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ListOp {
    /// Items added at its end (`push`, or an item written past it and those before it).
    Push(u32),
    /// Items added at its start.
    Unshift(u32),
    Pop,
    Shift,
    /// The item at that index written.
    Set(u32),
}

impl<P> Saving<P> {
    fn new(next_pid: u32, dirty: Vec<Rc<Obj<P>>>) -> Self {
        Saving { next_pid, dirty, gone: Vec::new(), ops: Vec::new(), lists: Vec::new() }
    }
}

/// A store's root's id in its save.
pub(crate) const ROOT_PID: u32 = 1;

/// A graph: a bot's (`Acct::id`) or a store's (`Store::id`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Place {
    Bot(u32),
    Store(u32),
}

#[derive(Clone, Copy)]
enum Step {
    Hold(Place),
    LetGo(Place),
}

/// Why a value cannot go into a store.
pub(crate) enum Halt {
    /// The tick's work ran out.
    Over,
    /// The store cannot hold it (mem.rs `refused`).
    Refused(&'static str),
}

impl From<Over> for Halt {
    fn from(_: Over) -> Self {
        Halt::Over
    }
}

/// How a step pays for what it goes through.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Pay {
    /// Charged as it goes: past the tick's budget it stops.
    Charged,
    /// Charged without stopping: what a write that made another bot keep an object owes.
    Owed,
    /// Paid already (`Keep::movable`).
    Paid,
}

impl<P: Clone> Table<P> {
    pub fn new() -> Rc<Self> {
        Rc::new_cyclic(|me: &Weak<Self>| {
            let world = Store::new(WORLD, "", MAX_SHARED as u64, 1, me.clone());
            Table {
                serial: Cell::new(1),
                epoch: Cell::new(0),
                stores: RefCell::new(vec![Some(Rc::new(world))]),
                names: RefCell::new(HashMap::new()),
                accts: RefCell::new(Vec::new()),
                user: RefCell::new(Rc::new(Kv::default())),
                changed: RefCell::new(Vec::new()),
            }
        })
    }

    #[inline]
    pub(crate) fn store(&self, id: u32) -> Rc<Store<P>> {
        self.stores.borrow()[id as usize].clone().expect("an open store")
    }

    #[inline]
    pub(crate) fn acct(&self, id: u32) -> Rc<Acct<P>> {
        self.accts.borrow()[id as usize].clone().expect("a running bot's graph")
    }

    pub fn world(&self) -> Rc<Store<P>> {
        self.store(WORLD)
    }

    /// The store of the running bot named `name`.
    pub fn named(&self, name: &str) -> Option<Rc<Store<P>>> {
        let id = *self.names.borrow().get(name)?;
        self.stores.borrow()[id as usize].clone()
    }

    /// A tick begins: its mark (`Obj::noted`).
    pub(crate) fn tick(&self) -> u32 {
        let e = self.epoch.get().wrapping_add(1).max(1);
        self.epoch.set(e);
        e
    }

    pub(crate) fn next_serial(&self) -> u32 {
        let n = self.serial.get().wrapping_add(1);
        self.serial.set(n);
        n
    }

    /// Bot `name`'s store opened, as `image` saved it (None for none): with whether the image read, the store empty
    /// where it did not.
    pub(crate) fn open(self: &Rc<Self>, name: &str, image: Option<&Image>) -> (Rc<Store<P>>, bool) {
        let id = self.stores.borrow().len() as u32;
        let serial = self.next_serial();
        let s = Rc::new(Store::new(id, name, MAX_MEMORY as u64, serial, Rc::downgrade(self)));
        self.stores.borrow_mut().push(Some(s.clone()));
        self.names.borrow_mut().insert(name.into(), id);
        let read = image.is_none_or(|img| self.load(&s, img));
        (s, read)
    }

    /// A graph for a bot starting, whose own store is `store`: last in the run order.
    pub(crate) fn add_acct(&self, store: u32) -> Rc<Acct<P>> {
        let mut accts = self.accts.borrow_mut();
        let a = Rc::new(Acct {
            id: accts.len() as u32,
            store: Cell::new(store),
            kept: Cell::new(0),
            foreign: Cell::new(0),
            noted: Cell::new(0),
            objs: RefCell::new(Vec::new()),
            held: RefCell::new(Vec::new()),
            holding: Cell::new(0),
        });
        accts.push(Some(a.clone()));
        drop(accts);
        self.store(store).owner.set(a.id);
        a
    }

    /// Store `s`, empty, as `image` saved it: false for an image that is not the format, the store then empty.
    fn load(&self, s: &Store<P>, image: &Image) -> bool {
        let prog = Program::default();
        let mut heap: Heap<P> = Heap { serial: self.serial.get(), ..Heap::default() };
        let root = s.root.borrow().clone();
        let image = image.compacted();
        let made =
            if image.objs.is_empty() { Some(HashMap::new()) } else { mem::build(&prog, &mut heap, &image.objs, &root) };
        let read = made.is_some();
        match made {
            Some(made) => {
                for o in made.values() {
                    o.home.set(s.id);
                }
                s.saving.borrow_mut().next_pid =
                    image.objs.keys().next_back().map_or(ROOT_PID, |m| *m).max(ROOT_PID) + 1;
            }
            None => {
                *root.data.borrow_mut() = Data::Coll(CollData::new_obj());
                mem::count(&prog, &heap, &root);
            }
        }
        root.home.set(s.id);
        let (mut work, mut released, mut undo) = (0, Vec::new(), Vec::new());
        let mut keep = Keep::new(&prog, &mut heap, &mut work, self, &mut released, &mut undo);
        keep.journal = false;
        keep.recount_store(s, true);
        drop(keep);
        let mut sv = s.saving.borrow_mut();
        sv.dirty.clear();
        sv.gone.clear();
        sv.ops.clear();
        sv.lists.clear();
        if image.objs.is_empty() {
            // A store saved for the first time writes its root whole.
            sv.dirty.push(root.clone());
        }
        drop(sv);
        for o in heap.born.drain(..).chain(released) {
            o.fresh.set(false);
            if !o.kept() {
                empty(&o);
            }
        }
        self.serial.set(heap.serial);
        read
    }

    /// Store `s` as `image` saved it, in place of all it held: what other bots hold of that theirs (`close`).
    pub(crate) fn reset(&self, s: &Store<P>, image: &Image) -> bool {
        self.detach_all(s);
        let serial = self.next_serial();
        let root = new_root(s.id, serial);
        s.kept.set(root_kept(&root));
        *s.root.borrow_mut() = root;
        *s.saving.borrow_mut() = Saving::new(ROOT_PID + 1, Vec::new());
        self.load(s, image)
    }

    /// Every object of store `s` out of it, its root too: what other bots hold of them theirs, the rest let go of.
    fn detach_all(&self, s: &Store<P>) {
        let prog = Program::default();
        let mut heap: Heap<P> = Heap::default();
        let (mut work, mut released, mut undo) = (0, Vec::new(), Vec::new());
        let mut keep = Keep::new(&prog, &mut heap, &mut work, self, &mut released, &mut undo);
        keep.journal = false;
        keep.recount_store(s, false);
        drop(keep);
        for o in released {
            if !o.kept() {
                empty(&o);
            }
        }
    }

    /// Store `id` closed, its bot stopped: what other bots hold of it theirs, the rest let go of. Its save stays.
    pub(crate) fn close(&self, id: u32) {
        let Some(s) = self.stores.borrow()[id as usize].clone() else { return };
        self.detach_all(&s);
        s.open.set(false);
        self.names.borrow_mut().remove(&s.name);
        self.stores.borrow_mut()[id as usize] = None;
    }

    /// Bot graph `id` gone, its bot stopped: what other bots hold of its objects theirs, the rest let go of; it holds
    /// nothing any more.
    pub(crate) fn drop_acct(&self, id: u32) {
        let Some(a) = self.accts.borrow().get(id as usize).cloned().flatten() else { return };
        let prog = Program::default();
        let mut heap: Heap<P> = Heap::default();
        let (mut work, mut released, mut undo) = (0, Vec::new(), Vec::new());
        let mut keep = Keep::new(&prog, &mut heap, &mut work, self, &mut released, &mut undo);
        keep.journal = false;
        let mut seen = HashSet::new();
        for o in a.held.take() {
            if seen.insert(Rc::as_ptr(&o)) {
                let n = o.held_by(id);
                if n > 0 {
                    keep.entry(&o, &a, -(n as i64));
                }
            }
        }
        for o in a.objs.take() {
            o.slot.set(NOWHERE);
            o.refs.set(0);
            o.owner.set(NOWHERE);
            keep.left(&o, Place::Bot(id), false);
        }
        keep.drain();
        drop(keep);
        self.accts.borrow_mut()[id as usize] = None;
        for o in released {
            if !o.kept() {
                empty(&o);
            }
        }
    }

    /// What changed of store `s` since its last save, to apply to its image (`Image::apply`): objects new to it or
    /// changed otherwise written whole, the entries set and deleted of the others; nothing while it holds more than
    /// its cap, what was saved standing until it holds less again.
    pub(crate) fn take_save(&self, s: &Store<P>) -> Save {
        let mut save = Save::default();
        if s.kept.get() > s.cap {
            return save;
        }
        let prog = Program::default();
        let heap: Heap<P> = Heap::default();
        let mut sv = s.saving.borrow_mut();
        let mut todo: Vec<Rc<Obj<P>>> = std::mem::take(&mut sv.dirty);
        todo.retain(|o| o.home.get() == s.id);
        let whole: HashSet<*const Obj<P>> = todo.iter().map(Rc::as_ptr).collect();
        let mut next = sv.next_pid;
        // Ids first, in the order changed, so that each is saved once: an object found through another is one with
        // none yet, given one as it is found.
        for o in &todo {
            if o.pid.get() == 0 {
                o.pid.set(next);
                next += 1;
            }
        }
        let mut ids = Ids { next, more: Vec::new() };
        let mut log: Vec<u8> = Vec::new();
        let mut at: Option<Rc<Obj<P>>> = None;
        for (o, k, deleted) in std::mem::take(&mut sv.ops) {
            if o.home.get() != s.id || whole.contains(&Rc::as_ptr(&o)) {
                continue;
            }
            if at.as_ref().is_none_or(|a| !Rc::ptr_eq(a, &o))
                && let Some(a) = at.replace(o.clone())
            {
                save.objs.push((a.pid.get(), Change::Entries(std::mem::take(&mut log))));
            }
            if deleted {
                if !matches!(&k, Value::Obj(x) if x.pid.get() == 0) {
                    mem::put_delete(&mut log, &prog, &heap, &k, &mut |x| ids.of(x));
                }
                continue;
            }
            let data = o.data.borrow();
            let Data::Coll(c) = &*data else { unreachable!("a Set, Map or object") };
            let h = coll::hash(&prog, &heap, &k);
            if let Some(i) = c.find(&prog, &heap, &k, h) {
                mem::put_entry(&mut log, &prog, &heap, &c.keys[i], c.map.then(|| &c.vals[i]), &mut |x| ids.of(x));
            }
        }
        if let Some(a) = at {
            save.objs.push((a.pid.get(), Change::Entries(log)));
        }
        // Each list's changes together, in the order made: a list in a store before this tick has its id.
        let mut lists = std::mem::take(&mut sv.lists);
        lists.retain(|(o, _)| o.home.get() == s.id && !whole.contains(&Rc::as_ptr(o)));
        lists.sort_by_key(|(o, _)| o.pid.get());
        let mut set = Vec::new();
        for ops in lists.chunk_by(|a, b| Rc::ptr_eq(&a.0, &b.0)) {
            let o = &ops[0].0;
            debug_assert!(o.pid.get() != 0, "a list saved before");
            let mut log = Vec::new();
            if list_edit(&mut log, &prog, &heap, o, ops.iter().map(|x| x.1), &mut set, &mut |x| ids.of(x)) {
                save.objs.push((o.pid.get(), Change::Entries(log)));
            }
        }
        todo.append(&mut ids.more);
        todo.sort_unstable_by_key(|o| std::cmp::Reverse(o.pid.get()));
        todo.dedup_by_key(|o| o.pid.get());
        let mut buf = Vec::new();
        while let Some(o) = todo.pop() {
            let id = o.pid.get();
            mem::record_into(&mut buf, &prog, &heap, &o, &mut |x| ids.of(x));
            todo.append(&mut ids.more);
            save.objs.push((id, Change::Whole(Rc::from(&buf[..]))));
        }
        let next = ids.next;
        sv.next_pid = next;
        let mut gone = std::mem::take(&mut sv.gone);
        gone.sort_unstable();
        gone.dedup();
        save.objs.extend(gone.into_iter().map(|id| (id, Change::Gone)));
        save
    }
}

/// The ids a save gives the objects it finds without one: those it writes whole once found.
struct Ids<P> {
    next: u32,
    more: Vec<Rc<Obj<P>>>,
}

impl<P> Ids<P> {
    fn of(&mut self, x: &Rc<Obj<P>>) -> u32 {
        if x.pid.get() == 0 {
            x.pid.set(self.next);
            self.next += 1;
            self.more.push(x.clone());
        }
        x.pid.get()
    }
}

/// What `ops`, the changes of list `o` since its save, come to, written to `out` as one edit (mem.rs `put_list_edit`):
/// its items as the save has them, some taken off each end and some written, then items added at each end, each
/// written as it is now. False where they come to none. `set` is scratch.
fn list_edit<P: Clone>(
    out: &mut Vec<u8>,
    prog: &Program,
    heap: &Heap<P>,
    o: &Rc<Obj<P>>,
    ops: impl Iterator<Item = ListOp> + Clone,
    set: &mut Vec<u32>,
    pid: &mut impl FnMut(&Rc<Obj<P>>) -> u32,
) -> bool {
    let data = o.data.borrow();
    let Data::List(items) = &*data else { unreachable!("a list") };
    let grew: i64 = ops
        .clone()
        .map(|op| match op {
            ListOp::Push(n) | ListOp::Unshift(n) => n as i64,
            ListOp::Pop | ListOp::Shift => -1,
            ListOp::Set(_) => 0,
        })
        .sum();
    let was = items.len() as i64 - grew;
    debug_assert!(was >= 0, "a list's changes since its save");
    // Its items now: `front` new ones, then those it had from `lo` on that are left (`left`), then `back` new ones.
    let (mut lo, mut left, mut front, mut back) = (0u32, was as u32, 0u32, 0u32);
    set.clear();
    for op in ops {
        match op {
            ListOp::Push(n) => back += n,
            ListOp::Unshift(n) => front += n,
            ListOp::Pop if back > 0 => back -= 1,
            ListOp::Pop if left > 0 => left -= 1,
            ListOp::Pop => front -= 1,
            ListOp::Shift if front > 0 => front -= 1,
            ListOp::Shift if left > 0 => {
                lo += 1;
                left -= 1;
            }
            ListOp::Shift => back -= 1,
            ListOp::Set(i) if i >= front && i - front < left => set.push(lo + i - front),
            ListOp::Set(_) => {}
        }
    }
    set.retain(|&k| k >= lo && k < lo + left);
    set.sort_unstable();
    set.dedup();
    let hi = was as u32 - lo - left;
    if lo == 0 && hi == 0 && front == 0 && back == 0 && set.is_empty() {
        return false;
    }
    let len = items.len();
    let sets = set.iter().map(|&k| (k - lo, &items[(front + k - lo) as usize]));
    let ends = (items.range(..front as usize), items.range(len - back as usize..));
    mem::put_list_edit(out, prog, heap, (lo, hi), sets, ends, pid);
    true
}

/// What store root `root` takes as its store's cap counts it: its items, not its record (`OBJ_BYTES`), which every
/// store has. The store's other objects are counted whole.
pub(crate) fn root_kept<P>(root: &Obj<P>) -> u64 {
    root.bytes.get() - crate::api::OBJ_BYTES as u64
}

/// An empty root of store `id`.
fn new_root<P: Clone>(id: u32, serial: u32) -> Rc<Obj<P>> {
    let data = CollData::new_obj();
    let bytes = crate::api::OBJ_BYTES as u64 + data.bytes();
    let root = Obj::new(serial, Data::Coll(data), bytes);
    root.fresh.set(false);
    root.home.set(id);
    root.srefs.set(1);
    root.pid.set(ROOT_PID);
    root
}

impl<P> Store<P> {
    fn new(id: u32, name: &str, cap: u64, serial: u32, table: Weak<Table<P>>) -> Self
    where
        P: Clone,
    {
        let root = new_root(id, serial);
        Store {
            id,
            name: name.into(),
            owner: Cell::new(NOWHERE),
            cap,
            kept: Cell::new(root_kept(&root)),
            root: RefCell::new(root.clone()),
            noted: Cell::new(0),
            objs: RefCell::new(Vec::new()),
            saving: RefCell::new(Saving::new(ROOT_PID + 1, vec![root.clone()])),
            poked: Cell::new(false),
            listed: Cell::new(false),
            open: Cell::new(true),
            table,
        }
    }

    pub fn id(&self) -> u32 {
        self.id
    }

    /// What its objects take, as its cap counts it.
    pub fn kept(&self) -> u64 {
        self.kept.get()
    }

    pub(crate) fn root(&self) -> Rc<Obj<P>> {
        self.root.borrow().clone()
    }

    /// Its name in a fault.
    pub(crate) fn label(&self) -> &'static str {
        if self.id == WORLD { "bot.worldMemory" } else { "bot.memory" }
    }

    pub(crate) fn table(&self) -> Rc<Table<P>> {
        self.table.upgrade().expect("a store's table")
    }
}

impl<P> Drop for Store<P> {
    fn drop(&mut self) {
        for o in self.objs.get_mut().drain(..) {
            empty(&o);
        }
        empty(&self.root.borrow());
    }
}

/// `o` into a registry, at its end.
fn register<P>(list: &RefCell<Vec<Rc<Obj<P>>>>, o: &Rc<Obj<P>>) {
    let mut l = list.borrow_mut();
    o.slot.set(l.len() as u32);
    l.push(o.clone());
}

/// `o` out of a registry, where it is in it.
fn unregister<P>(list: &RefCell<Vec<Rc<Obj<P>>>>, o: &Obj<P>) {
    let k = o.slot.get();
    if k == NOWHERE {
        return;
    }
    let mut l = list.borrow_mut();
    debug_assert!(std::ptr::eq(&*l[k as usize], o), "an object at its slot");
    l.swap_remove(k as usize);
    if let Some(moved) = l.get(k as usize) {
        moved.slot.set(k);
    }
    o.slot.set(NOWHERE);
}

/// A value to make its own as a graph keeps it (`homed`): a text of the tick's, a list, a command; in a store
/// (`shared`) a text of the program's too.
#[inline]
pub(crate) fn unhomed<P>(x: &Value<P>, shared: bool) -> bool {
    match x {
        Value::Text { .. } | Value::List(_) | Value::Cmd(_) => true,
        Value::Lit(_) | Value::Sym { .. } => shared,
        _ => false,
    }
}

/// An object's values, mutable: a list's items, or its keys and a Map's or object's values.
fn parts<P>(d: &mut Data<P>) -> (&mut [Value<P>], &mut [Value<P>]) {
    match d {
        Data::List(items) => items.as_mut_slices(),
        Data::Coll(c) => (&mut c.keys[..], &mut c.vals[..]),
    }
}

/// What changes graphs, within a tick: its work, its journal and the objects it let go of, in a table. Outside a tick
/// (`journal` false) nothing is journalled.
pub(crate) struct Keep<'a, P> {
    pub prog: &'a Program,
    pub heap: &'a mut Heap<P>,
    pub work: &'a mut u32,
    pub table: &'a Table<P>,
    pub released: &'a mut Vec<Rc<Obj<P>>>,
    pub undo: &'a mut Vec<Undo<P>>,
    pub epoch: u32,
    pub journal: bool,
    todo: Vec<(Rc<Obj<P>>, Step)>,
    pay: Pay,
}

impl<'a, P: Clone> Keep<'a, P> {
    pub(crate) fn new(
        prog: &'a Program,
        heap: &'a mut Heap<P>,
        work: &'a mut u32,
        table: &'a Table<P>,
        released: &'a mut Vec<Rc<Obj<P>>>,
        undo: &'a mut Vec<Undo<P>>,
    ) -> Self {
        let epoch = table.epoch.get();
        Keep { prog, heap, work, table, released, undo, epoch, journal: true, todo: Vec::new(), pay: Pay::Charged }
    }

    /// How `o` is kept, journalled as the tick first changes it.
    #[inline]
    pub(crate) fn note(&mut self, o: &Rc<Obj<P>>) {
        if self.journal && o.noted.get() != self.epoch {
            o.noted.set(self.epoch);
            self.undo.push(Undo::Kept { o: o.clone(), was: Kept::of(o) });
        }
    }

    #[inline]
    pub(crate) fn note_acct(&mut self, a: &Acct<P>) {
        if self.journal && a.noted.get() != self.epoch {
            a.noted.set(self.epoch);
            self.undo.push(Undo::Acct {
                id: a.id,
                kept: a.kept.get(),
                foreign: a.foreign.get(),
                holding: a.holding.get(),
            });
        }
    }

    /// Store `s` about to change: journalled as the tick first changes it, and to be saved.
    #[inline]
    pub(crate) fn note_store(&mut self, s: &Store<P>) {
        if self.journal && s.noted.get() != self.epoch {
            s.noted.set(self.epoch);
            let sv = s.saving.borrow();
            self.undo.push(Undo::Store {
                id: s.id,
                kept: s.kept.get(),
                next_pid: sv.next_pid,
                dirty: sv.dirty.len() as u32,
                gone: sv.gone.len() as u32,
                ops: sv.ops.len() as u32,
                lists: sv.lists.len() as u32,
            });
        }
        if !s.listed.replace(true) {
            self.table.changed.borrow_mut().push(s.id);
        }
    }

    /// Object `o` of store `s` changed or new to it: saved again once the tick is over.
    #[inline]
    pub(crate) fn dirty(&mut self, s: &Store<P>, o: &Rc<Obj<P>>) {
        self.note_store(s);
        if o.saved.get() != self.epoch {
            o.saved.set(self.epoch);
            s.saving.borrow_mut().dirty.push(o.clone());
        }
    }

    #[inline]
    fn pay(&mut self, n: u32) -> Result<(), Over> {
        match self.pay {
            Pay::Charged => spend(self.work, n),
            Pay::Owed => {
                let _ = spend(self.work, n);
                Ok(())
            }
            Pay::Paid => Ok(()),
        }
    }

    /// One place more of graph `at` holds `v`: an object new to a bot's graph is kept by it, charged `KEEP_LIST` and a
    /// `STEP` an item, its items made its own and kept in turn; one without a home new to a store moves there with
    /// those it reaches (paid by `movable`). An object of another graph held by a bot's is charged `HOLD`.
    pub(crate) fn hold(&mut self, v: &Value<P>, at: Place) -> Result<(), Over> {
        let Value::Obj(o) = v else { return Ok(()) };
        self.pay = Pay::Charged;
        self.todo.push((o.clone(), Step::Hold(at)));
        self.run()
    }

    /// One place fewer of graph `at` holds `v`: an object no place of its graph holds leaves it, its first holder's
    /// from then on, else let go of (`released`).
    pub(crate) fn let_go(&mut self, v: &Value<P>, at: Place) {
        let Value::Obj(o) = v else { return };
        self.todo.push((o.clone(), Step::LetGo(at)));
        self.drain();
    }

    pub(crate) fn drain(&mut self) {
        self.pay = Pay::Owed;
        let _ = self.run();
    }

    fn run(&mut self) -> Result<(), Over> {
        while let Some((o, step)) = self.todo.pop() {
            let r = match step {
                Step::Hold(Place::Bot(a)) => self.hold_bot(o, a),
                Step::Hold(Place::Store(s)) => {
                    self.hold_store(o, s);
                    Ok(())
                }
                Step::LetGo(Place::Bot(a)) => {
                    self.let_go_bot(o, a);
                    Ok(())
                }
                Step::LetGo(Place::Store(s)) => {
                    self.let_go_store(o, s);
                    Ok(())
                }
            };
            if r.is_err() {
                self.todo.clear();
                return r;
            }
        }
        Ok(())
    }

    fn hold_bot(&mut self, o: Rc<Obj<P>>, a: u32) -> Result<(), Over> {
        let (home, owner) = (o.home.get(), o.owner.get());
        if home == NOWHERE && owner == a {
            self.note(&o);
            o.refs.set(o.refs.get() + 1);
            return Ok(());
        }
        if home != NOWHERE || owner != NOWHERE {
            self.pay(HOLD)?;
            let acct = self.table.acct(a);
            self.entry(&o, &acct, 1);
            return Ok(());
        }
        self.pay(KEEP_LIST)?;
        let acct = self.table.acct(a);
        self.note(&o);
        self.note_acct(&acct);
        o.owner.set(a);
        o.refs.set(1);
        register(&acct.objs, &o);
        acct.kept.set(acct.kept.get() + o.bytes.get());
        let mut data = o.data.borrow_mut();
        let (x, y) = parts(&mut data);
        for x in x.iter_mut().chain(y.iter_mut()) {
            self.pay(STEP)?;
            if unhomed(x, false) {
                *x = homed(self.prog, self.heap, self.work, x, false)?;
            }
            if let Value::Obj(c) = x {
                self.todo.push((c.clone(), Step::Hold(Place::Bot(a))));
            }
        }
        Ok(())
    }

    fn let_go_bot(&mut self, o: Rc<Obj<P>>, a: u32) {
        if o.home.get() != NOWHERE || o.owner.get() != a {
            let acct = self.table.acct(a);
            self.entry(&o, &acct, -1);
            return;
        }
        self.note(&o);
        let r = o.refs.get() - 1;
        o.refs.set(r);
        if r > 0 {
            return;
        }
        let acct = self.table.acct(a);
        self.note_acct(&acct);
        o.owner.set(NOWHERE);
        unregister(&acct.objs, &o);
        acct.kept.set(acct.kept.get() - o.bytes.get());
        self.left(&o, Place::Bot(a), true);
    }

    fn hold_store(&mut self, o: Rc<Obj<P>>, s: u32) {
        let home = o.home.get();
        if home == s {
            self.note(&o);
            o.srefs.set(o.srefs.get() + 1);
            return;
        }
        assert_eq!(home, NOWHERE, "an object of another store moved into one");
        let store = self.table.store(s);
        self.note(&o);
        self.dirty(&store, &o);
        self.rehome(&o, s);
        o.home.set(s);
        o.srefs.set(1);
        let was = o.owner.replace(NOWHERE);
        if was != NOWHERE {
            let acct = self.table.acct(was);
            self.note_acct(&acct);
            unregister(&acct.objs, &o);
            acct.kept.set(acct.kept.get() - o.bytes.get());
            let r = o.refs.replace(0);
            // Its owner's places, but those of the objects moving with it, are its places as a holder now.
            self.entry(&o, &acct, r as i64);
        }
        register(&store.objs, &o);
        store.kept.set(store.kept.get() + o.bytes.get());
        let mut kids = Vec::new();
        o.children(&mut kids);
        for c in kids {
            if was != NOWHERE {
                self.todo.push((c.clone(), Step::LetGo(Place::Bot(was))));
            }
            self.todo.push((c, Step::Hold(Place::Store(s))));
        }
    }

    fn let_go_store(&mut self, o: Rc<Obj<P>>, s: u32) {
        debug_assert_eq!(o.home.get(), s, "a store's place holds an object of its own");
        self.note(&o);
        let r = o.srefs.get() - 1;
        o.srefs.set(r);
        if r > 0 {
            return;
        }
        let store = self.table.store(s);
        self.out_of(&store, &o);
        self.left(&o, Place::Store(s), true);
    }

    /// Object `o`, of store `s`, out of it: no home, not saved there.
    fn out_of(&mut self, s: &Store<P>, o: &Rc<Obj<P>>) {
        self.note(o);
        self.note_store(s);
        self.rehome(o, NOWHERE);
        o.home.set(NOWHERE);
        o.srefs.set(0);
        unregister(&s.objs, o);
        s.kept.set(s.kept.get() - o.bytes.get());
        let pid = o.pid.replace(0);
        if pid != 0 {
            s.saving.borrow_mut().gone.push(pid);
        }
    }

    /// `o`, which left graph `from` and has no home and no owner now, its first holder's, else let go of. What it
    /// holds a place more of the heir's, and, where `counted`, a place fewer of `from`'s.
    pub(crate) fn left(&mut self, o: &Rc<Obj<P>>, from: Place, counted: bool) {
        let heir = o.holders.borrow().first().map(|e| e.0);
        let mut kids = Vec::new();
        o.children(&mut kids);
        let Some(h) = heir else {
            self.released.push(o.clone());
            if counted {
                self.todo.extend(kids.into_iter().map(|c| (c, Step::LetGo(from))));
            }
            return;
        };
        let acct = self.table.acct(h);
        self.note(o);
        self.note_acct(&acct);
        let n = o.held_by(h);
        self.entry(o, &acct, -(n as i64));
        o.owner.set(h);
        o.refs.set(n);
        register(&acct.objs, o);
        acct.kept.set(acct.kept.get() + o.bytes.get());
        let _ = self.pay(KEEP_LIST.saturating_add(STEP.saturating_mul(kids.len() as u32)));
        for c in kids {
            if counted {
                self.todo.push((c.clone(), Step::LetGo(from)));
            }
            self.todo.push((c, Step::Hold(Place::Bot(h))));
        }
    }

    /// `o`'s home becomes `to`: its holders that hold it from another graph than their own store's counted so.
    fn rehome(&mut self, o: &Rc<Obj<P>>, to: u32) {
        let from = o.home.get();
        let holders = o.holders.borrow().clone();
        for (b, _) in holders {
            let acct = self.table.acct(b);
            let own = acct.store.get();
            let (was, now) = (from != own, to != own);
            if was != now {
                self.note_acct(&acct);
                acct.foreign.set(if now { acct.foreign.get() + 1 } else { acct.foreign.get() - 1 });
            }
        }
    }

    /// Bot `a`'s places holding `o` as a holder, `delta` more.
    pub(crate) fn entry(&mut self, o: &Rc<Obj<P>>, a: &Acct<P>, delta: i64) {
        if delta == 0 {
            return;
        }
        self.note(o);
        let foreign = o.home.get() != a.store.get();
        let mut h = o.holders.borrow_mut();
        match h.binary_search_by_key(&a.id, |e| e.0) {
            Ok(i) => {
                let n = h[i].1 as i64 + delta;
                debug_assert!(n >= 0, "a holder's places");
                if n > 0 {
                    h[i].1 = n as u32;
                    return;
                }
                h.remove(i);
                drop(h);
                self.note_acct(a);
                a.holding.set(a.holding.get() - 1);
                if foreign {
                    a.foreign.set(a.foreign.get() - 1);
                }
            }
            Err(i) => {
                debug_assert!(delta > 0, "a holder's places");
                h.insert(i, (a.id, delta as u32));
                drop(h);
                a.held.borrow_mut().push(o.clone());
                self.note_acct(a);
                a.holding.set(a.holding.get() + 1);
                if foreign {
                    a.foreign.set(a.foreign.get() + 1);
                }
            }
        }
    }

    /// Whether object `o`, with no home, can move into store `s` with the objects without a home it reaches: none of
    /// them reaches an object of another store. Its values made their own as a store's are on the way (`homed`), and
    /// the move paid for: `KEEP_LIST` and `STORE_OBJECT` an object, a `STEP` a value, `STORE_REF` one an object,
    /// a `STEP` and its cost a text, and a `STEP` per 2^`SAVE_SHIFT` bytes of each object's record as its save writes it
    /// (`mem::slot_bytes`). Refused where one of them is what a store cannot hold.
    pub(crate) fn movable(&mut self, o: &Rc<Obj<P>>, s: u32) -> Result<bool, Halt> {
        let mut seen: HashSet<*const Obj<P>> = HashSet::new();
        seen.insert(Rc::as_ptr(o));
        let mut todo = vec![o.clone()];
        while let Some(o) = todo.pop() {
            spend(self.work, KEEP_LIST + STORE_OBJECT)?;
            let mut data = o.data.borrow_mut();
            let (x, y) = parts(&mut data);
            // Its record's tag and count at their longest, then its items.
            let mut bytes = 4u64;
            for x in x.iter_mut().chain(y.iter_mut()) {
                bytes += mem::slot_bytes(self.prog, self.heap, x);
                spend(self.work, STEP)?;
                if let Some(why) = mem::refused(x) {
                    return Err(Halt::Refused(why));
                }
                if unhomed(x, true) {
                    *x = homed(self.prog, self.heap, self.work, x, true)?;
                }
                if let Some(t) = str_of(self.prog, self.heap, x) {
                    spend(self.work, STEP + text_cost(t))?;
                }
                if let Value::Obj(c) = x {
                    spend(self.work, STORE_REF)?;
                    match c.home.get() {
                        h if h == s => {}
                        NOWHERE => {
                            if seen.insert(Rc::as_ptr(c)) {
                                todo.push(c.clone());
                            }
                        }
                        _ => return Ok(false),
                    }
                }
            }
            spend(self.work, ((bytes >> SAVE_SHIFT) * STEP as u64).min(u32::MAX as u64) as u32)?;
        }
        Ok(true)
    }

    /// `v`, an object without a home that `movable` found can move, into store `s`.
    pub(crate) fn move_in(&mut self, v: &Value<P>, s: u32) {
        let Value::Obj(o) = v else { return };
        self.pay = Pay::Paid;
        self.todo.push((o.clone(), Step::Hold(Place::Store(s))));
        let _ = self.run();
    }

    /// Bot `a`'s graph counted again from its variables: its objects and the places it holds others in, and what it
    /// keeps, `sizes` its variables' own. Those of its objects it no longer reaches leave it (`left`). A `STEP` an item
    /// gone through, charged without stopping.
    pub(crate) fn recount_bot(&mut self, a: &Acct<P>, globals: &[Value<P>], sizes: &[u32]) {
        self.note_acct(a);
        let mine = a.objs.take();
        for o in &mine {
            self.note(o);
            o.refs.set(0);
            o.slot.set(NOWHERE);
        }
        // Those it no longer holds stay listed: an undo of the tick may make it hold them again.
        let mut seen = HashSet::new();
        let mut held: Vec<Rc<Obj<P>>> = a.held.take();
        held.retain(|o| seen.insert(Rc::as_ptr(o)));
        for o in &held {
            let h = o.holders.borrow_mut();
            if let Ok(i) = h.binary_search_by_key(&a.id, |e| e.0) {
                drop(h);
                self.note(o);
                o.holders.borrow_mut()[i].1 = 0;
            }
        }
        *a.held.borrow_mut() = held;
        let mut kept: u64 = sizes.iter().map(|&s| s as u64).sum();
        let mut todo: Vec<Rc<Obj<P>>> = Vec::new();
        let mut steps = 0u64;
        let count = |k: &mut Self, v: &Value<P>, todo: &mut Vec<Rc<Obj<P>>>, kept: &mut u64| {
            let Value::Obj(o) = v else { return };
            if o.home.get() == NOWHERE && o.owner.get() == a.id {
                o.refs.set(o.refs.get() + 1);
                if o.refs.get() == 1 {
                    register(&a.objs, o);
                    *kept += o.bytes.get();
                    todo.push(o.clone());
                }
            } else {
                let mut h = o.holders.borrow_mut();
                if let Ok(i) = h.binary_search_by_key(&a.id, |e| e.0) {
                    h[i].1 += 1;
                } else {
                    drop(h);
                    k.entry(o, a, 1);
                }
            }
        };
        for g in globals {
            count(self, g, &mut todo, &mut kept);
        }
        while let Some(o) = todo.pop() {
            let mut kids = Vec::new();
            o.each(|x| kids.push(x.clone()));
            steps += 1 + kids.len() as u64;
            for x in &kids {
                count(self, x, &mut todo, &mut kept);
            }
        }
        let held = a.held.borrow().clone();
        for o in &held {
            let zero = o.holders.borrow().iter().any(|e| e.0 == a.id && e.1 == 0);
            if zero {
                let mut h = o.holders.borrow_mut();
                let i = h.binary_search_by_key(&a.id, |e| e.0).expect("an entry");
                h[i].1 = 1;
                drop(h);
                self.entry(o, a, -1);
            }
        }
        a.kept.set(kept);
        let _ = spend(self.work, (steps.min(u32::MAX as u64) as u32).saturating_mul(STEP));
        for o in mine {
            if o.refs.get() == 0 && o.owner.get() == a.id {
                o.owner.set(NOWHERE);
                self.left(&o, Place::Bot(a.id), false);
            }
        }
        self.drain();
    }

    /// Bot `a`'s graph counted again without its variables, for a write of another bot's that took it past its cap, by
    /// trial deletion: the places its objects hold each other in taken off those each counts, an object with places
    /// left is held by a variable, and those it reaches stay; the rest leave it (`left`), and the places they held
    /// let go of. Exact, as `recount_bot` is. A `STEP` an object and an item gone through, charged without stopping.
    pub(crate) fn collect_bot(&mut self, a: &Acct<P>) {
        let objs = a.objs.borrow().clone();
        let mine = |c: &Obj<P>| c.home.get() == NOWHERE && c.owner.get() == a.id;
        let mut inner = vec![0u32; objs.len()];
        let mut steps = objs.len() as u64;
        for o in &objs {
            o.each(|x| {
                steps += 1;
                if let Value::Obj(c) = x
                    && mine(c)
                {
                    inner[c.slot.get() as usize] += 1;
                }
            });
        }
        let mut live = vec![false; objs.len()];
        let mut todo: Vec<usize> = (0..objs.len()).filter(|&i| objs[i].refs.get() > inner[i]).collect();
        for &i in &todo {
            live[i] = true;
        }
        while let Some(i) = todo.pop() {
            objs[i].each(|x| {
                if let Value::Obj(c) = x
                    && mine(c)
                    && !std::mem::replace(&mut live[c.slot.get() as usize], true)
                {
                    todo.push(c.slot.get() as usize);
                }
            });
        }
        let _ = spend(self.work, (steps.min(u32::MAX as u64) as u32).saturating_mul(STEP));
        if live.iter().all(|&l| l) {
            return;
        }
        self.note_acct(a);
        let dead: Vec<Rc<Obj<P>>> = (0..objs.len()).filter(|&i| !live[i]).map(|i| objs[i].clone()).collect();
        for o in &dead {
            let mut kids = Vec::new();
            o.children(&mut kids);
            for c in kids {
                if !mine(&c) {
                    self.entry(&c, a, -1);
                } else if live[c.slot.get() as usize] {
                    self.note(&c);
                    c.refs.set(c.refs.get() - 1);
                }
            }
        }
        for o in dead {
            self.note(&o);
            o.refs.set(0);
            unregister(&a.objs, &o);
            a.kept.set(a.kept.get() - o.bytes.get());
            o.owner.set(NOWHERE);
            self.left(&o, Place::Bot(a.id), false);
        }
        self.drain();
    }

    /// Store `s` counted again from its root: its objects, and what they take. Those it no longer reaches leave it
    /// (`left`); without `from_root`, all of them, its root too. A `STEP` an item gone through, charged without
    /// stopping.
    pub(crate) fn recount_store(&mut self, s: &Store<P>, from_root: bool) {
        self.note_store(s);
        let mut mine = s.objs.take();
        for o in &mine {
            self.note(o);
            o.srefs.set(0);
            o.slot.set(NOWHERE);
        }
        let root = s.root();
        self.note(&root);
        let mut kept = 0;
        let mut steps = 0u64;
        if from_root {
            root.srefs.set(1);
            kept = root_kept(&root);
            let mut todo = vec![root.clone()];
            while let Some(o) = todo.pop() {
                let mut kids = Vec::new();
                o.children(&mut kids);
                steps += 1 + kids.len() as u64;
                for c in kids {
                    debug_assert_eq!(c.home.get(), s.id, "a store's object holds its own");
                    c.srefs.set(c.srefs.get() + 1);
                    if c.srefs.get() == 1 && !Rc::ptr_eq(&c, &root) {
                        register(&s.objs, &c);
                        kept += c.bytes.get();
                        todo.push(c);
                    }
                }
            }
        } else {
            root.srefs.set(0);
            mine.push(root);
        }
        s.kept.set(kept);
        let _ = spend(self.work, (steps.min(u32::MAX as u64) as u32).saturating_mul(STEP));
        for o in mine {
            if o.srefs.get() == 0 && o.home.get() == s.id {
                self.rehome(&o, NOWHERE);
                o.home.set(NOWHERE);
                let pid = o.pid.replace(0);
                if pid != 0 && pid != ROOT_PID {
                    s.saving.borrow_mut().gone.push(pid);
                }
                self.left(&o, Place::Store(s.id), false);
            }
        }
        self.drain();
    }
}

impl<P> Drop for Acct<P> {
    fn drop(&mut self) {
        for o in self.objs.get_mut().drain(..) {
            empty(&o);
        }
    }
}

impl<P: Clone> Table<P> {
    /// `o` into (`into`) or out of graph `at`'s registry: none for a store's root.
    fn reregister(&self, at: Place, o: &Rc<Obj<P>>, into: bool) {
        let list = |l: &RefCell<Vec<Rc<Obj<P>>>>| if into { register(l, o) } else { unregister(l, o) };
        match at {
            Place::Bot(a) => list(&self.acct(a).objs),
            Place::Store(s) => {
                let s = self.store(s);
                if !Rc::ptr_eq(&s.root.borrow(), o) {
                    list(&s.objs);
                }
            }
        }
    }

    /// Object `o` kept as `was` again (`Machine::undo`): in its graph's registry again, and out of the one it went to.
    pub(crate) fn unkeep(&self, o: &Rc<Obj<P>>, was: &Kept) {
        let now = registry_of(o);
        o.refs.set(was.refs);
        o.srefs.set(was.srefs);
        o.home.set(was.home);
        o.owner.set(was.owner);
        o.pid.set(was.pid);
        *o.holders.borrow_mut() = was.holders.clone();
        let then = registry_of(o);
        if now == then {
            return;
        }
        if let Some(r) = now {
            self.reregister(r, o, false);
        }
        if let Some(r) = then {
            self.reregister(r, o, true);
        }
    }
}

/// The graph whose registry holds `o`: its home's or its owner's.
fn registry_of<P>(o: &Obj<P>) -> Option<Place> {
    if o.home.get() != NOWHERE {
        Some(Place::Store(o.home.get()))
    } else if o.owner.get() != NOWHERE {
        Some(Place::Bot(o.owner.get()))
    } else {
        None
    }
}

/// Bot `a`'s objects it holds as a holder, each once, those it no longer holds dropped: once they are many more than
/// it holds.
pub(crate) fn compact_held<P>(a: &Acct<P>) {
    let mut held = a.held.borrow_mut();
    if held.len() <= 2 * a.holding.get() as usize + 16 {
        return;
    }
    let mut seen = HashSet::new();
    held.retain(|o| seen.insert(Rc::as_ptr(o)) && o.held_by(a.id) > 0);
}

impl<P: Clone> Table<P> {
    /// Store `s` recorded whole, its objects numbered as they are found from its root: what its save comes to.
    pub fn snapshot(&self, s: &Store<P>) -> Image {
        let prog = Program::default();
        let heap: Heap<P> = Heap::default();
        let mut ids: HashMap<*const Obj<P>, u32> = HashMap::new();
        let root = s.root();
        ids.insert(Rc::as_ptr(&root), ROOT_PID);
        let mut todo = vec![root];
        let mut img = Image::default();
        let mut buf = Vec::new();
        while let Some(o) = todo.pop() {
            let id = ids[&Rc::as_ptr(&o)];
            mem::record_into(&mut buf, &prog, &heap, &o, &mut |x: &Rc<Obj<P>>| {
                let next = ids.len() as u32 + ROOT_PID;
                *ids.entry(Rc::as_ptr(x)).or_insert_with(|| {
                    todo.push(x.clone());
                    next
                })
            });
            img.objs.insert(id, Rc::from(&buf[..]));
        }
        img
    }

    /// Store `s`'s counts against its objects: each one's places in it, what it takes, and that it holds no object of
    /// another graph. The first that differs, said.
    pub(crate) fn audit_store(&self, s: &Store<P>) -> Result<(), String> {
        let root = s.root();
        let mut places: HashMap<*const Obj<P>, u32> = HashMap::new();
        places.insert(Rc::as_ptr(&root), 1);
        let objs = s.objs.borrow();
        let mut kept = root_kept(&root);
        for (i, o) in objs.iter().enumerate() {
            if o.home.get() != s.id || o.owner.get() != NOWHERE || o.slot.get() != i as u32 {
                return Err(format!("store {}: object {} registered as another's", s.id, o.serial));
            }
            kept += o.bytes.get();
        }
        for o in objs.iter().chain(std::iter::once(&root)) {
            let mut kids = Vec::new();
            o.children(&mut kids);
            for c in kids {
                if c.home.get() != s.id {
                    return Err(format!("store {}: object {} holds {} of another graph", s.id, o.serial, c.serial));
                }
                *places.entry(Rc::as_ptr(&c)).or_default() += 1;
            }
        }
        let accts = self.accts.borrow();
        for o in objs.iter().chain(std::iter::once(&root)) {
            for &(b, _) in o.holders.borrow().iter() {
                let Some(Some(a)) = accts.get(b as usize) else {
                    return Err(format!("store {}: object {} held by bot {b}, stopped", s.id, o.serial));
                };
                if !a.held.borrow().iter().any(|x| Rc::ptr_eq(x, o)) {
                    return Err(format!("store {}: object {} held by bot {b}, not among its held", s.id, o.serial));
                }
            }
        }
        drop(accts);
        for o in objs.iter().chain(std::iter::once(&root)) {
            let n = places.get(&Rc::as_ptr(o)).copied().unwrap_or(0);
            if o.srefs.get() != n {
                return Err(format!("store {}: object {} counts {} places of {}", s.id, o.serial, o.srefs.get(), n));
            }
        }
        if places.len() != objs.len() + 1 {
            return Err(format!("store {}: {} objects held, {} registered", s.id, places.len(), objs.len() + 1));
        }
        if s.kept.get() != kept {
            return Err(format!("store {}: keeps {} of {}", s.id, s.kept.get(), kept));
        }
        Ok(())
    }

    /// Bot graph `a`'s counts against its variables (`globals`, what each keeps beside its objects `sizes`) and its
    /// objects: each object's places in it, as its owner or a holder, what it keeps, and the objects of other graphs
    /// it counts as held from another store's. The first that differs, said.
    pub(crate) fn audit_bot(&self, a: &Acct<P>, globals: &[Value<P>], sizes: &[u32]) -> Result<(), String> {
        let objs = a.objs.borrow();
        let mut kept: u64 = sizes.iter().map(|&s| s as u64).sum();
        let mut places: HashMap<*const Obj<P>, (Rc<Obj<P>>, u32)> = HashMap::new();
        let mut count = |v: &Value<P>| {
            if let Value::Obj(o) = v {
                places.entry(Rc::as_ptr(o)).or_insert_with(|| (o.clone(), 0)).1 += 1;
            }
        };
        globals.iter().for_each(&mut count);
        for (i, o) in objs.iter().enumerate() {
            if o.owner.get() != a.id || o.home.get() != NOWHERE || o.slot.get() != i as u32 {
                return Err(format!("bot {}: object {} registered as another's", a.id, o.serial));
            }
            kept += o.bytes.get();
            o.each(&mut count);
        }
        let mut foreign = 0;
        let mut holding = 0;
        for (o, n) in places.values() {
            let owned = o.owner.get() == a.id && o.home.get() == NOWHERE;
            let has = if owned { o.refs.get() } else { o.held_by(a.id) };
            if has != *n {
                return Err(format!("bot {}: object {} counts {has} places of {n}", a.id, o.serial));
            }
            if !owned {
                holding += 1;
                foreign += (o.home.get() != a.store.get()) as u32;
            }
        }
        for o in objs.iter() {
            if !places.contains_key(&Rc::as_ptr(o)) && o.refs.get() != 0 {
                return Err(format!("bot {}: object {} counts {} places of none", a.id, o.serial, o.refs.get()));
            }
        }
        for o in a.held.borrow().iter() {
            if o.held_by(a.id) > 0 && !places.contains_key(&Rc::as_ptr(o)) {
                return Err(format!("bot {}: holds object {} from no place", a.id, o.serial));
            }
        }
        if a.kept.get() != kept || a.foreign.get() != foreign || a.holding.get() != holding {
            return Err(format!(
                "bot {}: keeps {} of {kept}, holds {} of {holding}, {} of {foreign} foreign",
                a.id,
                a.kept.get(),
                a.holding.get(),
                a.foreign.get()
            ));
        }
        Ok(())
    }
}
