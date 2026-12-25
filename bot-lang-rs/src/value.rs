//! A script's values. A value is 16 bytes: text, lists and commands made in a tick live in the tick's `Heap`, cleared
//! when the next starts; a program's literals are its own. A list a script changes or keeps, and every Set and Map,
//! has a home of its own (obj.rs). What a tick writes to a top-level variable outlives it, moved out of the heap then
//! ("kept").
//!
//! Lists, Sets and Maps (coll.rs), things seen and commands are objects in JavaScript: each made is a new one, equal
//! (`==`) only to itself. Each carries a serial for that, unique within a bot, whether it lives in a tick or is kept. A
//! def is one value per def, equal by its kind and id.

use crate::api::{BUDGET, Command, STEP, TEXT_SHIFT};
use crate::obj::{Data, Obj};
use crate::program::{ConstVal, Program};
use crate::sets::Set;
use crate::text::utf16_len;
use std::rc::Rc;

pub enum Value<P> {
    Undef,
    Null,
    Bool(bool),
    Num(f64),
    /// The program's text: a literal.
    Lit(u32),
    /// A name of a fixed set (sets.rs): text to the script, its id to the host and to another of its set.
    Sym {
        set: Set,
        id: u16,
    },
    /// Text made this tick, in the heap.
    Text {
        off: u32,
        len: u32,
    },
    Kept(Rc<String>),
    /// A list made this tick, or of the program's literals: the heap's `recs[i]`.
    List(u32),
    /// A list with a home, a Set or a Map (obj.rs).
    Obj(Rc<Obj<P>>),
    /// Something the host's: `kind` and `id` are its to give and read.
    Handle {
        kind: u8,
        serial: u32,
        id: u64,
    },
    /// A command made this tick: the heap's `cmds[i]`.
    Cmd(u32),
    KeptCmd(Rc<CmdRec<P>>),
    /// A def: `kind` as api.rs's `DEF_KINDS` numbers it; id -1 the def of what is not there.
    Def {
        kind: u8,
        id: i32,
    },
    /// `bot.userMemory`, by `kind` (run.rs `MEM_USER`); `run` and `id` are 0.
    Mem {
        kind: u8,
        run: u32,
        id: u32,
    },
    /// A request made of `bot.userMemory`, and its answer once done.
    Req(Rc<crate::mem::ReqCell>),
    /// A moment, as the game's tick it is: compared and moved by its methods alone (`isAfter`, `after`), no number.
    /// With the run it was read from `bot.now` in, by the machine's count, or moved from one so read; else 0
    /// (`Value::tick`): compared in that run, the run depends on the tick (`Host::ticks_compared`).
    Tick(f64, u32),
}

impl<P> Value<P> {
    /// The tick `t` as a host answers it.
    pub fn tick(t: f64) -> Self {
        Value::Tick(t, 0)
    }
}

impl<P> Clone for Value<P> {
    #[inline]
    fn clone(&self) -> Self {
        match self {
            Value::Undef => Value::Undef,
            Value::Null => Value::Null,
            Value::Bool(b) => Value::Bool(*b),
            Value::Num(n) => Value::Num(*n),
            Value::Tick(t, run) => Value::Tick(*t, *run),
            Value::Lit(s) => Value::Lit(*s),
            Value::Sym { set, id } => Value::Sym { set: *set, id: *id },
            Value::Text { off, len } => Value::Text { off: *off, len: *len },
            Value::Kept(s) => Value::Kept(s.clone()),
            Value::List(i) => Value::List(*i),
            Value::Obj(o) => Value::Obj(o.clone()),
            Value::Handle { kind, serial, id } => Value::Handle { kind: *kind, serial: *serial, id: *id },
            Value::Cmd(i) => Value::Cmd(*i),
            Value::KeptCmd(c) => Value::KeptCmd(c.clone()),
            Value::Def { kind, id } => Value::Def { kind: *kind, id: *id },
            Value::Mem { kind, run, id } => Value::Mem { kind: *kind, run: *run, id: *id },
            Value::Req(r) => Value::Req(r.clone()),
        }
    }
}

impl<P> std::fmt::Debug for Value<P> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Value::Undef => write!(f, "undefined"),
            Value::Null => write!(f, "null"),
            Value::Bool(b) => write!(f, "{b}"),
            Value::Num(n) => write!(f, "{n}"),
            Value::Lit(s) => write!(f, "lit#{s}"),
            Value::Sym { set, id } => write!(f, "{}#{id}", set.name()),
            Value::Text { off, len } => write!(f, "text@{off}+{len}"),
            Value::Kept(s) => write!(f, "{s:?}"),
            Value::List(i) => write!(f, "list@{i}"),
            Value::Obj(o) => write!(f, "obj#{}", o.serial),
            Value::Handle { kind, id, .. } => write!(f, "handle {kind}:{id}"),
            Value::Cmd(i) => write!(f, "cmd@{i}"),
            Value::KeptCmd(c) => write!(f, "cmd#{}", c.serial),
            Value::Def { kind, id } => write!(f, "def {kind}:{id}"),
            Value::Tick(t, _) => write!(f, "tick {t}"),
            Value::Mem { kind, id, .. } => write!(f, "memory {kind}:{id}"),
            Value::Req(_) => write!(f, "request"),
        }
    }
}

/// A list a tick made or read from the program: its items `len` from `off` in the heap's lists, or in the program's
/// pool where `pool`; once it has a home (obj.rs), there.
pub(crate) struct ListRec<P> {
    pub serial: u32,
    /// How deep lists nest in it as it was made, itself 1.
    pub depth: u8,
    pub pool: bool,
    pub off: u32,
    pub len: u32,
    pub home: Option<Rc<Obj<P>>>,
}

/// Where in the code: a span of a file of the program, by its index.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Site {
    pub at: u32,
    pub end: u32,
    pub file: u32,
}

/// A call running: its call expression, and the code it was made in.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Frame {
    pub call: u32,
    pub file: u32,
    /// The frame it was called from; NONE for onTick's code.
    pub parent: u32,
}

/// The functions running when a command was made: a tick's frame, or kept, outermost first.
pub(crate) enum Stack {
    Frame(u32),
    Kept(Box<[Frame]>),
    /// Kept by a bot of a program edited since: the calls as they were, no calls of the program running.
    Carried(Box<[Carried]>),
}

/// A call that was running when a command was made, in a program edited since: the function's name and index then,
/// and where it was called.
#[derive(Clone)]
pub(crate) struct Carried {
    pub name: Rc<str>,
    pub f: u32,
    pub site: Site,
}

/// A command made: its packet, and what the trace says of it.
pub struct CmdRec<P> {
    pub(crate) serial: u32,
    pub(crate) cmd: Command,
    pub(crate) idle: bool,
    pub(crate) packet: P,
    pub(crate) why: Value<P>,
    pub(crate) site: Site,
    pub(crate) stack: Stack,
}

/// What a tick makes: text, lists, commands and the calls it ran. Cleared as the next tick starts, its capacity kept,
/// so a bot's tick allocates nothing once its first ticks have grown it.
pub struct Heap<P> {
    pub(crate) text: String,
    pub(crate) recs: Vec<ListRec<P>>,
    pub(crate) lists: Vec<Value<P>>,
    pub(crate) cmds: Vec<CmdRec<P>>,
    pub(crate) frames: Vec<Frame>,
    /// The objects with a home the tick made (obj.rs), for its end: kept or emptied.
    pub(crate) born: Vec<Rc<Obj<P>>>,
    pub(crate) serial: u32,
}

impl<P> Default for Heap<P> {
    fn default() -> Self {
        Heap {
            text: String::new(),
            recs: Vec::new(),
            lists: Vec::new(),
            cmds: Vec::new(),
            frames: Vec::new(),
            born: Vec::new(),
            serial: 0,
        }
    }
}

impl<P> Heap<P> {
    pub(crate) fn clear(&mut self) {
        self.text.clear();
        self.recs.clear();
        self.lists.clear();
        self.cmds.clear();
        self.frames.clear();
    }

    #[inline]
    pub(crate) fn next_serial(&mut self) -> u32 {
        self.serial = self.serial.wrapping_add(1);
        self.serial
    }

    /// The text from `off` to the end, as a value: text just written.
    #[inline]
    pub(crate) fn text_from(&self, off: usize) -> Value<P> {
        Value::Text { off: offset(off), len: offset(self.text.len() - off) }
    }

    /// The list of the items from `off` to the end, as a value: items just pushed.
    #[inline]
    pub(crate) fn list_from(&mut self, off: usize, depth: u8) -> Value<P> {
        let len = offset(self.lists.len() - off);
        self.rec(ListRec { serial: 0, depth, pool: false, off: offset(off), len, home: None })
    }

    /// A list of `len` of the program's literals from `start` in its pool.
    #[inline]
    pub(crate) fn pool_list(&mut self, start: u32, len: u32) -> Value<P> {
        self.rec(ListRec { serial: 0, depth: 1, pool: true, off: start, len, home: None })
    }

    #[inline]
    fn rec(&mut self, mut r: ListRec<P>) -> Value<P> {
        r.serial = self.next_serial();
        self.recs.push(r);
        Value::List(offset(self.recs.len() - 1))
    }
}

/// A heap's offset or length as a value holds it. The caps (api.rs MAX_MADE) keep a tick's heap far below 4 GiB: past
/// it is a bug, not a script's doing.
#[inline]
pub(crate) fn offset(n: usize) -> u32 {
    u32::try_from(n).expect("a tick's heap within its cap")
}

/// The work going through values has spent past the tick's budget.
pub(crate) struct Over;

/// Charges `n` units: Over once the tick's work is past its budget.
#[inline]
pub(crate) fn spend(work: &mut u32, n: u32) -> Result<(), Over> {
    *work = work.saturating_add(n);
    if *work > BUDGET { Err(Over) } else { Ok(()) }
}

/// What text of `s` written, compared or searched costs: a unit per 64 UTF-16 units, counted only for a text long
/// enough to cost one.
#[inline]
pub(crate) fn text_cost(s: &str) -> u32 {
    if s.len() < 1 << TEXT_SHIFT { 0 } else { (utf16_len(s) >> TEXT_SHIFT) as u32 * STEP }
}

/// How deep lists nest in a value as it was made: 0 for no list. An object with a home counts as 1, whatever it holds:
/// what goes through values stops past `MAX_DEPTH` itself.
#[inline]
pub(crate) fn depth_of<P>(heap: &Heap<P>, v: &Value<P>) -> u8 {
    match v {
        Value::List(i) => heap.recs[*i as usize].depth,
        Value::Obj(_) => 1,
        _ => 0,
    }
}

/// What a host is handed to read its arguments and make its answers, and to charge what an answer took beyond its
/// cost (a planner's work).
pub struct Cx<'a, P> {
    pub(crate) heap: &'a mut Heap<P>,
    pub(crate) prog: &'a Program,
    /// The units the tick has left.
    pub(crate) left: u32,
    /// The units the host charged.
    pub(crate) work: u32,
    /// The fault the host gave, the first alone.
    pub(crate) fault: Option<String>,
    /// The values of the templates given in place as a command's lines (`LineArg`), side by side.
    pub(crate) holes: &'a [Value<P>],
    /// A command's arguments that are templates given in place (`Cx::line_onto`), at most two.
    pub(crate) lines: [Option<LineArg>; 2],
}

/// A command's argument that is a template given in place, `bot.packet.chat(`…${x}…`)`: argument `arg`, its fixed
/// parts the program's (`head`, then `len` of `Program::parts` from `parts`), its values `Cx::holes` from `at`, each a
/// text, a number, a flag, null or undefined (any other shown as text before).
#[derive(Clone, Copy)]
pub(crate) struct LineArg {
    pub(crate) arg: u8,
    pub(crate) head: u32,
    pub(crate) parts: u32,
    pub(crate) len: u32,
    pub(crate) at: u32,
}

/// Values read: a tick's, or a bot's state between ticks (`Machine::vals`).
pub struct Vals<'a, P> {
    pub(crate) heap: &'a Heap<P>,
    pub(crate) prog: &'a Program,
}

impl<'a, P: Clone> Vals<'a, P> {
    /// A text's content; None for a value that is not text.
    pub fn str<'v>(&'v self, v: &'v Value<P>) -> Option<&'v str> {
        str_of(self.prog, self.heap, v)
    }

    /// A script's object's field by its name; None for a value that is no object, or has no such field.
    pub fn field(&self, v: &Value<P>, name: &str) -> Option<Value<P>> {
        let Value::Obj(o) = v else { return None };
        let data = o.data.borrow();
        let Data::Coll(c) = &*data else { return None };
        if !c.obj {
            return None;
        }
        (0..c.keys.len())
            .find(|&i| !c.dead[i] && str_of(self.prog, self.heap, &c.keys[i]) == Some(name))
            .map(|i| c.vals[i].clone())
    }

    /// A list's length; None for a value that is not a list.
    pub fn len(&self, v: &Value<P>) -> Option<usize> {
        list_len(self.heap, v)
    }

    /// A list's item.
    pub fn item(&self, v: &Value<P>, i: usize) -> Value<P> {
        list_item(self.prog, self.heap, v, i)
    }

    /// A Set's keys, or a Map's `[key, value]` entries' keys and values after each other, in order; None for a value
    /// that is neither: whether it is a Map, and them.
    pub fn entries(&self, v: &Value<P>) -> Option<(bool, Vec<Value<P>>)> {
        let Value::Obj(o) = v else { return None };
        let data = o.data.borrow();
        let Data::Coll(c) = &*data else { return None };
        if c.obj {
            return None;
        }
        let mut out = Vec::with_capacity(c.live * if c.map { 2 } else { 1 });
        for i in (0..c.keys.len()).filter(|&i| !c.dead[i]) {
            out.push(c.keys[i].clone());
            if c.map {
                out.push(c.vals[i].clone());
            }
        }
        Some((c.map, out))
    }

    /// A script's object's fields, each its name and value, in JavaScript's order; None for a value that is none.
    pub fn fields(&self, v: &Value<P>) -> Option<Vec<(String, Value<P>)>> {
        let Value::Obj(o) = v else { return None };
        let data = o.data.borrow();
        let Data::Coll(c) = &*data else { return None };
        if !c.obj {
            return None;
        }
        let name = |i: usize| str_of(self.prog, self.heap, &c.keys[i]).unwrap_or("").to_owned();
        let mut order: Vec<usize> = (0..c.keys.len()).filter(|&i| !c.dead[i]).collect();
        order.sort_by_key(|&i| (crate::shape::index_of(&name(i)).map_or(u64::MAX, u64::from), i));
        Some(order.into_iter().map(|i| (name(i), c.vals[i].clone())).collect())
    }

    /// A command's name and packet; None for a value that is not a command.
    pub fn cmd<'v>(&'v self, v: &'v Value<P>) -> Option<(Command, &'v P)> {
        cmd_of(self.heap, v).map(|c| (c.cmd, &c.packet))
    }

    /// A command as it was made; None for a value that is not a command.
    pub fn command<'v>(&'v self, v: &'v Value<P>) -> Option<Cmd<'v, P>> {
        let c = cmd_of(self.heap, v)?;
        Some(Cmd {
            cmd: c.cmd,
            packet: &c.packet,
            why: str_of(self.prog, self.heap, &c.why).unwrap_or(""),
            site: c.site,
        })
    }
}

/// A command a script holds: its packet, what it does as the trace says it, and where it was made.
pub struct Cmd<'v, P> {
    pub cmd: Command,
    pub packet: &'v P,
    pub why: &'v str,
    pub site: Site,
}

impl<'a, P: Clone> Cx<'a, P> {
    pub(crate) fn new(heap: &'a mut Heap<P>, prog: &'a Program, left: u32) -> Self {
        Cx { heap, prog, left, work: 0, fault: None, holes: &[], lines: [None; 2] }
    }

    /// Argument `i` of `a` as a line a command sends, written onto `out`: a text as it is; a template given in place,
    /// its fixed parts and values written straight from the program and the values, as the template shows them, with
    /// no text made between. False for an argument that is neither, `out` as it was.
    pub fn line_onto(&self, a: &[Value<P>], i: usize, out: &mut String) -> bool {
        if let Some(t) = self.lines.iter().flatten().find(|t| t.arg as usize == i) {
            out.push_str(self.prog.str(t.head));
            for k in 0..t.len {
                match &self.holes[(t.at + k) as usize] {
                    Value::Undef => out.push_str("undefined"),
                    Value::Null => out.push_str("null"),
                    Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
                    Value::Num(n) | Value::Tick(n, _) => crate::text::js_num(out, *n),
                    v => out.push_str(str_of(self.prog, self.heap, v).expect("a template's value shown before")),
                }
                out.push_str(self.prog.str(self.prog.parts[(t.parts + k) as usize].1));
            }
            return true;
        }
        match a.get(i).and_then(|v| str_of(self.prog, self.heap, v)) {
            Some(s) => {
                out.push_str(s);
                true
            }
            None => false,
        }
    }

    /// The work the tick has left, in units (api.rs): what a planner may spend on this answer, less what it charged.
    pub fn left(&self) -> u32 {
        self.left.saturating_sub(self.work)
    }

    /// Charges work this answer took beyond its cost, in units: a planner's, as it counts it. Past the tick's budget,
    /// the script faults when the answer returns.
    pub fn charge(&mut self, units: u32) {
        self.work = self.work.saturating_add(units);
    }

    /// The script faults with `message` when the answer returns, before what it charged: the first such alone. As
    /// `Made::Fault` for a command, for a fact: a rule of the host's the script broke.
    pub fn fault(&mut self, message: &str) {
        if self.fault.is_none() {
            self.fault = Some(message.to_owned());
        }
    }

    pub fn vals(&self) -> Vals<'_, P> {
        Vals { heap: self.heap, prog: self.prog }
    }

    /// A text's content; None for a value that is not text.
    pub fn str<'v>(&'v self, v: &'v Value<P>) -> Option<&'v str> {
        str_of(self.prog, self.heap, v)
    }

    /// A list's length; None for a value that is not a list.
    pub fn len(&self, v: &Value<P>) -> Option<usize> {
        list_len(self.heap, v)
    }

    /// A list's item.
    pub fn item(&self, v: &Value<P>, i: usize) -> Value<P> {
        list_item(self.prog, self.heap, v, i)
    }

    /// New text.
    pub fn text(&mut self, s: &str) -> Value<P> {
        let off = self.heap.text.len();
        self.heap.text.push_str(s);
        self.heap.text_from(off)
    }

    /// A new handle, on something the host knows by `kind` and `id`.
    pub fn handle(&mut self, kind: u8, id: u64) -> Value<P> {
        Value::Handle { kind, serial: self.heap.next_serial(), id }
    }

    /// Where the next list's items start: push them with `push_item`, then make the list with `list_from`.
    pub fn list_start(&self) -> usize {
        self.heap.lists.len()
    }

    pub fn push_item(&mut self, v: Value<P>) {
        self.heap.lists.push(v);
    }

    /// The list of the items pushed since `start`.
    pub fn list_from(&mut self, start: usize) -> Value<P> {
        let heap = &*self.heap;
        let depth = heap.lists[start..].iter().map(|v| depth_of(heap, v)).max().unwrap_or(0).saturating_add(1);
        self.heap.list_from(start, depth)
    }
}

#[inline]
pub(crate) fn str_of<'v, P>(prog: &'v Program, heap: &'v Heap<P>, v: &'v Value<P>) -> Option<&'v str> {
    match v {
        Value::Lit(s) => Some(prog.str(*s)),
        Value::Sym { set, id } => Some(set.text(*id)),
        Value::Text { off, len } => Some(&heap.text[*off as usize..(*off + *len) as usize]),
        Value::Kept(s) => Some(s.as_str()),
        _ => None,
    }
}

#[inline]
pub(crate) fn list_len<P>(heap: &Heap<P>, v: &Value<P>) -> Option<usize> {
    match v {
        Value::List(i) => {
            let r = &heap.recs[*i as usize];
            match &r.home {
                None => Some(r.len as usize),
                Some(o) => home_len(o),
            }
        }
        Value::Obj(o) => home_len(o),
        _ => None,
    }
}

#[inline]
fn home_len<P>(o: &Obj<P>) -> Option<usize> {
    match &*o.data.borrow() {
        Data::List(items) => Some(items.len()),
        Data::Coll(_) => None,
    }
}

/// A list's items: in the program's pool, in the heap, or in its home.
pub(crate) enum Items<'v, P> {
    Pool(&'v [ConstVal]),
    Heap(&'v [Value<P>]),
    Home(std::cell::Ref<'v, Data<P>>),
}

impl<P: Clone> Items<'_, P> {
    #[inline]
    pub(crate) fn len(&self) -> usize {
        match self {
            Items::Pool(c) => c.len(),
            Items::Heap(v) => v.len(),
            Items::Home(d) => match &**d {
                Data::List(items) => items.len(),
                Data::Coll(_) => 0,
            },
        }
    }

    #[inline]
    pub(crate) fn get(&self, i: usize) -> Value<P> {
        match self {
            Items::Pool(c) => const_value(c[i]),
            Items::Heap(v) => v[i].clone(),
            Items::Home(d) => match &**d {
                Data::List(items) => items[i].clone(),
                Data::Coll(_) => Value::Undef,
            },
        }
    }

    /// Them pushed onto `out`.
    pub(crate) fn onto(&self, out: &mut Vec<Value<P>>) {
        match self {
            Items::Pool(c) => out.extend(c.iter().map(|c| const_value(*c))),
            Items::Heap(v) => out.extend_from_slice(v),
            Items::Home(d) => {
                if let Data::List(items) = &**d {
                    out.extend(items.iter().cloned())
                }
            }
        }
    }
}

/// A list's items; None for a value that is not a list.
#[inline]
pub(crate) fn items_of<'v, P>(prog: &'v Program, heap: &'v Heap<P>, v: &'v Value<P>) -> Option<Items<'v, P>> {
    let o = match v {
        Value::List(i) => {
            let r = &heap.recs[*i as usize];
            match &r.home {
                None => {
                    let (off, len) = (r.off as usize, r.len as usize);
                    return Some(if r.pool {
                        Items::Pool(&prog.pool[off..off + len])
                    } else {
                        Items::Heap(&heap.lists[off..off + len])
                    });
                }
                Some(o) => o,
            }
        }
        Value::Obj(o) => o,
        _ => return None,
    };
    let data = o.data.borrow();
    match &*data {
        Data::List(_) => Some(Items::Home(data)),
        Data::Coll(_) => None,
    }
}

#[inline]
pub(crate) fn const_value<P>(c: ConstVal) -> Value<P> {
    match c {
        ConstVal::Num(n) => Value::Num(n),
        ConstVal::Str(s) => Value::Lit(s),
        ConstVal::Sym(set, id) => Value::Sym { set, id },
        ConstVal::Bool(b) => Value::Bool(b),
    }
}

/// A list's item `i`, within its length.
#[inline]
pub(crate) fn list_item<P: Clone>(prog: &Program, heap: &Heap<P>, v: &Value<P>, i: usize) -> Value<P> {
    match items_of(prog, heap, v) {
        Some(items) if i < items.len() => items.get(i),
        _ => Value::Undef,
    }
}

/// Where `x` first is in the list `v`, as `same` finds it item by item: `includes` with `zero`, `indexOf` without.
pub(crate) fn position<P: Clone>(
    prog: &Program,
    heap: &Heap<P>,
    v: &Value<P>,
    x: &Value<P>,
    zero: bool,
) -> Option<usize> {
    match items_of(prog, heap, v)? {
        Items::Pool(items) => match *x {
            Value::Num(y) => items.iter().position(|c| matches!(*c, ConstVal::Num(n) if same_num(n, y, zero))),
            _ => items.iter().position(|c| same(prog, heap, &const_value(*c), x, zero)),
        },
        Items::Heap(items) => find(prog, heap, items, x, zero),
        Items::Home(d) => match &*d {
            Data::List(items) => {
                let (a, b) = items.as_slices();
                find(prog, heap, a, x, zero).or_else(|| find(prog, heap, b, x, zero).map(|k| a.len() + k))
            }
            Data::Coll(_) => None,
        },
    }
}

#[inline]
fn same_num(a: f64, b: f64, zero: bool) -> bool {
    a == b || (zero && a.is_nan() && b.is_nan())
}

/// `position` in items of the heap's or kept: a number, a def or text sought by what alone can be the same as it.
fn find<P>(prog: &Program, heap: &Heap<P>, items: &[Value<P>], x: &Value<P>, zero: bool) -> Option<usize> {
    match *x {
        Value::Num(y) => items.iter().position(|v| matches!(*v, Value::Num(n) if same_num(n, y, zero))),
        Value::Def { kind, id } => {
            items.iter().position(|v| matches!(*v, Value::Def { kind: k, id: i } if k == kind && i == id))
        }
        Value::Sym { set, id } => items.iter().position(|v| match *v {
            Value::Sym { set: s, id: i } if s == set => i == id,
            _ => str_of(prog, heap, v) == Some(set.text(id)),
        }),
        Value::Lit(_) | Value::Text { .. } | Value::Kept(_) => {
            let s = str_of(prog, heap, x).expect("text");
            items.iter().position(|v| str_of(prog, heap, v) == Some(s))
        }
        _ => items.iter().position(|v| same(prog, heap, v, x, zero)),
    }
}

/// What makes an object itself: its serial; None for a value that is not an object.
#[inline]
pub(crate) fn serial_of<P>(heap: &Heap<P>, v: &Value<P>) -> Option<u32> {
    match v {
        Value::List(i) => Some(heap.recs[*i as usize].serial),
        Value::Obj(o) => Some(o.serial),
        Value::Handle { serial, .. } => Some(*serial),
        Value::Cmd(i) => Some(heap.cmds[*i as usize].serial),
        Value::KeptCmd(c) => Some(c.serial),
        _ => None,
    }
}

/// A command's record, made this tick or kept.
#[inline]
pub(crate) fn cmd_of<'v, P>(heap: &'v Heap<P>, v: &'v Value<P>) -> Option<&'v CmdRec<P>> {
    match v {
        Value::Cmd(i) => Some(&heap.cmds[*i as usize]),
        Value::KeptCmd(c) => Some(c),
        _ => None,
    }
}

/// `a === b`; with `zero` JavaScript's SameValueZero instead (`includes`): NaN is NaN.
pub(crate) fn same<P>(prog: &Program, heap: &Heap<P>, a: &Value<P>, b: &Value<P>, zero: bool) -> bool {
    match (a, b) {
        (Value::Num(x), Value::Num(y)) => x == y || (zero && x.is_nan() && y.is_nan()),
        (Value::Tick(x, _), Value::Tick(y, _)) => x == y,
        (Value::Bool(x), Value::Bool(y)) => x == y,
        (Value::Undef, Value::Undef) | (Value::Null, Value::Null) => true,
        (Value::Lit(x), Value::Lit(y)) => x == y || prog.str(*x) == prog.str(*y),
        (Value::Sym { set: s, id: i }, Value::Sym { set: t, id: j }) if s == t => i == j,
        (Value::Def { kind: k, id: i }, Value::Def { kind: l, id: j }) => k == l && i == j,
        (Value::Mem { kind: k, run: r, id: i }, Value::Mem { kind: l, run: s, id: j }) => k == l && r == s && i == j,
        (Value::Req(x), Value::Req(y)) => Rc::ptr_eq(x, y),
        _ => {
            if let (Some(x), Some(y)) = (str_of(prog, heap, a), str_of(prog, heap, b)) {
                return x == y;
            }
            match (serial_of(heap, a), serial_of(heap, b)) {
                (Some(x), Some(y)) => x == y && is_object(a) == is_object(b) && is_cmd(a) == is_cmd(b),
                _ => false,
            }
        }
    }
}

/// A list, Set or Map: what has a serial of the bot's own besides things seen and commands.
#[inline]
fn is_object<P>(v: &Value<P>) -> bool {
    matches!(v, Value::List(_) | Value::Obj(_))
}

#[inline]
fn is_cmd<P>(v: &Value<P>) -> bool {
    matches!(v, Value::Cmd(_) | Value::KeptCmd(_))
}

/// As `if` reads a value: lists, handles and commands are objects, so always true; null and undefined are false.
#[inline]
pub(crate) fn truthy<P>(prog: &Program, v: &Value<P>) -> bool {
    match v {
        Value::Undef | Value::Null => false,
        Value::Bool(b) => *b,
        Value::Num(n) => *n != 0.0 && !n.is_nan(),
        Value::Lit(s) => !prog.str(*s).is_empty(),
        Value::Sym { set, id } => !set.text(*id).is_empty(),
        Value::Text { len, .. } => *len > 0,
        Value::Kept(s) => !s.is_empty(),
        _ => true,
    }
}

/// The functions running when a tick's frame `f` was made, outermost first.
pub(crate) fn frames_of(frames: &[Frame], mut f: u32, out: &mut Vec<Frame>) {
    let start = out.len();
    while f != crate::program::NONE {
        let fr = frames[f as usize];
        out.push(fr);
        f = fr.parent;
    }
    out[start..].reverse();
}

/// The bytes a value holds beyond its own 16: what kept text, lists and commands take of the allocator.
/// An object's own: its record, items and index, not the objects it holds.
pub(crate) fn kept_bytes<P>(v: &Value<P>) -> usize {
    use std::mem::size_of;
    match v {
        Value::Kept(s) => 16 + std::mem::size_of::<String>() + s.capacity(),
        Value::Obj(o) => {
            16 + size_of::<Obj<P>>()
                + match &*o.data.borrow() {
                    Data::List(items) => {
                        items.capacity() * size_of::<Value<P>>()
                            + items.iter().filter(|x| !matches!(x, Value::Obj(_))).map(kept_bytes).sum::<usize>()
                    }
                    Data::Coll(c) => {
                        (c.keys.capacity() + c.vals.capacity()) * size_of::<Value<P>>()
                            + c.dead.capacity()
                            + c.table.capacity() * 8
                            + c.keys
                                .iter()
                                .chain(&c.vals)
                                .filter(|x| !matches!(x, Value::Obj(_)))
                                .map(kept_bytes)
                                .sum::<usize>()
                    }
                }
        }
        Value::Req(r) => 16 + size_of::<crate::mem::ReqCell>() + r.holds as usize,
        Value::KeptCmd(c) => {
            16 + size_of::<CmdRec<P>>()
                + kept_bytes(&c.why)
                + match &c.stack {
                    Stack::Kept(s) => s.len() * size_of::<Frame>(),
                    Stack::Carried(s) => s.len() * size_of::<Carried>() + s.iter().map(|c| c.name.len()).sum::<usize>(),
                    Stack::Frame(_) => 0,
                }
        }
        _ => 0,
    }
}
