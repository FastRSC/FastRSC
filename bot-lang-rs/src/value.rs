//! A script's values. A value is 16 bytes and never allocates while a tick runs: text, lists and commands made in a
//! tick live in the tick's `Heap`, cleared when the next starts; a program's literals are its own. Only what a tick
//! writes to a top-level variable outlives it, and is moved to the allocator then ("kept").
//!
//! Lists, things seen and commands are objects in JavaScript: each made is a new one, equal (`==`) only to itself. Each
//! carries a serial for that, unique within a bot, whether it lives in a tick or is kept. A def is one value per def,
//! equal by its kind and id.

use crate::api::Command;
use crate::program::{ConstVal, Program};
use std::rc::Rc;

pub enum Value<P> {
    Undef,
    Null,
    Bool(bool),
    Num(f64),
    /// The program's text: a literal.
    Lit(u32),
    /// Text made this tick, in the heap.
    Text {
        off: u32,
        len: u32,
    },
    Kept(Rc<String>),
    /// A list of the program's literals: its items in the program's pool.
    ConstList {
        start: u32,
        len: u32,
        serial: u32,
    },
    /// A list made this tick: its items in the heap.
    List {
        off: u32,
        len: u32,
        serial: u32,
    },
    KeptList(Rc<KeptList<P>>),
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
}

impl<P> Clone for Value<P> {
    #[inline]
    fn clone(&self) -> Self {
        match self {
            Value::Undef => Value::Undef,
            Value::Null => Value::Null,
            Value::Bool(b) => Value::Bool(*b),
            Value::Num(n) => Value::Num(*n),
            Value::Lit(s) => Value::Lit(*s),
            Value::Text { off, len } => Value::Text { off: *off, len: *len },
            Value::Kept(s) => Value::Kept(s.clone()),
            Value::ConstList { start, len, serial } => Value::ConstList { start: *start, len: *len, serial: *serial },
            Value::List { off, len, serial } => Value::List { off: *off, len: *len, serial: *serial },
            Value::KeptList(l) => Value::KeptList(l.clone()),
            Value::Handle { kind, serial, id } => Value::Handle { kind: *kind, serial: *serial, id: *id },
            Value::Cmd(i) => Value::Cmd(*i),
            Value::KeptCmd(c) => Value::KeptCmd(c.clone()),
            Value::Def { kind, id } => Value::Def { kind: *kind, id: *id },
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
            Value::Text { off, len } => write!(f, "text@{off}+{len}"),
            Value::Kept(s) => write!(f, "{s:?}"),
            Value::ConstList { serial, .. } | Value::List { serial, .. } => write!(f, "list#{serial}"),
            Value::KeptList(l) => write!(f, "list#{}", l.serial),
            Value::Handle { kind, id, .. } => write!(f, "handle {kind}:{id}"),
            Value::Cmd(i) => write!(f, "cmd@{i}"),
            Value::KeptCmd(c) => write!(f, "cmd#{}", c.serial),
            Value::Def { kind, id } => write!(f, "def {kind}:{id}"),
        }
    }
}

pub struct KeptList<P> {
    pub(crate) serial: u32,
    pub(crate) items: Box<[Value<P>]>,
}

/// Where in the code: in the library's source (`lib`) or the script's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Site {
    pub at: u32,
    pub end: u32,
    pub lib: bool,
}

/// A call running: its call expression, and the code it was made in.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Frame {
    pub call: u32,
    pub lib: bool,
    /// The frame it was called from; NONE for onTick's code.
    pub parent: u32,
}

/// The functions running when a command was made: a tick's frame, or kept, outermost first.
pub(crate) enum Stack {
    Frame(u32),
    Kept(Box<[Frame]>),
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
    pub(crate) lists: Vec<Value<P>>,
    pub(crate) cmds: Vec<CmdRec<P>>,
    pub(crate) frames: Vec<Frame>,
    pub(crate) serial: u32,
}

impl<P> Default for Heap<P> {
    fn default() -> Self {
        Heap { text: String::new(), lists: Vec::new(), cmds: Vec::new(), frames: Vec::new(), serial: 0 }
    }
}

impl<P> Heap<P> {
    pub(crate) fn clear(&mut self) {
        self.text.clear();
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
        Value::Text { off: off as u32, len: (self.text.len() - off) as u32 }
    }
}

/// What a host is handed to read its arguments and make its answers.
pub struct Cx<'a, P> {
    pub(crate) heap: &'a mut Heap<P>,
    pub(crate) prog: &'a Program,
}

/// Values read: a tick's, or a bot's state between ticks (`Machine::vals`).
pub struct Vals<'a, P> {
    pub(crate) heap: &'a Heap<P>,
    pub(crate) prog: &'a Program,
}

impl<'a, P> Vals<'a, P> {
    /// A text's content; None for a value that is not text.
    pub fn str<'v>(&'v self, v: &'v Value<P>) -> Option<&'v str> {
        str_of(self.prog, self.heap, v)
    }

    /// A list's length; None for a value that is not a list.
    pub fn len(&self, v: &Value<P>) -> Option<usize> {
        list_len(v)
    }

    /// A list's item.
    pub fn item(&self, v: &Value<P>, i: usize) -> Value<P> {
        list_item(self.prog, self.heap, v, i)
    }

    /// A command's name and packet; None for a value that is not a command.
    pub fn cmd<'v>(&'v self, v: &'v Value<P>) -> Option<(Command, &'v P)> {
        cmd_of(self.heap, v).map(|c| (c.cmd, &c.packet))
    }
}

impl<'a, P> Cx<'a, P> {
    pub fn vals(&self) -> Vals<'_, P> {
        Vals { heap: self.heap, prog: self.prog }
    }

    /// A text's content; None for a value that is not text.
    pub fn str<'v>(&'v self, v: &'v Value<P>) -> Option<&'v str> {
        str_of(self.prog, self.heap, v)
    }

    /// A list's length; None for a value that is not a list.
    pub fn len(&self, v: &Value<P>) -> Option<usize> {
        list_len(v)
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
        let len = (self.heap.lists.len() - start) as u32;
        Value::List { off: start as u32, len, serial: self.heap.next_serial() }
    }
}

#[inline]
pub(crate) fn str_of<'v, P>(prog: &'v Program, heap: &'v Heap<P>, v: &'v Value<P>) -> Option<&'v str> {
    match v {
        Value::Lit(s) => Some(prog.str(*s)),
        Value::Text { off, len } => Some(&heap.text[*off as usize..(*off + *len) as usize]),
        Value::Kept(s) => Some(s.as_str()),
        _ => None,
    }
}

#[inline]
pub(crate) fn list_len<P>(v: &Value<P>) -> Option<usize> {
    match v {
        Value::ConstList { len, .. } | Value::List { len, .. } => Some(*len as usize),
        Value::KeptList(l) => Some(l.items.len()),
        _ => None,
    }
}

#[inline]
pub(crate) fn const_value<P>(c: ConstVal) -> Value<P> {
    match c {
        ConstVal::Num(n) => Value::Num(n),
        ConstVal::Str(s) => Value::Lit(s),
        ConstVal::Bool(b) => Value::Bool(b),
    }
}

/// A list's item `i`, within its length.
#[inline]
pub(crate) fn list_item<P>(prog: &Program, heap: &Heap<P>, v: &Value<P>, i: usize) -> Value<P> {
    match v {
        Value::ConstList { start, .. } => const_value(prog.pool[*start as usize + i]),
        Value::List { off, .. } => heap.lists[*off as usize + i].clone(),
        Value::KeptList(l) => l.items[i].clone(),
        _ => Value::Undef,
    }
}

/// What makes an object itself: its serial; None for a value that is not an object.
#[inline]
pub(crate) fn serial_of<P>(heap: &Heap<P>, v: &Value<P>) -> Option<u32> {
    match v {
        Value::ConstList { serial, .. } | Value::List { serial, .. } | Value::Handle { serial, .. } => Some(*serial),
        Value::KeptList(l) => Some(l.serial),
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
        (Value::Bool(x), Value::Bool(y)) => x == y,
        (Value::Undef, Value::Undef) | (Value::Null, Value::Null) => true,
        (Value::Lit(x), Value::Lit(y)) => x == y || prog.str(*x) == prog.str(*y),
        (Value::Def { kind: k, id: i }, Value::Def { kind: l, id: j }) => k == l && i == j,
        _ => {
            if let (Some(x), Some(y)) = (str_of(prog, heap, a), str_of(prog, heap, b)) {
                return x == y;
            }
            match (serial_of(heap, a), serial_of(heap, b)) {
                (Some(x), Some(y)) => x == y && is_list(a) == is_list(b) && is_cmd(a) == is_cmd(b),
                _ => false,
            }
        }
    }
}

#[inline]
fn is_list<P>(v: &Value<P>) -> bool {
    matches!(v, Value::ConstList { .. } | Value::List { .. } | Value::KeptList(_))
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

impl<P: Clone> Heap<P> {
    /// A value as it outlives the tick: what it holds of the heap's, moved to the allocator.
    pub(crate) fn keep(&self, v: &Value<P>) -> Value<P> {
        match v {
            Value::Text { off, len } => {
                Value::Kept(Rc::new(self.text[*off as usize..(*off + *len) as usize].to_owned()))
            }
            Value::List { off, len, serial } => Value::KeptList(Rc::new(KeptList {
                serial: *serial,
                items: self.lists[*off as usize..(*off + *len) as usize].iter().map(|x| self.keep(x)).collect(),
            })),
            Value::Cmd(i) => {
                let c = &self.cmds[*i as usize];
                let stack = match &c.stack {
                    Stack::Frame(f) => {
                        let mut out = Vec::new();
                        frames_of(&self.frames, *f, &mut out);
                        out.into_boxed_slice()
                    }
                    Stack::Kept(s) => s.clone(),
                };
                Value::KeptCmd(Rc::new(CmdRec {
                    serial: c.serial,
                    cmd: c.cmd,
                    idle: c.idle,
                    packet: c.packet.clone(),
                    why: self.keep(&c.why),
                    site: c.site,
                    stack: Stack::Kept(stack),
                }))
            }
            v => v.clone(),
        }
    }
}

/// The bytes a value holds beyond its own 16: what kept text, lists and commands take of the allocator.
pub(crate) fn kept_bytes<P>(v: &Value<P>) -> usize {
    use std::mem::size_of;
    match v {
        Value::Kept(s) => 16 + std::mem::size_of::<String>() + s.capacity(),
        Value::KeptList(l) => {
            16 + 8 + l.items.len() * size_of::<Value<P>>() + l.items.iter().map(kept_bytes).sum::<usize>()
        }
        Value::KeptCmd(c) => {
            16 + size_of::<CmdRec<P>>()
                + kept_bytes(&c.why)
                + match &c.stack {
                    Stack::Kept(s) => s.len() * size_of::<Frame>(),
                    Stack::Frame(_) => 0,
                }
        }
        _ => 0,
    }
}
