//! What a run read of the world, so a tick can tell whether to run the script again. A script is a function of what it
//! reads and keeps: when nothing it read from has changed and it wrote no variable, a run would decide as the last
//! did, so the tick skips it and sends the last run's commands again (the lab's `LabBot.stepped`).
//!
//! The watch never asks the host a script's question again. A run goes through `Watched`, which after each answer
//! asks the host what the answer was read from (`Inputs::depended`): inputs, each a key and its version then.
//! `Watch::changed` asks each input's version now (`Inputs::version`) and compares: a number compared for each input
//! the run recorded, `MAX_INPUTS` at most, whatever the script asked. A run that read from more is not skipped: it
//! runs, and pays, every tick.
//!
//! What an input is is the host's: a part of the world's state with a version that changes when the part does, or a
//! value the host tells in bounded steps from what it holds (the bot's tile; whether its fatigue is over a number).
//! An input must cover all its answer was read from, or a tick is skipped that would have decided otherwise; one
//! that covers more only runs the script more.
//!
//! `bot.cpu.remaining(n)` is the runtime's own to answer (`Host::remaining`): the watch keeps `n` and what the run had
//! taken as it asked, and tells from the next tick's limit alone whether the answer would be another
//! (`Watch::changed_within`).

use crate::api::{BUDGET, Command, CompareOp, Name};
use crate::host::{Again, Host, Made, Test};
use crate::run::{cpu_remains, literal_cut};
use crate::value::{Cx, Site, Value};

/// The most inputs a run is skipped by: one that read from more runs every tick.
pub const MAX_INPUTS: usize = 64;

/// What a host that a watch gates says of what its answers are read from.
pub trait Inputs {
    /// The inputs the answer just given was read from, each a key and its version as it was read, added to `out`.
    /// None for an answer that is the same all session.
    fn depended(&mut self, out: &mut Vec<(u64, u64)>);

    /// An input's version now: in bounded steps, no search and nothing that changes what the host holds.
    fn version(&mut self, key: u64) -> u64;

    /// What input `key` is now, for the lab to show what moved in it: the parts its version is of, each named, added
    /// to `out`. Asked in a traced run alone (`Recorded`, `trace::put_changes`); it changes nothing, as `version`.
    fn described(&mut self, key: u64, out: &mut Vec<Elem>) {
        let _ = (key, out);
    }
}

/// The call that first read from an input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum By {
    Fact { on: Option<u8>, name: Name },
    Command(Command),
}

#[derive(Clone, Copy)]
enum Read {
    Input {
        key: u64,
        version: u64,
        by: By,
    },
    /// `bot.cpu.remaining(n)`, each `n` once: the most the tick had taken as it was answered yes, and the least as
    /// it was answered no. The answer falls as the tick takes more, so these two say every answer the run got.
    Cpu {
        n: f64,
        yes: Option<u32>,
        no: Option<u32>,
    },
}

pub struct Watch {
    /// The run's reads, each input once, in the order the run first made them.
    reads: Vec<Read>,
    inputs: usize,
    /// The run read from more than `MAX_INPUTS`: every tick runs.
    blind: bool,
    scratch: Vec<(u64, u64)>,
    /// A test of facts under way (`Host::testing`): the inputs its answers were read from, held until it ends, kept
    /// only where the host does not take what it came to as their one input.
    testing: bool,
    held: Vec<(u64, u64, By)>,
    /// The inputs `bot.now` was read from this run outside a test of facts: noted once two Ticks are compared
    /// (`Host::ticks_compared`), as a Tick printed or kept tells the run nothing of the tick.
    now: Vec<(u64, u64)>,
    /// The inputs the last answer was read from, for the run's asks (`Host::took`).
    last: Vec<(u64, u64)>,
    /// The inputs read by a call the skip gate cannot ask again: a command, or a fact the run's asks keep none of
    /// (asks.rs). One of these changed wakes the script.
    fixed: Vec<u64>,
}

impl Default for Watch {
    fn default() -> Self {
        Self::new()
    }
}

impl Watch {
    pub fn new() -> Self {
        Watch {
            reads: Vec::new(),
            inputs: 0,
            blind: false,
            scratch: Vec::new(),
            testing: false,
            held: Vec::new(),
            now: Vec::new(),
            last: Vec::new(),
            fixed: Vec::new(),
        }
    }

    /// Forgets the last run's reads: the next run notes its own.
    pub fn clear(&mut self) {
        self.reads.clear();
        self.inputs = 0;
        self.blind = false;
        self.testing = false;
        self.held.clear();
        self.now.clear();
        self.last.clear();
        self.fixed.clear();
    }

    /// The inputs of `last` read by a call the gate cannot ask again.
    fn fix(&mut self) {
        for &(key, _) in &self.last {
            if !self.fixed.contains(&key) {
                self.fixed.push(key);
            }
        }
    }

    /// The reads noted: each input once, a `bot.cpu.remaining(n)` by its `n`.
    pub fn len(&self) -> usize {
        self.reads.len()
    }

    pub fn is_empty(&self) -> bool {
        self.reads.is_empty()
    }

    /// Whether the run read from more inputs than a tick is skipped by.
    pub fn blind(&self) -> bool {
        self.blind
    }

    pub fn bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + self.reads.capacity() * std::mem::size_of::<Read>()
            + self.scratch.capacity() * std::mem::size_of::<(u64, u64)>()
            + self.held.capacity() * std::mem::size_of::<(u64, u64, By)>()
            + self.now.capacity() * std::mem::size_of::<(u64, u64)>()
            + self.last.capacity() * std::mem::size_of::<(u64, u64)>()
            + self.fixed.capacity() * 8
    }

    /// `bot.cpu.remaining(n)` answered, the tick having taken `used`. Each `n` is an input.
    fn remaining(&mut self, n: f64, used: u32, answer: bool) {
        if self.blind {
            return;
        }
        let at = self.reads.iter().position(|r| matches!(r, Read::Cpu { n: m, .. } if m.to_bits() == n.to_bits()));
        let at = at.unwrap_or_else(|| {
            self.reads.push(Read::Cpu { n, yes: None, no: None });
            self.inputs += 1;
            self.reads.len() - 1
        });
        if self.inputs > MAX_INPUTS {
            self.blind = true;
            return;
        }
        let Read::Cpu { yes, no, .. } = &mut self.reads[at] else { unreachable!("a cpu read") };
        if answer {
            *yes = Some(yes.map_or(used, |u| u.max(used)));
        } else {
            *no = Some(no.map_or(used, |u| u.min(used)));
        }
    }

    fn note(&mut self, by: By) {
        if self.testing {
            self.held.extend(self.scratch.drain(..).map(|(key, version)| (key, version, by)));
            return;
        }
        for i in 0..self.scratch.len() {
            let (key, version) = self.scratch[i];
            if self.reads.iter().any(|r| matches!(r, Read::Input { key: k, .. } if *k == key)) {
                continue;
            }
            if self.inputs >= MAX_INPUTS {
                self.blind = true;
                break;
            }
            self.inputs += 1;
            self.reads.push(Read::Input { key, version, by });
        }
        self.scratch.clear();
    }

    /// A test of facts ended, the host's inputs for it in `scratch`: where `taken` they are its facts' one input, read
    /// by `by`, and the inputs held are dropped; else each held input is noted as its answer read it.
    fn tested(&mut self, taken: bool, by: Option<By>) {
        self.testing = false;
        let told = std::mem::take(&mut self.scratch);
        if !taken {
            let mut held = std::mem::take(&mut self.held);
            for &(key, version, by) in &held {
                self.scratch.push((key, version));
                self.note(by);
            }
            held.clear();
            self.held = held;
        }
        self.held.clear();
        self.scratch = told;
        match by {
            Some(by) => self.note(by),
            None => self.scratch.clear(),
        }
    }

    /// The reads noted, in the order the run first made them: an input, its key and the call that first read it; a
    /// `bot.cpu.remaining(n)`, its `n`.
    pub fn reads(&self) -> impl Iterator<Item = Noted> + '_ {
        self.reads.iter().map(|r| match *r {
            Read::Input { key, by, .. } => Noted::Input { key, by },
            Read::Cpu { n, .. } => Noted::Cpu { n },
        })
    }

    /// Whether each read noted would read differently in a tick that may take `limit` units, in `reads`' order, as
    /// `changed_within` tells the first.
    pub fn changes<H: Inputs>(&self, host: &mut H, limit: u32, out: &mut Vec<bool>) {
        out.extend(self.reads.iter().map(|r| differs(r, host, limit)));
    }

    /// Whether anything the last run read from has changed. True when the run read from more than a tick is skipped
    /// by.
    pub fn changed<H: Inputs>(&self, host: &mut H) -> bool {
        self.changed_within(host, BUDGET).is_some()
    }

    /// The first read of the last run, in the order it made them, that would read differently in a tick that may
    /// take `limit` units (`Machine::tick_within`); None when none would. An input reads differently when its
    /// version is another. A `bot.cpu.remaining(n)` does when the limit, less what the run had taken as it asked,
    /// answers otherwise: exact, as with every other read as it was a run takes the same way to the call, and as
    /// much. `Changed::Blind` when the run read from more than a tick is skipped by.
    pub fn changed_within<H: Inputs>(&self, host: &mut H, limit: u32) -> Option<Changed> {
        if self.blind {
            return Some(Changed::Blind);
        }
        for r in &self.reads {
            if differs(r, host, limit) {
                return Some(match *r {
                    Read::Input { by: By::Fact { on, name }, .. } => Changed::Fact { on, name },
                    Read::Input { by: By::Command(c), .. } => Changed::Command(c),
                    Read::Cpu { .. } => Changed::Fact { on: None, name: Name::CpuRemaining },
                });
            }
        }
        None
    }

    /// The skip gate's reading of the last run's reads in a tick that may take `limit` units, where any changed: the
    /// inputs that changed, each its key and its version now, onto `out`, where each was read only by facts the run's
    /// asks kept, which the gate may ask again (`Machine::recheck`); else the first read, in the order the run made
    /// them, that changed and wakes the script as it is: one a command read or a fact not kept, a
    /// `bot.cpu.remaining(n)` (whose answer an answer the same may not keep: its charge may differ), or any input of a
    /// run that read such a one or more than a tick is skipped by.
    pub fn changed_inputs<H: Inputs>(
        &self,
        host: &mut H,
        limit: u32,
        out: &mut Vec<(u64, u64)>,
    ) -> Result<(), Changed> {
        if self.blind {
            return Err(Changed::Blind);
        }
        let cpu = self.reads.iter().any(|r| matches!(r, Read::Cpu { .. }));
        for r in &self.reads {
            let now = match *r {
                Read::Input { key, version, .. } => {
                    let now = host.version(key);
                    if now == version {
                        continue;
                    }
                    if cpu || self.fixed.contains(&key) {
                        return Err(changed_by(r));
                    }
                    Some((key, now))
                }
                Read::Cpu { .. } if differs(r, host, limit) => return Err(changed_by(r)),
                Read::Cpu { .. } => None,
            };
            out.extend(now);
        }
        Ok(())
    }

    /// The read of input `key` as what woke the script: the call that first read it.
    pub fn changed_of(&self, key: u64) -> Changed {
        let r = self.reads.iter().find(|r| matches!(r, Read::Input { key: k, .. } if *k == key));
        r.map_or(Changed::Blind, changed_by)
    }

    /// The inputs of `now` read again the same by the gate, each at its version now: the last run's reads, as a run
    /// that read them now would read them.
    pub fn set_versions(&mut self, now: &[(u64, u64)]) {
        for r in &mut self.reads {
            if let Read::Input { key, version, .. } = r
                && let Some(&(_, v)) = now.iter().find(|n| n.0 == *key)
            {
                *version = v;
            }
        }
    }

    /// Input `key`'s reads at version `now`.
    pub fn set_version(&mut self, key: u64, now: u64) {
        for r in &mut self.reads {
            if let Read::Input { key: k, version, .. } = r
                && *k == key
            {
                *version = now;
            }
        }
    }

    /// The keys of the reads noted, in `reads`' order; none for a `bot.cpu.remaining(n)`.
    pub fn keys(&self) -> impl Iterator<Item = Option<u64>> + '_ {
        self.reads.iter().map(|r| match *r {
            Read::Input { key, .. } => Some(key),
            Read::Cpu { .. } => None,
        })
    }
}

/// What a read that changed tells as what woke the script.
fn changed_by(r: &Read) -> Changed {
    match *r {
        Read::Input { by: By::Fact { on, name }, .. } => Changed::Fact { on, name },
        Read::Input { by: By::Command(c), .. } => Changed::Command(c),
        Read::Cpu { .. } => Changed::Fact { on: None, name: Name::CpuRemaining },
    }
}

/// Whether read `r` would read differently in a tick that may take `limit` units (`Watch::changed_within`).
#[inline]
fn differs<H: Inputs>(r: &Read, host: &mut H, limit: u32) -> bool {
    match *r {
        Read::Input { key, version, .. } => host.version(key) != version,
        Read::Cpu { n, yes, no } => {
            yes.is_some_and(|used| !cpu_remains(limit, used, n)) || no.is_some_and(|used| cpu_remains(limit, used, n))
        }
    }
}

/// A read a watch noted (`Watch::reads`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Noted {
    Input { key: u64, by: By },
    Cpu { n: f64 },
}

/// The read that made a tick run again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Changed {
    /// What a fact was read from changed: the bot's, or with `on` one of something it sees, by the kind of handle.
    /// The first fact the run read from it.
    Fact { on: Option<u8>, name: Name },
    /// What a command was made from changed: its target went, or moved.
    Command(Command),
    /// The run read from more than a tick is skipped by.
    Blind,
}

impl Changed {
    /// A fact in words: "fatigue", "x of a npc", "count of a ground item"; None for what is no one fact.
    pub fn label<H: Host>(&self, host: &H) -> Option<String> {
        let Changed::Fact { on, name } = *self else { return None };
        // /([a-z])([A-Z])/g spaced, in lower case.
        let mut words = String::new();
        let mut lower = false;
        for c in name.as_str().chars() {
            if lower && c.is_ascii_uppercase() {
                words.push(' ');
            }
            lower = c.is_ascii_lowercase();
            words.push(c.to_ascii_lowercase());
        }
        Some(match on {
            None => words,
            Some(kind) => {
                let kind = host.kind_name(kind);
                format!("{words} of a {}", if kind == "ground" { "ground item" } else { kind })
            }
        })
    }
}

/// A host whose every answer's inputs are noted in a watch.
pub struct Watched<'a, H> {
    pub host: &'a mut H,
    pub watch: &'a mut Watch,
}

impl<H: Inputs> Watched<'_, H> {
    fn note(&mut self, by: By) {
        self.watch.last.clear();
        if !self.watch.blind {
            self.host.depended(&mut self.watch.scratch);
            self.watch.last.extend_from_slice(&self.watch.scratch);
            if matches!(by, By::Command(_)) {
                self.watch.fix();
            }
            self.watch.note(by);
        }
    }
}

impl<H: Host + Inputs> Host for Watched<'_, H> {
    type Packet = H::Packet;

    fn kind_name(&self, kind: u8) -> &str {
        self.host.kind_name(kind)
    }

    fn thing_kind(&self, kind: u8) -> Option<u16> {
        self.host.thing_kind(kind)
    }

    fn aside(&mut self) -> u32 {
        self.host.aside()
    }

    fn said(&mut self) -> Option<String> {
        self.host.said()
    }

    fn remaining(&mut self, n: f64, used: u32, answer: bool) {
        self.host.remaining(n, used, answer);
        self.watch.remaining(n, used, answer);
    }

    fn testing(&mut self, cx: &mut Cx<Self::Packet>) {
        self.host.testing(cx);
        if !self.watch.blind {
            self.watch.testing = true;
            self.watch.held.clear();
        }
    }

    fn tested(&mut self, cx: &mut Cx<Self::Packet>, test: Option<&Test<'_, Self::Packet>>, holds: bool) -> bool {
        let taken = self.host.tested(cx, test, holds);
        if self.watch.testing {
            self.host.depended(&mut self.watch.scratch);
            // A test the host took is an input of its own, what it came to its version: no question's.
            if taken {
                self.watch.last.clear();
                self.watch.last.extend_from_slice(&self.watch.scratch);
                self.watch.fix();
            }
            let by = match test {
                Some(Test::Truthy(o) | Test::Compare(o, ..)) => Some(By::Fact { on: o.on.map(|o| o.0), name: o.name }),
                None => None,
            };
            self.watch.tested(taken, by);
        }
        taken
    }

    fn bot(
        &mut self,
        cx: &mut Cx<Self::Packet>,
        name: Name,
        args: Option<&[Value<Self::Packet>]>,
    ) -> Value<Self::Packet> {
        let v = self.host.bot(cx, name, args);
        if name == Name::Now && !self.watch.blind {
            self.host.depended(&mut self.watch.scratch);
            self.watch.last.clear();
            self.watch.last.extend_from_slice(&self.watch.scratch);
            if self.watch.testing {
                // A test's fact: its input once more, however the host told it before.
                self.watch.scratch.extend_from_slice(&self.watch.now);
                self.watch.note(By::Fact { on: None, name });
            } else {
                // Kept until two Ticks are compared (`ticks_compared`).
                self.watch.now.append(&mut self.watch.scratch);
            }
        } else {
            self.note(By::Fact { on: None, name });
        }
        v
    }

    fn read_shared(&mut self) {
        self.host.read_shared();
        self.watch.blind = true;
    }

    fn ticks_compared(&mut self) {
        self.host.ticks_compared();
        if !self.watch.blind && !self.watch.now.is_empty() {
            // Its own input whatever test is under way: the test's facts are not what was read before it.
            let testing = std::mem::replace(&mut self.watch.testing, false);
            self.watch.scratch.extend_from_slice(&self.watch.now);
            self.watch.note(By::Fact { on: None, name: Name::Now });
            self.watch.testing = testing;
        }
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
        self.note(By::Fact { on: Some(kind), name });
        v
    }

    fn command(&mut self, cx: &mut Cx<Self::Packet>, cmd: Command, args: &[Value<Self::Packet>]) -> Made<Self::Packet> {
        let made = self.host.command(cx, cmd, args);
        self.note(By::Command(cmd));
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
        self.note(By::Fact { on: on.map(|o| o.0), name });
        t
    }

    // What a def is, its lookups and whether the realm has it are the same all session.
    fn def(&mut self, cx: &mut Cx<Self::Packet>, kind: u8, id: i32, name: Name) -> Value<Self::Packet> {
        self.host.def(cx, kind, id, name)
    }

    fn lookup(
        &mut self,
        cx: &mut Cx<Self::Packet>,
        kind: u8,
        by_name: bool,
        key: &Value<Self::Packet>,
    ) -> Result<Value<Self::Packet>, Value<Self::Packet>> {
        self.host.lookup(cx, kind, by_name, key)
    }

    fn lacks(&mut self, cx: &mut Cx<Self::Packet>, v: &Value<Self::Packet>) -> Option<Value<Self::Packet>> {
        self.host.lacks(cx, v)
    }

    // Asked with the trace alone: nothing the run read.
    fn shown(&mut self, cx: &mut Cx<Self::Packet>, v: &Value<Self::Packet>) -> Option<String> {
        self.host.shown(cx, v)
    }

    fn asked(&mut self, at: Site) {
        self.host.asked(at)
    }

    fn took(&mut self, kept: bool, out: &mut Vec<(u64, u64)>) {
        self.host.took(kept, out);
        out.extend_from_slice(&self.watch.last);
        if !kept {
            self.watch.fix();
        }
    }

    fn again(&mut self, cx: &mut Cx<Self::Packet>, again: Again<'_, Self::Packet>, inputs: &[(u64, u64)]) {
        let by = By::Fact { on: again.on.map(|o| o.0), name: again.name };
        self.host.again(cx, again, inputs);
        self.watch.last.clear();
        if !self.watch.blind {
            self.watch.last.extend_from_slice(inputs);
            self.watch.scratch.extend_from_slice(inputs);
            self.watch.note(by);
        }
    }
}

/// The longest answer a note keeps, in UTF-16 units.
pub const NOTE_MOST: usize = 40;

/// The longest part's name or value a note keeps, in UTF-16 units.
pub const ELEM_MOST: usize = 32;

/// The most parts a note keeps of an answer or an input.
pub const ELEMS_MOST: usize = 256;

/// A part of an answer or of an input (`Note`), as the lab shows what changed in it: what it is, and its value, the
/// handle it is where it is one. A list's item is named by the argument it answers (`bot.seenBy`'s tile), a field
/// or a Map's entry by its key; an item of a list of no such argument, or of a Set, is named by its value alone,
/// `name` empty.
#[derive(Clone, Debug, PartialEq)]
pub struct Elem {
    pub name: String,
    pub value: String,
    pub got: Option<(u8, u64)>,
}

/// A read of a traced run beside its watch's (`Recorded`): where in the code it was read, what it was read of, the
/// answer, and what the input was as it was read.
#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub site: Site,
    /// The handle a member was read of, or a command's first.
    pub of: Option<(u8, u64)>,
    /// The answer as the trace writes it, cut at `NOTE_MOST`; the handle it was, where it was one.
    pub value: String,
    pub got: Option<(u8, u64)>,
    /// A list's, an object's, a Set's or a Map's parts, `ELEMS_MOST` at most; None for an answer of none.
    pub parts: Option<Vec<Elem>>,
    /// The input's parts as it was read (`Inputs::described`).
    pub input: Vec<Elem>,
}

/// An answer as a note keeps it: its text, the handle it is, its parts.
type Noting = (String, Option<(u8, u64)>, Option<Vec<Elem>>);

/// A watched host whose run notes each read the watch notes, its note at the same place in `notes` as the read in
/// `Watch::reads`: the lab's, which shows what a tick is skipped by. Its places come from `Host::asked`, told in a
/// traced run alone.
pub struct Recorded<'a, 'w, H> {
    pub watched: Watched<'w, H>,
    pub notes: &'a mut Vec<Note>,
    at: Site,
    /// Where the test of facts under way began: its reads are noted as it ends.
    test: Site,
}

impl<'a, 'w, H: Host + Inputs> Recorded<'a, 'w, H> {
    pub fn new(watched: Watched<'w, H>, notes: &'a mut Vec<Note>) -> Self {
        let none = Site { at: 0, end: 0, file: 0 };
        Recorded { watched, notes, at: none, test: none }
    }

    /// The reads the watch noted since the last: each noted at `at`, of `of`, with what `value` says.
    fn noted(&mut self, at: Site, of: Option<(u8, u64)>, value: impl FnOnce(&Self) -> Noting) {
        let from = self.notes.len();
        if self.watched.watch.len() > from {
            let (value, got, parts) = value(self);
            let Watched { host, watch } = &mut self.watched;
            for read in watch.reads().skip(from) {
                let mut input = Vec::new();
                if let Noted::Input { key, .. } = read {
                    host.described(key, &mut input);
                }
                self.notes.push(Note { site: at, of, value: value.clone(), got, parts: parts.clone(), input });
            }
        }
    }

    fn text(value: &str) -> Noting {
        (value.to_owned(), None, None)
    }

    /// Answer `v` to a call given `args`.
    fn value(&self, cx: &Cx<H::Packet>, v: &Value<H::Packet>, args: Option<&[Value<H::Packet>]>) -> Noting {
        (literal_cut(cx.prog, cx.heap, self, v, NOTE_MOST), handle(v), self.parts(cx, v, args))
    }

    fn parts(&self, cx: &Cx<H::Packet>, v: &Value<H::Packet>, args: Option<&[Value<H::Packet>]>) -> Option<Vec<Elem>> {
        let vals = cx.vals();
        let elem = |name: String, x: &Value<H::Packet>| {
            let got = handle(x);
            let value = if got.is_some() { String::new() } else { literal_cut(cx.prog, cx.heap, self, x, ELEM_MOST) };
            Elem { name, value, got }
        };
        if let Some(n) = vals.len(v) {
            let by = args.and_then(|a| a.first()).filter(|a| vals.len(a) == Some(n));
            let name = |i: usize| by.map_or_else(String::new, |a| self.key(cx, &vals.item(a, i)));
            return Some((0..n.min(ELEMS_MOST)).map(|i| elem(name(i), &vals.item(v, i))).collect());
        }
        if let Some(f) = vals.fields(v) {
            return Some(f.into_iter().take(ELEMS_MOST).map(|(k, x)| elem(k, &x)).collect());
        }
        let (map, e) = vals.entries(v)?;
        Some(if map {
            e.chunks(2).take(ELEMS_MOST).map(|kv| elem(self.key(cx, &kv[0]), &kv[1])).collect()
        } else {
            e.iter().take(ELEMS_MOST).map(|x| elem(String::new(), x)).collect()
        })
    }

    /// A part's name from the value it is of: a short list of numbers as "x,y", else as the trace writes it.
    fn key(&self, cx: &Cx<H::Packet>, k: &Value<H::Packet>) -> String {
        let vals = cx.vals();
        if let Some(n @ 1..=4) = vals.len(k) {
            let mut s = String::new();
            for i in 0..n {
                let Value::Num(x) = vals.item(k, i) else { return literal_cut(cx.prog, cx.heap, self, k, ELEM_MOST) };
                if i > 0 {
                    s.push(',');
                }
                crate::text::js_num(&mut s, x);
            }
            return s;
        }
        literal_cut(cx.prog, cx.heap, self, k, ELEM_MOST)
    }
}

fn handle<P>(v: &Value<P>) -> Option<(u8, u64)> {
    match *v {
        Value::Handle { kind, id, .. } => Some((kind, id)),
        _ => None,
    }
}

fn handle_of<P>(args: &[Value<P>]) -> Option<(u8, u64)> {
    args.iter().find_map(handle)
}

impl<H: Host + Inputs> Host for Recorded<'_, '_, H> {
    type Packet = H::Packet;

    fn kind_name(&self, kind: u8) -> &str {
        self.watched.kind_name(kind)
    }

    fn thing_kind(&self, kind: u8) -> Option<u16> {
        self.watched.thing_kind(kind)
    }

    fn aside(&mut self) -> u32 {
        self.watched.aside()
    }

    fn said(&mut self) -> Option<String> {
        self.watched.said()
    }

    fn asked(&mut self, at: Site) {
        self.at = at;
        self.watched.asked(at);
    }

    fn remaining(&mut self, n: f64, used: u32, answer: bool) {
        self.watched.remaining(n, used, answer);
        self.noted(self.at, None, |_| Self::text(if answer { "true" } else { "false" }));
    }

    fn testing(&mut self, cx: &mut Cx<Self::Packet>) {
        self.test = self.at;
        self.watched.testing(cx);
    }

    fn tested(&mut self, cx: &mut Cx<Self::Packet>, test: Option<&Test<'_, Self::Packet>>, holds: bool) -> bool {
        let of = match test {
            Some(Test::Truthy(o) | Test::Compare(o, ..)) => o.on,
            None => None,
        };
        let taken = self.watched.tested(cx, test, holds);
        self.noted(self.test, of, |_| Self::text(if holds { "true" } else { "false" }));
        taken
    }

    fn bot(
        &mut self,
        cx: &mut Cx<Self::Packet>,
        name: Name,
        args: Option<&[Value<Self::Packet>]>,
    ) -> Value<Self::Packet> {
        let v = self.watched.bot(cx, name, args);
        self.noted(self.at, None, |r| r.value(cx, &v, args));
        v
    }

    fn read_shared(&mut self) {
        self.watched.read_shared();
    }

    fn ticks_compared(&mut self) {
        self.watched.ticks_compared();
        self.noted(self.at, None, |_| Self::text(""));
    }

    fn member(
        &mut self,
        cx: &mut Cx<Self::Packet>,
        kind: u8,
        id: u64,
        name: Name,
        args: Option<&[Value<Self::Packet>]>,
    ) -> Value<Self::Packet> {
        let v = self.watched.member(cx, kind, id, name, args);
        self.noted(self.at, Some((kind, id)), |r| r.value(cx, &v, args));
        v
    }

    fn command(&mut self, cx: &mut Cx<Self::Packet>, cmd: Command, args: &[Value<Self::Packet>]) -> Made<Self::Packet> {
        let made = self.watched.command(cx, cmd, args);
        self.noted(self.at, handle_of(args), |r| match &made {
            Made::Packet { why: v, .. } | Made::Warn(v) | Made::Fault(v) => {
                (literal_cut(cx.prog, cx.heap, r, v, NOTE_MOST), None, None)
            }
            Made::Packets(ps) => match ps.first() {
                Some((_, v)) => (literal_cut(cx.prog, cx.heap, r, v, NOTE_MOST), None, None),
                None => ("[]".to_owned(), None, None),
            },
            Made::Done => ("done".to_owned(), None, None),
        });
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
        let t = self.watched.compare(cx, on, name, args, op, rhs);
        self.noted(self.at, on, |_| {
            let mut s = format!("{} ", op.as_str());
            crate::text::js_num(&mut s, rhs);
            s.push_str(match t {
                Some(true) => ": true",
                Some(false) => ": false",
                None => "",
            });
            (s, None, None)
        });
        t
    }

    fn def(&mut self, cx: &mut Cx<Self::Packet>, kind: u8, id: i32, name: Name) -> Value<Self::Packet> {
        self.watched.def(cx, kind, id, name)
    }

    fn lookup(
        &mut self,
        cx: &mut Cx<Self::Packet>,
        kind: u8,
        by_name: bool,
        key: &Value<Self::Packet>,
    ) -> Result<Value<Self::Packet>, Value<Self::Packet>> {
        self.watched.lookup(cx, kind, by_name, key)
    }

    fn lacks(&mut self, cx: &mut Cx<Self::Packet>, v: &Value<Self::Packet>) -> Option<Value<Self::Packet>> {
        self.watched.lacks(cx, v)
    }

    fn shown(&mut self, cx: &mut Cx<Self::Packet>, v: &Value<Self::Packet>) -> Option<String> {
        self.watched.shown(cx, v)
    }

    fn took(&mut self, kept: bool, out: &mut Vec<(u64, u64)>) {
        self.watched.took(kept, out);
    }

    fn again(&mut self, cx: &mut Cx<Self::Packet>, again: Again<'_, Self::Packet>, inputs: &[(u64, u64)]) {
        let of = again.on;
        let note = match again.compare {
            Some((op, rhs)) => {
                let mut s = format!("{} ", op.as_str());
                crate::text::js_num(&mut s, rhs);
                s.push_str(if matches!(again.answer, Value::Bool(true)) { ": true" } else { ": false" });
                (s, None, None)
            }
            None => self.value(cx, again.answer, again.args),
        };
        self.watched.again(cx, again, inputs);
        self.noted(self.at, of, |_| note);
    }
}
