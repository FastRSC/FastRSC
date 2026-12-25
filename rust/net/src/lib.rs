//! The server's connection layer, `:net`'s port: the game port's TCP and the WebSocket port's wire, each connection
//! read and written by one of a few IO shards, its frames handed to the world in order and its bytes written in order
//! from a bounded queue. The launcher's realm ports carry their clients' connections with the same code ([`conn`],
//! [`gate`]).

#![forbid(unsafe_code)]

pub use fastrsc_addresses::client_addresses;
pub mod conn;
pub mod event;
pub mod frame;
pub mod gate;
pub mod memory;
pub mod proxy;
pub mod seats;
pub mod shard;
pub mod socket;
pub mod tls;
pub use fastrsc_addresses::trusted;
pub mod ws;

/// Where a line for the operator goes.
pub type Log = std::sync::Arc<dyn Fn(&str) + Send + Sync>;

/// A lock taken whether or not a thread panicked holding it: what it guards is whole between any two statements here.
pub(crate) trait Locked<T> {
    fn locked(&self) -> std::sync::MutexGuard<'_, T>;
}

impl<T> Locked<T> for std::sync::Mutex<T> {
    fn locked(&self) -> std::sync::MutexGuard<'_, T> {
        self.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}
