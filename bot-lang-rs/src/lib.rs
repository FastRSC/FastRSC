//! The bot language's runtime: the lab's TypeScript interpreter (web/frontend/src/lab/bots/lang/run.ts), tick for tick
//! the same, for running every hosted character's script on a server.
//!
//! A `Program` (the compiler's IR, lowered) is shared by every bot running the script; a `Bot` is a script's state
//! alone, its top-level variables; a `Machine` is the scratch a thread's ticks reuse, so a tick allocates nothing once
//! warm. The world is the `Host`'s. Nothing here needs threads, files or a clock: it builds for wasm32 as it is.

pub mod api;
mod host;
mod program;
mod run;
pub mod text;
mod value;
mod watch;

pub use host::{Host, Made};
pub use program::{Global, MAX_NESTING, Program, Span};
pub use run::{Bot, Error, GoalState, Machine, Mark, MarkKind, Outcome, Running, Sent, TextSpan};
pub use value::{Cx, Heap, Site, Vals, Value};
pub use watch::{Watch, Watched};

#[cfg(test)]
mod tests {
    #[test]
    fn a_value_is_16_bytes() {
        assert_eq!(std::mem::size_of::<crate::Value<u32>>(), 16);
    }
}
