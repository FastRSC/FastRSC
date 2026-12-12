//! What the runtime asks of the world, as the lab's `lang/host.ts` answers it: `bot`'s facts, the facts of what the bot
//! sees, each command as its packet, and a fact compared with a number as one test.

use crate::api::{Command, CompareOp, Name};
use crate::value::{Cx, Value};

/// A command's packet, or why it cannot be made, a warning: its target is not there.
pub enum Made<P> {
    Packet {
        packet: P,
        /// What it does, as the trace says it: "Chop Willow Tree (16, 10)".
        why: Value<P>,
        /// It is idle: it sends nothing and is no command to the cap of four.
        idle: bool,
    },
    Warn(Value<P>),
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
}
