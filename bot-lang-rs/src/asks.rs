//! The facts a bot asks of the host in a run, each question once: its answer kept, so that asked again in the run it
//! is answered again for its repeat price (api.rs `ask_again_cost`), no call made; and kept past the run, with what each
//! answer was read from, so that the skip gate can ask again those whose inputs changed (`Machine::recheck`).
//!
//! A question is its call (a fact of `bot`, of a handle, or one compared with a number), its name and its arguments,
//! written as words: numbers by their bits, a fixed set's names (sets.rs) by their set and id, other texts by their
//! bytes, handles by their kind and id, lists item by item. An answer is written the same way. Arguments or answers of
//! another kind (a Set, a Map, an object, a command) are kept by none: such a question is asked of the host each time,
//! and the gate cannot ask it again.

use crate::api::{AGAIN_ARG, AGAIN_TEXT, CompareOp, Name};
use crate::program::Program;
use crate::sets::Set;
use crate::value::{Cx, Heap, Value, list_item, list_len, str_of};

/// The questions a run keeps at most: past them, each is asked of the host as if new, and the gate does not skip on
/// asking again.
pub const MAX_ASKS: usize = 64;
const _: () = assert!(MAX_ASKS <= u64::BITS as usize, "`Asks::used` a bit each");

/// The words the kept questions and answers take at most, together: past them as past `MAX_ASKS`.
pub const MAX_ASK_WORDS: usize = 2048;

/// The inputs the kept answers were read from at most, together.
pub const MAX_ASK_INPUTS: usize = 256;

/// The index's slots: twice `MAX_ASKS`, a power of two.
const SLOTS: usize = 2 * MAX_ASKS;

/// The slots a question is looked for in, from its hash's: a question with none free among them is not kept. However
/// its arguments are chosen to collide, finding one compares it with no more questions than this.
const PROBES: usize = 8;

/// A question's call: a fact of `bot`, of a handle, or a fact compared with a number by the host (`Host::compare`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Call {
    Bot,
    Member { kind: u8, id: u64 },
    Compare { on: Option<(u8, u64)>, op: CompareOp, rhs: f64 },
}

impl Call {
    /// The handle the fact is of.
    pub fn on(self) -> Option<(u8, u64)> {
        match self {
            Call::Bot => None,
            Call::Member { kind, id } => Some((kind, id)),
            Call::Compare { on, .. } => on,
        }
    }
}

/// A question kept, its words and its answer's in `Asks::words`, its inputs in `Asks::inputs`.
#[derive(Clone, Debug)]
struct Entry {
    hash: u64,
    call: Call,
    name: Name,
    /// Whether it was given arguments (`bot.f()` against `bot.f`).
    has: bool,
    q: (u32, u32),
    a: (u32, u32),
    i: (u32, u32),
}

/// A run's questions, each once, in the order first asked.
#[derive(Clone, Debug)]
pub struct Asks {
    entries: Vec<Entry>,
    words: Vec<u64>,
    inputs: Vec<(u64, u64)>,
    /// Each slot an entry's place plus one, 0 for none, probed in order from its question's hash.
    index: [u16; SLOTS],
    /// The entries in the order the run first asked them, and which of them it has.
    order: Vec<u16>,
    used: u64,
    /// A question went unkept: past the caps, or of arguments or an answer no words write.
    pub missed: bool,
}

impl Default for Asks {
    fn default() -> Self {
        Asks {
            entries: Vec::new(),
            words: Vec::new(),
            inputs: Vec::new(),
            index: [0; SLOTS],
            order: Vec::new(),
            used: 0,
            missed: false,
        }
    }
}

/// A question being asked: written at the end of `Asks::words` until it is kept or dropped.
#[derive(Clone, Copy, Debug)]
pub struct Asking {
    hash: u64,
    slot: usize,
    q: (u32, u32),
    call: Call,
    name: Name,
    has: bool,
}

/// What a question finds among the run's: asked before (its place), new, or one no words write.
#[derive(Clone, Copy, Debug)]
pub enum Found {
    Again(usize),
    New(Asking),
    Unkept,
}

const K: u64 = 0x517c_c1b7_2722_0a95;

#[inline]
fn fold(h: u64, w: u64) -> u64 {
    (h.rotate_left(5) ^ w).wrapping_mul(K)
}

#[inline]
fn finish(h: u64) -> u64 {
    let h = (h ^ h >> 33).wrapping_mul(0xff51_afd7_ed55_8ccd);
    h ^ h >> 33
}

// A value's words: its tag in the low byte of the first, then what it holds.
const UNDEF: u64 = 0;
const NULL: u64 = 1;
const BOOL: u64 = 2;
const NUM: u64 = 3;
const TICK: u64 = 4;
const DEF: u64 = 5;
const HANDLE: u64 = 6;
const TEXT: u64 = 7;
const LIST: u64 = 8;
const SYM: u64 = 9;

/// `v` written onto `out`; false for a value no words write, `out` then as it was.
fn put<P: Clone>(p: &Program, heap: &Heap<P>, v: &Value<P>, out: &mut Vec<u64>) -> bool {
    let start = out.len();
    let ok = put_in(p, heap, v, out);
    if !ok {
        out.truncate(start);
    }
    ok
}

fn put_in<P: Clone>(p: &Program, heap: &Heap<P>, v: &Value<P>, out: &mut Vec<u64>) -> bool {
    if out.len() > MAX_ASK_WORDS {
        return false;
    }
    if let Value::Sym { set, id } = *v {
        out.push(SYM | (set as u64) << 8 | (id as u64) << 16);
        return true;
    }
    if let Some(s) = str_of(p, heap, v) {
        let b = s.as_bytes();
        out.push(TEXT | (b.len() as u64) << 8);
        let (words, rest) = b.as_chunks::<8>();
        out.extend(words.iter().map(|w| u64::from_le_bytes(*w)));
        if !rest.is_empty() {
            let mut w = [0u8; 8];
            w[..rest.len()].copy_from_slice(rest);
            out.push(u64::from_le_bytes(w));
        }
        return true;
    }
    match *v {
        Value::Undef => out.push(UNDEF),
        Value::Null => out.push(NULL),
        Value::Bool(b) => out.push(BOOL | (b as u64) << 8),
        Value::Num(n) => out.extend([NUM, n.to_bits()]),
        Value::Tick(t, _) => out.extend([TICK, t.to_bits()]),
        Value::Def { kind, id } => out.push(DEF | (kind as u64) << 8 | (id as u32 as u64) << 32),
        Value::Handle { kind, id, .. } => out.extend([HANDLE | (kind as u64) << 8, id]),
        Value::List(_) | Value::Obj(_) => {
            let Some(n) = list_len(heap, v) else { return false };
            out.push(LIST | (n as u64) << 8);
            for i in 0..n {
                if !put_in(p, heap, &list_item(p, heap, v, i), out) {
                    return false;
                }
            }
        }
        _ => return false,
    }
    true
}

/// The value written at `words[*at..]`, made anew in `cx`'s heap as the host makes an answer; `*at` moved past it.
fn get<P: Clone>(cx: &mut Cx<P>, words: &[u64], at: &mut usize) -> Value<P> {
    let w = words[*at];
    *at += 1;
    match w & 0xff {
        UNDEF => Value::Undef,
        NULL => Value::Null,
        BOOL => Value::Bool(w >> 8 != 0),
        NUM => {
            *at += 1;
            Value::Num(f64::from_bits(words[*at - 1]))
        }
        TICK => {
            *at += 1;
            Value::tick(f64::from_bits(words[*at - 1]))
        }
        DEF => Value::Def { kind: (w >> 8) as u8, id: (w >> 32) as u32 as i32 },
        SYM => Value::Sym { set: Set::from_u8((w >> 8) as u8).expect("a set"), id: (w >> 16) as u16 },
        HANDLE => {
            *at += 1;
            cx.handle((w >> 8) as u8, words[*at - 1])
        }
        TEXT => {
            let len = (w >> 8) as usize;
            let n = len.div_ceil(8);
            let mut bytes = Vec::with_capacity(n * 8);
            for x in &words[*at..*at + n] {
                bytes.extend_from_slice(&x.to_le_bytes());
            }
            *at += n;
            bytes.truncate(len);
            cx.text(std::str::from_utf8(&bytes).expect("a text kept as its bytes"))
        }
        LIST => {
            let n = (w >> 8) as usize;
            let items: Vec<Value<P>> = (0..n).map(|_| get(cx, words, at)).collect();
            let start = cx.list_start();
            for v in items {
                cx.push_item(v);
            }
            cx.list_from(start)
        }
        t => unreachable!("a value's tag {t}"),
    }
}

/// The words the value written first in `words` takes, its list's items too.
fn width(words: &[u64]) -> usize {
    let w = words[0];
    match w & 0xff {
        NUM | TICK | HANDLE => 2,
        TEXT => 1 + ((w >> 8) as usize).div_ceil(8),
        LIST => {
            let mut at = 1;
            for _ in 0..(w >> 8) {
                at += width(&words[at..]);
            }
            at
        }
        _ => 1,
    }
}

/// The list items, nested ones too, of the values written in `words`: what handing them to the host charges
/// (`ARG_ITEM` each).
fn items_in(words: &[u64]) -> u32 {
    let (mut at, mut n) = (0, 0u32);
    while at < words.len() {
        let w = words[at];
        at += match w & 0xff {
            NUM | TICK | HANDLE => 2,
            TEXT => 1 + ((w >> 8) as usize).div_ceil(8),
            LIST => {
                n += (w >> 8) as u32;
                1
            }
            _ => 1,
        };
    }
    n
}

impl Asks {
    /// Forgets every question: a new run's.
    pub fn clear(&mut self) {
        self.entries.clear();
        self.words.clear();
        self.inputs.clear();
        self.index = [0; SLOTS];
        self.order.clear();
        self.used = 0;
        self.missed = false;
    }

    /// Entry `i` asked by the run: its place in `order`, if first.
    pub fn used(&mut self, i: usize) {
        if self.used & 1 << i == 0 {
            self.used |= 1 << i;
            self.order.push(i as u16);
        }
    }

    /// The entries kept so far asked by no run yet: those the gate asked again, before the run asks them.
    pub fn unused(&mut self) {
        self.order.clear();
        self.used = 0;
    }

    /// The entries the run asked, in the order it first asked them.
    pub fn order(&self) -> impl Iterator<Item = usize> + Clone + '_ {
        self.order.iter().map(|&i| i as usize)
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + self.entries.capacity() * std::mem::size_of::<Entry>()
            + self.words.capacity() * 8
            + self.inputs.capacity() * 16
    }

    /// The question `call` of `name`, its arguments `args` where `has`: where it was asked before in the run, or new
    /// (written at the end of the words until `keep` or `drop`), or one this keeps none of.
    pub fn find<P: Clone>(
        &mut self,
        p: &Program,
        heap: &Heap<P>,
        call: Call,
        name: Name,
        has: bool,
        args: &[Value<P>],
    ) -> Found {
        let start = self.words.len();
        let (tag, op, extra): (u64, u64, [Option<u64>; 2]) = match call {
            Call::Bot => (0, 0, [None, None]),
            Call::Member { kind, id } => (1 | (kind as u64) << 2, 0, [Some(id), None]),
            Call::Compare { on, op, rhs } => {
                let k = on.map_or(0, |(k, _)| (k as u64) << 3 | 4);
                (2 | k, op as u64, [on.map(|(_, id)| id), Some(rhs.to_bits())])
            }
        };
        self.words.push(tag << 24 | (name as u64) << 8 | (has as u64) | op << 1 | (args.len() as u64) << 48);
        self.words.extend(extra.into_iter().flatten());
        if has {
            for a in args {
                if !put(p, heap, a, &mut self.words) {
                    self.words.truncate(start);
                    self.missed = true;
                    return Found::Unkept;
                }
            }
        }
        if self.words.len() - start > MAX_ASK_WORDS {
            self.words.truncate(start);
            self.missed = true;
            return Found::Unkept;
        }
        let q = &self.words[start..];
        let hash = finish(q.iter().fold(0, |h, &w| fold(h, w)));
        let mut slot = hash as usize & (SLOTS - 1);
        for _ in 0..PROBES {
            let e = self.index[slot];
            if e == 0 {
                if self.entries.len() >= MAX_ASKS || self.words.len() > MAX_ASK_WORDS {
                    break;
                }
                return Found::New(Asking { hash, slot, q: (start as u32, self.words.len() as u32), call, name, has });
            }
            let x = &self.entries[e as usize - 1];
            if x.hash == hash && self.words[x.q.0 as usize..x.q.1 as usize] == self.words[start..] {
                self.words.truncate(start);
                return Found::Again(e as usize - 1);
            }
            slot = (slot + 1) & (SLOTS - 1);
        }
        self.words.truncate(start);
        self.missed = true;
        Found::Unkept
    }

    /// The question being asked answered `answer` (`Some(holds)` for a compare's), read from `inputs`: kept, unless
    /// past the caps or of an answer no words write.
    pub fn keep<P: Clone>(
        &mut self,
        p: &Program,
        heap: &Heap<P>,
        a: Asking,
        answer: Result<&Value<P>, bool>,
        inputs: &[(u64, u64)],
    ) -> bool {
        debug_assert_eq!(a.q.1 as usize, self.words.len(), "the question asked last");
        let start = self.words.len();
        let ok = match answer {
            Ok(v) => put(p, heap, v, &mut self.words),
            Err(holds) => {
                self.words.push(BOOL | (holds as u64) << 8);
                true
            }
        };
        if !ok || self.words.len() > MAX_ASK_WORDS || self.inputs.len() + inputs.len() > MAX_ASK_INPUTS {
            self.words.truncate(a.q.0 as usize);
            self.missed = true;
            return false;
        }
        let i0 = self.inputs.len();
        self.inputs.extend_from_slice(inputs);
        let at = self.entries.len();
        self.entries.push(Entry {
            hash: a.hash,
            call: a.call,
            name: a.name,
            has: a.has,
            q: a.q,
            a: (start as u32, self.words.len() as u32),
            i: (i0 as u32, self.inputs.len() as u32),
        });
        debug_assert_eq!(self.index[a.slot], 0, "the slot found free");
        self.index[a.slot] = at as u16 + 1;
        self.used(at);
        true
    }

    /// The question being asked not kept: its answer faulted, or the host took it aside.
    pub fn drop(&mut self, a: Asking) {
        self.words.truncate(a.q.0 as usize);
    }

    /// Entry `i`'s answer, made anew in `cx`'s heap.
    pub fn answer<P: Clone>(&self, i: usize, cx: &mut Cx<P>) -> Value<P> {
        let e = &self.entries[i];
        let words = &self.words[e.a.0 as usize..e.a.1 as usize];
        let mut at = 0;
        get(cx, words, &mut at)
    }

    /// A compare's answer kept: whether it held.
    pub fn holds(&self, i: usize) -> bool {
        self.words[self.entries[i].a.0 as usize] >> 8 != 0
    }

    /// What entry `i`'s answer was read from.
    pub fn inputs(&self, i: usize) -> &[(u64, u64)] {
        let e = &self.entries[i];
        &self.inputs[e.i.0 as usize..e.i.1 as usize]
    }

    pub fn call(&self, i: usize) -> (Call, Name) {
        let e = &self.entries[i];
        (e.call, e.name)
    }

    /// Entry `i`'s arguments made anew in `cx`'s heap, pushed onto `out`; whether it was given them.
    pub fn args<P: Clone>(&self, i: usize, cx: &mut Cx<P>, out: &mut Vec<Value<P>>) -> bool {
        let e = &self.entries[i];
        let q = &self.words[e.q.0 as usize..e.q.1 as usize];
        let n = (q[0] >> 48) as usize;
        let mut at = 1 + match e.call {
            Call::Bot => 0,
            Call::Member { .. } => 1,
            Call::Compare { on, .. } => 1 + on.is_some() as usize,
        };
        if e.has {
            for _ in 0..n {
                out.push(get(cx, q, &mut at));
            }
        }
        e.has
    }

    /// What entry `i`'s arguments and answer add to its price asked again (api.rs `again_cost`): `AGAIN_TEXT` a text
    /// of them, `AGAIN_ARG` another argument.
    pub fn again_extra(&self, i: usize) -> u32 {
        let e = &self.entries[i];
        let q = &self.words[e.q.0 as usize..e.q.1 as usize];
        let mut at = 1 + match e.call {
            Call::Bot => 0,
            Call::Member { .. } => 1,
            Call::Compare { on, .. } => 1 + on.is_some() as usize,
        };
        let text = |w: u64| if w & 0xff == TEXT { AGAIN_TEXT } else { AGAIN_ARG };
        let mut extra = 0;
        if e.has {
            for _ in 0..(q[0] >> 48) {
                extra += text(q[at]);
                at += width(&q[at..]);
            }
        }
        if self.words[e.a.0 as usize] & 0xff == TEXT { extra + AGAIN_TEXT } else { extra }
    }

    /// The list items, nested ones too, of entry `i`'s arguments: what handing them to the host charges.
    pub fn arg_items(&self, i: usize) -> u32 {
        let e = &self.entries[i];
        let q = &self.words[e.q.0 as usize..e.q.1 as usize];
        let skip = 1 + match e.call {
            Call::Bot => 0,
            Call::Member { .. } => 1,
            Call::Compare { on, .. } => 1 + on.is_some() as usize,
        };
        items_in(&q[skip..])
    }

    /// Whether entry `i`'s answer, written at `words[from..]` of `other`, is the same as its own.
    pub fn same_answer(&self, i: usize, other: &Asks, j: usize) -> bool {
        let (a, b) = (&self.entries[i], &other.entries[j]);
        self.words[a.a.0 as usize..a.a.1 as usize] == other.words[b.a.0 as usize..b.a.1 as usize]
    }

    /// Whether entry `i` of `self` and entry `j` of `other` ask the same question.
    pub fn same_question(&self, i: usize, other: &Asks, j: usize) -> bool {
        let (a, b) = (&self.entries[i], &other.entries[j]);
        a.hash == b.hash && self.words[a.q.0 as usize..a.q.1 as usize] == other.words[b.q.0 as usize..b.q.1 as usize]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_question_asked_again_is_found_and_a_new_one_is_not() {
        let p = Program::default();
        let mut heap: Heap<u32> = Heap::default();
        let mut asks = Asks::default();
        let args = [Value::Num(3.0), Value::Bool(true)];
        let Found::New(a) = asks.find(&p, &heap, Call::Bot, Name::Level, true, &args) else { panic!("new") };
        assert!(asks.keep(&p, &heap, a, Ok(&Value::Num(7.0)), &[(1, 2)]));
        assert!(matches!(asks.find(&p, &heap, Call::Bot, Name::Level, true, &args), Found::Again(0)));
        let other = [Value::Num(4.0), Value::Bool(true)];
        assert!(matches!(asks.find(&p, &heap, Call::Bot, Name::Level, true, &other), Found::New(_)));
        let mut cx = Cx::new(&mut heap, &p, 0);
        assert!(matches!(asks.answer(0, &mut cx), Value::Num(n) if n == 7.0));
        assert_eq!(asks.inputs(0), &[(1, 2)]);
    }

    /// Asked again, each argument adds to the price, a text more, and a text answer too.
    #[test]
    fn a_question_asked_again_adds_its_arguments_and_text_answer() {
        let p = Program::default();
        let mut heap: Heap<u32> = Heap::default();
        let mut asks = Asks::default();
        let args = [Value::Num(3.0), Value::Bool(true)];
        let Found::New(a) = asks.find(&p, &heap, Call::Bot, Name::Level, true, &args) else { panic!("new") };
        assert!(asks.keep(&p, &heap, a, Ok(&Value::Num(7.0)), &[]));
        assert_eq!(asks.again_extra(0), 2 * AGAIN_ARG);
        let text = Cx::new(&mut heap, &p, u32::MAX).text("kimchi");
        let Found::New(a) = asks.find(&p, &heap, Call::Bot, Name::Realm, false, &[]) else { panic!("new") };
        assert!(asks.keep(&p, &heap, a, Ok(&text), &[]));
        assert_eq!(asks.again_extra(1), AGAIN_TEXT);
        let list = [text.clone(), Value::Num(1.0)];
        let mut cx = Cx::new(&mut heap, &p, u32::MAX);
        let start = cx.list_start();
        for v in list {
            cx.push_item(v);
        }
        let args = [cx.list_from(start), text];
        let Found::New(a) = asks.find(&p, &heap, Call::Bot, Name::Count, true, &args) else { panic!("new") };
        assert!(asks.keep(&p, &heap, a, Ok(&Value::Num(0.0)), &[]));
        assert_eq!(asks.again_extra(2), AGAIN_ARG + AGAIN_TEXT);
    }

    /// A fixed set's name is asked and answered as its id, priced as a number, and made again as itself.
    #[test]
    fn a_name_of_a_fixed_set_is_asked_and_answered_as_its_id() {
        let p = Program::default();
        let mut heap: Heap<u32> = Heap::default();
        let mut asks = Asks::default();
        let hits = Value::Sym { set: Set::Skill, id: 3 };
        let Found::New(a) = asks.find(&p, &heap, Call::Bot, Name::Level, true, std::slice::from_ref(&hits)) else {
            panic!("new")
        };
        assert!(asks.keep(&p, &heap, a, Ok(&Value::Num(10.0)), &[]));
        let kimchi = Value::Sym { set: Set::Realm, id: 1 };
        let Found::New(b) = asks.find(&p, &heap, Call::Bot, Name::Realm, false, &[]) else { panic!("new") };
        assert!(asks.keep(&p, &heap, b, Ok(&kimchi), &[]));
        assert_eq!(asks.again_extra(0), AGAIN_ARG);
        assert_eq!(asks.again_extra(1), 0);
        let text = Cx::new(&mut heap, &p, u32::MAX).text("Hits");
        assert!(matches!(asks.find(&p, &heap, Call::Bot, Name::Level, true, &[text]), Found::New(_)));
        let mut cx = Cx::new(&mut heap, &p, 0);
        assert!(matches!(asks.answer(1, &mut cx), Value::Sym { set: Set::Realm, id: 1 }));
    }

    /// A fact asked again costs no more than asked of the host, whatever its arguments and answer add.
    #[test]
    fn a_fact_asked_again_costs_no_more_than_asked_of_the_host() {
        use crate::api::{again_cost, ask_cost, asked_again};
        for &name in Name::ALL.iter().filter(|&&n| asked_again(n)) {
            for member in [false, true] {
                for extra in [0, AGAIN_ARG, AGAIN_TEXT, 2 * AGAIN_ARG, 3 * AGAIN_ARG + AGAIN_TEXT, 16 * AGAIN_TEXT] {
                    assert!(again_cost(name, extra, member) <= ask_cost(name, member), "{name:?} {member} {extra}");
                }
            }
        }
    }

    /// p-sees-own's questions: `npc.sees(x, y)` of 18 NPCs and the 9 tiles round each. A question is found again only
    /// as the same NPC's of the same tile, answered its own answer; past `MAX_ASKS` none is found. Asked in the probe's
    /// order (`k = i % 18` and the tile of `i % 9`) they are 18 questions, not 162: 18 is a multiple of 9.
    #[test]
    fn a_things_question_is_found_again_only_as_the_same_things_of_the_same_tile() {
        let p = Program::default();
        let mut heap: Heap<u32> = Heap::default();
        let mut asks = Asks::default();
        let sees = |k: u64| Call::Member { kind: 1, id: 100 + k };
        let tile = |k: u64, t: u64| [Value::Num((600 + k * 3 + t % 3) as f64), Value::Num((700 + t / 3) as f64)];
        let answer = |k: u64, t: u64| (k * 9 + t) as f64;
        let mut kept = Vec::new();
        for k in 0..18 {
            for t in 0..9 {
                match asks.find(&p, &heap, sees(k), Name::Sees, true, &tile(k, t)) {
                    Found::New(a) => {
                        if asks.keep(&p, &heap, a, Ok(&Value::Num(answer(k, t))), &[]) {
                            kept.push((k, t));
                        }
                    }
                    Found::Again(i) => panic!("({k}, {t}) found as entry {i}, never asked"),
                    Found::Unkept => assert!(asks.len() >= MAX_ASKS || asks.missed, "({k}, {t}) unkept with room"),
                }
            }
        }
        assert!(kept.len() <= MAX_ASKS && kept.len() > MAX_ASKS / 2, "{} kept", kept.len());
        for k in 0..18 {
            for t in 0..9 {
                let found = asks.find(&p, &heap, sees(k), Name::Sees, true, &tile(k, t));
                match (kept.iter().position(|&q| q == (k, t)), found) {
                    (Some(e), Found::Again(i)) => {
                        assert_eq!(i, e, "({k}, {t})");
                        let mut cx = Cx::new(&mut heap, &p, u32::MAX);
                        assert!(matches!(asks.answer(i, &mut cx), Value::Num(n) if n == answer(k, t)));
                    }
                    (None, Found::Unkept) => {}
                    (e, _) => panic!("({k}, {t}) kept as {e:?}, found otherwise"),
                }
            }
        }
        let asked: std::collections::HashSet<(u64, u64)> =
            (1..10_000u64).map(|i| (i % 18, (i % 3) + 3 * ((i / 3) % 3))).collect();
        assert_eq!(asked.len(), 18);
    }

    /// Of many questions, each kept is found again as itself, and none past `MAX_ASKS`; one not kept is not found.
    #[test]
    fn each_question_kept_is_found_again_within_the_caps() {
        let p = Program::default();
        let heap: Heap<u32> = Heap::default();
        let mut asks = Asks::default();
        let mut kept = Vec::new();
        for i in 0..200 {
            let args = [Value::Num(i as f64 * 1024.0)];
            match asks.find(&p, &heap, Call::Bot, Name::Level, true, &args) {
                Found::New(a) => {
                    if asks.keep(&p, &heap, a, Ok(&Value::Num(i as f64)), &[]) {
                        kept.push(i);
                    }
                }
                _ => assert!(asks.len() >= MAX_ASKS || asks.missed, "question {i} unkept with room"),
            }
        }
        assert_eq!(asks.len(), kept.len());
        assert!(kept.len() <= MAX_ASKS && kept.len() > MAX_ASKS / 2, "{} kept", kept.len());
        for (e, &i) in kept.iter().enumerate() {
            let args = [Value::Num(i as f64 * 1024.0)];
            assert!(matches!(asks.find(&p, &heap, Call::Bot, Name::Level, true, &args), Found::Again(x) if x == e));
        }
    }
}
