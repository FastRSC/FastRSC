//! The bot language's runtime: what runs a bot's script, a tick at a time, for every hosted character's on a server
//! and for the lab's bots in the browser (the hosted engine's lab module, engine/lab).
//!
//! A `Program` (the compiler's IR, lowered) is shared by every bot running the script; a `Bot` is a script's state
//! alone, its top-level variables; a `Machine` is the scratch a thread's ticks reuse, so a tick allocates nothing once
//! warm. The world is the `Host`'s. Nothing here needs threads, files or a clock: it builds for wasm32 as it is.

pub mod api;
pub mod asks;
mod coll;
mod host;
pub mod interest;
#[cfg(feature = "measure")]
pub mod measure;
pub mod mem;
pub mod memtree;
pub mod notes;
mod obj;
mod program;
mod run;
pub mod sets;
mod shape;
pub mod sight;
pub mod store;
pub mod text;
pub mod trace;
mod value;
pub mod walks;
mod watch;

pub use host::{Again, Host, Lin, Made, Operand, Other, Test};
pub use program::{ArithOp, Global, MAX_NESTING, Program, Span};
pub use run::{
    Bot, Error, GoalState, Machine, Mark, MarkKind, Node, NodeKind, Outcome, Recheck, Running, Sent, TextSpan,
};
pub use value::{Cmd, Cx, Heap, Site, Vals, Value};
pub use watch::{
    By, Changed, ELEM_MOST, ELEMS_MOST, Elem, Inputs, MAX_INPUTS, NOTE_MOST, Note, Noted, Recorded, Watch, Watched,
};

#[cfg(test)]
mod tests {
    #[test]
    fn a_value_is_16_bytes() {
        assert_eq!(std::mem::size_of::<crate::Value<u32>>(), 16);
    }
}
