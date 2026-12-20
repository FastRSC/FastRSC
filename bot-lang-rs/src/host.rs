//! What the runtime asks of the world, as the lab's `lang/host.ts` answers it: `bot`'s facts, the facts of what the bot
//! sees, each command as its packet, a fact compared with a number as one test, and the defs: their facts, lookups,
//! and whether the realm running has them.

use crate::api::{Command, CompareOp, Name};
use crate::program::ArithOp;
use crate::value::{Cx, Value};

/// A fact a test read, as the script asked it: of the bot (`on` None) or of a handle, with its arguments (None for a
/// property), and the arithmetic the test did on its number: `bot.level("Hits") * 2`.
pub struct Operand<'a, P> {
    pub on: Option<(u8, u64)>,
    pub name: Name,
    pub args: Option<&'a [Value<P>]>,
    pub lin: Option<Lin>,
}

/// One operation on a fact's number with a constant: `fact op k`, or `k op fact` where `fact_first` is false.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lin {
    pub op: ArithOp,
    pub k: f64,
    pub fact_first: bool,
}

impl Lin {
    /// `n`, the fact's number, as the test's arithmetic makes it.
    pub fn apply(self, n: f64) -> f64 {
        let (a, b) = if self.fact_first { (n, self.k) } else { (self.k, n) };
        match self.op {
            ArithOp::Add => a + b,
            ArithOp::Sub => a - b,
            ArithOp::Mul => a * b,
            ArithOp::Div => a / b,
            ArithOp::Rem => a % b,
        }
    }
}

/// A test a run made of facts alone, and constants: what it came to is all the script took of them.
pub enum Test<'a, P> {
    /// A fact used only as a condition: whether its answer is truthy.
    Truthy(Operand<'a, P>),
    /// Facts' numbers compared: with another's, or with a number the run made of no fact.
    Compare(Operand<'a, P>, CompareOp, Other<'a, P>),
}

pub enum Other<'a, P> {
    Num(f64),
    Fact(Operand<'a, P>),
}

/// A command's packet; or why it cannot be made, a warning: its target is not there; or why it must not be, a fault
/// that stops the bot: a command its target's def has on another realm only.
pub enum Made<P> {
    Packet {
        packet: P,
        /// What it does, as the trace says it: "Chop Willow Tree (16, 10)".
        why: Value<P>,
        /// It is idle: it sends nothing and is no command to the cap of four.
        idle: bool,
    },
    Warn(Value<P>),
    Fault(Value<P>),
}

pub trait Host {
    /// A command's packet, as the host makes it: sent when the tick returns the command.
    type Packet: Clone;

    /// What kind of thing a handle's `kind` is, as a template shows a handle: "[npc]".
    fn kind_name(&self, kind: u8) -> &str;

    /// `bot.name`, or `bot.name(args)`.
    fn bot(
        &mut self,
        cx: &mut Cx<Self::Packet>,
        name: Name,
        args: Option<&[Value<Self::Packet>]>,
    ) -> Value<Self::Packet>;

    /// A fact of something the host handed the script: `tree.x`.
    fn member(
        &mut self,
        cx: &mut Cx<Self::Packet>,
        kind: u8,
        id: u64,
        name: Name,
        args: Option<&[Value<Self::Packet>]>,
    ) -> Value<Self::Packet>;

    fn command(&mut self, cx: &mut Cx<Self::Packet>, cmd: Command, args: &[Value<Self::Packet>]) -> Made<Self::Packet>;

    /// A number fact of the bot (`on` None) or of something seen, compared with a number, as one test: None when it is
    /// not a fact the host tests so, and the runtime reads both sides instead.
    fn compare(
        &mut self,
        cx: &mut Cx<Self::Packet>,
        on: Option<(u8, u64)>,
        name: Name,
        args: &[Value<Self::Packet>],
        op: CompareOp,
        rhs: f64,
    ) -> Option<bool>;

    /// A def's fact: the game's data, the same all session.
    fn def(&mut self, cx: &mut Cx<Self::Packet>, kind: u8, id: i32, name: Name) -> Value<Self::Packet>;

    /// The def of the kind with the id (`by_name` false) or the name `key`; Err, the fault's text, when there is none
    /// or more than one.
    fn lookup(
        &mut self,
        cx: &mut Cx<Self::Packet>,
        kind: u8,
        by_name: bool,
        key: &Value<Self::Packet>,
    ) -> Result<Value<Self::Packet>, Value<Self::Packet>>;

    /// Why an argument cannot be used on the realm running, the fault's text: a def, or a skill's name given `bot`,
    /// of another realm's alone; None when it can. The same all session.
    fn lacks(&mut self, cx: &mut Cx<Self::Packet>, v: &Value<Self::Packet>) -> Option<Value<Self::Packet>>;

    /// A thing's or a def's name, as a trace's words show it (a warning's condition, `Machine` run.rs `explain`):
    /// asked with the trace alone, so no part of what the run reads, and it charges nothing. None for no name.
    fn shown(&mut self, _cx: &mut Cx<Self::Packet>, _v: &Value<Self::Packet>) -> Option<String> {
        None
    }

    /// What the answers since this was last asked took beside the tick's work, in its units: a new route's price.
    /// It counts against the tick's limit as the work does (`Machine::tick_within`; what the tick has left is
    /// `Cx::left`), a tick's trace shows it where it was asked for (`Outcome::costs`), and it is no part of the
    /// tick's `work`. Asked after each answer.
    fn aside(&mut self) -> u32 {
        0
    }

    /// What the host says of the answer just given, for a tick's trace to note at its call: a no route's lack, "no
    /// route: lacks Front door key". Asked after each answer, traced or not; None for nothing.
    fn said(&mut self) -> Option<String> {
        None
    }

    /// A test of facts begins (`Test`): what the answers from here to `tested` are read from is the test's.
    fn testing(&mut self, cx: &mut Cx<Self::Packet>) {
        let _ = cx;
    }

    /// The test begun came to `holds`, each fact it read answered as the host answered it in the test; `test` None
    /// for one that is no `Test`: a fact's answer no number, or a run that stopped in it. True when the host takes
    /// what it came to as the one input of the facts' answers (`Inputs::depended`), telling it again from the test
    /// alone; false to keep the inputs each answer was read from.
    fn tested(&mut self, cx: &mut Cx<Self::Packet>, test: Option<&Test<'_, Self::Packet>>, holds: bool) -> bool {
        let _ = (cx, test, holds);
        false
    }

    /// Two Ticks compared by their methods, not as a test of facts the host took: a Tick read from `bot.now` this run
    /// may be one of them. Printed or kept, such a Tick tells the script nothing of a later tick's; compared, the
    /// run depends on the tick.
    fn ticks_compared(&mut self) {}

    /// The user's shared memory for the tick (`memory.world`, `memory.user`): asked once, as the tick first reads
    /// either. Each bot of a user on a world runs after another, so the world's is changed by one at a time.
    fn shared(&mut self) -> crate::mem::Shared {
        crate::mem::Shared::default()
    }

    /// Another bot's memory (`memory.of(name)`): one of the user's on this world, as its last world tick left it, so
    /// that what each reads does not hang on the order they run in. None for none.
    fn peer_memory(&mut self, name: &str) -> Option<std::rc::Rc<crate::mem::BotImage>> {
        let _ = name;
        None
    }

    /// The run read memory another bot may change (`memory.world`, `memory.user`, `memory.of`): what a watch cannot
    /// tell the change of, so the next tick runs.
    fn read_shared(&mut self) {}

    /// The script asked `bot.cpu.remaining(n)`, the runtime's own to answer: the tick had taken `used` units of its
    /// limit, and the answer was `answer`. For a watch, which tells from it whether a later tick's limit would
    /// answer otherwise (`Watch::changed_within`).
    fn remaining(&mut self, n: f64, used: u32, answer: bool) {
        let _ = (n, used, answer);
    }
}
