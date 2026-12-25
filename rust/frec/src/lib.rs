//! The flight recorder: what the process did, kept to look back on. Each thread writes events (a world's tick with its
//! phases, a handler that ran long, each thread's CPU each second, the allocator's figures, marks such as a stop or a
//! caught panic) into rings of its own at a few nanoseconds an event; a flusher appends the always tier to a
//! repository of compressed files a day long, and a dump writes the last minute with the detail tier (each packet's
//! handler and each player's turn, the last 30 to 60 s of a busy world) on a crash, a stall or an operator's ask.
//! `fastrsc-frec` prints a recording, sums it, writes each world's ticks as the tick trace's TSV, and exports it to
//! Perfetto or the Firefox Profiler.
//!
//! The same crate dumps every thread's stack ([`stacks`]), samples them ([`stacks::sample`]), and writes a fatal
//! signal's report ([`fatal`]), since all of them walk frame pointers and symbolize against the loaded objects.

pub mod chunk;
pub mod clock;
pub mod control;
pub mod export;
pub mod fatal;
#[cfg(feature = "jemalloc")]
pub mod heap;
pub mod read;
pub mod recorder;
pub mod ring;
pub mod schema;
pub mod stacks;
pub mod symbols;
pub mod watch;

pub use recorder::{Settings, dump, dump_named, enabled, event, mark, now, since, start, text, thread};
pub use schema::Mark;
