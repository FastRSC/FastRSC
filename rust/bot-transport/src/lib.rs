//! A JVM's bot transport as the Rust world serves it (docs/bot-transport.md, docs/launcher-tunnel.md §6): links over
//! the endpoint's WebSocket and over TCP, each carrying many characters as channels, every channel a connection of its
//! own to its world. A deliberate deviation (design §2, D-bot-transport).
//!
//! The wire is `fastrsc-botlink`'s, shared with the links' clients. What the transport asks of a world is [`Hooks`];
//! what it asks of the store is [`Hooks::token_kind`]; the map's links are [`map::MapLinks`], whose stand-in refuses
//! each.

#![forbid(unsafe_code)]

pub mod bot_channel;
pub mod bot_link;
pub mod bot_settings;
pub mod bot_transport;
pub mod bot_zstd;
pub mod family;
pub mod link_io;
pub mod map;
pub mod memory_link;
mod monitor;
pub mod pipes;
pub mod session;
mod timers;
pub mod web_sockets;

pub use bot_channel::{BotChannel, Carrier, State};
pub use bot_link::{BotLink, Fed, Pipe};
pub use bot_settings::BotSettings;
pub use bot_transport::{BotTransport, Bucket, Hooks, LinkStats, LinkTotals, Opener, Seats, Shared, World};
pub use bot_zstd::BotZstd;
pub use fastrsc_botlink::wire;
pub use memory_link::MemoryLink;
pub use web_sockets::{Listener, Opening, WebSockets};

pub(crate) trait Locked<T> {
    fn locked(&self) -> std::sync::MutexGuard<'_, T>;
}

impl<T> Locked<T> for std::sync::Mutex<T> {
    fn locked(&self) -> std::sync::MutexGuard<'_, T> {
        self.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}
