//! What the runtime asks of the world, as the lab's `lang/host.ts` answers it: `bot`'s facts, the facts of what the bot
//! sees, each command as its packet, a fact compared with a number as one test, and the defs: their facts, lookups,
//! and whether the realm running has them.

use crate::api::{Command, CompareOp, Name};
use crate::value::{Cx, Value};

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
}
