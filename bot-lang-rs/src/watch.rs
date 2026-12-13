//! What a run read of the world, so a tick can tell whether to run the script again. A script is a function of what it
//! reads and keeps: when nothing it read reads differently and it wrote no variable, a run would decide as the last
//! did, so the tick skips it and sends the last run's commands again (the lab's `stepScript`).
//!
//! A run goes through `Watched`, which notes each call it makes of the host (a command among them: its target may be
//! gone) and a hash of the answer. `Watch::changed` asks each again, once, and compares. Neither allocates once warm.
//! What a def is, its lookups and whether the realm has it are the same all session: those calls are counted, not
//! noted.

use crate::api::{Command, CompareOp, Name};
use crate::host::{Host, Made};
use crate::program::Program;
use crate::run::Machine;
use crate::value::{Cx, Vals, Value};
use std::hash::{Hash, Hasher};

#[derive(Clone, Copy, PartialEq, Eq)]
enum What {
    Bot,
    Member,
    Compare,
    Command,
}

#[derive(Clone, Copy)]
struct Read {
    what: What,
    /// The `Name`, `Command` or `CompareOp` asked, as its index.
    name: u8,
    op: u8,
    has_on: bool,
    has_args: bool,
    kind: u8,
    id: u64,
    rhs: f64,
    /// The arguments, from `args`, written as `Arg`s.
    args: u32,
    nargs: u32,
    /// The call, for telling the same call made twice apart from another.
    key: u64,
    answer: u64,
    /// Which call of the run it was.
    seq: u32,
}

/// An argument kept beyond its tick: a list as its length, its items after it.
#[derive(Clone, Copy)]
enum Arg {
    Undef,
    Null,
    Bool(bool),
    Num(f64),
    Text(u32, u32),
    List(u32),
    Handle(u8, u64),
    Def(u8, i32),
    /// The program's own text and lists, which outlive a tick as they are.
    Lit(u32),
    ConstList(u32, u32, u32),
}

#[derive(Default)]
pub struct Watch {
    reads: Vec<Read>,
    args: Vec<Arg>,
    text: String,
    /// A read the watch cannot ask again (a command as an argument): every tick runs.
    blind: bool,
    calls: u32,
}

/// FNV-1a over 64-bit words: answers and calls compared by hash.
struct Fnv(u64);

impl Hasher for Fnv {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        let mut words = bytes.chunks_exact(8);
        for w in &mut words {
            self.write_u64(u64::from_le_bytes(w.try_into().expect("8 bytes")));
        }
        let rest = words.remainder();
        if !rest.is_empty() {
            let mut w = [0u8; 8];
            w[..rest.len()].copy_from_slice(rest);
            self.write_u64(u64::from_le_bytes(w));
        }
    }

    fn write_u64(&mut self, x: u64) {
        self.0 = (self.0 ^ x).wrapping_mul(0x100_0000_01b3).rotate_left(29);
    }
}

fn fnv() -> Fnv {
    Fnv(0xcbf2_9ce4_8422_2325)
}

/// A value's hash, by what it holds: a list by its items, a handle by what it is on.
fn hash_value<P: Hash>(vals: &Vals<P>, v: &Value<P>, h: &mut Fnv) {
    match v {
        Value::Undef => h.write_u64(1),
        Value::Null => h.write_u64(2),
        Value::Bool(b) => h.write_u64(3 + *b as u64),
        Value::Num(n) => {
            h.write_u64(5);
            h.write_u64(n.to_bits());
        }
        Value::Handle { kind, id, .. } => {
            h.write_u64(6 + ((*kind as u64) << 8));
            h.write_u64(*id);
        }
        Value::Def { kind, id } => {
            h.write_u64(13 + ((*kind as u64) << 8));
            h.write_u64(*id as u64);
        }
        _ => {
            if let Some(s) = vals.str(v) {
                h.write_u64(7);
                h.write(s.as_bytes());
                h.write_u64(s.len() as u64);
            } else if let Some((cmd, p)) = vals.cmd(v) {
                h.write_u64(8 + ((cmd as u64) << 8));
                p.hash(h);
            } else if let Some(n) = vals.len(v) {
                h.write_u64(9);
                h.write_u64(n as u64);
                for i in 0..n {
                    hash_value(vals, &vals.item(v, i), h);
                }
            }
        }
    }
}

impl Watch {
    pub fn new() -> Self {
        Self::default()
    }

    /// Forgets the last run's reads: the next run notes its own.
    pub fn clear(&mut self) {
        self.reads.clear();
        self.args.clear();
        self.text.clear();
        self.blind = false;
        self.calls = 0;
    }

    /// The reads noted, each once.
    pub fn len(&self) -> usize {
        self.reads.len()
    }

    pub fn is_empty(&self) -> bool {
        self.reads.is_empty()
    }

    /// Which calls of the run the reads were, in the order `changed` asks them again.
    pub fn calls(&self) -> impl Iterator<Item = u32> + '_ {
        self.reads.iter().map(|r| r.seq)
    }

    /// After a run: each read kept once, as `changed` asks them.
    pub fn settle(&mut self) {
        self.reads.sort_unstable_by_key(|r| r.key);
        self.reads.dedup_by_key(|r| r.key);
    }

    pub fn bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + self.reads.capacity() * std::mem::size_of::<Read>()
            + self.args.capacity() * std::mem::size_of::<Arg>()
            + self.text.capacity()
    }

    fn note_args<P: Hash>(&mut self, vals: &Vals<P>, args: &[Value<P>], key: &mut Fnv) -> (u32, u32) {
        let start = self.args.len() as u32;
        for a in args {
            self.note_arg(vals, a, key);
        }
        (start, args.len() as u32)
    }

    fn note_arg<P: Hash>(&mut self, vals: &Vals<P>, v: &Value<P>, key: &mut Fnv) {
        hash_value(vals, v, key);
        let arg = match v {
            Value::Undef => Arg::Undef,
            Value::Null => Arg::Null,
            Value::Bool(b) => Arg::Bool(*b),
            Value::Num(n) => Arg::Num(*n),
            Value::Handle { kind, id, .. } => Arg::Handle(*kind, *id),
            Value::Def { kind, id } => Arg::Def(*kind, *id),
            Value::Lit(sid) => Arg::Lit(*sid),
            Value::ConstList { start, len, serial } => Arg::ConstList(*start, *len, *serial),
            _ => {
                if let Some(s) = vals.str(v) {
                    let off = self.text.len() as u32;
                    self.text.push_str(s);
                    Arg::Text(off, s.len() as u32)
                } else if let Some(n) = vals.len(v) {
                    self.args.push(Arg::List(n as u32));
                    for i in 0..n {
                        let x = vals.item(v, i);
                        let mut ignore = fnv();
                        self.note_arg(vals, &x, &mut ignore);
                    }
                    return;
                } else {
                    self.blind = true;
                    Arg::Undef
                }
            }
        };
        self.args.push(arg);
    }

    /// An argument noted, made a value again; returns the next argument's index.
    fn make<P>(&self, cx: &mut Cx<P>, i: usize, out: &mut Vec<Value<P>>) -> usize {
        let (v, next) = match self.args[i] {
            Arg::Undef => (Value::Undef, i + 1),
            Arg::Null => (Value::Null, i + 1),
            Arg::Bool(b) => (Value::Bool(b), i + 1),
            Arg::Num(n) => (Value::Num(n), i + 1),
            Arg::Handle(kind, id) => (cx.handle(kind, id), i + 1),
            Arg::Def(kind, id) => (Value::Def { kind, id }, i + 1),
            Arg::Lit(sid) => (Value::Lit(sid), i + 1),
            Arg::ConstList(start, len, serial) => (Value::ConstList { start, len, serial }, i + 1),
            Arg::Text(off, len) => (cx.text(&self.text[off as usize..(off + len) as usize]), i + 1),
            Arg::List(n) => {
                let base = out.len();
                let mut j = i + 1;
                for _ in 0..n {
                    j = self.make(cx, j, out);
                }
                let start = cx.list_start();
                for v in out.drain(base..) {
                    cx.push_item(v);
                }
                (cx.list_from(start), j)
            }
        };
        out.push(v);
        next
    }

    /// Whether anything the last run read now reads differently: asks each read again, until one does. True when
    /// the run made a read that cannot be asked again.
    pub fn changed<H: Host>(&mut self, m: &mut Machine<H::Packet>, prog: &Program, host: &mut H) -> bool
    where
        H::Packet: Hash + Clone,
    {
        if self.blind {
            return true;
        }
        m.with_cx(prog, |cx, args| {
            for r in &self.reads {
                args.clear();
                let mut i = r.args as usize;
                for _ in 0..r.nargs {
                    i = self.make(cx, i, args);
                }
                let mut h = fnv();
                match r.what {
                    What::Bot | What::Member => {
                        let name = Name::ALL[r.name as usize];
                        let a = if r.has_args { Some(&args[..]) } else { None };
                        let v = if r.what == What::Bot {
                            host.bot(cx, name, a)
                        } else {
                            host.member(cx, r.kind, r.id, name, a)
                        };
                        hash_value(&cx.vals(), &v, &mut h);
                    }
                    What::Compare => {
                        let on = if r.has_on { Some((r.kind, r.id)) } else { None };
                        let op = CompareOp::ALL[r.op as usize];
                        let t = host.compare(cx, on, Name::ALL[r.name as usize], args, op, r.rhs);
                        h.write_u64(t.map_or(2, |b| b as u64));
                    }
                    What::Command => {
                        let made = host.command(cx, Command::ALL[r.name as usize], args);
                        hash_made(&cx.vals(), &made, &mut h);
                    }
                }
                if h.finish() != r.answer {
                    return true;
                }
            }
            false
        })
    }
}

fn hash_made<P: Hash>(vals: &Vals<P>, made: &Made<P>, h: &mut Fnv) {
    match made {
        Made::Packet { packet, why, idle } => {
            h.write_u64(10 + *idle as u64);
            packet.hash(h);
            hash_value(vals, why, h);
        }
        Made::Warn(why) => {
            h.write_u64(12);
            hash_value(vals, why, h);
        }
        Made::Fault(why) => {
            h.write_u64(14);
            hash_value(vals, why, h);
        }
    }
}

/// A host whose every call is noted in a watch.
pub struct Watched<'a, H> {
    pub host: &'a mut H,
    pub watch: &'a mut Watch,
}

impl<H: Host> Watched<'_, H>
where
    H::Packet: Hash,
{
    #[allow(clippy::too_many_arguments)]
    fn note(
        &mut self,
        vals: &Vals<H::Packet>,
        what: What,
        name: u8,
        op: u8,
        on: Option<(u8, u64)>,
        args: Option<&[Value<H::Packet>]>,
        rhs: f64,
        answer: u64,
    ) {
        let mut key = fnv();
        key.write_u64(what as u64 | (name as u64) << 8 | (op as u64) << 16 | (args.is_some() as u64) << 24);
        if let Some((kind, id)) = on {
            key.write_u64(kind as u64 + 1);
            key.write_u64(id);
        }
        key.write_u64(rhs.to_bits());
        let (start, n) = self.watch.note_args(vals, args.unwrap_or(&[]), &mut key);
        let seq = self.watch.calls;
        self.watch.calls += 1;
        self.watch.reads.push(Read {
            what,
            name,
            op,
            has_on: on.is_some(),
            has_args: args.is_some(),
            kind: on.map_or(0, |o| o.0),
            id: on.map_or(0, |o| o.1),
            rhs,
            args: start,
            nargs: n,
            key: key.finish(),
            answer,
            seq,
        });
    }
}

impl<H: Host> Host for Watched<'_, H>
where
    H::Packet: Hash,
{
    type Packet = H::Packet;

    fn kind_name(&self, kind: u8) -> &str {
        self.host.kind_name(kind)
    }

    fn bot(
        &mut self,
        cx: &mut Cx<Self::Packet>,
        name: Name,
        args: Option<&[Value<Self::Packet>]>,
    ) -> Value<Self::Packet> {
        let v = self.host.bot(cx, name, args);
        let mut h = fnv();
        hash_value(&cx.vals(), &v, &mut h);
        self.note(&cx.vals(), What::Bot, name as u8, 0, None, args, 0.0, h.finish());
        v
    }

    fn member(
        &mut self,
        cx: &mut Cx<Self::Packet>,
        kind: u8,
        id: u64,
        name: Name,
        args: Option<&[Value<Self::Packet>]>,
    ) -> Value<Self::Packet> {
        let v = self.host.member(cx, kind, id, name, args);
        let mut h = fnv();
        hash_value(&cx.vals(), &v, &mut h);
        self.note(&cx.vals(), What::Member, name as u8, 0, Some((kind, id)), args, 0.0, h.finish());
        v
    }

    fn command(&mut self, cx: &mut Cx<Self::Packet>, cmd: Command, args: &[Value<Self::Packet>]) -> Made<Self::Packet> {
        let made = self.host.command(cx, cmd, args);
        let mut h = fnv();
        hash_made(&cx.vals(), &made, &mut h);
        self.note(&cx.vals(), What::Command, cmd as u8, 0, None, Some(args), 0.0, h.finish());
        made
    }

    fn compare(
        &mut self,
        cx: &mut Cx<Self::Packet>,
        on: Option<(u8, u64)>,
        name: Name,
        args: &[Value<Self::Packet>],
        op: CompareOp,
        rhs: f64,
    ) -> Option<bool> {
        let t = self.host.compare(cx, on, name, args, op, rhs);
        let mut h = fnv();
        h.write_u64(t.map_or(2, |b| b as u64));
        self.note(&cx.vals(), What::Compare, name as u8, op as u8, on, Some(args), rhs, h.finish());
        t
    }

    fn def(&mut self, cx: &mut Cx<Self::Packet>, kind: u8, id: i32, name: Name) -> Value<Self::Packet> {
        self.watch.calls += 1;
        self.host.def(cx, kind, id, name)
    }

    fn lookup(
        &mut self,
        cx: &mut Cx<Self::Packet>,
        kind: u8,
        by_name: bool,
        key: &Value<Self::Packet>,
    ) -> Result<Value<Self::Packet>, Value<Self::Packet>> {
        self.watch.calls += 1;
        self.host.lookup(cx, kind, by_name, key)
    }

    fn lacks(&mut self, cx: &mut Cx<Self::Packet>, v: &Value<Self::Packet>) -> Option<Value<Self::Packet>> {
        self.watch.calls += 1;
        self.host.lacks(cx, v)
    }
}
