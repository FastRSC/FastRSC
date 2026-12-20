//! The bot language's runtime: what runs a bot's script, a tick at a time, for every hosted character's on a server
//! and for the lab's bots in the browser (page.rs).
//!
//! A `Program` (the compiler's IR, lowered) is shared by every bot running the script; a `Bot` is a script's state
//! alone, its top-level variables; a `Machine` is the scratch a thread's ticks reuse, so a tick allocates nothing once
//! warm. The world is the `Host`'s. Nothing here needs threads, files or a clock: it builds for wasm32 as it is.

pub mod api;
mod coll;
mod host;
#[cfg(feature = "measure")]
pub mod measure;
pub mod mem;
mod obj;
#[cfg(target_arch = "wasm32")]
pub mod page;
mod program;
mod run;
pub mod sight;
pub mod text;
mod value;
pub mod walks;
mod watch;

pub use host::{Host, Lin, Made, Operand, Other, Test};
pub use program::{ArithOp, Global, MAX_NESTING, Program, Span};
pub use run::{Bot, Error, GoalState, Machine, Mark, MarkKind, Node, NodeKind, Outcome, Running, Sent, TextSpan};
pub use value::{Cmd, Cx, Heap, Site, Vals, Value};
pub use watch::{Changed, Inputs, MAX_INPUTS, Watch, Watched};

#[cfg(test)]
mod tests {
    #[test]
    fn a_value_is_16_bytes() {
        assert_eq!(std::mem::size_of::<crate::Value<u32>>(), 16);
    }
}
