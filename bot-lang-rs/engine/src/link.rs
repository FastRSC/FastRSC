//! The hosted engine's link to a JVM's worlds (docs/hosted-engine.md §2-§4): frames each way, a seat's records and its
//! commands, and the world's changes it mirrors (`world`). It reads and writes bytes alone, whatever carries them: a
//! byte stream (`stream`: a Unix socket, `socket` with feature `socket`, or a pipe), or memory between two WebAssembly
//! modules.

pub mod command;
pub mod frames;
pub mod records;
#[cfg(all(feature = "socket", unix))]
pub mod socket;
pub mod stream;
pub mod world;

pub use command::*;
pub use frames::*;
pub use records::*;
pub use world::{Mirror, Section};
