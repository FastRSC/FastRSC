//! Runs a program one tick at a time: `onTick` from the top, and what it returns is sent. The trace (marks) is made only when asked for: the interpreter
//! is compiled twice, with and without it, so a tick that is not watched pays nothing for it. What the trace's words
//! need evaluated (a warning's condition, read with its values) is evaluated either way, since it counts as work and asks
//! the host. tests/corpus.json.gz holds what every tick must come to: the runs of the TypeScript interpreter this
//! followed step for step, the lab's until it ran on this.

use crate::api::{
    ANSWER_ITEM, ARG_ITEM, BUDGET, CALL_NODE, COMMAND_BYTES, COPY_ITEM, COPY_OBJECT, Command, CompareOp, DEF_KINDS,
    DIGITS, ENTRY, FACT, FIND, FRACTION, ITEM_BYTES, KEPT_CHANGE, KIND, LIST, LOG_ENTRY, MAX_CALLS, MAX_COMMANDS,
    MAX_DEPTH, MAX_HOST_TEXT, MAX_KEPT, MAX_LIST, MAX_MADE, MAX_MESSAGE, MAX_TEXT, MEMORY, MathFn, NOTE, NOTE_HOLE,
    NOTE_LINES, Name, PAIR, PUT, REHASH, RESAVE, REVERSE_ITEM, RUNAWAY, RUNAWAY_UNBUDGETED, SAVE_ENTRY, SAVE_ITEM,
    SAVE_LIST, SAVE_SHIFT, SCAN_SHIFT, SEARCH_SHIFT, SLOT_BYTES, SORT_ITEM, STEP, TEST, TEXT_ITEM, TEXT_METHOD,
    TEXT_SHIFT, UNIT_BYTES, again_cost, ask_cost, asked_again, command_cost, rem_cost,
};
use crate::asks::{Asks, Call, Found};
use crate::coll::{self, CollData};
use crate::host::{Again, Host, Lin, Made, Operand, Other, Test};
use crate::mem::{UserRequest, slot_bytes};
use crate::notes::{self as notes, Notes, Pending, TEXT_LINE, Writer};
use crate::obj::{Data, NOWHERE, Obj, Undo, empty, extra, home, homed};
use crate::program::{ArithOp, AssignOp, ConstVal, NONE, Program, S, Side, Span, X};
use crate::sets::Set;
use crate::store::{Acct, Halt, Keep, ListOp, Place, Store, Table, compact_held, unhomed};
use crate::text::{self, js_num, json_str, utf16_cmp, utf16_index_of, utf16_len, words};
use crate::value::{
    Carried, CmdRec, Cx, Frame, Heap, Items, LineArg, Over, Site, Stack, Value, cmd_of, depth_of, frames_of, items_of,
    kept_bytes, list_item, list_len, position, same, spend, str_of, text_cost, truthy,
};
use std::collections::HashMap;
use std::rc::Rc;

#[path = "memrun.rs"]
mod memrun;
#[path = "objrun.rs"]
mod objrun;
pub(crate) use memrun::{MEM_BOT, MEM_USER, MEM_WORLD};

/// Text of a tick's result: in `Outcome::text`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct TextSpan {
    pub off: u32,
    pub len: u32,
}

/// What a call came to: met (done), run (commands sent), wait (idle), warn (nothing could be done).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GoalState {
    Met,
    Run,
    Wait,
    Warn,
}

impl GoalState {
    pub fn as_str(self) -> &'static str {
        match self {
            GoalState::Met => "met",
            GoalState::Run => "run",
            GoalState::Wait => "wait",
            GoalState::Warn => "warn",
        }
    }
}

/// What the trace marks at a place in the code (the lab's `Mark`, lang/value.ts).
#[derive(Clone, Copy, Debug)]
pub struct Mark {
    pub site: Site,
    pub kind: MarkKind,
}

#[derive(Clone, Copy, Debug)]
pub enum MarkKind {
    If {
        holds: bool,
        parts: bool,
    },
    Test {
        holds: bool,
    },
    Loop {
        n: u32,
    },
    Case {
        value: TextSpan,
    },
    Ran,
    /// What the host said of a call's answer (`Host::said`).
    Said {
        text: TextSpan,
    },
    /// `fun` is a name of the program's: `Outcome::name`.
    Step {
        fun: u32,
        state: GoalState,
        why: TextSpan,
        source: bool,
    },
}

/// A packet the tick sends, and the command that made it.
#[derive(Clone, Debug)]
pub struct Sent<P> {
    pub packet: P,
    pub cmd: Command,
    /// It is idle: it sends nothing.
    pub idle: bool,
    pub why: TextSpan,
    pub site: Site,
}

/// A function running when the first command sent was made, or the command itself.
#[derive(Clone, Copy, Debug)]
pub struct Running {
    /// Its name: `Outcome::name`.
    pub fun: u32,
    /// The function called, by its index in the program; None for the command.
    pub f: Option<u32>,
    pub site: Site,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error {
    pub site: Site,
    pub message: String,
}

/// What the skip gate's asking again came to (`Machine::recheck`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Recheck {
    /// What the questions asked took, in units.
    pub work: u32,
    /// How many were asked.
    pub asked: u32,
    /// The questions of the last run looked at, in the order it asked them (`Asks::order`): as many as this.
    pub upto: usize,
    /// The question that answered otherwise than the run was answered, or that no question kept, by its place.
    pub answered: Option<usize>,
    /// An input that changed which no question of the last run's asks was read from, by its key: none was asked.
    pub unasked: Option<u64>,
    /// Asking went past the limit: no answer told.
    pub over: bool,
}

/// A bot's state between ticks: its top-level variables, by the program's order, what each keeps beside the objects
/// it holds, and its graph (store.rs `Acct`): its kept objects and what they take as api.rs's `MAX_KEPT` counts it.
/// Its memory is its own store's (`bot.memory`), in the table of its user's bots on its world.
pub struct Bot<P> {
    globals: Box<[Value<P>]>,
    sizes: Box<[u32]>,
    acct: Rc<Acct<P>>,
    mem: Rc<Store<P>>,
    table: Rc<Table<P>>,
    /// Objects a tick that faulted or went past its limit let go of: whether they are let go of is the next tick's to
    /// say, once the host undid it (`Machine::undo`).
    pending: Vec<Rc<Obj<P>>>,
    known: Known,
    /// What its graph comes to as it stops (`Table::drop_acct`).
    stop: fn(&Table<P>, u32),
    /// The questions its last run asked of the host, each with its answer and what that was read from (asks.rs): what
    /// the skip gate asks again (`Machine::recheck`).
    last: Asks,
    /// What its script told its owner: its status and its log (notes.rs).
    notes: Notes,
}

/// The defs the host said the realm running has (`Host::lacks`, the same all session), not asked of again: a bit by
/// kind and id, for ids below `KNOWN_IDS`.
#[derive(Clone, Default)]
struct Known([Vec<u64>; DEF_KINDS.len()]);

/// The ids `Known` holds: the game's defs are fewer.
const KNOWN_IDS: i32 = 1 << 13;

impl Known {
    #[inline]
    fn has(&self, kind: u8, id: i32) -> bool {
        let (k, i) = (kind as usize, id as usize);
        (0..KNOWN_IDS).contains(&id)
            && self.0.get(k).and_then(|b| b.get(i >> 6)).is_some_and(|w| w >> (i & 63) & 1 != 0)
    }

    fn add(&mut self, kind: u8, id: i32) {
        let (k, i) = (kind as usize, id as usize);
        if !(0..KNOWN_IDS).contains(&id) || k >= self.0.len() {
            return;
        }
        let bits = &mut self.0[k];
        if bits.len() <= i >> 6 {
            bits.resize((i >> 6) + 1, 0);
        }
        bits[i >> 6] |= 1 << (i & 63);
    }
}

impl<P: Clone> Clone for Bot<P> {
    /// Another bot of the same state, alone in a table of its own: its objects copies of these, its memory's and its
    /// world's too, holding each other as these do.
    fn clone(&self) -> Self {
        let table = Table::new();
        let (mem, _) = table.open(&self.mem.name, None);
        let acct = table.add_acct(mem.id);
        let mut copies = Copies::new(None);
        let pairs = [(self.mem.root(), mem.root()), (self.table.world().root(), table.world().root())];
        for (from, to) in &pairs {
            copies.by.insert(Rc::as_ptr(from), to.clone());
            *to.data.borrow_mut() = match &*from.data.borrow() {
                Data::List(items) => Data::List(items.clone()),
                Data::Coll(d) => Data::Coll(d.clone()),
            };
            to.bytes.set(from.bytes.get());
            copies.todo.push(to.clone());
        }
        let globals: Box<[Value<P>]> = self.globals.iter().map(|v| copies.copy(v)).collect();
        copies.finish();
        table.serial.set(self.table.serial.get());
        mark_home(&mem.root(), mem.id);
        mark_home(&table.world().root(), crate::store::WORLD);
        for o in &copies.made {
            if o.home.get() == NOWHERE {
                o.owner.set(acct.id);
                o.slot.set(acct.objs.borrow().len() as u32);
                acct.objs.borrow_mut().push(o.clone());
            }
        }
        let bot = Bot {
            globals,
            sizes: self.sizes.clone(),
            acct,
            mem,
            table,
            pending: Vec::new(),
            known: self.known.clone(),
            stop: Table::drop_acct,
            last: self.last.clone(),
            notes: self.notes.clone(),
        };
        bot.recount(true);
        bot
    }
}

impl<P: Clone> Bot<P> {
    /// The questions its last run asked of the host (asks.rs).
    pub fn asks(&self) -> &Asks {
        &self.last
    }

    /// Its graph counted from scratch, outside a tick, and with `stores` its memory's and its world's.
    fn recount(&self, stores: bool) {
        let prog = Program::default();
        let mut heap: Heap<P> = Heap::default();
        let (mut work, mut released, mut undo) = (0, Vec::new(), Vec::new());
        let mut k = Keep::new(&prog, &mut heap, &mut work, &self.table, &mut released, &mut undo);
        k.journal = false;
        if stores {
            k.recount_store(&self.mem, true);
            k.recount_store(&self.table.world(), true);
        }
        k.recount_bot(&self.acct, &self.globals, &self.sizes);
        drop(k);
        for o in released {
            if !o.kept() {
                empty(&o);
            }
        }
    }
}

/// Every object `root` reaches homed in store `id`: copies made for a store (`Bot::clone`).
fn mark_home<P>(root: &Rc<Obj<P>>, id: u32) {
    let mut seen = std::collections::HashSet::new();
    let mut todo = vec![root.clone()];
    while let Some(o) = todo.pop() {
        if !seen.insert(Rc::as_ptr(&o)) {
            continue;
        }
        o.home.set(id);
        o.children(&mut todo);
    }
}

impl<P> Drop for Bot<P> {
    /// The bot stopped: what other bots hold of its objects theirs, the rest let go of. Its store stays open, for
    /// another bot of its name (`Machine::restart`), until the host closes it (`MemStore::close`).
    fn drop(&mut self) {
        (self.stop)(&self.table, self.acct.id);
        for o in self.pending.drain(..) {
            if !o.kept() {
                empty(&o);
            }
        }
    }
}

/// Whether two keys of a store's Set, Map or object are the same entry's.
fn same_key<P>(a: &Value<P>, b: &Value<P>) -> bool {
    match (a, b) {
        (Value::Kept(x), Value::Kept(y)) => x == y,
        (Value::Num(x), Value::Num(y)) => x.to_bits() == y.to_bits(),
        (Value::Obj(x), Value::Obj(y)) => Rc::ptr_eq(x, y),
        _ => false,
    }
}

/// Objects copied, each once, for another bot: a copy holds the copies of what its original holds. With `p`, for a
/// bot of another program than `p`'s: what it holds of `p`'s its own (`carried`).
struct Copies<'p, P> {
    by: HashMap<*const Obj<P>, Rc<Obj<P>>>,
    made: Vec<Rc<Obj<P>>>,
    /// Copies whose items are still the originals'.
    todo: Vec<Rc<Obj<P>>>,
    p: Option<&'p Program>,
    /// Objects of this bot's alone copied: those of a store or another bot's graph are the same objects.
    own: Option<u32>,
}

impl<'p, P: Clone> Copies<'p, P> {
    fn new(p: Option<&'p Program>) -> Self {
        Copies { by: HashMap::new(), made: Vec::new(), todo: Vec::new(), p, own: None }
    }

    /// The copy of `v`. Objects however deep in steps of their own, not calls.
    fn copy(&mut self, v: &Value<P>) -> Value<P> {
        let out = self.shell(v);
        self.finish();
        out
    }

    /// The copies' items copied in turn.
    fn finish(&mut self) {
        while let Some(c) = self.todo.pop() {
            let mut data = c.data.borrow_mut();
            let items: Box<dyn Iterator<Item = &mut Value<P>>> = match &mut *data {
                Data::List(items) => Box::new(items.iter_mut()),
                Data::Coll(d) => Box::new(d.keys.iter_mut().chain(d.vals.iter_mut())),
            };
            for x in items {
                *x = self.shell(x);
            }
        }
    }

    /// `v`, an object of it copied with the originals' items.
    fn shell(&mut self, v: &Value<P>) -> Value<P> {
        let Value::Obj(o) = v else {
            return match self.p {
                Some(p) => carried(p, v),
                None => v.clone(),
            };
        };
        if let Some(c) = self.by.get(&Rc::as_ptr(o)) {
            return Value::Obj(c.clone());
        }
        if let Some(a) = self.own
            && (o.home.get() != NOWHERE || o.owner.get() != a)
        {
            return v.clone();
        }
        let data = match &*o.data.borrow() {
            Data::List(items) => Data::List(items.clone()),
            Data::Coll(d) => Data::Coll(d.clone()),
        };
        let c = Obj::new(o.serial, data, o.bytes.get());
        c.fresh.set(false);
        self.by.insert(Rc::as_ptr(o), c.clone());
        self.made.push(c.clone());
        self.todo.push(c.clone());
        Value::Obj(c)
    }
}

impl<P> Bot<P> {
    /// What its script told its owner: its status and its log.
    pub fn notes(&self) -> &Notes {
        &self.notes
    }

    pub fn notes_mut(&mut self) -> &mut Notes {
        &mut self.notes
    }

    pub fn globals(&self) -> &[Value<P>] {
        &self.globals
    }

    /// What its variables keep, as api.rs's `MAX_KEPT` counts it.
    pub fn kept(&self) -> u32 {
        self.acct.kept.get().min(u32::MAX as u64) as u32
    }

    /// What `bot.memory` takes, as `MAX_MEMORY` counts it.
    pub fn memory_kept(&self) -> u32 {
        self.mem.kept.get().min(u32::MAX as u64) as u32
    }

    /// Its store: `bot.memory`.
    pub fn memory(&self) -> &Rc<Store<P>> {
        &self.mem
    }

    pub fn table(&self) -> &Rc<Table<P>> {
        &self.table
    }

    /// Its graph's counts, its memory's and its world's against what they hold (store.rs `Table::audit_bot`): the
    /// first that differs, said.
    pub fn audit(&self) -> Result<(), String>
    where
        P: Clone,
    {
        self.table.audit_bot(&self.acct, &self.globals, &self.sizes)?;
        self.table.audit_store(&self.mem)?;
        self.table.audit_store(&self.table.world())
    }

    /// Whether its next tick runs whatever it reads: another bot wrote its memory since it last ran, or it holds an
    /// object another bot may change (a store's other than its own, or another bot's).
    pub fn reads_shared(&self) -> bool {
        self.mem.poked.get() || self.acct.foreign.get() > 0
    }

    /// The bytes the bot takes: its own, its variables', and what they keep.
    pub fn bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + self.globals.len() * std::mem::size_of::<Value<P>>()
            + self.globals.iter().filter(|v| !matches!(v, Value::Obj(_))).map(kept_bytes).sum::<usize>()
            + self.acct.objs.borrow().iter().map(|o| kept_bytes(&Value::Obj(o.clone()))).sum::<usize>()
            + self.acct.objs.borrow().capacity() * std::mem::size_of::<Rc<Obj<P>>>()
            + self.known.0.iter().map(|b| b.capacity() * std::mem::size_of::<u64>()).sum::<usize>()
    }
}

/// A done with a note or a warning, as the tick says why: its text, and for a warning the condition that led to it,
/// once known.
#[derive(Clone, Copy)]
struct Note {
    /// Its mark; NONE without the trace.
    mark: u32,
    warning: bool,
    text: Option<TextSpan>,
    cond: Option<TextSpan>,
    /// The calls running when it was made: only that function's own conditions explain it. NONE for a command's.
    depth: u32,
}

/// A fact a test of facts asked (`Run::testing`): what the host is told of it (`Operand`), its arguments on the value
/// stack from `base` to `end`.
#[derive(Clone, Copy)]
struct Asked {
    on: Option<(u8, u64)>,
    name: Name,
    base: usize,
    end: usize,
    has: bool,
    lin: Option<Lin>,
}

/// A side of a test of facts: a fact's number, with one operation with a number or alone; a number; or neither.
enum Part {
    Fact(Asked),
    Num(f64),
    No,
}

/// A test a run made of facts, as `Run::testing` tells the host it.
enum Tested {
    Truthy(Asked),
    Compare(Part, CompareOp, Part),
    /// Not one the host is told: a fact of no handle.
    No,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum NullFrom {
    None,
    Done,
    /// A done with a note or a warning: its note.
    Note(u32),
}

/// What a key's text costs a Set or Map, beside `ENTRY` or `FIND`: hashed, then compared whole with the key of the
/// same hash, at `TEXT_SHIFT` each.
#[inline]
fn key_cost<P>(p: &Program, heap: &Heap<P>, key: &Value<P>) -> u32 {
    str_of(p, heap, key).map_or(0, |t| 2 * text_cost(t))
}

/// `at` sorted by `less`, stably: a bottom-up merge sort, whose comparisons are fewer than `n ⌈log2 n⌉` however the
/// items are ordered (`list_sort` charges that many).
fn merge_sort(at: &mut Vec<u32>, less: impl Fn(u32, u32) -> bool) {
    let n = at.len();
    let mut from = std::mem::take(at);
    let mut to = vec![0; n];
    let mut width = 1;
    while width < n {
        let mut lo = 0;
        while lo < n {
            let mid = (lo + width).min(n);
            let hi = (lo + 2 * width).min(n);
            let (mut i, mut j) = (lo, mid);
            for slot in &mut to[lo..hi] {
                if j < hi && (i == mid || less(from[j], from[i])) {
                    *slot = from[j];
                    j += 1;
                } else {
                    *slot = from[i];
                    i += 1;
                }
            }
            lo = hi;
        }
        std::mem::swap(&mut from, &mut to);
        width *= 2;
    }
    *at = from;
}

/// The methods that change a list, a Set or a Map.
const CHANGES: &[Name] = &[
    Name::Push,
    Name::Pop,
    Name::Shift,
    Name::Unshift,
    Name::Splice,
    Name::Sort,
    Name::Reverse,
    Name::Add,
    Name::Put,
    Name::Delete,
    Name::Clear,
    Name::GetAndSet,
    Name::CompareAndSet,
    Name::SetIfAbsent,
];

/// A list's items, or a Set's or Map's entries not deleted.
fn live<P>(o: &Obj<P>) -> usize {
    match &*o.data.borrow() {
        Data::List(items) => items.len(),
        Data::Coll(c) => c.live,
    }
}

/// A Set's or Map's place `i`: None past its places, Some(None) for an entry deleted, else its key and value (a Set's
/// key twice).
fn entry_at<P: Clone>(o: &Obj<P>, i: usize) -> Option<Option<(Value<P>, Value<P>)>> {
    let data = o.data.borrow();
    let Data::Coll(c) = &*data else { return None };
    if i >= c.places() {
        return None;
    }
    if c.dead[i] {
        return Some(None);
    }
    let k = c.keys[i].clone();
    let v = if c.map { c.vals[i].clone() } else { k.clone() };
    Some(Some((k, v)))
}

/// What a Set or Map takes beside its entries' text and commands (`CollData::bytes`).
fn coll_frame<P: Clone>(o: &Obj<P>) -> u64 {
    match &*o.data.borrow() {
        Data::Coll(c) => c.bytes(),
        Data::List(_) => 0,
    }
}

/// What of a Set's or Map's entries is gone through: its keys, a Map's values (a Set's keys), each entry as for…of
/// reads it (a Set's key, a Map's `[key, value]`), or each as `[key, value]` (a Set's `[key, key]`).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Yield {
    Keys,
    Values,
    Items,
    Pairs,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Sig {
    Normal,
    Break,
    Continue,
    Return,
}

/// Why evaluation stopped: a fault, its error the machine's; or a `?.` on undefined, unwinding to its chain.
enum Stop {
    Fault,
    Short,
}

type R<T> = Result<T, Stop>;

/// What runs ticks: the scratch every tick reuses, for any bot of any program. One a thread.
pub struct Machine<P> {
    /// The most work a tick may take, past which it is a runaway: `BUDGET`, or a bot's with no bucket
    /// (`unbudgeted`'s).
    ceiling: u32,
    heap: Heap<P>,
    vals: Vec<Value<P>>,
    marks: Vec<Mark>,
    out: String,
    scratch: String,
    notes: Vec<Note>,
    sent: Vec<Sent<P>>,
    chain: Vec<Running>,
    flat: Vec<Value<P>>,
    frames: Vec<Frame>,
    error: Option<Error>,
    /// The tick's work by the function it was spent in, by its index in the program, its calls of others apart.
    by: Vec<u32>,
    /// The functions `by` has work of, in the order each first had some.
    by_order: Vec<u32>,
    /// What each statement and each function took of the tick, all it ran within it (`Costs`).
    costs: Costs,
    /// What the tick changed of the bot's variables and objects, in order: what a tick past its limit puts back. A
    /// variable's first value in the tick only, which is all its undoing needs (`journal_global`).
    undo: Vec<Undo<P>>,
    /// The run each top-level variable's first value was journalled in, by index.
    journalled: Vec<u32>,
    /// With the trace, what the conditions under way read of a variable's facts (`tree.distance`), by the node read:
    /// a warning's condition in words reads them here, and asks nothing again (`explain`).
    seen: Vec<(u32, Value<P>)>,
    /// The conditions under way whose reads `seen` notes.
    reading: u32,
    /// What of `seen` the condition explained read.
    explained: (usize, usize),
    /// The requests of `bot.userMemory` the tick made, to send where it is not undone.
    requests: Vec<UserRequest>,
    /// Values encoded for `bot.userMemory`, the tick's arguments of one change at a time.
    enc: [Vec<u8>; 2],
    /// The objects the tick let go of (`Keep::release`).
    released: Vec<Rc<Obj<P>>>,
    /// The tick went past its limit.
    over: bool,
    /// The names of functions of a program edited since (`Machine::restart`) that a command sent was made in: a
    /// `Running::fun` with `CARRIED` set is one of these.
    names: Vec<Rc<str>>,
    /// The runs begun, never 0: a run's mark on the Ticks it read from `bot.now` (`Value::Tick`).
    runs: u32,
    /// A traced tick's nodes, kept while `set_profile` asks for them.
    prof: Profile,
    /// The questions the run under way asked of the host (asks.rs), each once; and what the host said the last was
    /// read from (`Host::took`).
    asks: Asks,
    took: Vec<(u64, u64)>,
    /// `asks` holds what the skip gate asked again this tick (`recheck`): the run that follows begins with them.
    primed: bool,
    /// The tick's status and log entries (`bot.setStatus`, `bot.log`), the bot's once it ends (`Notes::commit`).
    pending: Pending,
}

/// What a profiled tick ran (`Machine::profile`), in the order each began: each function's call, each statement's
/// run, each answer of the host's and each new route's price within one, with the work counted when it began and when
/// it was over, from the tick's start (what the host took beside the work too). A node's parent is the call or statement
/// it ran within, NONE for onTick's call; a route's is the host's answer it was bought in.
#[derive(Clone, Copy, Debug)]
pub struct Node {
    pub kind: NodeKind,
    pub parent: u32,
    /// A call's place, onTick's its declaration; a statement's; a host answer's expression.
    pub site: Site,
    /// A call's function, by its index in the program; NONE for the others.
    pub fun: u32,
    pub start: u32,
    pub end: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum NodeKind {
    Call = 0,
    Stmt = 1,
    Host = 2,
    Route = 3,
}

/// A profiled tick's nodes as they are made: the calls and statements running, innermost last, and the host's answer
/// under way.
struct Profile {
    on: bool,
    nodes: Vec<Node>,
    open: Vec<u32>,
    host: u32,
}

/// What a traced tick took, by where in the code: each statement's and each function's, with all that ran within it,
/// the functions it called and what the host took beside the tick's work (`Host::aside`). One running within itself
/// (a function that calls itself) counts once, from its outermost; so a function's statements together are its
/// total, but where it calls itself: there a statement that ends before the next call has each of its runs, which the
/// statement that calls has too.
#[derive(Default)]
struct Costs {
    /// Per statement, by its index in the program; and how deep within itself it is running.
    stmt: Vec<u32>,
    stmt_deep: Vec<u16>,
    /// The statements that ran, each with its file, in the order each first began.
    stmt_order: Vec<(u32, u32)>,
    /// Per function, as per statement.
    func: Vec<u32>,
    func_deep: Vec<u16>,
    func_order: Vec<u32>,
    /// Per call of a function, by where it is called: what it took, and how deep within itself it is running; and
    /// the calls that ran, in the order each first began. A statement of several lines has its calls each on its own.
    call: HashMap<Site, (u32, u16)>,
    call_order: Vec<Site>,
    /// What the host took beside the tick's work.
    aside: u32,
}

impl Costs {
    fn begin(&mut self, stmts: usize, fns: usize) {
        for v in [&mut self.stmt, &mut self.func] {
            v.clear();
        }
        for v in [&mut self.stmt_deep, &mut self.func_deep] {
            v.clear();
        }
        self.stmt_order.clear();
        self.func_order.clear();
        self.call.clear();
        self.call_order.clear();
        self.aside = 0;
        self.stmt.resize(stmts, 0);
        self.stmt_deep.resize(stmts, 0);
        self.func.resize(fns, 0);
        self.func_deep.resize(fns, 0);
    }
}

/// Set in a `Running::fun` that is no name of the program's: of `Machine::names`.
const CARRIED: u32 = 1 << 31;

impl<P: Clone> Default for Machine<P> {
    fn default() -> Self {
        Self::new()
    }
}

/// A tick's result (the lab's `TickResult`, lang/value.ts), read from the machine until its next tick.
pub struct Outcome<'a, P> {
    m: &'a Machine<P>,
    prog: &'a Program,
    /// A top-level variable was given another value than it had.
    pub wrote: bool,
    /// A top-level variable ends the tick with another value than it began it with: what makes the next tick run
    /// the script whatever it reads. Not so for one written and written back.
    pub changed: bool,
    /// The tick went past its limit (`Machine::tick_within`): it sends nothing, and `error` says where it stopped,
    /// for a bot that is to stop for it. `work` is what it took until then. What it wrote until then stands, until
    /// `Machine::undo` puts it back, as a host does for every tick with an `error`.
    pub over: bool,
    /// How much work the tick took, in units (api.rs): what its bot's owner is charged.
    pub work: u32,
    /// The part of `work` that is the host's answers: their costs (api.rs `host_cost`) and what they charged beyond.
    pub host: u32,
}

impl<'a, P> Outcome<'a, P> {
    /// The packets the tick sends, in order; idle sends none but is one.
    pub fn sent(&self) -> &'a [Sent<P>] {
        &self.m.sent
    }

    /// In order, everything this tick's run decided; empty without the trace.
    pub fn marks(&self) -> &'a [Mark] {
        &self.m.marks
    }

    /// Where the first command sent was made: the functions running, outermost first, and the command.
    pub fn chain(&self) -> &'a [Running] {
        &self.m.chain
    }

    pub fn error(&self) -> Option<&'a Error> {
        self.m.error.as_ref()
    }

    pub fn text(&self, t: TextSpan) -> &'a str {
        &self.m.out[t.off as usize..(t.off + t.len) as usize]
    }

    pub fn name(&self, id: u32) -> &'a str {
        if id & CARRIED != 0 { &self.m.names[(id & !CARRIED) as usize] } else { self.prog.str(id) }
    }

    /// `work` by the function it was spent in, its calls of other functions apart, by name: `onTick`'s own under its
    /// name, functions of one name in several files together; in the order each first spent some. Of a tick run with
    /// the trace: empty without it.
    /// What each statement that ran took, with all that ran within it: the functions it called, and what the host took
    /// beside the tick's work (`aside`). By the statement's place, in the order each first began; then each call of
    /// a function likewise, by the call's place. A statement or call within another is in the other's too. Of a tick
    /// run with the trace: empty without it.
    pub fn costs(&self) -> impl Iterator<Item = (Site, u32)> + 'a {
        let (m, p) = (self.m, self.prog);
        let stmts = m.costs.stmt_order.iter().map(move |&(s, file)| {
            let span = p.sspan[s as usize];
            (Site { at: span.at, end: span.end, file }, m.costs.stmt[s as usize])
        });
        stmts.chain(m.costs.call_order.iter().map(move |site| (*site, m.costs.call[site].0)))
    }

    /// What each function that ran took, with all that ran within it, by its declaration's place, in the order each
    /// first began: `onTick` first, with the whole tick's.
    pub fn totals(&self) -> impl Iterator<Item = (Site, u32)> + 'a {
        let (m, p) = (self.m, self.prog);
        m.costs.func_order.iter().map(move |&f| {
            let func = &p.fns[f as usize];
            (Site { at: func.span.at, end: func.span.end, file: func.file }, m.costs.func[f as usize])
        })
    }

    /// A traced tick's nodes, while the machine keeps them (`Machine::set_profile`): empty otherwise.
    pub fn profile(&self) -> &'a [Node] {
        &self.m.prof.nodes
    }

    /// What the host took beside the tick's work (`Host::aside`): in `costs` and `totals` and within the tick's limit,
    /// not in `work`.
    pub fn aside(&self) -> u32 {
        self.m.costs.aside
    }

    pub fn by(&self) -> Vec<(&'a str, u32)> {
        let mut out: Vec<(&'a str, u32)> = Vec::with_capacity(self.m.by_order.len());
        for &f in &self.m.by_order {
            let name = self.prog.str(self.prog.fns[f as usize].name);
            let work = self.m.by[f as usize];
            match out.iter_mut().find(|(n, _)| *n == name) {
                Some((_, w)) => *w += work,
                None => out.push((name, work)),
            }
        }
        out
    }

    /// What the tick sends, as the trace notes it where it was made: "▶ Chop Willow Tree (16, 10)", "waiting: idle";
    /// empty when it sends nothing.
    pub fn doing(&self) -> String {
        let sent = &self.m.sent;
        if sent.is_empty() {
            return String::new();
        }
        if sent.iter().all(|x| x.idle) {
            return "waiting: idle".to_owned();
        }
        let mut out = String::from("▶ ");
        for (i, x) in sent.iter().enumerate() {
            if i > 0 {
                out.push_str(" · ");
            }
            let why = self.text(x.why);
            out.push_str(if why.is_empty() { x.cmd.as_str() } else { why });
        }
        out
    }
}

impl<P: Clone> Machine<P> {
    pub fn new() -> Self {
        Machine {
            ceiling: BUDGET,
            heap: Heap::default(),
            vals: Vec::new(),
            marks: Vec::new(),
            out: String::new(),
            scratch: String::new(),
            notes: Vec::new(),
            sent: Vec::new(),
            chain: Vec::new(),
            flat: Vec::new(),
            frames: Vec::new(),
            error: None,
            by: Vec::new(),
            by_order: Vec::new(),
            costs: Costs::default(),
            undo: Vec::new(),
            journalled: Vec::new(),
            seen: Vec::new(),
            reading: 0,
            explained: (0, 0),
            requests: Vec::new(),
            enc: Default::default(),
            released: Vec::new(),
            over: false,
            names: Vec::new(),
            runs: 0,
            prof: Profile { on: false, nodes: Vec::new(), open: Vec::new(), host: NONE },
            asks: Asks::default(),
            took: Vec::new(),
            primed: false,
            pending: Pending::default(),
        }
    }

    /// Whether a traced tick keeps its nodes (`Outcome::profile`). What it charges is the same either way.
    pub fn set_profile(&mut self, on: bool) {
        self.prof.on = on;
    }

    /// The last tick's nodes (`Outcome::profile`).
    pub fn profile(&self) -> &[Node] {
        &self.prof.nodes
    }

    fn clear(&mut self) {
        self.prof.nodes.clear();
        self.prof.open.clear();
        self.prof.host = NONE;
        self.heap.clear();
        self.vals.clear();
        self.marks.clear();
        self.out.clear();
        self.notes.clear();
        self.sent.clear();
        self.chain.clear();
        self.flat.clear();
        self.error = None;
        self.undo.clear();
        self.seen.clear();
        self.reading = 0;
        self.requests.clear();
        for o in self.heap.born.drain(..) {
            if !o.kept() {
                empty(&o);
            }
        }
        self.released.clear();
        self.over = false;
        self.by_order.clear();
        self.names.clear();
        self.pending.clear();
    }

    /// Runs the top level once: the variables' first values, the bot's state, and the constants. Its memory is a store
    /// of its own, in a table of its own.
    pub fn start<H: Host<Packet = P>>(&mut self, p: &Program, host: &mut H) -> Result<Bot<P>, Error> {
        let table = Table::new();
        let (store, _) = table.open("", None);
        self.start_from(p, host, &store)
    }

    /// `start`, with `bot.memory` the store `mem` (`MemStore::open`), as its table's other bots read it: the bot last
    /// of them in the run order.
    pub fn start_from<H: Host<Packet = P>>(
        &mut self,
        p: &Program,
        host: &mut H,
        mem: &Rc<Store<P>>,
    ) -> Result<Bot<P>, Error> {
        self.start_at(p, host, mem, |_, _| Ok(()))
    }

    /// A script edited: `p` started as `start` starts it, then each variable (a `let`) it still declares, by its
    /// file's path and its name, as `from` has it, a bot of `from_p`; its constants are its own. What `from` keeps
    /// stays itself: a list is the list it was. Its memory is `from`'s store, as it is. Its notes are its own, following
    /// `from`'s (`Notes::follow`): its status and log of `p`'s templates alone.
    pub fn restart<H: Host<Packet = P>>(
        &mut self,
        p: &Program,
        host: &mut H,
        from_p: &Program,
        from: &Bot<P>,
    ) -> Result<Bot<P>, Error> {
        let mut copies = Copies::new(Some(from_p));
        copies.own = Some(from.acct.id);
        let mut bot = self.start_at(p, host, &from.mem, |_, _| Ok(()))?;
        // `from_p`'s variables by file and name, the first of a pair, so that a program of many is matched in time
        // linear in them.
        let mut was: HashMap<(&str, &str), usize> = HashMap::new();
        for (j, (n, o)) in from_p.globals().enumerate() {
            if o.mutable {
                was.entry((from_p.file(o.file), n)).or_insert(j);
            }
        }
        for (i, (name, g)) in p.globals().enumerate() {
            if !g.mutable {
                continue;
            }
            let Some(&j) = was.get(&(p.file(g.file), name)) else {
                continue;
            };
            bot.sizes[i] = from.sizes[j];
            bot.globals[i] = copies.copy(&from.globals[j]);
        }
        for o in &copies.made {
            o.owner.set(bot.acct.id);
            o.slot.set(bot.acct.objs.borrow().len() as u32);
            bot.acct.objs.borrow_mut().push(o.clone());
        }
        bot.recount(false);
        // A note holds its template's index in its program: the new one's notes begin anew, as a start's do.
        bot.notes.follow(&from.notes);
        Ok(bot)
    }

    /// `prepare` gives the bot what it starts with before the top level runs.
    fn start_at<H: Host<Packet = P>>(
        &mut self,
        p: &Program,
        host: &mut H,
        mem: &Rc<Store<P>>,
        prepare: impl FnOnce(&mut Self, &mut Bot<P>) -> Result<(), Error>,
    ) -> Result<Bot<P>, Error> {
        self.clear();
        self.asks.clear();
        self.primed = false;
        let table = mem.table();
        let acct = table.add_acct(mem.id);
        let n = p.globals.len();
        let mut bot = Bot {
            globals: (0..n).map(|_| Value::Undef).collect(),
            sizes: vec![0; n].into(),
            acct,
            mem: mem.clone(),
            table,
            pending: Vec::new(),
            known: Known::default(),
            stop: Table::drop_acct,
            last: Asks::default(),
            notes: Notes::default(),
        };
        prepare(self, &mut bot)?;
        bot.table.tick();
        self.heap.serial = bot.table.serial.get();
        let mut r = Run::<H, false>::new(p, self, &mut bot, host, 0);
        for (i, g) in p.globals.iter().enumerate() {
            r.file = g.file;
            let span = r.xspan(g.init);
            if r.expr(g.init).and_then(|v| r.keep(i, &v, span)).is_err() {
                let error = r.m.error.take().expect("a fault's error");
                self.undo(&mut bot);
                self.settle(&mut bot);
                return Err(error);
            }
        }
        bot.notes.commit(&mut self.pending);
        self.settle(&mut bot);
        Ok(bot)
    }

    /// One tick: `onTick` from the top; what it returns is sent. `bot` is updated in place. With `trace`, the marks.
    pub fn tick<'a, H: Host<Packet = P>>(
        &'a mut self,
        p: &'a Program,
        bot: &mut Bot<P>,
        host: &mut H,
        trace: bool,
    ) -> Outcome<'a, P> {
        self.tick_within(p, bot, host, trace, self.ceiling)
    }

    /// `tick`, within `limit` units, the machine's ceiling at most (`BUDGET`, or `set_ceiling`'s): what the bot has to spend. Its work and what the host takes
    /// beside it (`Host::aside`) count against the limit together; past it the tick is `over`.
    pub fn tick_within<'a, H: Host<Packet = P>>(
        &'a mut self,
        p: &'a Program,
        bot: &mut Bot<P>,
        host: &mut H,
        trace: bool,
        limit: u32,
    ) -> Outcome<'a, P> {
        self.clear();
        if !std::mem::take(&mut self.primed) {
            self.asks.clear();
        }
        bot.table.tick();
        bot.mem.poked.set(false);
        self.heap.serial = bot.table.serial.get();
        let from = self.ceiling - limit.min(self.ceiling);
        let (wrote, changed, work, host) = if trace {
            Run::<H, true>::new(p, self, bot, host, from).tick()
        } else {
            Run::<H, false>::new(p, self, bot, host, from).tick()
        };
        if self.error.is_none() && !self.over {
            bot.notes.commit(&mut self.pending);
        } else {
            self.pending.clear();
        }
        self.settle(bot);
        std::mem::swap(&mut self.asks, &mut bot.last);
        Outcome { m: self, prog: p, wrote, changed, over: self.over, work, host }
    }

    /// Asks `host` again the questions `bot`'s last run asked of it (`Bot::asks`) whose answers were read from an
    /// input of `changed` (each its key and its version now), in the order the run first asked them, each charged as
    /// the run's own call was charged anew (`CALL_NODE`, its `ask_cost`, `ARG_ITEM` an item of its arguments' lists,
    /// what the host charged, `ANSWER_ITEM` an item of its answer's list), within `limit` units: until one answers
    /// otherwise than the run was answered, past which none is asked. The questions asked are the tick's run's asks
    /// as it begins (`tick_within`): asked again in it, each is answered again for its repeat price.
    pub fn recheck<H: Host<Packet = P> + crate::watch::Inputs>(
        &mut self,
        p: &Program,
        bot: &Bot<P>,
        host: &mut H,
        changed: &[(u64, u64)],
        limit: u32,
    ) -> Recheck {
        self.clear();
        self.asks.clear();
        self.primed = true;
        self.heap.serial = bot.table.serial.get();
        let last = &bot.last;
        let order = last.order();
        let mut r =
            Recheck { work: 0, asked: 0, upto: order.clone().count(), answered: None, unasked: None, over: false };
        // An input no question kept was read from cannot be asked again.
        if let Some(&(key, _)) =
            changed.iter().find(|c| !order.clone().any(|i| last.inputs(i).iter().any(|&(k, _)| k == c.0)))
        {
            r.unasked = Some(key);
            r.upto = 0;
            return r;
        }
        let touched = |i: usize| last.inputs(i).iter().any(|&(k, _)| changed.iter().any(|c| c.0 == k));
        for (at, i) in order.enumerate() {
            if !touched(i) {
                continue;
            }
            let (call, name) = last.call(i);
            let cost = (CALL_NODE + ask_cost(name, call.on().is_some()))
                .saturating_add(ARG_ITEM.saturating_mul(last.arg_items(i)));
            r.work = r.work.saturating_add(cost);
            r.asked += 1;
            if r.work > limit {
                r.over = true;
                r.upto = at;
                self.asks.unused();
                return r;
            }
            self.vals.clear();
            let has = {
                let mut cx = Cx::new(&mut self.heap, p, limit - r.work);
                last.args(i, &mut cx, &mut self.vals)
            };
            let Found::New(a) = self.asks.find(p, &self.heap, call, name, has, &self.vals) else {
                unreachable!("each question of a run once, kept")
            };
            let mut cx = Cx::new(&mut self.heap, p, limit - r.work);
            let args = if has { Some(&self.vals[..]) } else { None };
            let answer = match call {
                Call::Bot => Ok(host.bot(&mut cx, name, args)),
                Call::Member { kind, id } => Ok(host.member(&mut cx, kind, id, name, args)),
                Call::Compare { on, op, rhs } => Err(host.compare(&mut cx, on, name, &self.vals, op, rhs)),
            };
            let (charged, fault) = (cx.work, cx.fault.take());
            r.work = r.work.saturating_add(charged);
            if let Ok(v) = &answer
                && let Some(n) = list_len(&self.heap, v)
            {
                r.work = r.work.saturating_add((n as u32).saturating_mul(ANSWER_ITEM));
            }
            self.took.clear();
            host.depended(&mut self.took);
            let kept = fault.is_none()
                && match &answer {
                    Ok(v) => self.asks.keep(p, &self.heap, a, Ok(v), &self.took),
                    Err(Some(b)) => self.asks.keep(p, &self.heap, a, Err(*b), &self.took),
                    Err(None) => false,
                };
            if r.work > limit {
                r.over = true;
                r.upto = at;
                self.asks.unused();
                return r;
            }
            if !kept || !self.asks.same_answer(self.asks.len() - 1, last, i) {
                r.answered = Some(i);
                r.upto = at + 1;
                self.asks.unused();
                return r;
            }
        }
        self.asks.unused();
        r
    }

    /// The inputs the questions the gate asked again this tick (`recheck`) were read from, for the run that begins
    /// with them; none where it asked none.
    pub fn primed_inputs(&self) -> impl Iterator<Item = u64> + Clone + '_ {
        let n = if self.primed { self.asks.len() } else { 0 };
        (0..n).flat_map(|i| self.asks.inputs(i).iter().map(|k| k.0))
    }

    /// The inputs the questions the gate asked again this tick (`recheck`) were read from, each with its version as
    /// they left it: what a question that answers anew changes of its own (a `nearest*`'s answer kept) is in it.
    pub fn primed_versions(&self) -> impl Iterator<Item = (u64, u64)> + '_ {
        let n = if self.primed { self.asks.len() } else { 0 };
        (0..n).flat_map(|i| self.asks.inputs(i).iter().copied())
    }

    /// The skip gate's questions asked again this tick (`recheck`) left unused: the tick runs no script.
    pub fn unprime(&mut self) {
        self.primed = false;
        self.asks.clear();
    }

    /// The tick's end for its objects: those it made that nothing keeps are emptied, and those let go of that nothing
    /// keeps now. A tick that faulted or went past its limit leaves the second to the next, once it is undone.
    fn settle(&mut self, bot: &mut Bot<P>) {
        bot.table.serial.set(self.heap.serial);
        for o in self.heap.born.drain(..) {
            o.fresh.set(false);
            if !o.kept() {
                empty(&o);
            }
        }
        if self.error.is_some() {
            bot.pending.append(&mut self.released);
            return;
        }
        let mut gone = std::mem::take(&mut bot.pending);
        gone.append(&mut self.released);
        for o in gone {
            if !o.kept() {
                empty(&o);
            }
        }
        compact_held(&bot.acct);
    }

    /// The last tick, of `bot`, undone: the bot's variables and objects as they were before it, the stores it changed
    /// and the graphs of the bots it made keep or hold objects too, as if it had not run; its requests dropped. For a
    /// tick that faulted or went past its limit, before the next bot of its table runs: what such a tick changed of
    /// any store never stands, nor is saved.
    pub fn undo(&mut self, bot: &mut Bot<P>) {
        let table = bot.table.clone();
        let mut unkept = Vec::new();
        while let Some(u) = self.undo.pop() {
            match u {
                Undo::Global { i, before, size } => {
                    bot.globals[i as usize] = before;
                    bot.sizes[i as usize] = size;
                }
                Undo::Item { o, i, before } => {
                    if let Data::List(items) = &mut *o.data.borrow_mut() {
                        items[i as usize] = before;
                    }
                }
                Undo::Truncate { o, len } => {
                    if let Data::List(items) = &mut *o.data.borrow_mut() {
                        items.truncate(len as usize);
                    }
                }
                Undo::DropFront { o, n } => {
                    if let Data::List(items) = &mut *o.data.borrow_mut() {
                        items.drain(..n as usize);
                    }
                }
                Undo::PushBack { o, v } => {
                    if let Data::List(items) = &mut *o.data.borrow_mut() {
                        items.push_back(v);
                    }
                }
                Undo::PushFront { o, v } => {
                    if let Data::List(items) = &mut *o.data.borrow_mut() {
                        items.push_front(v);
                    }
                }
                Undo::Tail { o, at, tail } => {
                    if let Data::List(items) = &mut *o.data.borrow_mut() {
                        items.truncate(at as usize);
                        items.extend(tail.into_vec());
                    }
                }
                Undo::Reverse { o } => {
                    if let Data::List(items) = &mut *o.data.borrow_mut() {
                        items.make_contiguous().reverse();
                    }
                }
                Undo::Unput { o, at, was } => {
                    if let Data::Coll(c) = &mut *o.data.borrow_mut() {
                        c.unput(at as usize, was);
                    }
                }
                Undo::Val { o, i, before } => {
                    if let Data::Coll(c) = &mut *o.data.borrow_mut() {
                        c.vals[i as usize] = before;
                    }
                }
                Undo::Undelete { o, i, at, gone } => {
                    if let Data::Coll(c) = &mut *o.data.borrow_mut() {
                        let (key, val, h) = *gone;
                        c.undelete(i as usize, at as usize, key, val, h);
                    }
                }
                Undo::Whole { o, data } => *o.data.borrow_mut() = Data::Coll(*data),
                Undo::Unfield { o, was } => {
                    if let Data::Coll(c) = &mut *o.data.borrow_mut() {
                        c.pop_field(was);
                    }
                }
                Undo::Reshape { o, was } => {
                    if let Data::Coll(c) = &mut *o.data.borrow_mut() {
                        c.reshape(was);
                    }
                }
                Undo::Bytes { o, before } => o.bytes.set(before),
                Undo::Kept { o, was } => {
                    table.unkeep(&o, &was);
                    if !o.kept() {
                        unkept.push(o);
                    }
                }
                Undo::Acct { id, kept, foreign, holding } => {
                    let a = table.acct(id);
                    a.kept.set(kept);
                    a.foreign.set(foreign);
                    a.holding.set(holding);
                }
                Undo::Store { id, kept, next_pid, dirty, gone, ops, lists } => {
                    let s = table.store(id);
                    s.kept.set(kept);
                    let mut sv = s.saving.borrow_mut();
                    sv.next_pid = next_pid;
                    sv.dirty.truncate(dirty as usize);
                    sv.gone.truncate(gone as usize);
                    sv.ops.truncate(ops as usize);
                    sv.lists.truncate(lists as usize);
                }
            }
        }
        self.requests.clear();
        for o in unkept {
            if !o.kept() {
                empty(&o);
            }
        }
    }

    /// A value as a template string shows it, for words: cut at `MAX_MESSAGE`. Of the last tick's
    /// values, or a bot's state.
    pub fn show<H: Host<Packet = P>>(&self, p: &Program, host: &H, v: &Value<P>) -> String {
        let mut out = String::new();
        show(p, &self.heap, host, &mut out, v, limit_from(0));
        capped(&mut out, 0);
        out
    }

    /// A value as the trace writes it: a text quoted, a list `[a, b]`, an object `{a: 1}`; cut at `MAX_MESSAGE`.
    pub fn literal<H: Host<Packet = P>>(&self, p: &Program, host: &H, v: &Value<P>) -> String {
        let mut out = String::new();
        literal(p, &self.heap, host, &mut out, v, limit_from(0));
        capped(&mut out, 0);
        out
    }
}

/// A value a bot of `p` keeps, as a bot of another program keeps it: what it holds of `p`'s (text, the calls a command
/// was made in) its own. Objects are `Copies::copy`'s.
fn carried<P: Clone>(p: &Program, v: &Value<P>) -> Value<P> {
    match v {
        Value::Lit(s) => Value::Kept(Rc::new(p.str(*s).to_owned())),
        Value::KeptCmd(c) => {
            let stack = match &c.stack {
                Stack::Kept(frames) => frames
                    .iter()
                    .map(|fr| {
                        let X::Call { f, .. } = p.x[fr.call as usize] else { unreachable!("a frame's call") };
                        let s = p.xspan[fr.call as usize];
                        let site = Site { at: s.at, end: s.end, file: fr.file };
                        Carried { name: p.str(p.fns[f as usize].name).into(), f, site }
                    })
                    .collect(),
                Stack::Carried(s) => s.clone(),
                Stack::Frame(_) => unreachable!("a kept command's stack"),
            };
            Value::KeptCmd(Rc::new(CmdRec {
                serial: c.serial,
                cmd: c.cmd,
                idle: c.idle,
                packet: c.packet.clone(),
                why: carried(p, &c.why),
                site: c.site,
                stack: Stack::Carried(stack),
            }))
        }
        v => v.clone(),
    }
}

/// A condition's value, and what of `Machine::seen` its evaluation noted.
struct Reading<P> {
    v: R<Value<P>>,
    seen: (usize, usize),
}

struct Run<'a, H: Host, const T: bool> {
    p: &'a Program,
    m: &'a mut Machine<H::Packet>,
    g: &'a mut [Value<H::Packet>],
    /// What each top-level variable keeps beside the objects it holds.
    sizes: &'a mut [u32],
    /// The bot's graph: what it keeps.
    acct: &'a Rc<Acct<H::Packet>>,
    /// `bot.memory`.
    mem: &'a Rc<Store<H::Packet>>,
    table: &'a Rc<Table<H::Packet>>,
    known: &'a mut Known,
    host: &'a mut H,
    /// Where the running function's locals start in `m.vals`.
    base: usize,
    /// The file of the function running: whose source the spans are in.
    file: u32,
    /// The calls running, onTick aside.
    depth: u32,
    /// The innermost call running, in the heap's frames; NONE for onTick's code.
    frame: u32,
    /// Where the null last returned came from: a done() with a note or a warning, or a bare done().
    null_from: NullFrom,
    /// The return statement that ended the last call; None when it fell off its end.
    returned_at: Option<Span>,
    /// What the last return returned.
    ret: Value<H::Packet>,
    wrote: bool,
    /// An object made before the tick was changed.
    changed_obj: bool,
    /// An object put in a graph by `taken`, counted against its cap by the `grew` after it, once what it replaces is gone.
    placed: bool,
    /// The work so far, counted from `from`, with what the host took beside it (`Costs::aside`).
    work: u32,
    from: u32,
    /// The most work the tick may take: the machine's ceiling.
    ceiling: u32,
    /// What the tick made, as api.rs's `MAX_MADE` counts it.
    made: u64,
    /// The part of `work` that is the host's answers'.
    host_work: u32,
    /// The function running, by its index in the program, and the work when it began or last took over: what is
    /// spent since is its own (`enter`).
    spender: u32,
    since: u32,
    /// This run, by the machine's count: what a Tick read from `bot.now` in it is marked with (`Value::Tick`).
    run: u32,
    /// It wrote a log entry: a skipped tick would write none, so the next is run.
    logged: bool,
}

/// Whether JavaScript writes a number's digits with its float formatter: not a whole number below 2^53.
#[inline]
fn fraction(n: f64) -> bool {
    n.is_finite() && !(n.fract() == 0.0 && n.abs() < 9_007_199_254_740_992.0)
}

/// What a value counts as made, as the host answered it: a text by its units, a list by its items and theirs. A
/// host's answer is new, its lists the heap's.
fn made_of<P: Clone>(p: &Program, heap: &Heap<P>, v: &Value<P>) -> u64 {
    if let Some(s) = str_of(p, heap, v) {
        return UNIT_BYTES as u64 * utf16_len(s) as u64;
    }
    match v {
        Value::List(_) => {
            let n = list_len(heap, v).unwrap_or(0);
            (0..n).map(|i| ITEM_BYTES as u64 + made_of(p, heap, &list_item(p, heap, v, i))).sum()
        }
        _ => 0,
    }
}

/// A host's argument, or a list's item given as one, that `usable` asks the host of (`Host::lacks`): a def it has not
/// said the realm has, or for `bot`'s facts a text; None for the rest.
#[inline]
fn asks<P: Clone>(known: &Known, x: &Value<P>, bot: bool) -> Option<Value<P>> {
    match *x {
        Value::Def { kind, id } => (!known.has(kind, id)).then(|| x.clone()),
        Value::Lit(_) | Value::Sym { .. } | Value::Text { .. } | Value::Kept(_) if bot => Some(x.clone()),
        _ => None,
    }
}

/// Goes through a list's items, nested ones too, `ARG_ITEM` each, and where `objects`, an object's fields' values
/// as a list's items: whether it is or holds a Set or Map (or an object, but where `objects`), where it stops.
fn walk<P: Clone>(
    p: &Program,
    heap: &Heap<P>,
    work: &mut u32,
    v: &Value<P>,
    deep: u8,
    objects: bool,
) -> Result<bool, Deep> {
    if let Value::Obj(o) = v
        && o.is_object()
        && objects
    {
        if deep >= MAX_DEPTH {
            return Err(Deep::Deep);
        }
        let data = o.data.borrow();
        let Data::Coll(c) = &*data else { return Ok(false) };
        for i in (0..c.keys.len()).filter(|&i| !c.dead[i]) {
            spend(work, ARG_ITEM)?;
            let x = &c.vals[i];
            if matches!(x, Value::List(_) | Value::Obj(_)) && walk(p, heap, work, x, deep + 1, objects)? {
                return Ok(true);
            }
        }
        return Ok(false);
    }
    if matches!(v, Value::Obj(o) if !o.is_list()) {
        return Ok(true);
    }
    let Some(items) = items_of(p, heap, v) else { return Ok(false) };
    if deep >= MAX_DEPTH {
        return Err(Deep::Deep);
    }
    let mut each = |x: &Value<P>| -> Result<bool, Deep> {
        spend(work, ARG_ITEM)?;
        Ok(matches!(x, Value::List(_) | Value::Obj(_)) && walk(p, heap, work, x, deep + 1, objects)?)
    };
    match &items {
        Items::Pool(c) => {
            for _ in c.iter() {
                spend(work, ARG_ITEM)?;
            }
        }
        Items::Heap(xs) => {
            for x in xs.iter() {
                if each(x)? {
                    return Ok(true);
                }
            }
        }
        Items::Home(d) => {
            if let Data::List(xs) = &**d {
                for x in xs {
                    if each(x)? {
                        return Ok(true);
                    }
                }
            }
        }
    }
    Ok(false)
}

/// Whether a host's argument is, or holds as a list's item, a text of more than `MAX_HOST_TEXT` characters.
fn long_text<P: Clone>(p: &Program, heap: &Heap<P>, a: &Value<P>) -> bool {
    let long = |s: &str| s.len() > MAX_HOST_TEXT && utf16_len(s) > MAX_HOST_TEXT;
    let text = |x: &Value<P>| str_of(p, heap, x).is_some_and(long);
    match items_of(p, heap, a) {
        None => text(a),
        Some(Items::Pool(c)) => c.iter().any(|c| match *c {
            ConstVal::Str(s) => long(p.str(s)),
            ConstVal::Sym(set, id) => long(set.text(id)),
            _ => false,
        }),
        Some(Items::Heap(xs)) => xs.iter().any(text),
        Some(Items::Home(d)) => matches!(&*d, Data::List(xs) if xs.iter().any(text)),
    }
}

/// Going through values stopped: past the work's budget, or past `MAX_DEPTH` lists deep.
enum Deep {
    Over,
    Deep,
}

impl From<Over> for Deep {
    fn from(_: Over) -> Self {
        Deep::Over
    }
}

/// A value as a template shows it, charged as it is written (api.rs): a list's item a unit, a text its length, a
/// whole number `DIGITS`, a fraction `FRACTION`. With `out` None it is only charged. `deep` lists hold it.
fn show_charged<P: Clone, H: Host<Packet = P>>(
    p: &Program,
    heap: &Heap<P>,
    host: &H,
    mut out: Option<&mut String>,
    v: &Value<P>,
    work: &mut u32,
    deep: u8,
) -> Result<(), Deep> {
    match v {
        Value::Num(n) | Value::Tick(n, _) => {
            spend(work, if fraction(*n) { FRACTION } else { DIGITS })?;
            if let Some(o) = out {
                js_num(o, *n);
            }
        }
        Value::Lit(_) | Value::Sym { .. } | Value::Text { .. } | Value::Kept(_) => {
            let s = str_of(p, heap, v).expect("text");
            spend(work, text_cost(s))?;
            if let Some(o) = out {
                o.push_str(s);
            }
        }
        v if list_len(heap, v).is_some() => {
            if deep >= MAX_DEPTH {
                return Err(Deep::Deep);
            }
            let mut i = 0;
            while let Some(x) = list_len(heap, v).filter(|&n| i < n).map(|_| list_item(p, heap, v, i)) {
                spend(work, STEP)?;
                if i > 0
                    && let Some(o) = out.as_deref_mut()
                {
                    o.push(',');
                }
                show_charged(p, heap, host, out.as_deref_mut(), &x, work, deep + 1)?;
                i += 1;
            }
        }
        v => {
            if let Some(o) = out {
                show(p, heap, host, o, v, usize::MAX);
            }
        }
    }
    Ok(())
}

/// A command that takes a template given in place as a line, its parts and values written into the packet's text by
/// the host (`Cx::line_onto`): no text made between.
#[inline]
fn takes_lines(cmd: Command) -> bool {
    matches!(cmd, Command::PChat | Command::PCommand | Command::PPrivateMessage | Command::PrivateMessage)
}

/// What comparing two texts costs: a unit per 64 UTF-16 units of the shorter.
#[inline]
fn compare_cost(a: &str, b: &str) -> u32 {
    if a.len() < 1 << TEXT_SHIFT || b.len() < 1 << TEXT_SHIFT {
        0
    } else {
        (utf16_len(a).min(utf16_len(b)) >> TEXT_SHIFT) as u32 * STEP
    }
}

/// A value as a template shows it, uncharged: for the trace's words and messages, which stop going through it once
/// `out` is past `limit` bytes (`capped`), or `MAX_DEPTH` lists deep.
fn show<P: Clone, H: Host<Packet = P>>(
    p: &Program,
    heap: &Heap<P>,
    host: &H,
    out: &mut String,
    v: &Value<P>,
    limit: usize,
) {
    show_in(p, heap, host, out, v, limit, 0)
}

fn show_in<P: Clone, H: Host<Packet = P>>(
    p: &Program,
    heap: &Heap<P>,
    host: &H,
    out: &mut String,
    v: &Value<P>,
    limit: usize,
    deep: u8,
) {
    if out.len() > limit || deep > MAX_DEPTH {
        return;
    }
    match v {
        Value::Undef => out.push_str("undefined"),
        Value::Null => out.push_str("null"),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Num(n) | Value::Tick(n, _) => js_num(out, *n),
        Value::Lit(_) | Value::Sym { .. } | Value::Text { .. } | Value::Kept(_) => {
            out.push_str(str_of(p, heap, v).unwrap_or(""))
        }
        Value::Handle { kind, .. } => {
            out.push('[');
            out.push_str(host.kind_name(*kind));
            out.push(']');
        }
        Value::Cmd(_) | Value::KeptCmd(_) => {
            out.push('[');
            out.push_str(cmd_of(heap, v).map_or("", |c| c.cmd.as_str()));
            out.push(']');
        }
        Value::Def { kind, .. } => {
            out.push('[');
            out.push_str(DEF_KINDS[*kind as usize]);
            out.push(']');
        }
        Value::Mem { .. } => out.push_str("[memory]"),
        Value::Req(_) => out.push_str("[request]"),
        // As JavaScript writes one in a template.
        Value::Obj(o) if !o.is_list() => out.push_str(match o.is_map() {
            Some(true) => "[object Map]",
            Some(false) => "[object Set]",
            None => "[object Object]",
        }),
        _ => {
            let n = list_len(heap, v).unwrap_or(0);
            for i in 0..n {
                if out.len() > limit {
                    return;
                }
                if i > 0 {
                    out.push(',');
                }
                show_in(p, heap, host, out, &list_item(p, heap, v, i), limit, deep + 1);
            }
        }
    }
}

/// Where words written from values from `start` of `out` may stop being written: once they reach past `MAX_MESSAGE`
/// UTF-16 units, which bytes past three a unit are sure to; `capped` cuts them back.
#[inline]
fn limit_from(start: usize) -> usize {
    start + 3 * (MAX_MESSAGE + 1)
}

/// The words written from `start` of `out` cut to `MAX_MESSAGE` UTF-16 units, "…" ending them when cut.
fn capped(out: &mut String, start: usize) {
    if out.len() - start > MAX_MESSAGE {
        let mut tail = out.split_off(start);
        text::cut(&mut tail, MAX_MESSAGE);
        out.push_str(&tail);
    }
}

/// A value as a template shows it, charged, written to the end of the heap's text; text the heap holds by way of
/// `scratch`.
fn show_onto<P: Clone, H: Host<Packet = P>>(
    p: &Program,
    heap: &mut Heap<P>,
    scratch: &mut String,
    host: &H,
    v: &Value<P>,
    work: &mut u32,
) -> Result<(), Deep> {
    match v {
        Value::Lit(s) => {
            let s = p.str(*s);
            spend(work, text_cost(s))?;
            heap.text.push_str(s);
            Ok(())
        }
        Value::Sym { set, id } => {
            let s = set.text(*id);
            spend(work, text_cost(s))?;
            heap.text.push_str(s);
            Ok(())
        }
        Value::Kept(s) => {
            spend(work, text_cost(s))?;
            heap.text.push_str(s);
            Ok(())
        }
        Value::Num(n) | Value::Tick(n, _) => {
            spend(work, if fraction(*n) { FRACTION } else { DIGITS })?;
            js_num(&mut heap.text, *n);
            Ok(())
        }
        v => {
            scratch.clear();
            show_charged(p, heap, host, Some(scratch), v, work, 0)?;
            heap.text.push_str(scratch);
            Ok(())
        }
    }
}

/// A value as the trace writes it (`Machine::literal`), cut at `most` UTF-16 units.
pub(crate) fn literal_cut<P: Clone, H: Host<Packet = P>>(
    p: &Program,
    heap: &Heap<P>,
    host: &H,
    v: &Value<P>,
    most: usize,
) -> String {
    let mut out = String::new();
    literal(p, heap, host, &mut out, v, 4 * most);
    text::cut(&mut out, most);
    out
}

/// A value as code writes it: lists in brackets, text quoted; for a message, cut at `MAX_MESSAGE` (`capped`).
fn literal<P: Clone, H: Host<Packet = P>>(
    p: &Program,
    heap: &Heap<P>,
    host: &H,
    out: &mut String,
    v: &Value<P>,
    limit: usize,
) {
    literal_in(p, heap, host, out, v, limit, 0)
}

fn literal_in<P: Clone, H: Host<Packet = P>>(
    p: &Program,
    heap: &Heap<P>,
    host: &H,
    out: &mut String,
    v: &Value<P>,
    limit: usize,
    deep: u8,
) {
    if out.len() > limit {
        return;
    }
    if deep > MAX_DEPTH {
        out.push('…');
        return;
    }
    if let Some(n) = list_len(heap, v) {
        out.push('[');
        for i in 0..n {
            if out.len() > limit {
                return;
            }
            if i > 0 {
                out.push_str(", ");
            }
            literal_in(p, heap, host, out, &list_item(p, heap, v, i), limit, deep + 1);
        }
        out.push(']');
    } else if let Some(s) = str_of(p, heap, v) {
        json_str(out, s);
    } else if let Value::Obj(o) = v
        && o.is_object()
    {
        let fields: Vec<(Value<P>, Value<P>)> = {
            let data = o.data.borrow();
            let Data::Coll(c) = &*data else { unreachable!("an object") };
            let mut order: Vec<usize> = (0..c.places()).filter(|&i| !c.dead[i]).collect();
            let index =
                |i: &usize| str_of(p, heap, &c.keys[*i]).and_then(crate::shape::index_of).map_or(u64::MAX, u64::from);
            order.sort_by_key(|i| (index(i), *i));
            order.into_iter().map(|i| (c.keys[i].clone(), c.vals[i].clone())).collect()
        };
        out.push('{');
        for (i, (k, x)) in fields.iter().enumerate() {
            if out.len() > limit {
                return;
            }
            if i > 0 {
                out.push_str(", ");
            }
            crate::mem::show_key(str_of(p, heap, k).unwrap_or(""), out);
            out.push_str(": ");
            literal_in(p, heap, host, out, x, limit, deep + 1);
        }
        out.push('}');
    } else {
        show(p, heap, host, out, v, limit);
    }
}

/// A value in words: a list as "a, b or c"; cut at `MAX_MESSAGE`.
fn value_text<P: Clone, H: Host<Packet = P>>(p: &Program, heap: &Heap<P>, host: &H, v: &Value<P>) -> String {
    let mut out = String::new();
    let limit = limit_from(0);
    match list_len(heap, v) {
        Some(n) if n > 1 => {
            for i in 0..n - 1 {
                if out.len() > limit {
                    break;
                }
                if i > 0 {
                    out.push_str(", ");
                }
                show(p, heap, host, &mut out, &list_item(p, heap, v, i), limit);
            }
            if out.len() <= limit {
                out.push_str(" or ");
                show(p, heap, host, &mut out, &list_item(p, heap, v, n - 1), limit);
            }
        }
        Some(n) => show(p, heap, host, &mut out, &if n == 1 { list_item(p, heap, v, 0) } else { Value::Undef }, limit),
        None => show(p, heap, host, &mut out, v, limit),
    }
    capped(&mut out, 0);
    out
}

/// `Math.min` and `Math.max`, NaN and the signed zeros as JavaScript has them.
fn min_max(xs: impl Iterator<Item = f64>, max: bool) -> f64 {
    let mut r = if max { f64::NEG_INFINITY } else { f64::INFINITY };
    let mut nan = false;
    for x in xs {
        if x.is_nan() {
            nan = true;
        } else if (max && (x > r || (x == 0.0 && r == 0.0 && r.is_sign_negative())))
            || (!max && (x < r || (x == 0.0 && r == 0.0 && x.is_sign_negative())))
        {
            r = x;
        }
    }
    if nan { f64::NAN } else { r }
}

/// `Math.round`: the nearest integer, halves up; -0 for -0.5 up to 0.
fn js_round(x: f64) -> f64 {
    if !x.is_finite() || x == 0.0 {
        return x;
    }
    if (-0.5..0.0).contains(&x) {
        return -0.0;
    }
    let f = x.floor();
    if x - f >= 0.5 { f + 1.0 } else { f }
}

/// Words, then more words when there are any.
fn spaced(mut a: String, b: &str) -> String {
    if !b.is_empty() {
        a.push(' ');
        a.push_str(b);
    }
    a
}

const OPS: [(&str, &str); 7] = [("<=", "≤"), (">=", "≥"), ("==", "="), ("!=", "≠"), ("*", "×"), ("/", "÷"), ("-", "−")];

fn op_text(op: &str) -> &str {
    OPS.iter().find(|(k, _)| *k == op).map_or(op, |(_, v)| v)
}

fn arith_str(op: ArithOp) -> &'static str {
    match op {
        ArithOp::Add => "+",
        ArithOp::Sub => "-",
        ArithOp::Mul => "*",
        ArithOp::Div => "/",
        ArithOp::Rem => "%",
    }
}

fn negated(op: CompareOp) -> CompareOp {
    match op {
        CompareOp::Lt => CompareOp::Ge,
        CompareOp::Le => CompareOp::Gt,
        CompareOp::Gt => CompareOp::Le,
        CompareOp::Ge => CompareOp::Lt,
        CompareOp::Eq => CompareOp::Ne,
        CompareOp::Ne => CompareOp::Eq,
    }
}

impl<'a, H: Host, const T: bool> Run<'a, H, T>
where
    H::Packet: Clone,
{
    /// A run whose work counts from `from`: the tick's budget less its limit, so that past the limit is past the
    /// budget.
    fn new(
        p: &'a Program,
        m: &'a mut Machine<H::Packet>,
        bot: &'a mut Bot<H::Packet>,
        host: &'a mut H,
        from: u32,
    ) -> Self {
        m.by.clear();
        if T {
            m.by.resize(p.fns.len(), 0);
            m.costs.begin(p.s.len(), p.fns.len());
        } else {
            m.costs.begin(0, 0);
        }
        m.runs = m.runs.checked_add(1).unwrap_or_else(|| {
            m.journalled.fill(0);
            1
        });
        let run = m.runs;
        let ceiling = m.ceiling;
        if m.journalled.len() < bot.globals.len() {
            m.journalled.resize(bot.globals.len(), 0);
        }
        Run {
            p,
            m,
            g: &mut bot.globals,
            sizes: &mut bot.sizes,
            acct: &bot.acct,
            mem: &bot.mem,
            table: &bot.table,
            known: &mut bot.known,
            host,
            base: 0,
            file: p.fns[p.main as usize].file,
            depth: 0,
            frame: NONE,
            null_from: NullFrom::None,
            returned_at: None,
            ret: Value::Undef,
            wrote: false,
            changed_obj: false,
            placed: false,
            work: from,
            from,
            ceiling,
            made: 0,
            host_work: 0,
            spender: p.main,
            since: from,
            run,
            logged: false,
        }
    }

    /// The work since the last call is the spender's; `f` runs from here. The function that ran. Kept with the trace
    /// only: a run without it pays nothing for it.
    #[inline]
    fn enter(&mut self, f: u32) -> u32 {
        if !T {
            return f;
        }
        let was = self.spender;
        if self.work > self.since {
            let by = &mut self.m.by[was as usize];
            if *by == 0 {
                self.m.by_order.push(was);
            }
            *by += self.work - self.since;
        }
        self.since = self.work;
        self.spender = f;
        was
    }

    fn tick(mut self) -> (bool, bool, u32, u32) {
        let main = self.p.main;
        let span = self.p.fns[main as usize].span;
        let base = self.m.vals.len();
        if let Ok(v) = self.call(main, base, 0, span) {
            let _ = self.finish(v);
        }
        if T {
            // `onTick`'s is the whole tick's: its call, and what it returned being sent.
            self.m.costs.func[main as usize] = self.work - self.from;
        }
        if self.m.error.is_some() {
            self.m.sent.clear();
            self.m.chain.clear();
        }
        self.enter(main);
        let changed = self.logged || self.changed();
        (self.wrote, changed, self.work - self.from - self.m.costs.aside, self.host_work)
    }

    /// What onTick returned, sent: its commands in order, lists flattened, done() dropped.
    fn finish(&mut self, v: Value<H::Packet>) -> R<()> {
        // Fallen off its end: at its closing brace.
        let at = self.returned_at.unwrap_or_else(|| {
            let end = self.p.fns[self.p.main as usize].span.end;
            Span { at: end - 1, end }
        });
        if matches!(v, Value::Undef) {
            return Err(self.fault(at, "onTick returned no action.".into()));
        }
        let mut flat = std::mem::take(&mut self.m.flat);
        let ok = self.flatten(&v, &mut flat, 0);
        if !matches!(ok, Ok(true)) {
            self.m.flat = flat;
            match ok {
                Err(Deep::Over) => return Err(self.over(at)),
                Err(Deep::Deep) => return Err(self.too_deep(at)),
                _ => {}
            }
            let mut msg = String::from("Not an action: ");
            literal(self.p, &self.m.heap, &*self.host, &mut msg, &v, limit_from(0));
            msg.push('.');
            return Err(self.fault(at, msg));
        }
        let busy = flat.iter().filter(|c| cmd_of(&self.m.heap, c).is_some_and(|c| !c.idle)).count();
        if busy > MAX_COMMANDS {
            self.m.flat = flat;
            return Err(self.fault(at, format!("More than {MAX_COMMANDS} commands in one tick.")));
        }
        for (i, c) in flat.iter().enumerate() {
            let rec = cmd_of(&self.m.heap, c).expect("flattened to commands");
            let why = Self::text_of(self.p, &self.m.heap, &mut self.m.out, &rec.why);
            self.m.sent.push(Sent { packet: rec.packet.clone(), cmd: rec.cmd, idle: rec.idle, why, site: rec.site });
            if T {
                let state = if rec.idle { GoalState::Wait } else { GoalState::Run };
                let fun = self.p.cmd_names[rec.cmd as usize];
                self.m.marks.push(Mark { site: rec.site, kind: MarkKind::Step { fun, state, why, source: true } });
            }
            if i == 0 {
                match &rec.stack {
                    Stack::Frame(f) => frames_of(&self.m.heap.frames, *f, &mut self.m.frames),
                    Stack::Kept(s) => self.m.frames.extend_from_slice(s),
                    // Made in a program edited since: its calls as they were, by their names then.
                    Stack::Carried(s) => {
                        for c in s.iter() {
                            let fun = CARRIED | self.m.names.len() as u32;
                            self.m.names.push(c.name.clone());
                            self.m.chain.push(Running { fun, f: Some(c.f), site: c.site });
                        }
                    }
                }
                for fr in self.m.frames.drain(..) {
                    let X::Call { f, .. } = self.p.x[fr.call as usize] else { unreachable!("a frame's call") };
                    let s = self.p.xspan[fr.call as usize];
                    let site = Site { at: s.at, end: s.end, file: fr.file };
                    self.m.chain.push(Running { fun: self.p.fns[f as usize].name, f: Some(f), site });
                }
                let fun = self.p.cmd_names[rec.cmd as usize];
                self.m.chain.push(Running { fun, f: None, site: rec.site });
            }
        }
        flat.clear();
        self.m.flat = flat;
        Ok(())
    }

    /// A returned action's commands, in order, into `out`: false when it is not an action. Each item costs a unit.
    fn flatten(&mut self, v: &Value<H::Packet>, out: &mut Vec<Value<H::Packet>>, deep: u8) -> Result<bool, Deep> {
        match v {
            Value::Null => Ok(true),
            Value::Cmd(_) | Value::KeptCmd(_) => {
                out.push(v.clone());
                Ok(true)
            }
            _ => match list_len(&self.m.heap, v) {
                Some(_) if deep >= MAX_DEPTH => Err(Deep::Deep),
                Some(n) => {
                    for i in 0..n {
                        spend(&mut self.work, STEP)?;
                        if !self.flatten(&list_item(self.p, &self.m.heap, v, i), out, deep + 1)? {
                            return Ok(false);
                        }
                    }
                    Ok(true)
                }
                None => Ok(false),
            },
        }
    }

    #[cold]
    fn too_deep(&mut self, at: Span) -> Stop {
        self.fault(at, format!("Lists nested more than {MAX_DEPTH} deep."))
    }

    /// A text value, copied into the result's text.
    fn text_of(p: &Program, heap: &Heap<H::Packet>, out: &mut String, v: &Value<H::Packet>) -> TextSpan {
        let off = out.len();
        out.push_str(str_of(p, heap, v).unwrap_or(""));
        TextSpan { off: off as u32, len: (out.len() - off) as u32 }
    }

    #[cold]
    fn fault(&mut self, at: Span, mut message: String) -> Stop {
        text::cut(&mut message, MAX_MESSAGE);
        self.m.error = Some(Error { site: Site { at: at.at, end: at.end, file: self.file }, message });
        Stop::Fault
    }

    /// The fault of a tick past its budget.
    #[cold]
    fn over(&mut self, at: Span) -> Stop {
        self.m.over = true;
        let why = if self.ceiling > BUDGET { RUNAWAY_UNBUDGETED } else { RUNAWAY };
        self.fault(at, why.to_owned())
    }

    /// A fault whose message is a host's text.
    #[cold]
    fn fault_text(&mut self, at: Span, text: &Value<H::Packet>) -> Stop {
        let message = str_of(self.p, &self.m.heap, text).unwrap_or("").to_owned();
        self.fault(at, message)
    }

    /// Faults on an argument, from `base` on the value stack, that the realm running cannot use: a def, or for `bot`'s
    /// facts a skill's name, of another realm's alone. A list's items are its arguments too.
    /// A list's items, nested ones too, cost `ARG_ITEM` each. The host takes no Set or Map, alone or in a list, and
    /// an object only where `objects` (`Command::takes_objects`), its fields' values costing as a list's items.
    fn usable(&mut self, e: u32, base: usize, bot: bool) -> R<()> {
        self.usable_of(e, base, bot, false)
    }

    fn usable_of(&mut self, e: u32, base: usize, bot: bool, objects: bool) -> R<()> {
        for i in base..self.m.vals.len() {
            let a = &self.m.vals[i];
            if !matches!(a, Value::List(_) | Value::Obj(_)) {
                if let Some(x) = asks(self.known, a, bot) {
                    self.usable_one(e, &x)?;
                }
                continue;
            }
            let a = a.clone();
            let coll = match walk(self.p, &self.m.heap, &mut self.work, &a, 0, objects) {
                Ok(coll) => coll,
                Err(Deep::Over) => return Err(self.over(self.xspan(e))),
                Err(Deep::Deep) => return Err(self.too_deep(self.xspan(e))),
            };
            if coll {
                return Err(
                    self.fault(self.xspan(e), "The game takes a list, not a Set or Map: spread it, [...s].".into())
                );
            }
            // An object's defs are the host's to check, as it reads them.
            let Some(n) = list_len(&self.m.heap, &a) else { continue };
            for j in 0..n {
                let x = match items_of(self.p, &self.m.heap, &a) {
                    Some(Items::Pool(c)) => match c[j] {
                        ConstVal::Str(s) if bot => Some(Value::Lit(s)),
                        ConstVal::Sym(set, id) if bot => Some(Value::Sym { set, id }),
                        _ => None,
                    },
                    Some(Items::Heap(xs)) => asks(self.known, &xs[j], bot),
                    Some(Items::Home(d)) => match &*d {
                        Data::List(xs) => asks(self.known, &xs[j], bot),
                        Data::Coll(_) => None,
                    },
                    None => None,
                };
                if let Some(x) = x {
                    self.usable_one(e, &x)?;
                }
            }
        }
        Ok(())
    }

    /// A profiled tick's node begun here (`Profile`); NONE when the tick keeps none.
    #[inline]
    fn open(&mut self, kind: NodeKind, at: Span, fun: u32) -> u32 {
        if !T || !self.m.prof.on {
            return NONE;
        }
        let w = self.work - self.from;
        let pr = &mut self.m.prof;
        let i = pr.nodes.len() as u32;
        let parent = if kind == NodeKind::Route { pr.host } else { pr.open.last().copied().unwrap_or(NONE) };
        let site = Site { at: at.at, end: at.end, file: self.file };
        pr.nodes.push(Node { kind, parent, site, fun, start: w, end: w });
        match kind {
            NodeKind::Call | NodeKind::Stmt => {
                pr.host = NONE;
                pr.open.push(i);
            }
            NodeKind::Host => pr.host = i,
            NodeKind::Route => {}
        }
        i
    }

    /// Node `i` is over, as far as it has come; a call's or a statement's ends here.
    #[inline]
    fn reach(&mut self, i: u32) {
        if i == NONE {
            return;
        }
        let w = self.work - self.from;
        let pr = &mut self.m.prof;
        pr.nodes[i as usize].end = w;
        if matches!(pr.nodes[i as usize].kind, NodeKind::Call | NodeKind::Stmt) {
            pr.open.pop();
            pr.host = NONE;
        }
    }

    /// The host's answer under way, begun here if it has not been.
    #[inline]
    fn host_node(&mut self, at: Span) -> u32 {
        if !T || !self.m.prof.on {
            return NONE;
        }
        if self.m.prof.host == NONE { self.open(NodeKind::Host, at, NONE) } else { self.m.prof.host }
    }

    /// The run's asks' question `call` of `name`, its arguments on the value stack from `base` (`has`): asked before in
    /// the run, new, or one they keep none of (asks.rs).
    fn find_ask(&mut self, call: Call, name: Name, base: usize, has: bool) -> Found {
        if !asked_again(name) {
            return Found::Unkept;
        }
        let m = &mut *self.m;
        m.asks.find(self.p, &m.heap, call, name, has, &m.vals[base..])
    }

    /// Fact `name` of `call` (the bot's, or a handle's), its arguments on the value stack from `base` (`has`), left
    /// there: asked before in the run, answered again from its asks for `again_cost`, no call made; else asked of the
    /// host for its `ask_cost` and what it charges, its answer kept (asks.rs).
    fn ask_fact(&mut self, at: Span, call: Call, name: Name, base: usize, has: bool) -> R<Value<H::Packet>> {
        let found = self.find_ask(call, name, base, has);
        if let Found::Again(i) = found {
            self.ask(at, base, again_cost(name, self.m.asks.again_extra(i), call.on().is_some()))?;
            let m = &mut *self.m;
            m.asks.used(i);
            let mut cx = Cx::new(&mut m.heap, self.p, self.ceiling - self.work);
            let v = m.asks.answer(i, &mut cx);
            let args = if has { Some(&m.vals[base..]) } else { None };
            let again = Again { on: call.on(), name, answer: &v, args, compare: None };
            self.host.again(&mut cx, again, m.asks.inputs(i));
            self.answered(at, (0, None), &v)?;
            return Ok(v);
        }
        if let Err(e) = self.ask(at, base, ask_cost(name, call.on().is_some())) {
            self.unasked(found);
            return Err(e);
        }
        let m = &mut *self.m;
        let a = if has { Some(&m.vals[base..]) } else { None };
        let mut cx = Cx::new(&mut m.heap, self.p, self.ceiling - self.work);
        let v = match call {
            Call::Member { kind, id } => self.host.member(&mut cx, kind, id, name, a),
            _ => self.host.bot(&mut cx, name, a),
        };
        let gave = (cx.work, cx.fault.take());
        let aside = self.m.costs.aside;
        if let Err(e) = self.answered(at, gave, &v) {
            self.unasked(found);
            return Err(e);
        }
        // An answer that bought something beside the work (a route's plan) is no fact to answer again.
        self.kept(found, self.m.costs.aside != aside, Ok(&v));
        Ok(v)
    }

    /// `name` (the bot's, or `on`'s) compared with `rhs` by the host (`Host::compare`), its arguments on the value
    /// stack from `base`, taken off it where the host tested: as `ask_fact`. None where the host does not test it so.
    fn ask_compare(
        &mut self,
        at: Span,
        on: Option<(u8, u64)>,
        name: Name,
        base: usize,
        op: CompareOp,
        rhs: f64,
    ) -> R<Option<bool>> {
        let call = Call::Compare { on, op, rhs };
        let found = self.find_ask(call, name, base, true);
        if let Found::Again(i) = found {
            self.ask(at, base, again_cost(name, self.m.asks.again_extra(i), on.is_some()))?;
            let m = &mut *self.m;
            m.asks.used(i);
            let holds = m.asks.holds(i);
            let mut cx = Cx::new(&mut m.heap, self.p, self.ceiling - self.work);
            let again =
                Again { on, name, answer: &Value::Bool(holds), args: Some(&m.vals[base..]), compare: Some((op, rhs)) };
            self.host.again(&mut cx, again, m.asks.inputs(i));
            m.vals.truncate(base);
            self.settle(at, (0, None))?;
            return Ok(Some(holds));
        }
        if let Err(e) = self.ask(at, base, ask_cost(name, on.is_some())) {
            self.unasked(found);
            return Err(e);
        }
        let m = &mut *self.m;
        let mut cx = Cx::new(&mut m.heap, self.p, self.ceiling - self.work);
        let tested = self.host.compare(&mut cx, on, name, &m.vals[base..], op, rhs);
        let gave = (cx.work, cx.fault.take());
        let aside = self.m.costs.aside;
        if tested.is_some() {
            self.m.vals.truncate(base);
        }
        if let Err(e) = self.settle(at, gave) {
            self.unasked(found);
            return Err(e);
        }
        match tested {
            Some(b) => self.kept(found, self.m.costs.aside != aside, Err(b)),
            None => {
                self.unasked(found);
                self.m.took.clear();
                self.host.took(false, &mut self.m.took);
            }
        }
        Ok(tested)
    }

    /// The question `found` not asked after all: the run stopped before the host answered.
    fn unasked(&mut self, found: Found) {
        if let Found::New(a) = found {
            self.m.asks.drop(a);
        }
    }

    /// The host answered question `found`, `answer` (a compare's whether it held): kept by the run's asks, with what
    /// the host says it was read from, unless `dropped` (it bought something beside the work) or they keep none of it;
    /// the host told either way (`Host::took`).
    fn kept(&mut self, found: Found, dropped: bool, answer: Result<&Value<H::Packet>, bool>) {
        let m = &mut *self.m;
        m.took.clear();
        let a = match found {
            Found::New(a) if !dropped => a,
            found => {
                self.unasked(found);
                self.host.took(false, &mut self.m.took);
                return;
            }
        };
        self.host.took(true, &mut m.took);
        if !m.asks.keep(self.p, &m.heap, a, answer, &m.took) {
            self.host.took(false, &mut m.took);
        }
    }

    /// Before the host answers: its text arguments, alone or a list's items, within `MAX_HOST_TEXT`, and its cost.
    fn ask(&mut self, at: Span, base: usize, cost: u32) -> R<()> {
        for i in base..self.m.vals.len() {
            if long_text(self.p, &self.m.heap, &self.m.vals[i]) {
                return Err(self.fault(at, format!("More than {MAX_HOST_TEXT} characters of text asked of the game.")));
            }
        }
        self.host_work = self.host_work.saturating_add(cost);
        if T && self.m.prof.on {
            self.m.prof.host = NONE;
        }
        self.tell_site(at);
        let node = self.host_node(at);
        let r = self.charge(cost, |_| at);
        self.reach(node);
        r
    }

    /// The host told where the next answer is asked from (`Host::asked`): in a traced run alone.
    #[inline]
    fn tell_site(&mut self, at: Span) {
        if T {
            self.host.asked(Site { at: at.at, end: at.end, file: self.file });
        }
    }

    /// What the host gave as it answered (`Cx::work`, `Cx::fault`): its fault, else what it charged.
    fn settle(&mut self, at: Span, gave: (u32, Option<String>)) -> R<()> {
        let r = self.settle_in(at, gave);
        if T && self.m.prof.on {
            self.m.prof.host = NONE;
        }
        r
    }

    fn settle_in(&mut self, at: Span, (charged, fault): (u32, Option<String>)) -> R<()> {
        let node = self.host_node(at);
        // What the host took beside the work is within the limit as the work is, and no function's own.
        if let Some(text) = self.host.said()
            && T
        {
            let off = self.m.out.len();
            self.m.out.push_str(&text);
            capped(&mut self.m.out, off);
            let text = TextSpan { off: off as u32, len: (self.m.out.len() - off) as u32 };
            self.mark(at, MarkKind::Said { text });
        }
        let aside = self.host.aside();
        if aside > 0 {
            let route = self.open(NodeKind::Route, at, NONE);
            self.m.costs.aside = self.m.costs.aside.saturating_add(aside);
            self.work = self.work.saturating_add(aside);
            self.since = self.since.saturating_add(aside);
            self.reach(route);
        }
        if let Some(message) = fault {
            self.reach(node);
            return Err(self.fault(at, message));
        }
        self.host_work = self.host_work.saturating_add(charged);
        let r = self.charge(charged, |_| at);
        self.reach(node);
        r
    }

    /// After the host answered: what it gave (`settle`), a list's items, and what it made.
    fn answered(&mut self, at: Span, gave: (u32, Option<String>), v: &Value<H::Packet>) -> R<()> {
        let r = self.answered_in(at, gave, v);
        if T && self.m.prof.on {
            self.m.prof.host = NONE;
        }
        r?;
        let made = made_of(self.p, &self.m.heap, v);
        self.make(made, at)
    }

    /// `answered`'s answer: what the host gave, and the list's items.
    fn answered_in(&mut self, at: Span, gave: (u32, Option<String>), v: &Value<H::Packet>) -> R<()> {
        self.settle_in(at, gave)?;
        if let Some(n) = list_len(&self.m.heap, v) {
            let node = self.host_node(at);
            let items = (n as u32).saturating_mul(ANSWER_ITEM);
            self.host_work = self.host_work.saturating_add(items);
            let r = self.charge(items, |_| at);
            self.reach(node);
            r?;
        }
        Ok(())
    }

    #[cold]
    fn too_long(&mut self, e: u32) -> Stop {
        self.fault(self.xspan(e), format!("A list of more than {MAX_LIST} items."))
    }

    /// The list of the `n` values from `base` on the value stack, its items `depth` deep, moved to the heap.
    fn list_made(&mut self, e: u32, base: usize, n: usize, depth: u8) -> R<Value<H::Packet>> {
        if depth >= MAX_DEPTH {
            return Err(self.fault(self.xspan(e), format!("Lists nested more than {MAX_DEPTH} deep.")));
        }
        self.make(ITEM_BYTES as u64 * n as u64, self.xspan(e))?;
        let m = &mut *self.m;
        let off = m.heap.lists.len();
        m.heap.lists.extend(m.vals.drain(base..));
        Ok(m.heap.list_from(off, depth + 1))
    }

    /// Counts what the tick made, as `MAX_MADE` counts it.
    #[inline]
    fn make(&mut self, bytes: u64, at: Span) -> R<()> {
        self.made += bytes;
        if self.made > MAX_MADE as u64 {
            return Err(self.fault(at, format!("More than {} MB of lists and text made in one tick.", MAX_MADE >> 20)));
        }
        Ok(())
    }

    /// A text made, within `MAX_TEXT`, counted as made.
    fn made_text(&mut self, at: Span, s_units: usize) -> R<()> {
        if s_units > MAX_TEXT {
            return Err(self.fault(at, format!("A text of more than {MAX_TEXT} characters.")));
        }
        self.make(UNIT_BYTES as u64 * s_units as u64, at)
    }

    /// `a === b`, two texts compared costing as `compare_cost` does.
    fn same_charged(&mut self, a: &Value<H::Packet>, b: &Value<H::Packet>, at: Span) -> R<bool> {
        if let (Some(x), Some(y)) = (str_of(self.p, &self.m.heap, a), str_of(self.p, &self.m.heap, b)) {
            let cost = compare_cost(x, y);
            self.charge(cost, |_| at)?;
        }
        Ok(self.same(a, b, false))
    }

    /// Whether the tick leaves the bot's state otherwise than it found it: a top-level variable it wrote with another
    /// value than it found in it, each by what it held first (`Machine::undo`'s), compared as an assignment compares,
    /// at no charge, in steps bounded by what a bot keeps (`MAX_KEPT`); or an object made before it changed, which
    /// counts however it was changed.
    fn changed(&self) -> bool {
        if self.changed_obj {
            return true;
        }
        let mut seen = vec![false; self.g.len()];
        self.wrote
            && self.m.undo.iter().any(|u| {
                let Undo::Global { i, before, .. } = u else { return false };
                let i = *i as usize;
                !std::mem::replace(&mut seen[i], true) && !self.same(before, &self.g[i], false)
            })
    }

    fn keeper(&mut self) -> Keep<'_, H::Packet> {
        Keep::new(self.p, &mut self.m.heap, &mut self.work, self.table, &mut self.m.released, &mut self.m.undo)
    }

    /// Top-level variable `i`'s value `before` a write, journalled where it is the tick's first.
    #[inline]
    fn journal_global(&mut self, i: usize, before: Value<H::Packet>) {
        if self.m.journalled[i] != self.run {
            self.m.journalled[i] = self.run;
            self.m.undo.push(Undo::Global { i: i as u32, before, size: self.sizes[i] });
        }
    }

    /// A value written to top-level variable `i`, kept: its text and commands its own, an object held by one place
    /// of the bot's graph more (`Keep::hold`); within `MAX_KEPT` with the rest.
    fn keep(&mut self, i: usize, v: &Value<H::Packet>, at: Span) -> R<()> {
        let me = Place::Bot(self.acct.id);
        let x = if unhomed(v, false) {
            match homed(self.p, &mut self.m.heap, &mut self.work, v, false) {
                Ok(x) => x,
                Err(Over) => return Err(self.over(at)),
            }
        } else {
            v.clone()
        };
        if self.keeper().hold(&x, me).is_err() {
            return Err(self.over(at));
        }
        let size = match &x {
            Value::Obj(_) => 0,
            x => extra(self.p, &self.m.heap, x),
        };
        let before = std::mem::replace(&mut self.g[i], x);
        let acct = self.acct;
        let mut k = self.keeper();
        k.let_go(&before, me);
        k.note_acct(acct);
        self.acct.kept.set(self.acct.kept.get() - self.sizes[i] as u64 + size);
        self.journal_global(i, before);
        self.sizes[i] = size as u32;
        self.within(me, at)
    }

    /// Faults where graph `at` keeps more than its cap, once what it keeps is counted again: objects holding each
    /// other in a ring that none reaches count until then. The bot's own graph is counted from its variables, a
    /// store's from its root, another bot's from its objects (`Keep::collect_bot`): a write is never faulted for what
    /// none reaches. The count is the writer's, a `STEP` an item.
    fn within(&mut self, place: Place, at: Span) -> R<()> {
        match place {
            Place::Bot(a) => {
                if a == self.acct.id && self.acct.kept.get() <= MAX_KEPT as u64 {
                    return Ok(());
                }
                let acct = self.table.acct(a);
                if acct.kept.get() <= MAX_KEPT as u64 {
                    return Ok(());
                }
                let mut k = Keep::new(
                    self.p,
                    &mut self.m.heap,
                    &mut self.work,
                    self.table,
                    &mut self.m.released,
                    &mut self.m.undo,
                );
                if a == self.acct.id {
                    k.recount_bot(&acct, self.g, self.sizes);
                } else {
                    k.collect_bot(&acct);
                }
                if self.work > self.ceiling {
                    return Err(self.over(at));
                }
                if acct.kept.get() <= MAX_KEPT as u64 {
                    return Ok(());
                }
                let whose = if a == self.acct.id {
                    String::new()
                } else {
                    format!(" by bot {}", self.table.store(acct.store.get()).name)
                };
                Err(self.fault(at, format!("More than {} KB kept between ticks{whose}.", MAX_KEPT >> 10)))
            }
            Place::Store(s) => {
                let store = self.table.store(s);
                if store.kept.get() <= store.cap {
                    return Ok(());
                }
                self.keeper().recount_store(&store, true);
                if self.work > self.ceiling {
                    return Err(self.over(at));
                }
                if store.kept.get() <= store.cap {
                    return Ok(());
                }
                let label = store.label();
                Err(self.fault(at, format!("More than {} KB in {label}.", store.cap >> 10)))
            }
        }
    }

    /// The graph a place of object `o` is in: its store's or its bot's; None for an object no graph keeps.
    #[inline]
    fn graph_of(o: &Obj<H::Packet>) -> Option<Place> {
        if o.home.get() != NOWHERE {
            Some(Place::Store(o.home.get()))
        } else if o.owner.get() != NOWHERE {
            Some(Place::Bot(o.owner.get()))
        } else {
            None
        }
    }

    /// `usable`'s question of the host, of a def or text (`asks`).
    fn usable_one(&mut self, e: u32, x: &Value<H::Packet>) -> R<()> {
        let m = &mut *self.m;
        if let Some(why) = self.host.lacks(&mut Cx::new(&mut m.heap, self.p, self.ceiling - self.work), x) {
            return Err(self.fault_text(self.xspan(e), &why));
        }
        if let Value::Def { kind, id } = *x {
            self.known.add(kind, id);
        }
        Ok(())
    }

    #[inline]
    fn xspan(&self, e: u32) -> Span {
        self.p.xspan[e as usize]
    }

    #[inline]
    fn count(&mut self, at: impl FnOnce(&Self) -> Span) -> R<()> {
        self.charge(STEP, at)
    }

    /// Charges `n` units of work (api.rs): a fault past the tick's budget, at `at`.
    #[inline]
    fn charge(&mut self, n: u32, at: impl FnOnce(&Self) -> Span) -> R<()> {
        self.work = self.work.saturating_add(n);
        if self.work > self.ceiling {
            let at = at(self);
            return Err(self.over(at));
        }
        Ok(())
    }

    #[inline]
    fn mark(&mut self, at: Span, kind: MarkKind) {
        self.m.marks.push(Mark { site: Site { at: at.at, end: at.end, file: self.file }, kind });
    }

    #[inline]
    fn num(&mut self, at: Span, v: &Value<H::Packet>) -> R<f64> {
        match v {
            Value::Num(n) => Ok(*n),
            Value::Tick(..) => Err(self.fault(at, "A Tick is no number: use isAfter, isBefore or after.".into())),
            _ => Err(self.fault(at, "Not a number.".into())),
        }
    }

    #[inline]
    fn truthy(&self, v: &Value<H::Packet>) -> bool {
        truthy(self.p, v)
    }

    #[inline]
    fn same(&self, a: &Value<H::Packet>, b: &Value<H::Packet>, zero: bool) -> bool {
        same(self.p, &self.m.heap, a, b, zero)
    }

    fn is_join(&self, e: u32) -> bool {
        matches!(self.p.x[e as usize], X::And(..) | X::Or(..))
    }

    /// Runs a function whose arguments are on the value stack from `base`.
    /// `call`, what it took kept with the trace (`Costs`).
    #[inline]
    fn call(&mut self, f: u32, base: usize, nargs: u32, at: Span) -> R<Value<H::Packet>> {
        if !T {
            return self.call_in(f, base, nargs, at);
        }
        let from = self.work;
        let c = &mut self.m.costs;
        if c.func_deep[f as usize] == 0 && c.func[f as usize] == 0 && !c.func_order.contains(&f) {
            c.func_order.push(f);
        }
        c.func_deep[f as usize] += 1;
        // Where it is called: the tick's own call of `onTick` is nowhere in the code.
        let site = Site { at: at.at, end: at.end, file: self.file };
        let called = at != self.p.fns[f as usize].span;
        if called {
            let n = c.call.len();
            let e = c.call.entry(site).or_insert((0, 0));
            e.1 += 1;
            if c.call.len() > n {
                c.call_order.push(site);
            }
        }
        let node = self.open(NodeKind::Call, at, f);
        let r = self.call_in(f, base, nargs, at);
        self.reach(node);
        let c = &mut self.m.costs;
        let took = self.work - from;
        c.func_deep[f as usize] -= 1;
        if c.func_deep[f as usize] == 0 {
            c.func[f as usize] += took;
        }
        if called {
            let e = c.call.get_mut(&site).expect("the call begun");
            e.1 -= 1;
            if e.1 == 0 {
                e.0 += took;
            }
        }
        r
    }

    fn call_in(&mut self, f: u32, base: usize, nargs: u32, at: Span) -> R<Value<H::Packet>> {
        if self.depth > MAX_CALLS {
            return Err(self.fault(at, "Functions call each other too deep.".into()));
        }
        let func = &self.p.fns[f as usize];
        if nargs > func.params {
            self.m.vals.truncate(base + func.params as usize);
        }
        self.m.vals.resize(base + func.slots as usize, Value::Undef);
        let (body, n, file) = (func.body, func.n, func.file);
        let outer = self.base;
        self.base = base;
        let caller = self.file;
        self.file = file;
        let s = self.block(body, n)?;
        self.file = caller;
        self.base = outer;
        self.m.vals.truncate(base);
        if s == Sig::Return {
            return Ok(std::mem::replace(&mut self.ret, Value::Undef));
        }
        self.returned_at = None;
        Ok(Value::Undef)
    }

    fn block(&mut self, start: u32, n: u32) -> R<Sig> {
        for s in start..start + n {
            let r = self.stmt(s)?;
            if r != Sig::Normal {
                return Ok(r);
            }
        }
        Ok(Sig::Normal)
    }

    /// `stmt`, what it took kept with the trace (`Costs`).
    #[inline]
    fn stmt(&mut self, s: u32) -> R<Sig> {
        if !T {
            return self.stmt_in(s);
        }
        let from = self.work;
        let file = self.file;
        let c = &mut self.m.costs;
        if c.stmt_deep[s as usize] == 0 && c.stmt[s as usize] == 0 {
            c.stmt_order.push((s, file));
        }
        c.stmt_deep[s as usize] += 1;
        let node = self.open(NodeKind::Stmt, self.p.sspan[s as usize], NONE);
        let r = self.stmt_in(s);
        self.reach(node);
        let c = &mut self.m.costs;
        c.stmt_deep[s as usize] -= 1;
        if c.stmt_deep[s as usize] == 0 {
            c.stmt[s as usize] += self.work - from;
        }
        r
    }

    fn stmt_in(&mut self, s: u32) -> R<Sig> {
        #[cfg(feature = "measure-nodes")]
        let _kind = crate::measure::enter(crate::measure::stmt(&self.p.s[s as usize]));
        self.count(|r| r.p.sspan[s as usize])?;
        let span = self.p.sspan[s as usize];
        if T {
            self.mark(span, MarkKind::Ran);
        }
        match self.p.s[s as usize] {
            S::Let { slot, e } => {
                let v = self.ex(e)?;
                self.m.vals[self.base + slot as usize] = v;
                Ok(Sig::Normal)
            }
            S::SetLocal { slot, op, e } => {
                let i = self.base + slot as usize;
                let next = match op {
                    AssignOp::Set => self.ex(e)?,
                    AssignOp::Arith(op) => {
                        let old = self.m.vals[i].clone();
                        let v = self.ex(e)?;
                        self.arith(span, op, &old, &v)?
                    }
                };
                self.m.vals[i] = next;
                Ok(Sig::Normal)
            }
            S::SetGlobal { slot, op, e } => {
                let i = slot as usize;
                let next = match op {
                    AssignOp::Set => self.ex(e)?,
                    AssignOp::Arith(op) => {
                        let old = self.g[i].clone();
                        let v = self.ex(e)?;
                        self.arith(span, op, &old, &v)?
                    }
                };
                if matches!(
                    next,
                    Value::Undef
                        | Value::Null
                        | Value::Bool(_)
                        | Value::Num(_)
                        | Value::Handle { .. }
                        | Value::Def { .. }
                        | Value::Mem { .. }
                ) {
                    // Kept as it is, at no cost (`keep`), compared with a text at none (`same_charged`).
                    if !self.same(&self.g[i], &next, false) {
                        let acct = self.acct;
                        if self.sizes[i] != 0 {
                            self.keeper().note_acct(acct);
                            acct.kept.set(acct.kept.get() - self.sizes[i] as u64);
                        }
                        let before = std::mem::replace(&mut self.g[i], next);
                        if matches!(before, Value::Obj(_)) {
                            self.keeper().let_go(&before, Place::Bot(acct.id));
                        }
                        self.journal_global(i, before);
                        self.sizes[i] = 0;
                        self.wrote = true;
                    }
                    return Ok(Sig::Normal);
                }
                let old = self.g[i].clone();
                if !self.same_charged(&old, &next, span)? {
                    self.keep(i, &next, span)?;
                    self.wrote = true;
                }
                Ok(Sig::Normal)
            }
            S::Expr(e) => {
                self.expr(e)?;
                Ok(Sig::Normal)
            }
            S::If { c, then, nthen, els, nels } => {
                let read = self.reading(c);
                let holds = self.truthy(&read.v?);
                if T {
                    let parts = self.is_join(c);
                    self.mark(self.xspan(c), MarkKind::If { holds, parts });
                }
                let r = if holds {
                    self.block(then, nthen)?
                } else if els != NONE {
                    self.block(els, nels)?
                } else {
                    Sig::Normal
                };
                if T && r == Sig::Return && matches!(self.ret, Value::Null) {
                    self.explain(c, holds, read.seen);
                }
                if T {
                    self.m.seen.truncate(read.seen.0);
                }
                Ok(r)
            }
            S::While { c, body, n } => {
                let mut k = 0;
                let mark = self.m.marks.len();
                if T {
                    self.mark(self.xspan(c), MarkKind::Loop { n: 0 });
                }
                loop {
                    let v = self.ex(c)?;
                    if !self.truthy(&v) {
                        break;
                    }
                    self.count(|r| r.p.sspan[s as usize])?;
                    k += 1;
                    if T {
                        self.m.marks[mark].kind = MarkKind::Loop { n: k };
                    }
                    match self.block(body, n)? {
                        Sig::Break => break,
                        Sig::Return => return Ok(Sig::Return),
                        _ => {}
                    }
                }
                Ok(Sig::Normal)
            }
            S::For { slot, of, body, n } => {
                let list = self.ex(of)?;
                if matches!(&list, Value::Obj(o) if o.is_object()) {
                    let message = "for…of goes through a list, a Set or a Map: Object.keys(o) or Object.entries(o).";
                    return Err(self.fault(self.xspan(of), message.into()));
                }
                if let Value::Obj(o) = &list
                    && !o.is_list()
                {
                    // Its entries keep their places while it is gone through (coll.rs).
                    let o = o.clone();
                    o.iters.set(o.iters.get() + 1);
                    let r = self.for_entries(s, slot, of, body, n, &o);
                    o.iters.set(o.iters.get() - 1);
                    if r.is_ok() {
                        self.pack_dead(of, &o)?;
                    }
                    return r;
                }
                if list_len(&self.m.heap, &list).is_none() {
                    return Err(self.fault(self.xspan(of), "for…of needs a list.".into()));
                }
                let mark = self.m.marks.len();
                if T {
                    self.mark(self.xspan(of), MarkKind::Loop { n: 0 });
                }
                // Its length read again at each step, as JavaScript's iterator reads it: items pushed in the loop are
                // gone through too.
                let mut i = 0;
                while list_len(&self.m.heap, &list).is_some_and(|len| i < len) {
                    self.count(|r| r.p.sspan[s as usize])?;
                    if T {
                        self.m.marks[mark].kind = MarkKind::Loop { n: i as u32 + 1 };
                    }
                    self.m.vals[self.base + slot as usize] = list_item(self.p, &self.m.heap, &list, i);
                    i += 1;
                    match self.block(body, n)? {
                        Sig::Break => break,
                        Sig::Return => return Ok(Sig::Return),
                        _ => {}
                    }
                }
                Ok(Sig::Normal)
            }
            S::SetField { on, key, op, e } => {
                self.set_field(s, on, key, op, e)?;
                Ok(Sig::Normal)
            }
            S::SetItem { on, i, op, e } => {
                let lv = self.ex(on)?;
                let iv = self.ex(i)?;
                if let Value::Obj(o) = &lv
                    && o.is_object()
                {
                    let o = o.clone();
                    self.set_index_field(s, &o, i, iv, op, e)?;
                    return Ok(Sig::Normal);
                }
                let next = match op {
                    AssignOp::Set => self.ex(e)?,
                    AssignOp::Arith(op) => {
                        let old = match list_len(&self.m.heap, &lv) {
                            Some(len) => match iv {
                                Value::Num(k) if k.fract() == 0.0 && k >= 0.0 && k < len as f64 => {
                                    list_item(self.p, &self.m.heap, &lv, k as usize)
                                }
                                _ => Value::Undef,
                            },
                            None => Value::Undef,
                        };
                        let v = self.expr(e)?;
                        self.arith(span, op, &old, &v)?
                    }
                };
                self.set_item(on, &lv, &iv, next)?;
                Ok(Sig::Normal)
            }
            S::Switch { e, cases, n } => {
                let v = self.expr(e)?;
                if T {
                    let off = self.m.out.len();
                    literal(self.p, &self.m.heap, &*self.host, &mut self.m.out, &v, limit_from(off));
                    capped(&mut self.m.out, off);
                    let value = TextSpan { off: off as u32, len: (self.m.out.len() - off) as u32 };
                    self.mark(self.xspan(e), MarkKind::Case { value });
                }
                let mut at = None;
                for k in 0..n {
                    let c = self.p.cases[(cases + k) as usize];
                    if c.test != NONE {
                        let t = self.expr(c.test)?;
                        if self.same_charged(&t, &v, self.xspan(c.test))? {
                            at = Some(k);
                            break;
                        }
                    }
                }
                if at.is_none() {
                    at = (0..n).find(|&k| self.p.cases[(cases + k) as usize].test == NONE);
                }
                let Some(at) = at else { return Ok(Sig::Normal) };
                for k in at..n {
                    let c = self.p.cases[(cases + k) as usize];
                    match self.block(c.body, c.n)? {
                        Sig::Break => return Ok(Sig::Normal),
                        Sig::Normal => {}
                        r => return Ok(r),
                    }
                }
                Ok(Sig::Normal)
            }
            S::Break => Ok(Sig::Break),
            S::Continue => Ok(Sig::Continue),
            S::Return(e) => {
                self.null_from = NullFrom::None;
                let v = if e != NONE { self.ex(e)? } else { Value::Undef };
                self.returned_at = Some(span);
                // A function that answers yes or no is a condition: what it returned is marked as one.
                if T && e != NONE
                    && let Value::Bool(holds) = v
                    && !self.is_join(e)
                {
                    self.mark(self.xspan(e), MarkKind::Test { holds });
                }
                self.ret = v;
                Ok(Sig::Return)
            }
        }
    }

    /// A condition's value, marked held or not; an `&&` or `||` is marked by its operands instead.
    #[inline]
    fn test(&mut self, c: u32) -> R<Value<H::Packet>> {
        let v = self.expr(c)?;
        if T && !self.is_join(c) {
            let holds = self.truthy(&v);
            self.mark(self.xspan(c), MarkKind::Test { holds });
        }
        Ok(v)
    }

    #[inline]
    fn ran(&mut self, e: u32) {
        if T {
            self.mark(self.xspan(e), MarkKind::Ran);
        }
    }

    /// Evaluates `n` nodes from `start` onto the value stack; returns where they start.
    #[inline]
    fn push_args(&mut self, start: u32, n: u32) -> R<usize> {
        let base = self.m.vals.len();
        for a in start..start + n {
            let v = self.ex(a)?;
            self.m.vals.push(v);
        }
        Ok(base)
    }

    /// `expr` of a node that is a literal, a local or a global, where its unit cannot be past the budget: the same
    /// value and the same work, without the call. Anything else, or with the nodes measured, is `expr`'s.
    #[inline(always)]
    fn ex(&mut self, e: u32) -> R<Value<H::Packet>> {
        if !cfg!(feature = "measure-nodes") && self.work + STEP <= self.ceiling {
            match self.p.x[e as usize] {
                X::Num(n) => {
                    self.work += STEP;
                    return Ok(Value::Num(n));
                }
                X::Bool(b) => {
                    self.work += STEP;
                    return Ok(Value::Bool(b));
                }
                X::Str(t) => {
                    self.work += STEP;
                    return Ok(Value::Lit(t));
                }
                X::Local { slot, .. } => {
                    self.work += STEP;
                    return Ok(self.m.vals[self.base + slot as usize].clone());
                }
                X::Global(g) => {
                    self.work += STEP;
                    return Ok(self.g[g as usize].clone());
                }
                _ => {}
            }
        }
        self.expr(e)
    }

    fn expr(&mut self, e: u32) -> R<Value<H::Packet>> {
        #[cfg(feature = "measure-nodes")]
        let _kind = crate::measure::enter(crate::measure::expr(&self.p.x[e as usize]));
        self.count(|r| r.xspan(e))?;
        match self.p.x[e as usize] {
            X::Undef => Ok(Value::Undef),
            X::Memory(MEM_BOT) => {
                self.charge(MEMORY, |r| r.xspan(e))?;
                Ok(Value::Obj(self.mem.root()))
            }
            X::Memory(MEM_WORLD) => {
                self.charge(MEMORY, |r| r.xspan(e))?;
                self.host.read_shared();
                Ok(Value::Obj(self.table.world().root()))
            }
            X::Memory(kind) => {
                self.host.read_shared();
                Ok(Value::Mem { kind, run: 0, id: 0 })
            }
            X::Num(n) => Ok(Value::Num(n)),
            X::Str(s) => Ok(Value::Lit(s)),
            X::Sym(set, id) => Ok(Value::Sym { set, id }),
            X::Bool(b) => Ok(Value::Bool(b)),
            X::Known { v, .. } => Ok(match self.p.x[v as usize] {
                X::Num(n) => Value::Num(n),
                X::Str(s) => Value::Lit(s),
                X::Sym(set, id) => Value::Sym { set, id },
                X::Bool(b) => Value::Bool(b),
                _ => unreachable!("a known fact is a literal"),
            }),
            X::ConstList { start, len, items } => {
                // Each item is a node evaluated, as the lab counts it, up to the one past the longest list.
                let counted = len.min(MAX_LIST as u32 + 1);
                if self.work + counted * STEP <= self.ceiling {
                    self.work += counted * STEP;
                } else {
                    for i in items..items + counted {
                        self.count(|r| r.xspan(i))?;
                    }
                }
                if len as usize > MAX_LIST {
                    return Err(self.too_long(e));
                }
                self.make(ITEM_BYTES as u64 * len as u64, self.xspan(e))?;
                Ok(self.m.heap.pool_list(start, len))
            }
            X::List { start, len } => {
                self.charge(LIST, |r| r.xspan(e))?;
                let base = self.m.vals.len();
                let mut depth = 0;
                for it in start..start + len {
                    if let X::Spread(inner) = self.p.x[it as usize] {
                        let v = self.expr(inner)?;
                        if matches!(&v, Value::Obj(o) if o.is_object()) {
                            let message = "An object is spread into an object: Object.values(o) for its values.";
                            return Err(self.fault(self.xspan(it), message.into()));
                        }
                        if let Value::Obj(o) = &v
                            && !o.is_list()
                        {
                            let n = live(o);
                            if self.m.vals.len() - base + n > MAX_LIST {
                                return Err(self.too_long(e));
                            }
                            self.charge(n as u32 * STEP, |r| r.xspan(it))?;
                            depth = depth.max(self.entries_onto(it, o, Yield::Items)?);
                            continue;
                        }
                        let Some(n) = list_len(&self.m.heap, &v) else {
                            return Err(self.fault(self.xspan(it), "Only a list is spread.".into()));
                        };
                        if self.m.vals.len() - base + n > MAX_LIST {
                            return Err(self.too_long(e));
                        }
                        self.charge(n as u32 * STEP, |r| r.xspan(it))?;
                        depth = depth.max(depth_of(&self.m.heap, &v).saturating_sub(1));
                        let m = &mut *self.m;
                        items_of(self.p, &m.heap, &v).expect("a list").onto(&mut m.vals);
                    } else {
                        let v = self.expr(it)?;
                        if self.m.vals.len() - base + 1 > MAX_LIST {
                            return Err(self.too_long(e));
                        }
                        depth = depth.max(depth_of(&self.m.heap, &v));
                        self.m.vals.push(v);
                    }
                }
                let n = self.m.vals.len() - base;
                self.list_made(e, base, n, depth)
            }
            X::Spread(_) => Err(self.fault(self.xspan(e), "Spread is only in a list.".into())),
            X::Note { log, md, arg, n } => self.note(e, log, md, arg, n),
            X::Hole(x) => {
                let v = self.ex(x)?;
                if matches!(v, Value::Undef | Value::Null | Value::Bool(_) | Value::Num(_) | Value::Tick(..))
                    || matches!(v, Value::Def { .. } | Value::Handle { .. })
                    || str_of(self.p, &self.m.heap, &v).is_some()
                {
                    return Ok(v);
                }
                let m = &mut *self.m;
                let off = m.heap.text.len();
                let shown = show_onto(self.p, &mut m.heap, &mut m.scratch, &*self.host, &v, &mut self.work);
                match shown {
                    Err(Deep::Over) => return Err(self.over(self.xspan(e))),
                    Err(Deep::Deep) => return Err(self.too_deep(self.xspan(e))),
                    Ok(()) => {}
                }
                let units = utf16_len(&self.m.heap.text[off..]);
                self.made_text(self.xspan(e), units)?;
                Ok(self.m.heap.text_from(off))
            }
            X::Tmpl { head, parts, len, .. } => {
                let base = self.m.vals.len();
                // A list shows as it is when its part is evaluated, as JavaScript's template shows it: a later part
                // may change it. Its text, charged as it is written then, waits in a list of its own.
                let mut early: Vec<(u32, String)> = Vec::new();
                for k in parts..parts + len {
                    let v = self.expr(self.p.parts[k as usize].0)?;
                    if list_len(&self.m.heap, &v).is_some() {
                        let mut text = String::new();
                        let shown =
                            show_charged(self.p, &self.m.heap, &*self.host, Some(&mut text), &v, &mut self.work, 0);
                        match shown {
                            Err(Deep::Over) => return Err(self.over(self.xspan(e))),
                            Err(Deep::Deep) => return Err(self.too_deep(self.xspan(e))),
                            Ok(()) => {}
                        }
                        early.push((k - parts, text));
                        self.m.vals.push(Value::Undef);
                    } else {
                        self.m.vals.push(v);
                    }
                }
                // Its own text costs as written, together.
                let own = self.p.str(head).len()
                    + (parts..parts + len).map(|k| self.p.str(self.p.parts[k as usize].1).len()).sum::<usize>();
                if own >= 1 << TEXT_SHIFT {
                    let units = utf16_len(self.p.str(head))
                        + (parts..parts + len)
                            .map(|k| utf16_len(self.p.str(self.p.parts[k as usize].1)))
                            .sum::<usize>();
                    self.charge((units >> TEXT_SHIFT) as u32 * STEP, |r| r.xspan(e))?;
                }
                let m = &mut *self.m;
                let off = m.heap.text.len();
                m.heap.text.push_str(self.p.str(head));
                let mut early = early.into_iter().peekable();
                for k in 0..len {
                    if let Some((_, text)) = early.next_if(|(at, _)| *at == k) {
                        m.heap.text.push_str(&text);
                        m.heap.text.push_str(self.p.str(self.p.parts[(parts + k) as usize].1));
                        continue;
                    }
                    let shown = show_onto(
                        self.p,
                        &mut m.heap,
                        &mut m.scratch,
                        &*self.host,
                        &m.vals[base + k as usize],
                        &mut self.work,
                    );
                    match shown {
                        Err(Deep::Over) => return Err(self.over(self.xspan(e))),
                        Err(Deep::Deep) => return Err(self.too_deep(self.xspan(e))),
                        Ok(()) => {}
                    }
                    m.heap.text.push_str(self.p.str(self.p.parts[(parts + k) as usize].1));
                }
                m.vals.truncate(base);
                let units = utf16_len(&m.heap.text[off..]);
                self.made_text(self.xspan(e), units)?;
                Ok(self.m.heap.text_from(off))
            }
            X::Local { slot, .. } => Ok(self.m.vals[self.base + slot as usize].clone()),
            X::Global(g) => Ok(self.g[g as usize].clone()),
            X::Not(a) => {
                let v = self.expr(a)?;
                Ok(Value::Bool(!self.truthy(&v)))
            }
            X::Neg(a) => {
                let v = self.expr(a)?;
                Ok(Value::Num(-self.num(self.xspan(e), &v)?))
            }
            X::Pos(a) => {
                let v = self.expr(a)?;
                Ok(Value::Num(self.num(self.xspan(e), &v)?))
            }
            X::TypeOf(a) => {
                let v = self.expr(a)?;
                let t = match v {
                    Value::Undef => 0,
                    Value::Bool(_) => 2,
                    Value::Num(_) => 3,
                    Value::Lit(_) | Value::Sym { .. } | Value::Text { .. } | Value::Kept(_) => 4,
                    _ => 1,
                };
                Ok(Value::Lit(self.p.typeofs[t]))
            }
            X::And(l, r) | X::Or(l, r) => {
                let or = matches!(self.p.x[e as usize], X::Or(..));
                let lv = self.test(l)?;
                if self.truthy(&lv) == or {
                    return Ok(lv);
                }
                self.ran(r);
                self.test(r)
            }
            X::Nullish(l, r) => {
                let lv = self.expr(l)?;
                if !matches!(lv, Value::Null | Value::Undef) {
                    return Ok(lv);
                }
                self.ran(r);
                self.expr(r)
            }
            X::Cmp { op, side, l, r } => {
                match side {
                    Side::Left => return self.fact_test(e, op, l, r, false),
                    Side::Right => return self.fact_test(e, op, r, l, true),
                    Side::None => {}
                    Side::Lin => return self.testing(e, |run| run.lin_test(e, op, l, r)),
                }
                let lv = self.ex(l)?;
                let rv = self.ex(r)?;
                self.compared(e, op, &lv, &rv)
            }
            X::Arith { op, l, r } => {
                let lv = self.ex(l)?;
                let rv = self.ex(r)?;
                self.arith(self.xspan(e), op, &lv, &rv)
            }
            X::Cond { c, t, f } => {
                let read = if T { self.m.seen.len() } else { 0 };
                if T {
                    self.m.reading += 1;
                }
                let cv = self.test(c);
                if T {
                    self.m.reading -= 1;
                }
                let holds = self.truthy(&cv?);
                let seen = (read, if T { self.m.seen.len() } else { 0 });
                let branch = if holds { t } else { f };
                self.ran(branch);
                let v = self.expr(branch)?;
                if T && matches!(v, Value::Null) {
                    self.explain(c, holds, seen);
                }
                if T {
                    self.m.seen.truncate(read);
                }
                Ok(v)
            }
            X::Call { f, args, n, .. } => self.call_fn(e, f, args, n),
            X::Cmd { cmd, args, n } => self.command(e, cmd, args, n),
            X::Done { warning: false, msg: NONE } => {
                self.null_from = NullFrom::Done;
                Ok(Value::Null)
            }
            X::Done { warning, msg } => self.done(e, warning, msg),
            // What the tick has taken of its limit, the routes it bought with its work: the runtime's own to answer,
            // the same wherever the script runs.
            X::Bot { name: Name::CpuUsed, .. } => Ok(Value::Num((self.work - self.from) as f64)),
            X::Bot { name: Name::CpuRemaining, args, n, .. } => {
                let base = self.push_args(args, n)?;
                let want = match self.m.vals.get(base) {
                    Some(Value::Num(x)) => *x,
                    _ => f64::NAN,
                };
                self.m.vals.truncate(base);
                let used = self.work - self.from;
                let answer = cpu_remains(self.ceiling - self.from, used, want);
                self.tell_site(self.xspan(e));
                self.host.remaining(want, used, answer);
                Ok(Value::Bool(answer))
            }
            X::Member { .. } if self.p.tick_test(e) => self.testing(e, |run| run.tick_test(e)),
            X::Bot { .. } | X::Member { .. } if self.p.tested(e) => self.testing(e, |run| {
                let (v, a) = run.asked(e)?;
                Ok((v, a.map_or(Tested::No, Tested::Truthy)))
            }),
            X::Bot { name, args, n, has } => {
                let base = self.push_args(args, n)?;
                if has {
                    self.usable(e, base, true)?;
                }
                self.bot_fact(e, name, base, has)
            }
            X::Member { e: on, name, args, n, has, opt } => {
                let ov = self.ex(on)?;
                self.member_seen(e, on, ov, name, args, n, has, opt)
            }
            X::Chain(x) => {
                let base = self.m.vals.len();
                match self.expr(x) {
                    Err(Stop::Short) => {
                        self.m.vals.truncate(base);
                        Ok(Value::Undef)
                    }
                    r => r,
                }
            }
            X::Def { kind, id, .. } => Ok(Value::Def { kind, id }),
            X::DefOf { kind, by_name, e: x } => {
                let key = self.expr(x)?;
                let base = self.m.vals.len();
                self.m.vals.push(key.clone());
                let asked = self.ask(self.xspan(e), base, FACT);
                self.m.vals.truncate(base);
                asked?;
                let m = &mut *self.m;
                let mut cx = Cx::new(&mut m.heap, self.p, self.ceiling - self.work);
                let found = self.host.lookup(&mut cx, kind, by_name, &key);
                let gave = (cx.work, cx.fault.take());
                match found {
                    Ok(d) => {
                        self.answered(self.xspan(e), gave, &d)?;
                        Ok(d)
                    }
                    Err(why) => Err(self.fault_text(self.xspan(e), &why)),
                }
            }
            X::Math { f: f @ (MathFn::Set | MathFn::Map), args, n } => self.new_coll(e, f == MathFn::Map, args, n),
            X::Math {
                f: f @ (MathFn::ObjectKeys | MathFn::ObjectValues | MathFn::ObjectEntries | MathFn::ObjectAssign),
                args,
                n,
            } => self.object_fn(e, f, args, n),
            X::Math { f: MathFn::IsArray, args, .. } => {
                let v = self.expr(args)?;
                Ok(Value::Bool(list_len(&self.m.heap, &v).is_some()))
            }
            X::Math { f: MathFn::List, args, .. } => {
                let v = self.expr(args)?;
                if list_len(&self.m.heap, &v).is_some() {
                    return Ok(v);
                }
                let base = self.m.vals.len();
                self.m.vals.push(v);
                self.list_made(e, base, 1, 0)
            }
            X::Math { f, args, n } => {
                let base = self.m.vals.len();
                for a in args..args + n {
                    let v = self.expr(a)?;
                    let x = self.num(self.xspan(e), &v)?;
                    self.m.vals.push(Value::Num(x));
                }
                let xs = self.m.vals[base..].iter().map(|v| if let Value::Num(x) = v { *x } else { f64::NAN });
                let first =
                    self.m.vals.get(base).map_or(f64::NAN, |v| if let Value::Num(x) = v { *x } else { f64::NAN });
                let r = match f {
                    MathFn::Min => min_max(xs, false),
                    MathFn::Max => min_max(xs, true),
                    MathFn::Abs => first.abs(),
                    MathFn::Floor => first.floor(),
                    MathFn::Ceil => first.ceil(),
                    MathFn::Round => js_round(first),
                    MathFn::Sqrt => first.sqrt(),
                    _ => unreachable!("no number's"),
                };
                self.m.vals.truncate(base);
                Ok(Value::Num(r))
            }
            X::Object { start, len } => self.object_literal(e, start, len),
            X::Field { e: on, key, opt } => {
                let ov = self.ex(on)?;
                if opt && matches!(ov, Value::Undef) {
                    return Err(Stop::Short);
                }
                let o = self.object_of(e, &ov, "field", key)?;
                self.field_get(e, &o, &Value::Lit(key), self.p.str_hash(key), true)
            }
            X::Delete { e: on, key, i } => self.delete(e, on, key, i),
            X::In { key, e: on } => {
                let kv = self.expr(key)?;
                let ov = self.expr(on)?;
                self.field_in(e, kv, &ov).map(Value::Bool)
            }
            X::Index { e: on, i, opt } => {
                let lv = self.ex(on)?;
                if opt && matches!(lv, Value::Undef) {
                    return Err(Stop::Short);
                }
                let iv = self.ex(i)?;
                if let Value::Obj(o) = &lv
                    && o.is_object()
                {
                    let o = o.clone();
                    return self.index_field(i, &o, iv);
                }
                let i = self.num(self.xspan(i), &iv)?;
                let Some(len) = list_len(&self.m.heap, &lv) else {
                    return Err(self.fault(self.xspan(e), "Only a list is indexed.".into()));
                };
                Ok(if i.fract() == 0.0 && i >= 0.0 && i < len as f64 {
                    list_item(self.p, &self.m.heap, &lv, i as usize)
                } else {
                    Value::Undef
                })
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    /// Member `e` of `ov`, its object `on` evaluated: where a test reads a variable's member, what it read.
    #[allow(clippy::too_many_arguments)]
    fn member_seen(
        &mut self,
        e: u32,
        on: u32,
        ov: Value<H::Packet>,
        name: Name,
        args: u32,
        n: u32,
        has: bool,
        opt: bool,
    ) -> R<Value<H::Packet>> {
        let r = self.member(e, ov, name, args, n, has, opt);
        if T && self.m.reading > 0 && matches!(self.p.x[on as usize], X::Local { .. } | X::Global(_)) {
            self.saw(e, &r);
        }
        r
    }

    /// The bot's fact `name`, its arguments on the value stack from `base`: they are taken off it.
    fn bot_fact(&mut self, e: u32, name: Name, base: usize, has: bool) -> R<Value<H::Packet>> {
        let v = self.ask_fact(self.xspan(e), Call::Bot, name, base, has)?;
        self.m.vals.truncate(base);
        // Marked with the run: compared in it, the run depends on the tick (`tick_op`).
        Ok(match v {
            Value::Tick(t, _) if name == Name::Now => Value::Tick(t, self.run),
            v => v,
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn member(
        &mut self,
        e: u32,
        ov: Value<H::Packet>,
        name: Name,
        args: u32,
        n: u32,
        has: bool,
        opt: bool,
    ) -> R<Value<H::Packet>> {
        // A list's length, and an item added or taken, here rather than in `member_of`, whose frame is the size of
        // all it answers.
        let list = list_len(&self.m.heap, &ov);
        if let (Some(len), Name::Length, false) = (list, name, has) {
            return Ok(Value::Num(len as f64));
        }
        if opt && matches!(ov, Value::Undef) {
            return Err(Stop::Short);
        }
        let base = self.push_args(args, n)?;
        if list.is_some() && has && matches!(name, Name::Push | Name::Unshift | Name::Pop | Name::Shift) {
            let r = self.list_change(e, &ov, name, base)?;
            self.m.vals.truncate(base);
            return Ok(r);
        }
        if list.is_some() && has && matches!(name, Name::Splice | Name::Sort | Name::Reverse) {
            let r = self.list_order(e, &ov, name, base)?;
            self.m.vals.truncate(base);
            return Ok(r);
        }
        // What a list, a Set or a Map is given to hold, or sought in a Set or Map, is no argument of the game's.
        let holds = matches!(&ov, Value::Obj(o) if !o.is_list()) || CHANGES.contains(&name);
        if has && !holds {
            self.usable(e, base, false)?;
        }
        self.member_of(e, ov, name, base, has)
    }

    /// `ov.name`, `ov` evaluated and the arguments on the value stack from `base`: they are taken off it.
    fn member_of(&mut self, e: u32, ov: Value<H::Packet>, name: Name, base: usize, has: bool) -> R<Value<H::Packet>> {
        if let Some(len) = list_len(&self.m.heap, &ov) {
            let r = match name {
                Name::Length => Value::Num(len as f64),
                Name::Push | Name::Unshift | Name::Pop | Name::Shift if has => self.list_change(e, &ov, name, base)?,
                Name::Splice | Name::Sort | Name::Reverse if has => self.list_order(e, &ov, name, base)?,
                _ => return self.list_member(e, ov, len, name, base, has),
            };
            self.m.vals.truncate(base);
            return Ok(r);
        }
        let arg0 = if has { self.m.vals.get(base).cloned().unwrap_or(Value::Undef) } else { Value::Undef };
        let r = if let Some(s) = str_of(self.p, &self.m.heap, &ov) {
            let t = if has { str_of(self.p, &self.m.heap, &arg0).unwrap_or("") } else { "" };
            match name {
                Name::Length => {
                    let n = utf16_len(s);
                    self.charge(TEXT_METHOD + (n >> TEXT_SHIFT) as u32 * STEP, |r| r.xspan(e))?;
                    Value::Num(n as f64)
                }
                Name::Includes | Name::IndexOf => {
                    // What it seeks counts twice: a long needle's searcher is readied before it searches.
                    let units =
                        if s.len() + 2 * t.len() < 1 << SEARCH_SHIFT { 0 } else { utf16_len(s) + 2 * utf16_len(t) };
                    self.charge(TEXT_METHOD + (units >> SEARCH_SHIFT) as u32 * STEP, |r| r.xspan(e))?;
                    let s = str_of(self.p, &self.m.heap, &ov).expect("text");
                    let t = if has { str_of(self.p, &self.m.heap, &arg0).unwrap_or("") } else { "" };
                    if name == Name::Includes {
                        Value::Bool(text::find(s, t).is_some())
                    } else {
                        Value::Num(utf16_index_of(s, t))
                    }
                }
                _ => return Err(self.fault(self.xspan(e), format!("A string has no {}.", name.as_str()))),
            }
        } else if let Value::Obj(o) = &ov
            && o.is_object()
        {
            if has {
                let message = format!("An object has no methods: {} is no function.", name.as_str());
                return Err(self.fault(self.xspan(e), message));
            }
            self.named_field(e, o, name)?
        } else if let Value::Obj(o) = &ov {
            self.coll_member(e, o, name, base, has)?
        } else if let Value::Mem { .. } = ov {
            self.memory_member(e, name, base, has)?
        } else if let Value::Req(cell) = &ov {
            self.request_member(e, cell, name, has)?
        } else if let Value::Tick(t, run) = ov {
            self.tick_op(e, t, run, name, &arg0)?
        } else if let Some(k) = self.own_kind(&ov, name, has) {
            self.charge(KIND, |r| r.xspan(e))?;
            k
        } else if let Value::Handle { kind, id, .. } = ov {
            self.ask_fact(self.xspan(e), Call::Member { kind, id }, name, base, has)?
        } else if matches!(ov, Value::Undef) {
            let message = format!("undefined has no {}: test for undefined first.", name.as_str());
            return Err(self.fault(self.xspan(e), message));
        } else if let Value::Def { kind, id } = ov {
            if has {
                return Err(self.fault(self.xspan(e), format!("A def has no {}.", name.as_str())));
            }
            self.ask(self.xspan(e), base, FACT)?;
            let m = &mut *self.m;
            let mut cx = Cx::new(&mut m.heap, self.p, self.ceiling - self.work);
            let v = self.host.def(&mut cx, kind, id, name);
            let gave = (cx.work, cx.fault.take());
            self.answered(self.xspan(e), gave, &v)?;
            v
        } else {
            return Err(self.fault(self.xspan(e), format!("Not something with a {}.", name.as_str())));
        };
        self.m.vals.truncate(base);
        Ok(r)
    }

    /// `ov.kind` of a thing or a def whose kind says what it is (`Host::thing_kind`, sets.rs `def_kind`): the runtime's
    /// own to answer, the same for every one of its kind, read for its node and `KIND`; None for any other.
    #[inline]
    fn own_kind(&self, ov: &Value<H::Packet>, name: Name, has: bool) -> Option<Value<H::Packet>> {
        if name != Name::Kind || has {
            return None;
        }
        let id = match *ov {
            Value::Handle { kind, .. } => self.host.thing_kind(kind),
            Value::Def { kind, .. } => crate::sets::def_kind(kind),
            _ => None,
        }?;
        Some(Value::Sym { set: Set::Kind, id })
    }

    /// `ov.name(…)` of a list `ov`, `len` its items, but for its length and the four that add or take items: the
    /// arguments on the value stack from `base` taken off it.
    fn list_member(
        &mut self,
        e: u32,
        ov: Value<H::Packet>,
        len: usize,
        name: Name,
        base: usize,
        has: bool,
    ) -> R<Value<H::Packet>> {
        let arg0 = if has { self.m.vals.get(base).cloned().unwrap_or(Value::Undef) } else { Value::Undef };
        let r = match name {
            Name::Includes | Name::IndexOf if has => {
                // Each item scanned, and a text sought compared with each.
                let sought = str_of(self.p, &self.m.heap, &arg0).map_or(0, utf16_len) as u64;
                let cost = ((len as u64 * (1 + (sought >> 3))) >> SCAN_SHIFT) * STEP as u64;
                self.charge(cost.min(u32::MAX as u64) as u32, |r| r.xspan(e))?;
                let at = position(self.p, &self.m.heap, &ov, &arg0, name == Name::Includes);
                if name == Name::Includes {
                    Value::Bool(at.is_some())
                } else {
                    Value::Num(at.map_or(-1.0, |i| i as f64))
                }
            }
            Name::At if has => {
                let x = self.num(self.xspan(e), &arg0)?;
                let rel = if x.is_nan() { 0.0 } else { x.trunc() };
                let k = if rel >= 0.0 { rel } else { len as f64 + rel };
                if k >= 0.0 && k < len as f64 { list_item(self.p, &self.m.heap, &ov, k as usize) } else { Value::Undef }
            }
            _ => return Err(self.fault(self.xspan(e), format!("A list has no {}.", name.as_str()))),
        };
        self.m.vals.truncate(base);
        Ok(r)
    }

    /// `o.name(…)` of a Set or a Map `o`, its arguments on the value stack from `base`: `has`, `get` and `delete` find
    /// the key in steps that do not grow with the entries (coll.rs), for `FIND` and the key's text; `add` and `set` add
    /// one for `PUT` and the key's text.
    fn coll_member(
        &mut self,
        e: u32,
        o: &Rc<Obj<H::Packet>>,
        name: Name,
        base: usize,
        has: bool,
    ) -> R<Value<H::Packet>> {
        let Some(map) = o.is_map() else {
            return Err(self.fault(self.xspan(e), format!("A list has no {}.", name.as_str())));
        };
        let arg = |r: &Self, k: usize| if has { r.m.vals.get(base + k).cloned() } else { None }.unwrap_or(Value::Undef);
        let what = match name {
            Name::Size if !has => return Ok(Value::Num(live(o) as f64)),
            Name::Has | Name::Get if has && (map || name == Name::Has) => {
                let key = arg(self, 0);
                let cost = FIND + key_cost(self.p, &self.m.heap, &key);
                self.charge(cost, |r| r.xspan(e))?;
                let heap = &self.m.heap;
                let data = o.data.borrow();
                let Data::Coll(c) = &*data else { unreachable!("a Set or Map") };
                let at = c.find(self.p, heap, &key, coll::hash(self.p, heap, &key));
                return Ok(match name {
                    Name::Has => Value::Bool(at.is_some()),
                    _ => at.map_or(Value::Undef, |i| c.vals[i].clone()),
                });
            }
            Name::Add if has && !map => {
                self.coll_put(e, o, arg(self, 0), Value::Undef)?;
                return Ok(Value::Obj(o.clone()));
            }
            Name::Put if has && map => {
                let (k, v) = (arg(self, 0), arg(self, 1));
                self.coll_put(e, o, k, v)?;
                return Ok(Value::Obj(o.clone()));
            }
            Name::Delete if has => return self.coll_delete(e, o, arg(self, 0)).map(Value::Bool),
            Name::Clear if has => {
                self.coll_clear(e, o)?;
                return Ok(Value::Undef);
            }
            Name::Keys if has && self.m.vals.len() > base => {
                return Err(self.fault(self.xspan(e), "keys takes no arguments.".into()));
            }
            Name::Keys if has => Yield::Keys,
            Name::Values if has => Yield::Values,
            Name::Entries if has => Yield::Pairs,
            _ => {
                let kind = if map { "Map" } else { "Set" };
                return Err(self.fault(self.xspan(e), format!("A {kind} has no {}.", name.as_str())));
            }
        };
        // A list of them: each item copied, as a spread copies it.
        let len = live(o);
        self.charge(len as u32 * STEP, |r| r.xspan(e))?;
        let at = self.m.vals.len();
        let depth = self.entries_onto(e, o, what)?;
        self.list_made(e, at, len, depth)
    }

    /// A Set's or Map's entries, as `what` reads them, pushed onto the value stack: the deepest of them.
    fn entries_onto(&mut self, e: u32, o: &Rc<Obj<H::Packet>>, what: Yield) -> R<u8> {
        let map = o.is_map() == Some(true);
        let mut depth = 0;
        if what == Yield::Pairs || (what == Yield::Items && map) {
            let mut i = 0;
            while let Some(entry) = entry_at(o, i) {
                i += 1;
                let Some((k, v)) = entry else { continue };
                let x = self.pair(e, k, v)?;
                depth = depth.max(depth_of(&self.m.heap, &x));
                self.m.vals.push(x);
            }
            return Ok(depth);
        }
        let m = &mut *self.m;
        let data = o.data.borrow();
        let Data::Coll(c) = &*data else { unreachable!("a Set or Map") };
        let items = if what == Yield::Values && map { &c.vals } else { &c.keys };
        for (x, _) in items.iter().zip(&c.dead).filter(|(_, dead)| !**dead) {
            depth = depth.max(depth_of(&m.heap, x));
            m.vals.push(x.clone());
        }
        Ok(depth)
    }

    /// `[k, v]`, a list made for `PAIR`.
    fn pair(&mut self, e: u32, k: Value<H::Packet>, v: Value<H::Packet>) -> R<Value<H::Packet>> {
        self.charge(PAIR, |r| r.xspan(e))?;
        self.make(2 * ITEM_BYTES as u64, self.xspan(e))?;
        let heap = &mut self.m.heap;
        let depth = depth_of(heap, &k).max(depth_of(heap, &v));
        let off = heap.lists.len();
        heap.lists.push(k);
        heap.lists.push(v);
        Ok(heap.list_from(off, depth + 1))
    }

    /// `for (const x of s)` of a Set or Map `o`: its keys, or a Map's `[key, value]`, in order. Its places are read
    /// again at each step, as JavaScript's iterator reads them: an entry added in the loop is gone through, one deleted
    /// before its turn is not.
    fn for_entries(&mut self, s: u32, slot: u32, of: u32, body: u32, n: u32, o: &Rc<Obj<H::Packet>>) -> R<Sig> {
        let mark = self.m.marks.len();
        if T {
            self.mark(self.xspan(of), MarkKind::Loop { n: 0 });
        }
        let map = o.is_map() == Some(true);
        let (mut i, mut k) = (0, 0);
        while let Some(entry) = entry_at(o, i) {
            i += 1;
            let Some((key, v)) = entry else { continue };
            self.count(|r| r.p.sspan[s as usize])?;
            k += 1;
            if T {
                self.m.marks[mark].kind = MarkKind::Loop { n: k };
            }
            let x = if map { self.pair(of, key, v)? } else { key };
            self.m.vals[self.base + slot as usize] = x;
            match self.block(body, n)? {
                Sig::Break => break,
                Sig::Return => return Ok(Sig::Return),
                _ => {}
            }
        }
        Ok(Sig::Normal)
    }

    /// `new Set(items)` (`map` false) or `new Map(pairs)`, of the `n` arguments from `args`: none or undefined for
    /// none; a list, a Set or a Map. Each entry given costs `ENTRY` and its key's text, a Map's from a list each a
    /// `[key, value]` list.
    fn new_coll(&mut self, e: u32, map: bool, args: u32, n: u32) -> R<Value<H::Packet>> {
        let from = if n == 0 { Value::Undef } else { self.expr(args)? };
        let base = self.m.vals.len();
        let whole = if map {
            "new Map takes a list of [key, value] lists, or a Map."
        } else {
            "new Set takes a list, a Set or a Map."
        };
        let of_map = match &from {
            Value::Obj(o) => o.is_map(),
            _ => None,
        };
        match (&from, of_map) {
            (Value::Undef, _) => {}
            (Value::Obj(o), Some(true)) if map => {
                let m = &mut *self.m;
                let data = o.data.borrow();
                let Data::Coll(c) = &*data else { unreachable!("a Map") };
                for i in (0..c.places()).filter(|&i| !c.dead[i]) {
                    m.vals.push(c.keys[i].clone());
                    m.vals.push(c.vals[i].clone());
                }
            }
            (Value::Obj(o), Some(_)) => {
                let o = o.clone();
                self.entries_onto(e, &o, Yield::Items)?;
            }
            _ => {
                let m = &mut *self.m;
                let Some(items) = items_of(self.p, &m.heap, &from) else {
                    return Err(self.fault(self.xspan(e), whole.into()));
                };
                items.onto(&mut m.vals);
            }
        }
        // A Map's from a list or a Set: each item a [key, value] list.
        if map && of_map != Some(true) && !matches!(from, Value::Undef) {
            let mut items = std::mem::take(&mut self.m.flat);
            items.extend(self.m.vals.drain(base..));
            for x in &items {
                let Some(len) = list_len(&self.m.heap, x) else {
                    items.clear();
                    self.m.flat = items;
                    return Err(self.fault(self.xspan(e), whole.into()));
                };
                let k = if len > 0 { list_item(self.p, &self.m.heap, x, 0) } else { Value::Undef };
                let v = if len > 1 { list_item(self.p, &self.m.heap, x, 1) } else { Value::Undef };
                self.m.vals.push(k);
                self.m.vals.push(v);
            }
            items.clear();
            self.m.flat = items;
        }
        let step = if map { 2 } else { 1 };
        let count = (self.m.vals.len() - base) / step;
        let mut cost = 0u64;
        for x in self.m.vals[base..].iter().step_by(step) {
            cost += (ENTRY + key_cost(self.p, &self.m.heap, x)) as u64;
        }
        self.charge(cost.min(u32::MAX as u64) as u32, |r| r.xspan(e))?;
        let slots = coll::slots_for(count);
        self.make((ITEM_BYTES as usize * step * count + SLOT_BYTES as usize * slots) as u64, self.xspan(e))?;
        let m = &mut *self.m;
        let mut c = CollData::new(map);
        c.table.resize(slots, 0);
        let mut extras = 0;
        for k in (base..m.vals.len()).step_by(step) {
            let key = std::mem::replace(&mut m.vals[k], Value::Undef);
            let v = if map { std::mem::replace(&mut m.vals[k + 1], Value::Undef) } else { Value::Undef };
            let h = coll::hash(self.p, &m.heap, &key);
            match c.find(self.p, &m.heap, &key, h) {
                Some(i) if map => {
                    extras -= extra(self.p, &m.heap, &c.vals[i]) as i64;
                    extras += extra(self.p, &m.heap, &v) as i64;
                    c.vals[i] = v;
                }
                Some(_) => {}
                None => {
                    extras += (extra(self.p, &m.heap, &key) + extra(self.p, &m.heap, &v)) as i64;
                    let _ = c.put(self.p, &m.heap, key, v, h);
                }
            }
        }
        m.vals.truncate(base);
        let bytes = crate::api::OBJ_BYTES as u64 + c.bytes() + extras as u64;
        let o = Obj::new(m.heap.next_serial(), Data::Coll(c), bytes);
        m.heap.born.push(o.clone());
        Ok(Value::Obj(o))
    }

    /// The object a list is, to change: a list of the tick's its home, made for a unit an item.
    #[inline]
    fn obj_of(&mut self, e: u32, v: &Value<H::Packet>) -> R<Rc<Obj<H::Packet>>> {
        match v {
            Value::Obj(o) => Ok(o.clone()),
            _ => self.obj_homed(e, v),
        }
    }

    /// `obj_of` of a list not yet an object.
    fn obj_homed(&mut self, e: u32, v: &Value<H::Packet>) -> R<Rc<Obj<H::Packet>>> {
        match v {
            Value::List(i) => {
                let r = &self.m.heap.recs[*i as usize];
                if let Some(o) = &r.home {
                    return Ok(o.clone());
                }
                let len = r.len;
                self.charge(len * STEP, |r| r.xspan(e))?;
                Ok(home(self.p, &mut self.m.heap, *i))
            }
            _ => unreachable!("a list"),
        }
    }

    /// Before a Set or Map is cleared: one made before the tick changes the bot's state, for `KEPT_CHANGE`, and how
    /// much it takes is put back with the rest of it where the tick is undone.
    ///
    /// One of a store is saved again whole once the tick is over: its first clear in a tick charges it (`RESAVE`, and a
    /// `STEP` an item, `Obj::bytes`' items). A store written by a bot other than its own has that one run next tick.
    fn touch(&mut self, e: u32, o: &Rc<Obj<H::Packet>>) -> R<()> {
        self.change(e, o)?;
        let home = o.home.get();
        if home != NOWHERE && o.saved.get() != self.table.epoch.get() {
            let items = (o.bytes.get() / ITEM_BYTES as u64).min(u32::MAX as u64) as u32;
            self.charge(RESAVE.saturating_add(items.saturating_mul(STEP)), |r| r.xspan(e))?;
            let store = self.table.store(home);
            if store.owner.get() != self.acct.id {
                store.poked.set(true);
            }
            self.keeper().dirty(&store, o);
        }
        Ok(())
    }

    /// Before an object changes, its entries as they were (`unshape`, `pack`), or one at a time (`entry_saved`): one
    /// made before the tick changes the bot's state, for `KEPT_CHANGE`, and how much it takes is put back with the rest
    /// of it where the tick is undone.
    #[inline]
    fn change(&mut self, e: u32, o: &Rc<Obj<H::Packet>>) -> R<()> {
        if !o.fresh.get() {
            self.charge(KEPT_CHANGE, |r| r.xspan(e))?;
            self.changed_obj = true;
            self.wrote = true;
            self.m.undo.push(Undo::Bytes { o: o.clone(), before: o.bytes.get() });
        }
        Ok(())
    }

    /// Entry `key` of Set, Map or object `o` set or `deleted`, as `o` holds the key: in a store, saved once the tick is
    /// over (`SAVE_ENTRY` and the key's text), unless the object is saved whole. A store written by a bot other than
    /// its own has that one run next tick.
    pub(super) fn entry_saved(
        &mut self,
        e: u32,
        o: &Rc<Obj<H::Packet>>,
        key: &Value<H::Packet>,
        deleted: bool,
    ) -> R<()> {
        let home = o.home.get();
        if home == NOWHERE || o.saved.get() == self.table.epoch.get() {
            return Ok(());
        }
        let store = self.table.store(home);
        if store.owner.get() != self.acct.id {
            store.poked.set(true);
        }
        {
            let sv = store.saving.borrow();
            if let Some((last, k, d)) = sv.ops.last()
                && Rc::ptr_eq(last, o)
                && *d == deleted
                && same_key(k, key)
            {
                return Ok(());
            }
        }
        let text = str_of(self.p, &self.m.heap, key).map_or(0, text_cost);
        self.charge(SAVE_ENTRY.saturating_add(text), |r| r.xspan(e))?;
        self.keeper().note_store(&store);
        store.saving.borrow_mut().ops.push((o.clone(), key.clone(), deleted));
        Ok(())
    }

    /// A change `op` of list `o`, `items` its items added, taken off or written: in a store, saved once the tick is
    /// over (`SAVE_ITEM` an item, and `SAVE_LIST` its first in a tick), unless the list is saved whole. A store written by a bot other than its own has
    /// that one run next tick.
    #[inline]
    fn list_saved(&mut self, e: u32, o: &Rc<Obj<H::Packet>>, op: ListOp, items: u32) -> R<()> {
        if o.home.get() == NOWHERE || o.saved.get() == self.table.epoch.get() {
            return Ok(());
        }
        self.list_logged(e, o, op, items)
    }

    /// `list_saved` of a list in a store and not saved whole this tick.
    fn list_logged(&mut self, e: u32, o: &Rc<Obj<H::Packet>>, op: ListOp, items: u32) -> R<()> {
        let home = o.home.get();
        let epoch = self.table.epoch.get();
        let first = if o.logged.get() == epoch { 0 } else { SAVE_LIST };
        self.charge(SAVE_ITEM.saturating_mul(items).saturating_add(first), |r| r.xspan(e))?;
        o.logged.set(epoch);
        let store = self.table.store(home);
        if store.owner.get() != self.acct.id {
            store.poked.set(true);
        }
        self.keeper().note_store(&store);
        store.saving.borrow_mut().lists.push((o.clone(), op));
        Ok(())
    }

    /// What its store's next save writes of `v`, written into an object of the store (`mem::slot_bytes`).
    #[inline]
    fn slot_bytes(&self, v: &Value<H::Packet>) -> u64 {
        slot_bytes(self.p, &self.m.heap, v)
    }

    /// `bytes` written into object `o`, as its store's next save writes them (`slot_bytes`): in a store, a `STEP` per
    /// 2^`SAVE_SHIFT` of them, before the write, whether its record is saved whole this tick or not and whatever wrote
    /// the same place before.
    #[inline]
    fn save_bytes(&mut self, e: u32, o: &Obj<H::Packet>, bytes: u64) -> R<()> {
        if o.home.get() == NOWHERE || bytes >> SAVE_SHIFT == 0 {
            return Ok(());
        }
        let cost = ((bytes >> SAVE_SHIFT) * STEP as u64).min(u32::MAX as u64) as u32;
        self.charge(cost, |r| r.xspan(e))
    }

    /// A change of an object made before the tick, to undo.
    #[inline]
    fn journal(&mut self, o: &Obj<H::Packet>, u: impl FnOnce() -> Undo<H::Packet>) {
        if !o.fresh.get() {
            self.m.undo.push(u());
        }
    }

    /// `v` as object `o` holds it: kept with it where it is kept. In a bot's graph, held by it (`Keep::hold`); in a
    /// store, made a store's: an object without a home moved there with what it reaches, one of another store or
    /// that reaches one copied (`copy_into`), refused where it is what a store cannot hold.
    fn taken(&mut self, e: u32, o: &Obj<H::Packet>, v: Value<H::Packet>) -> R<Value<H::Packet>> {
        let Some(place) = Self::graph_of(o) else { return Ok(v) };
        let span = self.xspan(e);
        let Place::Store(s) = place else {
            if !matches!(v, Value::Obj(_)) && !unhomed(&v, false) {
                return Ok(v);
            }
            let x = if unhomed(&v, false) {
                match homed(self.p, &mut self.m.heap, &mut self.work, &v, false) {
                    Ok(x) => x,
                    Err(Over) => return Err(self.over(span)),
                }
            } else {
                v
            };
            if self.keeper().hold(&x, place).is_err() {
                return Err(self.over(span));
            }
            self.placed = true;
            return Ok(x);
        };
        if let Some(why) = crate::mem::refused(&v) {
            return Err(self.fault(span, why.into()));
        }
        let mut x = if unhomed(&v, true) {
            match homed(self.p, &mut self.m.heap, &mut self.work, &v, true) {
                Ok(x) => x,
                Err(Over) => return Err(self.over(span)),
            }
        } else {
            v
        };
        if let Value::Obj(c) = &x {
            match c.home.get() {
                h if h == s => {}
                NOWHERE => {
                    let fits = match self.keeper().movable(c, s) {
                        Ok(fits) => fits,
                        Err(Halt::Over) => return Err(self.over(span)),
                        Err(Halt::Refused(why)) => return Err(self.fault(span, why.into())),
                    };
                    if !fits {
                        x = self.copy_into(&x, s, span)?;
                    }
                }
                _ => x = self.copy_into(&x, s, span)?,
            }
            if let Value::Obj(c) = &x
                && c.home.get() == NOWHERE
            {
                self.keeper().move_in(&x, s);
            } else {
                let _ = self.keeper().hold(&x, place);
            }
            self.placed = true;
        }
        Ok(x)
    }

    /// A deep copy of `v` for store `s`: the objects it reaches but those of `s` new, holding each other as the
    /// originals do; `COPY_OBJECT` an object and `COPY_ITEM` an item. Moved into it (`movable`, which pays for the move)
    /// once made.
    fn copy_into(&mut self, v: &Value<H::Packet>, s: u32, at: Span) -> R<Value<H::Packet>> {
        let Value::Obj(o) = v else { return Ok(v.clone()) };
        let mut by: HashMap<*const Obj<H::Packet>, Rc<Obj<H::Packet>>> = HashMap::new();
        let mut todo = Vec::new();
        let mut shell =
            |r: &mut Self, o: &Rc<Obj<H::Packet>>, todo: &mut Vec<Rc<Obj<H::Packet>>>| -> R<Value<H::Packet>> {
                if o.home.get() == s {
                    return Ok(Value::Obj(o.clone()));
                }
                if let Some(c) = by.get(&Rc::as_ptr(o)) {
                    return Ok(Value::Obj(c.clone()));
                }
                r.charge(COPY_OBJECT, |_| at)?;
                r.make(o.bytes.get(), at)?;
                let data = match &*o.data.borrow() {
                    Data::List(items) => Data::List(items.clone()),
                    Data::Coll(d) => Data::Coll(d.clone()),
                };
                let c = Obj::new(r.m.heap.next_serial(), data, o.bytes.get());
                r.m.heap.born.push(c.clone());
                by.insert(Rc::as_ptr(o), c.clone());
                todo.push(c.clone());
                Ok(Value::Obj(c))
            };
        let out = shell(self, o, &mut todo)?;
        while let Some(c) = todo.pop() {
            let mut items: Vec<Value<H::Packet>> = Vec::new();
            c.each(|x| items.push(x.clone()));
            let mut copied = Vec::with_capacity(items.len());
            for x in &items {
                self.charge(COPY_ITEM, |_| at)?;
                copied.push(match x {
                    Value::Obj(o) => shell(self, o, &mut todo)?,
                    x => x.clone(),
                });
            }
            let mut it = copied.into_iter();
            let mut data = c.data.borrow_mut();
            match &mut *data {
                Data::List(list) => list.iter_mut().for_each(|x| *x = it.next().expect("an item")),
                Data::Coll(d) => {
                    let map = d.map;
                    for k in 0..d.keys.len() {
                        d.keys[k] = it.next().expect("a key");
                        if map {
                            d.vals[k] = it.next().expect("a value");
                        }
                    }
                }
            }
        }
        let Value::Obj(c) = &out else { unreachable!("an object") };
        match self.keeper().movable(c, s) {
            Ok(true) => Ok(out),
            Ok(false) => unreachable!("a copy reaches no other store"),
            Err(Halt::Over) => Err(self.over(at)),
            Err(Halt::Refused(why)) => Err(self.fault(at, why.into())),
        }
    }

    /// `v` no longer held by object `o`.
    fn dropped(&mut self, o: &Obj<H::Packet>, v: &Value<H::Packet>) {
        if let Some(place) = Self::graph_of(o) {
            self.keeper().let_go(v, place);
        }
    }

    /// Object `o` takes `delta` bytes more, and its graph as much: within its cap, at `e`.
    #[inline]
    fn grew(&mut self, e: u32, o: &Obj<H::Packet>, delta: i64) -> R<()> {
        o.add_bytes(delta);
        let placed = std::mem::take(&mut self.placed);
        let Some(place) = Self::graph_of(o) else { return Ok(()) };
        self.grew_in(e, place, delta, placed)
    }

    /// `grew` of an object a graph keeps, in `place`.
    fn grew_in(&mut self, e: u32, place: Place, delta: i64, placed: bool) -> R<()> {
        match place {
            Place::Bot(a) if a == self.acct.id => {
                let acct = self.acct;
                self.keeper().note_acct(acct);
                acct.kept.set((acct.kept.get() as i64 + delta) as u64);
            }
            Place::Bot(a) => {
                let acct = self.table.acct(a);
                self.keeper().note_acct(&acct);
                acct.kept.set((acct.kept.get() as i64 + delta) as u64);
            }
            Place::Store(s) => {
                let store = self.table.store(s);
                self.keeper().note_store(&store);
                store.kept.set((store.kept.get() as i64 + delta) as u64);
            }
        }
        if delta > 0 || placed { self.within(place, self.xspan(e)) } else { Ok(()) }
    }

    #[inline]
    fn extra(&self, v: &Value<H::Packet>) -> i64 {
        extra(self.p, &self.m.heap, v) as i64
    }

    /// `key` added to Set or Map `o`, with `v` a Map's value: its value set where it is there already. The key's hash
    /// and its entry's place.
    fn coll_put(
        &mut self,
        e: u32,
        o: &Rc<Obj<H::Packet>>,
        key: Value<H::Packet>,
        v: Value<H::Packet>,
    ) -> R<(u64, usize)> {
        let cost = PUT + key_cost(self.p, &self.m.heap, &key);
        self.charge(cost, |r| r.xspan(e))?;
        let h = coll::hash(self.p, &self.m.heap, &key);
        let (found, map, grows, live, places) = {
            let data = o.data.borrow();
            let Data::Coll(c) = &*data else { unreachable!("a Set or Map") };
            (c.find(self.p, &self.m.heap, &key, h), c.map, c.grows(), c.live, c.places())
        };
        if let Some(i) = found {
            if !map {
                return Ok((h, i));
            }
            self.change(e, o)?;
            self.save_bytes(e, o, self.slot_bytes(&key) + self.slot_bytes(&v))?;
            let v = self.taken(e, o, v)?;
            let add = self.extra(&v);
            let stored = o.home.get() != NOWHERE;
            let (before, k) = match &mut *o.data.borrow_mut() {
                Data::Coll(c) => (std::mem::replace(&mut c.vals[i], v), stored.then(|| c.keys[i].clone())),
                Data::List(_) => unreachable!("a Map"),
            };
            let delta = add - self.extra(&before);
            self.dropped(o, &before);
            self.journal(o, || Undo::Val { o: o.clone(), i: i as u32, before });
            if let Some(k) = k {
                self.entry_saved(e, o, &k, false)?;
            }
            return self.grew(e, o, delta).map(|()| (h, i));
        }
        if live >= MAX_LIST {
            let what = if o.is_object() { "An object of more than" } else { "A Set or Map of more than" };
            return Err(self.fault(self.xspan(e), format!("{what} {MAX_LIST} entries.")));
        }
        self.change(e, o)?;
        let frame = coll_frame(o);
        if grows {
            // Its index made again: each place gone through and its key hashed again, and a text key's text.
            let keys: u64 = {
                let data = o.data.borrow();
                let Data::Coll(c) = &*data else { unreachable!("a Set or Map") };
                let heap = &self.m.heap;
                c.keys.iter().map(|k| key_cost(self.p, heap, k) as u64).sum()
            };
            self.charge((REHASH as u64 * places as u64 + keys).min(u32::MAX as u64) as u32, |r| r.xspan(e))?;
            self.snapshot(e, o)?;
            let pack = o.iters.get() == 0;
            if let Data::Coll(c) = &mut *o.data.borrow_mut() {
                c.rebuild(self.p, &self.m.heap, pack);
            }
        }
        self.save_bytes(e, o, self.slot_bytes(&key) + if map { self.slot_bytes(&v) } else { 0 })?;
        let key = self.taken(e, o, key)?;
        let v = if map { self.taken(e, o, v)? } else { v };
        let add = self.extra(&key) + self.extra(&v);
        let put = match &mut *o.data.borrow_mut() {
            Data::Coll(c) => c.put(self.p, &self.m.heap, key, v, h),
            Data::List(_) => unreachable!("a Set or Map"),
        };
        let Err((i, at, was)) = put else { unreachable!("a new key") };
        self.journal(o, || Undo::Unput { o: o.clone(), at: at as u32, was });
        if o.home.get() != NOWHERE {
            let k = match &*o.data.borrow() {
                Data::Coll(c) => c.keys[i].clone(),
                Data::List(_) => unreachable!("a Set or Map"),
            };
            self.entry_saved(e, o, &k, false)?;
        }
        let delta = coll_frame(o) as i64 - frame as i64;
        self.make(delta.max(0) as u64, self.xspan(e))?;
        self.grew(e, o, delta + add).map(|()| (h, i))
    }

    /// `key` deleted from Set or Map `o`: whether it was there.
    fn coll_delete(&mut self, e: u32, o: &Rc<Obj<H::Packet>>, key: Value<H::Packet>) -> R<bool> {
        let cost = FIND + key_cost(self.p, &self.m.heap, &key);
        self.charge(cost, |r| r.xspan(e))?;
        let h = coll::hash(self.p, &self.m.heap, &key);
        let found = match &*o.data.borrow() {
            Data::Coll(c) => c.find(self.p, &self.m.heap, &key, h),
            Data::List(_) => unreachable!("a Set or Map"),
        };
        let Some(i) = found else { return Ok(false) };
        self.change(e, o)?;
        self.save_bytes(e, o, self.slot_bytes(&key))?;
        let (k, v, at) = match &mut *o.data.borrow_mut() {
            Data::Coll(c) => c.delete(i, h),
            Data::List(_) => unreachable!("a Set or Map"),
        };
        let delta = -(self.extra(&k) + self.extra(&v));
        self.dropped(o, &k);
        self.dropped(o, &v);
        let key = (o.home.get() != NOWHERE).then(|| k.clone());
        self.journal(o, || Undo::Undelete { o: o.clone(), i: i as u32, at: at as u32, gone: Box::new((k, v, h)) });
        if let Some(key) = key {
            self.entry_saved(e, o, &key, true)?;
        }
        self.grew(e, o, delta)?;
        self.pack_dead(e, o)?;
        Ok(true)
    }

    /// Set or Map `o`'s deleted places packed away once they come to its entries' number (`CollData::wants_pack`), so
    /// that a walk of it is of its entries: charged a unit a place and each key hashed again, to the change that brings
    /// it there, or, while a for…of goes through it, to that for…of's end.
    #[inline]
    fn pack_dead(&mut self, e: u32, o: &Rc<Obj<H::Packet>>) -> R<()> {
        let wants = o.iters.get() == 0 && matches!(&*o.data.borrow(), Data::Coll(c) if c.wants_pack());
        if wants { self.pack(e, o) } else { Ok(()) }
    }

    #[cold]
    fn pack(&mut self, e: u32, o: &Rc<Obj<H::Packet>>) -> R<()> {
        let cost = {
            let data = o.data.borrow();
            let Data::Coll(c) = &*data else { unreachable!("a Set or Map") };
            let heap = &self.m.heap;
            let keys: u64 = c.keys.iter().map(|k| key_cost(self.p, heap, k) as u64).sum();
            c.places() as u64 * STEP as u64 + keys
        };
        self.charge(cost.min(u32::MAX as u64) as u32, |r| r.xspan(e))?;
        self.change(e, o)?;
        let frame = coll_frame(o);
        self.snapshot(e, o)?;
        if let Data::Coll(c) = &mut *o.data.borrow_mut() {
            c.rebuild(self.p, &self.m.heap, true);
        }
        self.grew(e, o, coll_frame(o) as i64 - frame as i64)
    }

    /// Set or Map `o` copied whole to the journal, made before the tick, before its index is made again: a unit a
    /// place copied (its key, a Map's value, its two slots or more).
    #[inline]
    fn snapshot(&mut self, e: u32, o: &Rc<Obj<H::Packet>>) -> R<()> {
        if o.fresh.get() { Ok(()) } else { self.snapshot_kept(e, o) }
    }

    #[cold]
    fn snapshot_kept(&mut self, e: u32, o: &Rc<Obj<H::Packet>>) -> R<()> {
        let places = match &*o.data.borrow() {
            Data::Coll(c) => c.places(),
            Data::List(_) => unreachable!("a Set or Map"),
        };
        self.charge((places.min(u32::MAX as usize) as u32).saturating_mul(STEP), |r| r.xspan(e))?;
        let whole = match &*o.data.borrow() {
            Data::Coll(c) => Box::new(c.clone()),
            Data::List(_) => unreachable!("a Set or Map"),
        };
        self.m.undo.push(Undo::Whole { o: o.clone(), data: whole });
        Ok(())
    }

    /// Set or Map `o` emptied, for a unit an entry. While a for…of goes through it its entries keep their places,
    /// deleted, so that one goes on to those added after.
    fn coll_clear(&mut self, e: u32, o: &Rc<Obj<H::Packet>>) -> R<()> {
        let places = match &*o.data.borrow() {
            Data::Coll(c) => c.places(),
            Data::List(_) => unreachable!("a Set or Map"),
        };
        self.charge(STEP.saturating_mul(1 + places as u32), |r| r.xspan(e))?;
        self.touch(e, o)?;
        let frame = coll_frame(o);
        let gone = {
            let mut data = o.data.borrow_mut();
            let Data::Coll(c) = &mut *data else { unreachable!("a Set or Map") };
            if o.iters.get() == 0 {
                std::mem::replace(c, CollData::new(c.map))
            } else {
                // Its places kept, emptied, while a for…of goes through it; what it held copied out to drop and to
                // journal, as the clear's unit a place charges.
                let was = c.clone();
                c.keys.iter_mut().for_each(|k| *k = Value::Undef);
                c.vals.iter_mut().for_each(|v| *v = Value::Undef);
                c.dead.iter_mut().for_each(|d| *d = true);
                c.table.iter_mut().for_each(|s| *s = 0);
                c.live = 0;
                c.tombs = 0;
                was
            }
        };
        let mut delta = coll_frame(o) as i64 - frame as i64;
        for x in gone.keys.iter().chain(&gone.vals) {
            delta -= self.extra(x);
            self.dropped(o, x);
        }
        self.journal(o, || Undo::Whole { o: o.clone(), data: Box::new(gone) });
        self.grew(e, o, delta)?;
        self.pack_dead(e, o)
    }

    /// `push`, `unshift`, `pop` or `shift` of list `ov`, the items given on the value stack from `base`.
    fn list_change(&mut self, e: u32, ov: &Value<H::Packet>, name: Name, base: usize) -> R<Value<H::Packet>> {
        let o = self.obj_of(e, ov)?;
        let len = list_len(&self.m.heap, ov).expect("a list");
        if matches!(name, Name::Pop | Name::Shift) {
            if len == 0 {
                return Ok(Value::Undef);
            }
            self.change(e, &o)?;
            self.list_saved(e, &o, if name == Name::Pop { ListOp::Pop } else { ListOp::Shift }, 1)?;
            let v = match &mut *o.data.borrow_mut() {
                Data::List(items) if name == Name::Pop => items.pop_back(),
                Data::List(items) => items.pop_front(),
                Data::Coll(_) => unreachable!("a list"),
            }
            .expect("an item");
            let delta = -(ITEM_BYTES as i64 + self.extra(&v));
            if Self::graph_of(&o).is_some() {
                self.dropped(&o, &v);
            }
            self.journal(&o, || match name {
                Name::Pop => Undo::PushBack { o: o.clone(), v: v.clone() },
                _ => Undo::PushFront { o: o.clone(), v: v.clone() },
            });
            self.grew(e, &o, delta)?;
            return Ok(v);
        }
        let n = self.m.vals.len() - base;
        if len + n > MAX_LIST {
            return Err(self.too_long(e));
        }
        self.charge(n as u32 * STEP, |r| r.xspan(e))?;
        self.make(ITEM_BYTES as u64 * n as u64, self.xspan(e))?;
        self.change(e, &o)?;
        if o.home.get() != NOWHERE {
            let bytes = self.m.vals[base..].iter().map(|v| slot_bytes(self.p, &self.m.heap, v)).sum();
            self.save_bytes(e, &o, bytes)?;
        }
        let op = if name == Name::Push { ListOp::Push(n as u32) } else { ListOp::Unshift(n as u32) };
        self.list_saved(e, &o, op, n as u32)?;
        if name == Name::Push {
            self.journal(&o, || Undo::Truncate { o: o.clone(), len: len as u32 });
        }
        let mut delta = 0;
        let kept = Self::graph_of(&o).is_some();
        for k in 0..n {
            let at = if name == Name::Push { base + k } else { base + n - 1 - k };
            let v = std::mem::replace(&mut self.m.vals[at], Value::Undef);
            let v = match self.list_item_in(e, &o, v, kept) {
                Ok(v) => v,
                Err(stop) => {
                    // The items put at its start so far, taken off again where the tick is undone.
                    if name == Name::Unshift && k > 0 {
                        self.journal(&o, || Undo::DropFront { o: o.clone(), n: k as u32 });
                    }
                    return Err(stop);
                }
            };
            delta += ITEM_BYTES as i64 + self.extra(&v);
            match &mut *o.data.borrow_mut() {
                Data::List(items) if name == Name::Push => items.push_back(v),
                Data::List(items) => items.push_front(v),
                Data::Coll(_) => unreachable!("a list"),
            }
        }
        if name == Name::Unshift {
            self.journal(&o, || Undo::DropFront { o: o.clone(), n: n as u32 });
        }
        self.grew(e, &o, delta)?;
        Ok(Value::Num((len + n) as f64))
    }

    /// `splice`, `sort` or `reverse` of list `ov`, its arguments on the value stack from `base`. Each is charged its
    /// work in full before it starts (`list_reorder`), and a list in a store is saved again whole (`touch`).
    fn list_order(&mut self, e: u32, ov: &Value<H::Packet>, name: Name, base: usize) -> R<Value<H::Packet>> {
        let len = list_len(&self.m.heap, ov).expect("a list");
        let args = self.m.vals.len() - base;
        match name {
            Name::Reverse if args > 0 => Err(self.fault(self.xspan(e), "reverse takes no arguments.".into())),
            Name::Reverse => {
                let o = self.obj_of(e, ov)?;
                self.charge((len as u32).saturating_mul(REVERSE_ITEM), |r| r.xspan(e))?;
                if len > 1 {
                    self.list_reorder(e, &o)?;
                    self.journal(&o, || Undo::Reverse { o: o.clone() });
                    if let Data::List(items) = &mut *o.data.borrow_mut() {
                        items.make_contiguous().reverse();
                    }
                }
                Ok(Value::Obj(o))
            }
            Name::Sort => self.list_sort(e, ov, len, base),
            _ => self.list_splice(e, ov, len, base),
        }
    }

    /// Before list `o`'s items are reordered or taken out in the middle: a change (`change`), and one of a store saved
    /// again whole (`touch`), which no `ListOp` says.
    fn list_reorder(&mut self, e: u32, o: &Rc<Obj<H::Packet>>) -> R<()> {
        if o.home.get() == NOWHERE { self.change(e, o) } else { self.touch(e, o) }
    }

    /// List `o`'s items from `at` on, to undo a change of them.
    fn tail_of(o: &Obj<H::Packet>, at: usize) -> Box<[Value<H::Packet>]> {
        match &*o.data.borrow() {
            Data::List(items) => items.range(at..).cloned().collect(),
            Data::Coll(_) => unreachable!("a list"),
        }
    }

    /// `sort()`, texts in order of their UTF-16 code units as JavaScript's sort orders them, or `sort((a, b) => a - b)`
    /// and `sort((a, b) => b - a)`, numbers from the least or the most (the compiler's `sort_order`, its order the
    /// argument's text); undefined items last, as JavaScript puts them. A stable merge sort, whose comparisons are
    /// fewer than `n` times `⌈log2 n⌉`: it is charged `STEP` an item and that many `SORT_ITEM`s, and each text its
    /// `text_cost` once a pass, before it starts, for a comparison costs no more than the shorter text's and each
    /// pass gives each item out once.
    fn list_sort(&mut self, e: u32, ov: &Value<H::Packet>, len: usize, base: usize) -> R<Value<H::Packet>> {
        let order = match self.m.vals.len() - base {
            0 => None,
            _ => match str_of(self.p, &self.m.heap, &self.m.vals[base]) {
                Some("a - b") => Some(false),
                Some("b - a") => Some(true),
                _ => unreachable!("sort's order, as the compiler writes it"),
            },
        };
        let o = self.obj_of(e, ov)?;
        self.charge((len as u32).saturating_mul(STEP), |r| r.xspan(e))?;
        let mut texts: u64 = 0;
        {
            let data = o.data.borrow();
            let Data::List(items) = &*data else { unreachable!("a list") };
            for v in items {
                match (order, v) {
                    (_, Value::Undef) => {}
                    (None, v) if let Some(s) = str_of(self.p, &self.m.heap, v) => texts += text_cost(s) as u64,
                    (Some(_), Value::Num(x)) if !x.is_nan() => {}
                    (Some(_), _) => {
                        drop(data);
                        return Err(self.fault(self.xspan(e), "sort((a, b) => a - b) orders numbers, not NaN.".into()));
                    }
                    (None, _) => {
                        drop(data);
                        return Err(self.fault(
                            self.xspan(e),
                            "sort() orders texts: sort((a, b) => a - b) orders numbers.".into(),
                        ));
                    }
                }
            }
        }
        let passes = if len < 2 { 0 } else { (usize::BITS - (len - 1).leading_zeros()) as u64 };
        let cost = passes * (len as u64 * SORT_ITEM as u64 + texts);
        self.charge(cost.min(u32::MAX as u64) as u32, |r| r.xspan(e))?;
        if len < 2 {
            return Ok(Value::Obj(o));
        }
        self.list_reorder(e, &o)?;
        self.journal(&o, || Undo::Tail { o: o.clone(), at: 0, tail: Self::tail_of(&o, 0) });
        let mut data = o.data.borrow_mut();
        let Data::List(items) = &mut *data else { unreachable!("a list") };
        let all: Vec<Value<H::Packet>> = items.drain(..).collect();
        let (p, heap) = (self.p, &self.m.heap);
        let mut at: Vec<u32> = (0..len as u32).filter(|&i| !matches!(all[i as usize], Value::Undef)).collect();
        let undefs = len - at.len();
        match order {
            None => {
                let texts: Vec<&str> = all.iter().map(|v| str_of(p, heap, v).unwrap_or("")).collect();
                merge_sort(&mut at, |a, b| utf16_cmp(texts[a as usize], texts[b as usize]).is_lt());
            }
            Some(down) => {
                let nums: Vec<f64> = all.iter().map(|v| if let Value::Num(x) = v { *x } else { 0.0 }).collect();
                if down {
                    merge_sort(&mut at, |a, b| nums[a as usize] > nums[b as usize]);
                } else {
                    merge_sort(&mut at, |a, b| nums[a as usize] < nums[b as usize]);
                }
            }
        }
        let mut all: Vec<Option<Value<H::Packet>>> = all.into_iter().map(Some).collect();
        items.extend(at.iter().map(|&i| all[i as usize].take().expect("an item")));
        items.extend(std::iter::repeat_n(Value::Undef, undefs));
        drop(data);
        Ok(Value::Obj(o))
    }

    /// `splice(start, deleteCount, ...items)` as JavaScript's: `start` from the end where negative, `deleteCount` the
    /// rest where it is not given, both cut to the list. The items from `start` on are moved: `STEP` each, and each item
    /// given, before it starts. The items taken out, a new list.
    fn list_splice(&mut self, e: u32, ov: &Value<H::Packet>, len: usize, base: usize) -> R<Value<H::Packet>> {
        let span = self.xspan(e);
        let given = self.m.vals.len() - base;
        let whole = |x: f64| if x.is_nan() { 0.0 } else { x.trunc() };
        let s = whole(self.num(span, &self.m.vals[base].clone())?);
        let start = if s < 0.0 { (len as f64 + s).max(0.0) } else { s.min(len as f64) } as usize;
        let gone = if given < 2 {
            len - start
        } else {
            whole(self.num(span, &self.m.vals[base + 1].clone())?).clamp(0.0, (len - start) as f64) as usize
        };
        let added = given.saturating_sub(2);
        if len - gone + added > MAX_LIST {
            return Err(self.too_long(e));
        }
        let o = self.obj_of(e, ov)?;
        // The list it returns is made as a list's brackets make one.
        self.charge(LIST.saturating_add(((len - start + added) as u32).saturating_mul(STEP)), |r| r.xspan(e))?;
        self.make(ITEM_BYTES as u64 * added as u64, span)?;
        let out = self.m.vals.len();
        if gone == 0 && added == 0 {
            return self.list_made(e, out, 0, 0);
        }
        self.list_reorder(e, &o)?;
        if o.home.get() != NOWHERE {
            let added = &self.m.vals[base + 2..base + 2 + added];
            let bytes = added.iter().map(|v| slot_bytes(self.p, &self.m.heap, v)).sum();
            self.save_bytes(e, &o, bytes)?;
        }
        let kept = Self::graph_of(&o).is_some();
        let mut delta = 0;
        for k in base + 2..base + 2 + added {
            let v = std::mem::replace(&mut self.m.vals[k], Value::Undef);
            let v = self.list_item_in(e, &o, v, kept)?;
            delta += ITEM_BYTES as i64 + self.extra(&v);
            self.m.vals[k] = v;
        }
        let tail: Vec<Value<H::Packet>> = match &mut *o.data.borrow_mut() {
            Data::List(items) => items.drain(start..).collect(),
            Data::Coll(_) => unreachable!("a list"),
        };
        self.journal(&o, || Undo::Tail { o: o.clone(), at: start as u32, tail: tail.clone().into_boxed_slice() });
        let mut depth = 0;
        for v in &tail[..gone] {
            delta -= ITEM_BYTES as i64 + self.extra(v);
            self.dropped(&o, v);
            depth = depth.max(depth_of(&self.m.heap, v));
        }
        let mut tail = tail.into_iter();
        self.m.vals.extend(tail.by_ref().take(gone));
        if let Data::List(items) = &mut *o.data.borrow_mut() {
            items
                .extend(self.m.vals[base + 2..base + 2 + added].iter_mut().map(|v| std::mem::replace(v, Value::Undef)));
            items.extend(tail);
        }
        self.grew(e, &o, delta)?;
        self.list_made(e, out, gone, depth)
    }

    /// `a.length = v` of list `ov`: cut to `v` items, or made that long with undefined, as JavaScript's.
    pub(super) fn set_length(&mut self, e: u32, ov: &Value<H::Packet>, v: &Value<H::Packet>) -> R<()> {
        let span = self.xspan(e);
        let n = self.num(span, v)?;
        if !(n.fract() == 0.0 && n >= 0.0) {
            return Err(self.fault(span, "A list's length is a whole number from 0.".into()));
        }
        if n > MAX_LIST as f64 {
            return Err(self.too_long(e));
        }
        let (n, len) = (n as usize, list_len(&self.m.heap, ov).expect("a list"));
        if n == len {
            return Ok(());
        }
        let o = self.obj_of(e, ov)?;
        if n < len {
            self.charge(((len - n) as u32).saturating_mul(STEP), |r| r.xspan(e))?;
            self.list_reorder(e, &o)?;
            self.journal(&o, || Undo::Tail { o: o.clone(), at: n as u32, tail: Self::tail_of(&o, n) });
            let cut: Vec<Value<H::Packet>> = match &mut *o.data.borrow_mut() {
                Data::List(items) => items.drain(n..).collect(),
                Data::Coll(_) => unreachable!("a list"),
            };
            let mut delta = 0;
            for v in &cut {
                delta -= ITEM_BYTES as i64 + self.extra(v);
                self.dropped(&o, v);
            }
            return self.grew(e, &o, delta);
        }
        let k = n - len;
        self.charge((k as u32).saturating_mul(STEP), |r| r.xspan(e))?;
        self.make(ITEM_BYTES as u64 * k as u64, span)?;
        self.change(e, &o)?;
        self.save_bytes(e, &o, k as u64 * self.slot_bytes(&Value::Undef))?;
        self.list_saved(e, &o, ListOp::Push(k as u32), 1)?;
        self.journal(&o, || Undo::Truncate { o: o.clone(), len: len as u32 });
        if let Data::List(items) = &mut *o.data.borrow_mut() {
            items.resize(n, Value::Undef);
        }
        self.grew(e, &o, ITEM_BYTES as i64 * k as i64)
    }

    /// `v`, an item given to `push` or `unshift` of list `o`, as `o` holds it.
    #[inline]
    fn list_item_in(&mut self, e: u32, o: &Rc<Obj<H::Packet>>, v: Value<H::Packet>, kept: bool) -> R<Value<H::Packet>> {
        if matches!(v, Value::Text { .. }) {
            self.charge(TEXT_ITEM, |r| r.xspan(e))?;
        }
        if kept { self.taken(e, o, v) } else { Ok(v) }
    }

    /// `on[i] = v`, of the statement at `at`: past the list's end, the items between undefined.
    fn set_item(&mut self, e: u32, on: &Value<H::Packet>, iv: &Value<H::Packet>, v: Value<H::Packet>) -> R<()> {
        let Some(len) = list_len(&self.m.heap, on) else {
            return Err(self.fault(self.xspan(e), "Only a list is indexed.".into()));
        };
        let i = self.num(self.xspan(e), iv)?;
        if !(i.fract() == 0.0 && i >= 0.0) {
            return Err(self.fault(self.xspan(e), "A list's index is a whole number from 0.".into()));
        }
        if i >= MAX_LIST as f64 {
            return Err(self.too_long(e));
        }
        let i = i as usize;
        let o = self.obj_of(e, on)?;
        if i < len {
            self.change(e, &o)?;
            self.save_bytes(e, &o, self.slot_bytes(&v))?;
            self.list_saved(e, &o, ListOp::Set(i as u32), 1)?;
            let v = self.taken(e, &o, v)?;
            let add = self.extra(&v);
            let before = match &mut *o.data.borrow_mut() {
                Data::List(items) => std::mem::replace(&mut items[i], v),
                Data::Coll(_) => unreachable!("a list"),
            };
            let delta = add - self.extra(&before);
            self.dropped(&o, &before);
            self.journal(&o, || Undo::Item { o: o.clone(), i: i as u32, before });
            return self.grew(e, &o, delta);
        }
        let n = i + 1 - len;
        self.charge(n as u32 * STEP, |r| r.xspan(e))?;
        self.make(ITEM_BYTES as u64 * n as u64, self.xspan(e))?;
        self.change(e, &o)?;
        self.save_bytes(e, &o, (n as u64 - 1) * self.slot_bytes(&Value::Undef) + self.slot_bytes(&v))?;
        // The items between are written as undefined, paid for above.
        self.list_saved(e, &o, ListOp::Push(n as u32), 1)?;
        self.journal(&o, || Undo::Truncate { o: o.clone(), len: len as u32 });
        let v = self.taken(e, &o, v)?;
        let delta = ITEM_BYTES as i64 * n as i64 + self.extra(&v);
        if let Data::List(items) = &mut *o.data.borrow_mut() {
            items.resize(i, Value::Undef);
            items.push_back(v);
        }
        self.grew(e, &o, delta)
    }

    /// A Tick's method, `t.name(arg)`: compared with another Tick, or moved by a whole number of ticks.
    fn tick_op(&mut self, e: u32, t: f64, run: u32, name: Name, arg: &Value<H::Packet>) -> R<Value<H::Packet>> {
        if matches!((name, arg), (Name::IsAfter | Name::IsBefore | Name::Is, Value::Tick(_, u)) if run == self.run || *u == self.run)
        {
            self.tell_site(self.xspan(e));
            self.host.ticks_compared();
        }
        match (name, arg) {
            (Name::IsAfter, Value::Tick(u, _)) => Ok(Value::Bool(t > *u)),
            (Name::IsBefore, Value::Tick(u, _)) => Ok(Value::Bool(t < *u)),
            (Name::Is, Value::Tick(u, _)) => Ok(Value::Bool(t == *u)),
            (Name::IsAfter | Name::IsBefore | Name::Is, _) => {
                Err(self.fault(self.xspan(e), format!("{} takes a Tick.", name.as_str())))
            }
            (Name::After | Name::Before, Value::Num(n)) if *n >= 0.0 && n.fract() == 0.0 => {
                Ok(Value::Tick(if name == Name::After { t + n } else { t - n }, run))
            }
            (Name::After | Name::Before, _) => {
                Err(self.fault(self.xspan(e), format!("{} takes a whole number of ticks, 0 or more.", name.as_str())))
            }
            _ => Err(self.fault(self.xspan(e), format!("A Tick has no {}.", name.as_str()))),
        }
    }

    /// `lv op rv`, as node `e` compares them.
    fn compared(&mut self, e: u32, op: CompareOp, lv: &Value<H::Packet>, rv: &Value<H::Packet>) -> R<Value<H::Packet>> {
        if let (Value::Num(a), Value::Num(b)) = (lv, rv) {
            return Ok(Value::Bool(op.test(*a, *b)));
        }
        if matches!((lv, rv), (Value::Tick(..), Value::Tick(..))) && matches!(op, CompareOp::Eq | CompareOp::Ne) {
            return Err(self.fault(self.xspan(e), "Compare two Ticks with a.is(b).".into()));
        }
        // `==` and `===` are one operator here: the one pair they part on is refused.
        if matches!((lv, rv), (Value::Null, Value::Undef) | (Value::Undef, Value::Null))
            && matches!(op, CompareOp::Eq | CompareOp::Ne)
        {
            return Err(self.fault(self.xspan(e), "An action is never undefined: test it with ??.".into()));
        }
        match op {
            CompareOp::Eq => Ok(Value::Bool(self.same_charged(lv, rv, self.xspan(e))?)),
            CompareOp::Ne => Ok(Value::Bool(!self.same_charged(lv, rv, self.xspan(e))?)),
            _ => self.compare(self.xspan(e), op, lv, rv).map(Value::Bool),
        }
    }

    /// A test of facts (`Host::testing`): `run` evaluates it, each fact's arguments left on the value stack, and says
    /// the test it was; the host is told what it came to (`Host::tested`), or that it stopped. Node `e`'s, for `TEST`.
    fn testing(&mut self, e: u32, run: impl FnOnce(&mut Self) -> R<(Value<H::Packet>, Tested)>) -> R<Value<H::Packet>> {
        self.charge(TEST, |r| r.xspan(e))?;
        let base = self.m.vals.len();
        self.tell_site(self.xspan(e));
        let m = &mut *self.m;
        self.host.testing(&mut Cx::new(&mut m.heap, self.p, self.ceiling - self.work));
        let r = run(self);
        let m = &mut *self.m;
        // A test the CPU ran out in has its work past the ceiling.
        let mut cx = Cx::new(&mut m.heap, self.p, self.ceiling.saturating_sub(self.work));
        let vals = &m.vals;
        let operand =
            |d: &Asked| Operand { on: d.on, name: d.name, args: d.has.then(|| &vals[d.base..d.end]), lin: d.lin };
        let (test, holds) = match &r {
            Ok((v, t)) => {
                let test = match t {
                    Tested::Truthy(a) => Some(Test::Truthy(operand(a))),
                    Tested::Compare(Part::Fact(a), op, Part::Fact(b)) => {
                        Some(Test::Compare(operand(a), *op, Other::Fact(operand(b))))
                    }
                    Tested::Compare(Part::Fact(a), op, Part::Num(k)) => {
                        Some(Test::Compare(operand(a), *op, Other::Num(*k)))
                    }
                    Tested::Compare(Part::Num(k), op, Part::Fact(b)) => {
                        Some(Test::Compare(operand(b), op.flip(), Other::Num(*k)))
                    }
                    _ => None,
                };
                (test, truthy(self.p, v))
            }
            Err(_) => (None, false),
        };
        self.host.tested(&mut cx, test.as_ref(), holds);
        m.vals.truncate(base);
        r.map(|(v, _)| v)
    }

    /// `t.name(u)`, a Tick's method of one argument, `t` and `u` evaluated: as `member` does, `u` checked for use first.
    fn tick_member(&mut self, e: u32, t: Value<H::Packet>, name: Name, u: Value<H::Packet>) -> R<Value<H::Packet>> {
        let base = self.m.vals.len();
        self.m.vals.push(u);
        self.usable(e, base, false)?;
        self.member_of(e, t, name, base, true)
    }

    /// `t.isAfter(u)`, `t.isBefore(u)` or `t.is(u)` as a test of facts (`Program::ticked`): each side a fact's Tick as
    /// asked, alone or moved, or a variable's.
    fn tick_test(&mut self, e: u32) -> R<(Value<H::Packet>, Tested)> {
        let X::Member { e: on, name, args, .. } = self.p.x[e as usize] else { unreachable!("a Tick's method") };
        let (lv, lp) = self.lin_side(on)?;
        let (rv, rp) = self.lin_side(args)?;
        let v = self.tick_member(e, lv, name, rv)?;
        let op = match name {
            Name::IsAfter => CompareOp::Gt,
            Name::IsBefore => CompareOp::Lt,
            _ => CompareOp::Eq,
        };
        Ok((v, Tested::Compare(lp, op, rp)))
    }

    /// `l op r`, a test of facts (`Side::Lin`): each side a fact as asked, alone or with one operation with a number,
    /// or a number.
    fn lin_test(&mut self, e: u32, op: CompareOp, l: u32, r: u32) -> R<(Value<H::Packet>, Tested)> {
        let (lv, lp) = self.lin_side(l)?;
        let (rv, rp) = self.lin_side(r)?;
        let v = self.compared(e, op, &lv, &rv)?;
        Ok((v, Tested::Compare(lp, op, rp)))
    }

    /// A side of a test of facts: its value, and what the host is told of it.
    fn lin_side(&mut self, s: u32) -> R<(Value<H::Packet>, Part)> {
        let fact = |run: &Self, x: u32| matches!(run.p.x[x as usize], X::Bot { .. } | X::Member { .. });
        // A fact's Tick moved: `bot.movedAt.after(5)`.
        if let X::Member { e: on, name: name @ (Name::After | Name::Before), args, .. } = self.p.x[s as usize]
            && fact(self, on)
        {
            self.count(|run| run.xspan(s))?;
            self.count(|run| run.xspan(on))?;
            let (fv, asked) = self.asked(on)?;
            let kv = self.expr(args)?;
            let v = self.tick_member(s, fv.clone(), name, kv.clone())?;
            let part = match (asked, &fv, &kv) {
                (Some(mut a), Value::Tick(..), Value::Num(k)) => {
                    let op = if name == Name::After { ArithOp::Add } else { ArithOp::Sub };
                    a.lin = Some(Lin { op, k: *k, fact_first: true });
                    Part::Fact(a)
                }
                _ => Part::No,
            };
            return Ok((v, part));
        }
        let moved = matches!(self.p.x[s as usize], X::Member { name: Name::After | Name::Before, .. });
        if moved || !fact(self, s) && !matches!(self.p.x[s as usize], X::Arith { .. }) {
            let v = self.expr(s)?;
            let part = if let Value::Num(k) | Value::Tick(k, _) = v { Part::Num(k) } else { Part::No };
            return Ok((v, part));
        }
        self.count(|run| run.xspan(s))?;
        let X::Arith { op, l, r } = self.p.x[s as usize] else {
            let (v, a) = self.asked(s)?;
            let part = match a {
                Some(a) if matches!(v, Value::Num(_) | Value::Tick(..)) => Part::Fact(a),
                _ => Part::No,
            };
            return Ok((v, part));
        };
        let fact_first = fact(self, l);
        let (fv, asked, kv) = if fact_first {
            self.count(|run| run.xspan(l))?;
            let (fv, a) = self.asked(l)?;
            (fv, a, self.expr(r)?)
        } else {
            let kv = self.expr(l)?;
            self.count(|run| run.xspan(r))?;
            let (fv, a) = self.asked(r)?;
            (fv, a, kv)
        };
        let v = if fact_first {
            self.arith(self.xspan(s), op, &fv, &kv)?
        } else {
            self.arith(self.xspan(s), op, &kv, &fv)?
        };
        let part = match (asked, &fv, &kv) {
            (Some(mut a), Value::Num(_), Value::Num(k)) => {
                a.lin = Some(Lin { op, k: *k, fact_first });
                Part::Fact(a)
            }
            _ => Part::No,
        };
        Ok((v, part))
    }

    /// A fact as asked (`Lower::askable`) evaluated as `expr` does once it has counted the node, its arguments left
    /// on the value stack: its value, and what it asked; None for a fact of no handle.
    fn asked(&mut self, f: u32) -> R<(Value<H::Packet>, Option<Asked>)> {
        match self.p.x[f as usize] {
            X::Bot { name, args, n, has } => {
                let base = self.push_args(args, n)?;
                if has {
                    self.usable(f, base, true)?;
                }
                let v = self.ask_fact(self.xspan(f), Call::Bot, name, base, has)?;
                let end = self.m.vals.len();
                Ok((v, Some(Asked { on: None, name, base, end, has, lin: None })))
            }
            X::Member { e: on, name, args, n, has, .. } => {
                let ov = self.expr(on)?;
                let base = self.push_args(args, n)?;
                if has {
                    self.usable(f, base, false)?;
                }
                let Value::Handle { kind, id, .. } = ov else {
                    return Ok((self.member_of(f, ov, name, base, has)?, None));
                };
                if self.own_kind(&ov, name, has).is_some() {
                    return Ok((self.member_of(f, ov, name, base, has)?, None));
                }
                let v = self.ask_fact(self.xspan(f), Call::Member { kind, id }, name, base, has)?;
                let end = self.m.vals.len();
                Ok((v, Some(Asked { on: Some((kind, id)), name, base, end, has, lin: None })))
            }
            _ => unreachable!("a fact as asked"),
        }
    }

    /// Comparison `e`, `fact op other` (`other op fact` where `right`), `fact` the bot's or a member: where `fact` is
    /// one of the host's and `other` a number, the host's test, else both read and compared. Each side is evaluated
    /// once, the left first; the fact's node is counted as it is read.
    fn fact_test(&mut self, e: u32, op: CompareOp, fact: u32, other: u32, right: bool) -> R<Value<H::Packet>> {
        let (name, args, n, has, on, opt) = match self.p.x[fact as usize] {
            X::Bot { name, args, n, has } => (name, args, n, has, NONE, false),
            X::Member { e, name, args, n, has, opt } => (name, args, n, has, e, opt),
            _ => {
                let (fv, xv) = if right {
                    let xv = self.expr(other)?;
                    (self.expr(fact)?, xv)
                } else {
                    let fv = self.expr(fact)?;
                    (fv, self.expr(other)?)
                };
                return self.sides(e, op, fv, xv, right);
            }
        };
        let first = if right { Some(self.expr(other)?) } else { None };
        let ov = if on == NONE { Value::Null } else { self.expr(on)? };
        if !matches!(ov, Value::Null | Value::Handle { .. }) {
            self.count(|r| r.xspan(fact))?;
            let fv = self.member_seen(fact, on, ov, name, args, n, has, opt)?;
            let xv = match first {
                Some(v) => v,
                None => self.expr(other)?,
            };
            return self.sides(e, op, fv, xv, right);
        }
        let handle = if let Value::Handle { kind, id, .. } = ov { Some((kind, id)) } else { None };
        let base = self.push_args(args, n)?;
        self.usable(fact, base, on == NONE)?;
        let xv = match first {
            Some(v) => v,
            None => self.expr(other)?,
        };
        self.count(|r| r.xspan(fact))?;
        if let Value::Num(rhs) = xv {
            let op = if right { op.flip() } else { op };
            if let Some(b) = self.ask_compare(self.xspan(fact), handle, name, base, op, rhs)? {
                return Ok(Value::Bool(b));
            }
        }
        let fv =
            if on != NONE { self.member_of(fact, ov, name, base, has)? } else { self.bot_fact(fact, name, base, has)? };
        self.sides(e, op, fv, xv, right)
    }

    /// `fact op other`, both read, as the program has them: the other's side first where `right`.
    fn sides(
        &mut self,
        e: u32,
        op: CompareOp,
        fact: Value<H::Packet>,
        other: Value<H::Packet>,
        right: bool,
    ) -> R<Value<H::Packet>> {
        if right { self.compared(e, op, &other, &fact) } else { self.compared(e, op, &fact, &other) }
    }

    fn compare(&mut self, at: Span, op: CompareOp, l: &Value<H::Packet>, r: &Value<H::Packet>) -> R<bool> {
        if let (Some(a), Some(b)) = (str_of(self.p, &self.m.heap, l), str_of(self.p, &self.m.heap, r)) {
            let cost = compare_cost(a, b);
            self.charge(cost, |_| at)?;
            let (a, b) =
                (str_of(self.p, &self.m.heap, l).expect("text"), str_of(self.p, &self.m.heap, r).expect("text"));
            let o = utf16_cmp(a, b);
            return Ok(match op {
                CompareOp::Lt => o.is_lt(),
                CompareOp::Le => o.is_le(),
                CompareOp::Gt => o.is_gt(),
                _ => o.is_ge(),
            });
        }
        let a = self.num(at, l)?;
        let b = self.num(at, r)?;
        Ok(op.test(a, b))
    }

    fn arith(&mut self, at: Span, op: ArithOp, l: &Value<H::Packet>, r: &Value<H::Packet>) -> R<Value<H::Packet>> {
        if let (&Value::Num(a), &Value::Num(b)) = (l, r) {
            match op {
                ArithOp::Add => return Ok(Value::Num(a + b)),
                ArithOp::Sub => return Ok(Value::Num(a - b)),
                ArithOp::Mul => return Ok(Value::Num(a * b)),
                ArithOp::Div => return Ok(Value::Num(a / b)),
                ArithOp::Rem => {}
            }
        }
        if op == ArithOp::Add
            && (str_of(self.p, &self.m.heap, l).is_some() || str_of(self.p, &self.m.heap, r).is_some())
        {
            let m = &mut *self.m;
            m.scratch.clear();
            let shown = show_charged(self.p, &m.heap, &*self.host, Some(&mut m.scratch), l, &mut self.work, 0)
                .and_then(|()| show_charged(self.p, &m.heap, &*self.host, Some(&mut m.scratch), r, &mut self.work, 0));
            match shown {
                Err(Deep::Over) => return Err(self.over(at)),
                Err(Deep::Deep) => return Err(self.too_deep(at)),
                Ok(()) => {}
            }
            let units = utf16_len(&self.m.scratch);
            self.made_text(at, units)?;
            let m = &mut *self.m;
            let off = m.heap.text.len();
            m.heap.text.push_str(&m.scratch);
            return Ok(m.heap.text_from(off));
        }
        let a = self.num(at, l)?;
        let b = self.num(at, r)?;
        if op == ArithOp::Rem {
            self.charge(rem_cost(a, b), |_| at)?;
        }
        Ok(Value::Num(match op {
            ArithOp::Add => a + b,
            ArithOp::Sub => a - b,
            ArithOp::Mul => a * b,
            ArithOp::Div => a / b,
            ArithOp::Rem => a % b,
        }))
    }

    /// The function the code running is in.
    fn running(&self) -> u32 {
        if self.frame == NONE {
            return self.p.main_name;
        }
        let call = self.m.heap.frames[self.frame as usize].call;
        let X::Call { f, .. } = self.p.x[call as usize] else { unreachable!("a frame's call") };
        self.p.fns[f as usize].name
    }

    /// A call of the script's or the library's: one that acts is marked with what it returned.
    fn call_fn(&mut self, e: u32, f: u32, args: u32, n: u32) -> R<Value<H::Packet>> {
        let base = self.push_args(args, n)?;
        let file = self.file;
        let parent = self.frame;
        self.m.heap.frames.push(Frame { call: e, file, parent });
        self.frame = (self.m.heap.frames.len() - 1) as u32;
        self.depth += 1;
        let caller = self.enter(f);
        let v = self.call(f, base, n, self.xspan(e))?;
        self.enter(caller);
        self.depth -= 1;
        self.frame = parent;
        let func = &self.p.fns[f as usize];
        if !func.acts {
            return Ok(v);
        }
        let fun = func.name;
        // The commands it returned, gone through with the trace or not, as the lab always does.
        let (mut count, mut idle, mut first) = (0, true, None);
        if self.collect(&v, &mut count, &mut idle, &mut first, 0).is_err() {
            return Err(self.over(self.xspan(e)));
        }
        if matches!(v, Value::Null) {
            if T {
                let (state, why) = match self.null_from {
                    NullFrom::Note(ni) => {
                        let note = self.m.notes[ni as usize];
                        let MarkKind::Step { why, .. } = self.m.marks[note.mark as usize].kind else {
                            unreachable!("a note's mark")
                        };
                        (if note.warning { GoalState::Warn } else { GoalState::Met }, why)
                    }
                    _ => (GoalState::Met, TextSpan::default()),
                };
                let s = self.xspan(e);
                let site = Site { at: s.at, end: s.end, file };
                self.m.marks.push(Mark { site, kind: MarkKind::Step { fun, state, why, source: false } });
            }
        } else {
            if T {
                let state = if count > 0 && idle { GoalState::Wait } else { GoalState::Run };
                let why = match first {
                    Some(w) => Self::text_of(self.p, &self.m.heap, &mut self.m.out, &w),
                    None => TextSpan::default(),
                };
                let s = self.xspan(e);
                let site = Site { at: s.at, end: s.end, file };
                self.m.marks.push(Mark { site, kind: MarkKind::Step { fun, state, why, source: false } });
            }
            self.null_from = NullFrom::None;
        }
        Ok(v)
    }

    /// The commands in a value, as `flatten` finds them, without judging the rest; each item costs a unit.
    fn collect(
        &mut self,
        v: &Value<H::Packet>,
        count: &mut u32,
        idle: &mut bool,
        first: &mut Option<Value<H::Packet>>,
        deep: u8,
    ) -> Result<(), Over> {
        if let Some(c) = cmd_of(&self.m.heap, v) {
            *count += 1;
            *idle &= c.idle;
            if first.is_none() {
                *first = Some(c.why.clone());
            }
        } else if let Some(n) = list_len(&self.m.heap, v)
            && deep < MAX_DEPTH
        {
            for i in 0..n {
                spend(&mut self.work, STEP)?;
                self.collect(&list_item(self.p, &self.m.heap, v, i), count, idle, first, deep + 1)?;
            }
        }
        Ok(())
    }

    /// A command: its packet, made now and sent if the tick returns it; null, a warning, when its target is not there.
    /// One that answers several packets answers them as a list, each a command; one that has none to send, a done.
    fn command(&mut self, e: u32, cmd: Command, args: u32, n: u32) -> R<Value<H::Packet>> {
        let holes = self.m.vals.len();
        let (base, lines) =
            if takes_lines(cmd) && (args..args + n).any(|x| matches!(self.p.x[x as usize], X::Tmpl { .. })) {
                self.line_args(e, args, n)?
            } else {
                (self.push_args(args, n)?, [None; 2])
            };
        self.usable_of(e, base, false, cmd.takes_objects())?;
        let s = self.xspan(e);
        self.ask(s, base, command_cost(cmd))?;
        let site = Site { at: s.at, end: s.end, file: self.file };
        let m = &mut *self.m;
        let mut cx = Cx::new(&mut m.heap, self.p, self.ceiling - self.work);
        cx.holes = &m.vals[holes..base];
        cx.lines = lines;
        let made = self.host.command(&mut cx, cmd, &m.vals[base..]);
        let gave = (cx.work, cx.fault.take());
        m.vals.truncate(holes);
        self.settle(s, gave)?;
        if let Made::Packet { why, .. } = &made {
            let units = str_of(self.p, &self.m.heap, why).map_or(0, utf16_len);
            self.make(COMMAND_BYTES as u64 + UNIT_BYTES as u64 * units as u64, s)?;
        }
        if let Made::Packets(ps) = &made {
            for (_, why) in ps {
                let units = str_of(self.p, &self.m.heap, why).map_or(0, utf16_len);
                self.make(COMMAND_BYTES as u64 + UNIT_BYTES as u64 * units as u64, s)?;
            }
        }
        match made {
            Made::Fault(why) => Err(self.fault_text(s, &why)),
            Made::Done => {
                self.null_from = NullFrom::Done;
                Ok(Value::Null)
            }
            Made::Packets(ps) => {
                let heap = &mut self.m.heap;
                let start = heap.lists.len();
                for (packet, why) in ps {
                    let serial = heap.next_serial();
                    heap.cmds.push(CmdRec {
                        serial,
                        cmd,
                        idle: false,
                        packet,
                        why,
                        site,
                        stack: Stack::Frame(self.frame),
                    });
                    let c = Value::Cmd((heap.cmds.len() - 1) as u32);
                    heap.lists.push(c);
                }
                Ok(heap.list_from(start, 1))
            }
            Made::Warn(text) => {
                let mut note = Note { mark: NONE, warning: true, text: None, cond: None, depth: NONE };
                if T {
                    let why = Self::text_of(self.p, &self.m.heap, &mut self.m.out, &text);
                    note.mark = self.m.marks.len() as u32;
                    note.text = Some(why);
                    let fun = self.p.cmd_names[cmd as usize];
                    self.m
                        .marks
                        .push(Mark { site, kind: MarkKind::Step { fun, state: GoalState::Warn, why, source: true } });
                }
                self.m.notes.push(note);
                self.null_from = NullFrom::Note((self.m.notes.len() - 1) as u32);
                Ok(Value::Null)
            }
            Made::Packet { packet, why, idle } => {
                let heap = &mut self.m.heap;
                let serial = heap.next_serial();
                heap.cmds.push(CmdRec { serial, cmd, idle, packet, why, site, stack: Stack::Frame(self.frame) });
                Ok(Value::Cmd((heap.cmds.len() - 1) as u32))
            }
        }
    }

    /// A command's arguments where one or more is a template given in place as a line (`takes_lines`): each evaluated
    /// in order, a template's values side by side on the stack, each that is not a text, a number, a flag, null or
    /// undefined shown as text there, as the template shows it (a list as its value is reached, the rest after); then
    /// the arguments again from where they end, a template's as undefined, its values and parts the host's to write
    /// (`Cx::line_onto`). Its line's length is held to a text's and to what the game is asked, as the template's
    /// text and the command's would be. Where the arguments start, and the templates.
    fn line_args(&mut self, e: u32, args: u32, n: u32) -> R<(usize, [Option<LineArg>; 2])> {
        let holes = self.m.vals.len();
        let mut lines = [None; 2];
        let mut at = [NONE; 4];
        if n as usize > at.len() {
            return Err(self.fault(self.xspan(e), "A command of too many lines.".to_owned()));
        }
        for (i, x) in (args..args + n).enumerate() {
            let X::Tmpl { head, parts, len, .. } = self.p.x[x as usize] else {
                let v = self.ex(x)?;
                at[i] = (self.m.vals.len() - holes) as u32;
                self.m.vals.push(v);
                continue;
            };
            let first = self.m.vals.len();
            for k in parts..parts + len {
                let v = self.expr(self.p.parts[k as usize].0)?;
                let v = if list_len(&self.m.heap, &v).is_some() { self.shown_text(x, &v)? } else { v };
                self.m.vals.push(v);
            }
            for k in first..first + len as usize {
                // Each value costs as the template shows it: a number by its digits, a text by its length.
                let cost = match &self.m.vals[k] {
                    Value::Num(v) | Value::Tick(v, _) => {
                        if fraction(*v) {
                            FRACTION
                        } else {
                            DIGITS
                        }
                    }
                    v => str_of(self.p, &self.m.heap, v).map_or(0, text_cost),
                };
                self.charge(cost, |r| r.xspan(x))?;
                if !matches!(
                    self.m.vals[k],
                    Value::Undef
                        | Value::Null
                        | Value::Bool(_)
                        | Value::Num(_)
                        | Value::Tick(..)
                        | Value::Lit(_)
                        | Value::Sym { .. }
                        | Value::Text { .. }
                        | Value::Kept(_)
                ) {
                    let v = self.m.vals[k].clone();
                    self.m.vals[k] = self.shown_text(x, &v)?;
                }
            }
            let line = LineArg { arg: i as u8, head, parts, len, at: (first - holes) as u32 };
            let units = self.line_units(&line, holes);
            if units > MAX_TEXT {
                return Err(self.fault(self.xspan(x), format!("A text of more than {MAX_TEXT} characters.")));
            }
            if units > MAX_HOST_TEXT {
                let s = self.xspan(e);
                return Err(self.fault(s, format!("More than {MAX_HOST_TEXT} characters of text asked of the game.")));
            }
            let Some(slot) = lines.iter_mut().find(|l| l.is_none()) else {
                return Err(self.fault(self.xspan(e), "A command of too many lines.".to_owned()));
            };
            *slot = Some(line);
            at[i] = NONE;
        }
        let base = self.m.vals.len();
        for &a in &at[..n as usize] {
            let v = if a == NONE { Value::Undef } else { self.m.vals[holes + a as usize].clone() };
            self.m.vals.push(v);
        }
        Ok((base, lines))
    }

    /// `v`, a value of template `x`'s, as the template shows it: new text, charged as it is.
    fn shown_text(&mut self, x: u32, v: &Value<H::Packet>) -> R<Value<H::Packet>> {
        let m = &mut *self.m;
        let off = m.heap.text.len();
        let shown = show_onto(self.p, &mut m.heap, &mut m.scratch, &*self.host, v, &mut self.work);
        match shown {
            Err(Deep::Over) => return Err(self.over(self.xspan(x))),
            Err(Deep::Deep) => return Err(self.too_deep(self.xspan(x))),
            Ok(()) => {}
        }
        let units = utf16_len(&self.m.heap.text[off..]);
        self.made_text(self.xspan(x), units)?;
        Ok(self.m.heap.text_from(off))
    }

    /// The UTF-16 units of `line`'s text, its values on the stack from `holes`, where they may pass `MAX_HOST_TEXT`;
    /// else at most that. A number takes `NUMBER_UNITS` at most, and is written out, into the scratch, only where the
    /// most its line could take passes.
    fn line_units(&mut self, line: &LineArg, holes: usize) -> usize {
        const NUMBER_UNITS: usize = 25;
        let m = &mut *self.m;
        let mut units = utf16_len(self.p.str(line.head));
        let mut numbers = 0;
        for k in 0..line.len {
            units += utf16_len(self.p.str(self.p.parts[(line.parts + k) as usize].1));
            units += match &m.vals[holes + (line.at + k) as usize] {
                Value::Undef => 9,
                Value::Null => 4,
                Value::Bool(b) => 4 + !*b as usize,
                Value::Num(_) | Value::Tick(..) => {
                    numbers += 1;
                    0
                }
                v => str_of(self.p, &m.heap, v).map_or(0, utf16_len),
            };
        }
        if units + numbers * NUMBER_UNITS <= MAX_HOST_TEXT {
            return units;
        }
        for k in 0..line.len {
            if let Value::Num(x) | Value::Tick(x, _) = m.vals[holes + (line.at + k) as usize] {
                m.scratch.clear();
                js_num(&mut m.scratch, x);
                units += m.scratch.len();
            }
        }
        units
    }

    /// A done with a note or a warning: marked met with its note, or warn with its why, where it is.
    /// `bot.setStatus` or `bot.log` (`log`): each line's values evaluated in order, then written into the tick's
    /// pending notes as its template's index and the values (notes.rs), no text made; a value given whole a line of
    /// its own (`TEXT_LINE`), and a status's list of them a line an item, `NOTE_LINES` at most.
    fn note(&mut self, e: u32, log: bool, md: bool, arg: u32, n: u32) -> R<Value<H::Packet>> {
        self.charge(NOTE + if log { LOG_ENTRY } else { 0 }, |r| r.xspan(e))?;
        let base = self.m.vals.len();
        let mut lines = [(TEXT_LINE, 0u32); NOTE_LINES];
        let mut count = 0;
        for x in if n == 0 { arg..arg + 1 } else { arg..arg + n } {
            if let X::Tmpl { parts, len, t, .. } = self.p.x[x as usize]
                && t != NONE
            {
                self.count(|r| r.xspan(x))?;
                for k in parts..parts + len {
                    let x = self.p.parts[k as usize].0;
                    let v = self.ex(x)?;
                    let v = self.note_def(x, v)?;
                    self.m.vals.push(v);
                }
                lines[count] = (t, len);
                count += 1;
                continue;
            }
            let v = self.ex(x)?;
            if n == 0
                && !log
                && let Some(len) = list_len(&self.m.heap, &v)
            {
                for i in 0..len.min(NOTE_LINES) {
                    let item = list_item(self.p, &self.m.heap, &v, i);
                    self.m.vals.push(item);
                    lines[count] = (TEXT_LINE, 1);
                    count += 1;
                }
                continue;
            }
            self.m.vals.push(v);
            lines[count] = (TEXT_LINE, 1);
            count += 1;
        }
        let values = (self.m.vals.len() - base) as u32;
        self.charge(values * NOTE_HOLE, |r| r.xspan(e))?;
        if log {
            self.logged = true;
        }
        let mut pending = std::mem::take(&mut self.m.pending);
        let mut w = if log { pending.begin_entry(md) } else { pending.begin_status(md) };
        let mut i = base;
        let mut wrote = Ok(());
        for &(t, len) in &lines[..count] {
            w.line(t);
            for _ in 0..len {
                if let Err(d) = self.note_value(&mut w, i) {
                    wrote = Err(d);
                }
                i += 1;
            }
        }
        self.m.pending = pending;
        self.m.vals.truncate(base);
        match wrote {
            Err(Deep::Over) => Err(self.over(self.xspan(e))),
            Err(Deep::Deep) => Err(self.too_deep(self.xspan(e))),
            Ok(()) => Ok(Value::Undef),
        }
    }

    /// A thing's value in a note, `v` of node `e`: a thing as its def, which a page names, asked of the host as
    /// `thing.def` is; anything else as it is.
    fn note_def(&mut self, e: u32, v: Value<H::Packet>) -> R<Value<H::Packet>> {
        let Value::Handle { kind, id, .. } = v else { return Ok(v) };
        let base = self.m.vals.len();
        let def = self.ask_fact(self.xspan(e), Call::Member { kind, id }, Name::Def, base, false)?;
        Ok(if matches!(def, Value::Def { .. }) { def } else { v })
    }

    /// Value `i` of the stack written into a note: a number, a flag or a def as it is, a text cut (notes.rs), anything
    /// else as a template shows it, charged so.
    fn note_value(&mut self, w: &mut Writer, i: usize) -> Result<(), Deep> {
        let m = &mut *self.m;
        let v = &m.vals[i];
        match v {
            Value::Undef => w.tag(notes::UNDEFINED),
            Value::Null => w.tag(notes::NULL),
            Value::Bool(b) => w.tag(if *b { notes::TRUE } else { notes::FALSE }),
            Value::Num(x) => w.num(*x),
            Value::Tick(x, _) => w.tick(*x),
            Value::Def { kind, id } => w.def(*kind, *id),
            v => match str_of(self.p, &m.heap, v) {
                Some(s) => w.text(s),
                None => {
                    m.scratch.clear();
                    show_charged(self.p, &m.heap, &*self.host, Some(&mut m.scratch), v, &mut self.work, 0)?;
                    w.text(&m.scratch);
                }
            },
        }
        Ok(())
    }

    fn done(&mut self, e: u32, warning: bool, msg: u32) -> R<Value<H::Packet>> {
        let mut text = None;
        if msg != NONE {
            let v = self.expr(msg)?;
            let off = self.m.out.len();
            let out = if T { Some(&mut self.m.out) } else { None };
            match show_charged(self.p, &self.m.heap, &*self.host, out, &v, &mut self.work, 0) {
                Err(Deep::Over) => return Err(self.over(self.xspan(e))),
                Err(Deep::Deep) => return Err(self.too_deep(self.xspan(e))),
                Ok(()) => {}
            }
            if T {
                text = Some(TextSpan { off: off as u32, len: (self.m.out.len() - off) as u32 });
            }
        }
        let mut note = Note { mark: NONE, warning, text, cond: None, depth: self.depth };
        if T {
            let (state, why) = if warning {
                (GoalState::Warn, self.warning_text(&note))
            } else {
                (GoalState::Met, text.unwrap_or_default())
            };
            note.mark = self.m.marks.len() as u32;
            let fun = self.running();
            self.mark(self.xspan(e), MarkKind::Step { fun, state, why, source: true });
        }
        self.m.notes.push(note);
        self.null_from = NullFrom::Note((self.m.notes.len() - 1) as u32);
        Ok(Value::Null)
    }

    /// A warning's why: its text, then the condition that led to it; either alone; "no reason given" with neither.
    fn warning_text(&mut self, n: &Note) -> TextSpan {
        let out = &mut self.m.out;
        match (n.text, n.cond) {
            (Some(t), Some(c)) => {
                let off = out.len();
                let (t, c) = ((t.off as usize, (t.off + t.len) as usize), (c.off as usize, (c.off + c.len) as usize));
                // SAFETY: both are spans of text written to `out` before, whole characters.
                unsafe {
                    let v = out.as_mut_vec();
                    v.extend_from_within(t.0..t.1);
                    v.extend_from_slice(b" (");
                    v.extend_from_within(c.0..c.1);
                    v.push(b')');
                }
                TextSpan { off: off as u32, len: (out.len() - off) as u32 }
            }
            (Some(t), None) | (None, Some(t)) => t,
            (None, None) => {
                let off = out.len();
                out.push_str("no reason given");
                TextSpan { off: off as u32, len: (out.len() - off) as u32 }
            }
        }
    }

    /// Condition `c` evaluated, with the trace noting what it reads of variables' facts (`Machine::seen`): its value,
    /// and what of `seen` it noted.
    fn reading(&mut self, c: u32) -> Reading<H::Packet> {
        if !T {
            return Reading { v: self.expr(c), seen: (0, 0) };
        }
        let from = self.m.seen.len();
        self.m.reading += 1;
        let v = self.expr(c);
        self.m.reading -= 1;
        Reading { v, seen: (from, self.m.seen.len()) }
    }

    /// A variable's fact read in a condition, for its words (`values`): an object is left out, kept by nothing more.
    #[cold]
    fn saw(&mut self, e: u32, r: &R<Value<H::Packet>>) {
        let v = match r {
            Ok(Value::Obj(_) | Value::Req(_) | Value::Mem { .. } | Value::KeptCmd(_)) => return,
            Ok(v) => v.clone(),
            Err(Stop::Short) => Value::Undef,
            Err(_) => return,
        };
        self.m.seen.push((e, v));
    }

    /// A warning just returned through a condition of its own function: the condition, as it read, is its why. The
    /// trace's alone: its words read what the condition read (`seen`, the part of `Machine::seen` it noted), the
    /// variables as they are, and names the host shows (`Host::shown`); nothing is evaluated or charged again.
    fn explain(&mut self, c: u32, holds: bool, seen: (usize, usize)) {
        let NullFrom::Note(ni) = self.null_from else { return };
        let n = self.m.notes[ni as usize];
        if !n.warning || n.cond.is_some() || n.depth != self.depth {
            return;
        }
        self.m.explained = seen;
        let text = if holds { self.et(c, true) } else { self.et_not(c, true) };
        let off = self.m.out.len();
        text::cap_into(&mut self.m.out, &text);
        self.m.notes[ni as usize].cond = Some(TextSpan { off: off as u32, len: (self.m.out.len() - off) as u32 });
        let note = self.m.notes[ni as usize];
        let why = self.warning_text(&note);
        if let MarkKind::Step { why: w, .. } = &mut self.m.marks[note.mark as usize].kind {
            *w = why;
        }
    }

    // A condition in words (view.ts's exprText), its variables as their values when `vals`: a thing the script holds
    // reads as its name, a fact of one as the fact's value as the condition read it. The trace's alone (`explain`).

    fn et_list(&mut self, start: u32, n: u32, vals: bool, sep: &str) -> String {
        let mut out = String::new();
        for (k, a) in (start..start + n).enumerate() {
            let t = self.et(a, vals);
            if T {
                if k > 0 {
                    out.push_str(sep);
                }
                out.push_str(&t);
            }
        }
        out
    }

    fn et(&mut self, e: u32, vals: bool) -> String {
        if !T && !vals {
            return String::new();
        }
        let p = self.p;
        match p.x[e as usize] {
            X::Undef => {
                if T {
                    "undefined".to_owned()
                } else {
                    String::new()
                }
            }
            X::Memory(kind) => {
                if T {
                    match kind {
                        MEM_BOT => "bot.memory",
                        MEM_WORLD => "bot.worldMemory",
                        _ => "bot.userMemory",
                    }
                    .to_owned()
                } else {
                    String::new()
                }
            }
            X::Num(n) => {
                let mut s = String::new();
                if T {
                    js_num(&mut s, n);
                }
                s
            }
            X::Str(s) => {
                if T {
                    p.str(s).to_owned()
                } else {
                    String::new()
                }
            }
            X::Sym(set, id) => {
                if T {
                    set.text(id).to_owned()
                } else {
                    String::new()
                }
            }
            X::Bool(b) => {
                if T {
                    (if b { "yes" } else { "no" }).to_owned()
                } else {
                    String::new()
                }
            }
            X::ConstList { items: start, len, .. } | X::List { start, len } => self.et_list(start, len, vals, ", "),
            X::Spread(x) => self.et(x, vals),
            X::Local { name, .. } => match self.values(e, vals) {
                Some(s) => s,
                None => {
                    if T {
                        words(p.str(name)).to_lowercase()
                    } else {
                        String::new()
                    }
                }
            },
            X::Global(g) => match self.values(e, vals) {
                Some(s) => s,
                None => {
                    if T {
                        words(p.str(p.globals[g as usize].name)).to_lowercase()
                    } else {
                        String::new()
                    }
                }
            },
            X::Not(x) => self.et_not(x, vals),
            X::Neg(x) => {
                let t = self.et(x, vals);
                if T { format!("−{t}") } else { t }
            }
            X::Pos(x) => self.et(x, vals),
            X::TypeOf(x) => {
                let t = self.et(x, vals);
                if T { format!("typeof {t}") } else { t }
            }
            X::And(l, r) => self.et_bin(e, "&&", l, r, vals),
            X::Or(l, r) => self.et_bin(e, "||", l, r, vals),
            X::Nullish(l, r) => self.et_bin(e, "??", l, r, vals),
            X::Cmp { op, l, r, .. } => self.et_bin(e, op.as_str(), l, r, vals),
            X::Arith { op, l, r } => self.et_bin(e, arith_str(op), l, r, vals),
            X::Bot { name, args, n, has } => self.bot_text(name, args, if has { n } else { 0 }, vals, false),
            X::Chain(x) | X::DefOf { e: x, .. } => self.et(x, vals),
            X::Def { text, .. } => {
                if T {
                    p.str(text).to_owned()
                } else {
                    String::new()
                }
            }
            X::Known { e: on, name, .. } => {
                let t = self.et(on, vals);
                if T { format!("{t}'s {}", words(name.as_str()).to_lowercase()) } else { String::new() }
            }
            X::Member { e: on, name, has, .. } => {
                // A thing's def reads as the thing: `tree.def.level` is "tree's level".
                if name == Name::Def && !has {
                    return self.et(on, vals);
                }
                if let Some(v) = self.values(e, vals) {
                    return v;
                }
                let t = self.et(on, vals);
                if !T {
                    String::new()
                } else if name == Name::Distance {
                    format!("distance to {t}")
                } else {
                    format!("{t}'s {}", words(name.as_str()).to_lowercase())
                }
            }
            X::Call { f, args, n, .. } => {
                let a = self.et_list(args, n, vals, ", ");
                if T { spaced(words(p.str(p.fns[f as usize].name)).to_lowercase(), &a) } else { a }
            }
            X::Math { f, args, n } => {
                let a = self.et_list(args, n, vals, ", ");
                if T { format!("{}({a})", f.as_str()) } else { a }
            }
            X::Cmd { cmd, args, n } => self.step_text(cmd, args, n),
            X::Done { warning, .. } => {
                if T {
                    (if warning { "warning" } else { "done" }).to_owned()
                } else {
                    String::new()
                }
            }
            X::Note { log, arg, n, .. } => {
                let what = if n == 0 { self.et(arg, vals) } else { String::new() };
                if T { if log { format!("log {what}") } else { format!("status {what}") } } else { String::new() }
            }
            X::Hole(x) => self.et(x, vals),
            X::Tmpl { head, parts, len, .. } => {
                let mut out = String::new();
                if T {
                    out.push_str(p.str(head));
                }
                for k in parts..parts + len {
                    let (x, text) = p.parts[k as usize];
                    let t = self.et(x, vals);
                    if T {
                        out.push_str(&t);
                        out.push_str(p.str(text));
                    }
                }
                out
            }
            X::Cond { c, t, f } => {
                let a = self.et(t, vals);
                let b = self.et(c, vals);
                let d = self.et(f, vals);
                if T { format!("{a} if {b}, else {d}") } else { String::new() }
            }
            X::Index { e: on, i, .. } => {
                let a = self.et(on, vals);
                let b = self.et(i, vals);
                if T { format!("{a}[{b}]") } else { String::new() }
            }
            X::Object { .. } => {
                if T {
                    "an object".to_owned()
                } else {
                    String::new()
                }
            }
            X::Field { e: on, key, .. } => {
                if let Some(v) = self.values(e, vals) {
                    return v;
                }
                let t = self.et(on, vals);
                if T { format!("{t}'s {}", words(p.str(key)).to_lowercase()) } else { String::new() }
            }
            X::Delete { e: on, .. } => {
                let t = self.et(on, vals);
                if T { format!("a field of {t} deleted") } else { String::new() }
            }
            X::In { key, e: on } => self.et_bin(e, "in", key, on, vals),
        }
    }

    /// `!x` in words: "not wearing", "no tree", `!(a > b)` as `a ≤ b`.
    fn et_not(&mut self, x: u32, vals: bool) -> String {
        match self.p.x[x as usize] {
            X::Bot { name, args, n, has } => self.bot_text(name, args, if has { n } else { 0 }, vals, true),
            // A variable of nothing found, or not there yet: `!tree` is "no tree".
            X::Local { .. } | X::Global(_) if self.values(x, vals).is_none() => {
                let t = self.et(x, false);
                if T { format!("no {t}") } else { t }
            }
            X::Cmp { op, l, r, .. } => self.et_bin(x, negated(op).as_str(), l, r, vals),
            _ => {
                let t = self.et(x, vals);
                if T { format!("not {t}") } else { t }
            }
        }
    }

    fn et_bin(&mut self, e: u32, op: &str, l: u32, r: u32, vals: bool) -> String {
        if let Some(t) = self.none_text(e, op, l, r, vals) {
            return t;
        }
        if let Some(t) = self.undef_text(op, l, r, vals) {
            return t;
        }
        let a = self.et(l, vals);
        let b = self.et(r, vals);
        if T { format!("{a} {} {b}", op_text(op)) } else { String::new() }
    }

    /// `x == undefined` as "no x", by its name; `x != undefined` as "x there"; None for any other comparison.
    fn undef_text(&mut self, op: &str, l: u32, r: u32, vals: bool) -> Option<String> {
        if op != "==" && op != "!=" {
            return None;
        }
        let other = match (self.p.x[l as usize], self.p.x[r as usize]) {
            (_, X::Undef) => l,
            (X::Undef, _) => r,
            _ => return None,
        };
        Some(if op == "==" {
            let t = self.et(other, false);
            if T { format!("no {t}") } else { String::new() }
        } else {
            let t = self.et(other, vals);
            if T { format!("{t} there") } else { String::new() }
        })
    }

    /// `count == 0` as "no $ carried", `count > 0` and `count != 0` as "carrying $"; None for any other comparison.
    fn none_text(&mut self, _e: u32, op: &str, l: u32, r: u32, vals: bool) -> Option<String> {
        let X::Bot { name, args, n, has } = self.p.x[l as usize] else { return None };
        let some = match name {
            Name::Banked => ["$ in the bank", "no $ in the bank"],
            Name::Count => ["carrying $", "no $ carried"],
            Name::ShopStock => ["the shop has $", "the shop has no $"],
            _ => return None,
        };
        if !matches!(self.p.x[r as usize], X::Num(z) if z == 0.0) {
            return None;
        }
        let a = self.et(if has && n > 0 { args } else { r }, vals);
        match op {
            "==" => Some(if T { text::replace_dollar(some[1], &a) } else { String::new() }),
            "!=" | ">" => Some(if T { text::replace_dollar(some[0], &a) } else { String::new() }),
            _ => None,
        }
    }

    fn bot_text(&mut self, name: Name, args: u32, n: u32, vals: bool, not: bool) -> String {
        if !T {
            return String::new();
        }
        let mut a = Vec::with_capacity(n as usize);
        for x in args..args + n {
            a.push(self.et(x, vals));
        }
        if name == Name::Wearing {
            let says = if not { "not wearing $" } else { "wearing $" };
            return text::replace_dollar(says, a.first().map_or("", |s| s.as_str()));
        }
        let no = if not { "not " } else { "" };
        let s = name.as_str();
        if let Some(rest) = s.strip_prefix("nearest") {
            let what = if a.is_empty() { words(rest).to_lowercase() } else { a.join(", ") };
            return spaced(format!("{no}nearest"), &what);
        }
        if name == Name::Count {
            let first = a.first().map_or("undefined", |s| s.as_str());
            let more = a.get(1).map_or("", |s| s.as_str());
            return spaced(spaced(format!("{no}how many"), first), more);
        }
        let t = spaced(format!("{no}{}", words(s).to_lowercase()), &a.join(", "));
        text::replace_word(&text::replace_word(&t, "hp", "HP"), "in wilderness", "in the wilderness")
    }

    /// A command in words, its arguments as their code reads (view.ts's stepText).
    fn step_text(&mut self, cmd: Command, args: u32, n: u32) -> String {
        if !T {
            return String::new();
        }
        let name = words(cmd.as_str());
        if cmd == Command::Stop {
            return format!("Stop: {}", self.et_list(args, n, false, ", "));
        }
        let mut parts = Vec::new();
        for a in args..args + n {
            let t = match self.p.x[a as usize] {
                X::Bool(b) => (if b { "yes" } else { "" }).to_owned(),
                _ => self.et(a, false),
            };
            if !t.is_empty() {
                parts.push(t);
            }
        }
        text::cap(text::js_trim(&format!("{name} {}", parts.join(", "))))
    }

    /// What a variable, or a fact of one as the condition read it (`Machine::explained`), reads as in words: its
    /// value; a thing or a def as its name. None for anything else, a fact the condition did not read, and a thing
    /// without a name.
    fn values(&mut self, e: u32, vals: bool) -> Option<String> {
        if !vals {
            return None;
        }
        let v = match self.p.x[e as usize] {
            X::Local { slot, .. } => self.m.vals[self.base + slot as usize].clone(),
            X::Global(g) => self.g[g as usize].clone(),
            X::Member { e: on, .. } if matches!(self.p.x[on as usize], X::Local { .. } | X::Global(_)) => {
                let (from, to) = self.m.explained;
                self.m.seen[from..to].iter().rev().find(|(x, _)| *x == e)?.1.clone()
            }
            _ => return None,
        };
        // A def reads as its name; a list of defs as their names, "a, b or c".
        if let Value::Def { .. } = v {
            return Some(self.shown(&v).unwrap_or_default());
        }
        if let Some(n) = list_len(&self.m.heap, &v)
            && n > 0
            && (0..n).all(|i| matches!(list_item(self.p, &self.m.heap, &v, i), Value::Def { .. }))
        {
            let mut names = Vec::with_capacity(n);
            for i in 0..n {
                let d = list_item(self.p, &self.m.heap, &v, i);
                names.push(self.shown(&d).unwrap_or_default());
            }
            let mut words = match names.split_last() {
                Some((last, rest)) if !rest.is_empty() => format!("{} or {last}", rest.join(", ")),
                _ => names.pop().unwrap_or_default(),
            };
            text::cut(&mut words, MAX_MESSAGE);
            return Some(words);
        }
        match v {
            Value::Undef => None,
            Value::Handle { .. } => self.shown(&v).filter(|s| !s.is_empty()),
            _ => Some(value_text(self.p, &self.m.heap, &*self.host, &v)),
        }
    }

    /// A thing's or a def's name, as the host shows it (`Host::shown`).
    fn shown(&mut self, v: &Value<H::Packet>) -> Option<String> {
        let m = &mut *self.m;
        self.host.shown(&mut Cx::new(&mut m.heap, self.p, self.ceiling - self.work), v)
    }
}

/// `bot.cpu.remaining(n)`: whether a tick that may take `limit` units and has taken `used` has `n` left.
pub fn cpu_remains(limit: u32, used: u32, n: f64) -> bool {
    limit.saturating_sub(used) as f64 >= n
}

impl<P> Machine<P> {
    /// The most work a tick may take.
    pub fn ceiling(&self) -> u32 {
        self.ceiling
    }

    /// Ticks held to `ceiling` from now on, `BUDGET` at least: a bot with no bucket's (`unbudgeted`'s).
    pub fn set_ceiling(&mut self, ceiling: u32) {
        self.ceiling = ceiling.max(BUDGET);
    }

    /// Values as the last tick left them: its own, or a bot's state.
    pub fn vals<'a>(&'a self, prog: &'a Program) -> crate::value::Vals<'a, P> {
        crate::value::Vals { heap: &self.heap, prog }
    }

    /// The bytes the machine's scratch holds now: one machine serves every bot of a thread.
    pub fn bytes(&self) -> usize {
        use std::mem::size_of;
        size_of::<Self>()
            + self.heap.text.capacity()
            + self.heap.lists.capacity() * size_of::<Value<P>>()
            + self.heap.cmds.capacity() * size_of::<CmdRec<P>>()
            + self.heap.frames.capacity() * size_of::<Frame>()
            + self.heap.recs.capacity() * size_of::<crate::value::ListRec<P>>()
            + self.heap.born.capacity() * size_of::<Rc<Obj<P>>>()
            + self.vals.capacity() * size_of::<Value<P>>()
            + self.marks.capacity() * size_of::<Mark>()
            + self.out.capacity()
            + self.scratch.capacity()
            + self.notes.capacity() * size_of::<Note>()
            + self.sent.capacity() * size_of::<Sent<P>>()
            + self.chain.capacity() * size_of::<Running>()
            + self.by.capacity() * size_of::<u32>()
            + self.by_order.capacity() * size_of::<u32>()
    }
}
