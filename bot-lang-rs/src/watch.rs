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
use crate::host::{Host, Made, Test};
use crate::run::cpu_remains;
use crate::value::{Cx, Value};

/// The most inputs a run is skipped by: one that read from more runs every tick.
pub const MAX_INPUTS: usize = 64;

/// What a host that a watch gates says of what its answers are read from.
pub trait Inputs {
    /// The inputs the answer just given was read from, each a key and its version as it was read, added to `out`.
    /// None for an answer that is the same all session.
    fn depended(&mut self, out: &mut Vec<(u64, u64)>);

    /// An input's version now: in bounded steps, no search and nothing that changes what the host holds.
    fn version(&mut self, key: u64) -> u64;
}

/// The call that first read from an input.
#[derive(Clone, Copy)]
enum By {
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
            match *r {
                Read::Input { key, version, by } => {
                    if host.version(key) != version {
                        return Some(match by {
                            By::Fact { on, name } => Changed::Fact { on, name },
                            By::Command(c) => Changed::Command(c),
                        });
                    }
                }
                Read::Cpu { n, yes, no } => {
                    if yes.is_some_and(|used| !cpu_remains(limit, used, n))
                        || no.is_some_and(|used| cpu_remains(limit, used, n))
                    {
                        return Some(Changed::Fact { on: None, name: Name::CpuRemaining });
                    }
                }
            }
        }
        None
    }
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
        if !self.watch.blind {
            self.host.depended(&mut self.watch.scratch);
            self.watch.note(by);
        }
    }
}

impl<H: Host + Inputs> Host for Watched<'_, H> {
    type Packet = H::Packet;

    fn kind_name(&self, kind: u8) -> &str {
        self.host.kind_name(kind)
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

    fn shared(&mut self) -> crate::mem::Shared {
        self.host.shared()
    }

    fn peer_memory(&mut self, name: &str) -> Option<std::rc::Rc<crate::mem::BotImage>> {
        self.host.peer_memory(name)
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
}
