//! `WorldLinks`: each world's link, the URL of the WebSocket endpoint of the JVM that serves it,
//! `<link_origin>/ws/<name>`, the endpoint the world published at its boot, `<name>` or `<name>:<port>`
//! (`fastrsc_websocket_name`, the port it listens on). Behind a proxy that routes each path to its port the origin is
//! the proxy's; with `ports` the origin's host is reached on each endpoint's own port, as published. Worlds of one JVM
//! share a URL, and a client keeps one link a URL. The names are read again at most every [`FRESH_NANOS`], by the
//! first caller after; a read that fails keeps the names read before. Thread-safe.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// How long the names read are used before they are read again: a second, as long as a shared cache keeps the list.
pub const FRESH_NANOS: i64 = 1_000_000_000;

/// Each world's endpoint name, by number, as the worlds published them; an error when they cannot be read.
pub type Names = dyn Fn() -> Result<HashMap<i32, String>, String> + Send + Sync;

pub struct WorldLinks {
    origin: String,
    ports: bool,
    names: Box<Names>,
    nanos: Box<dyn Fn() -> i64 + Send + Sync>,
    read: Mutex<Read>,
}

struct Read {
    names: Arc<HashMap<i32, String>>,
    at: i64,
    ever: bool,
}

impl WorldLinks {
    /// `origin` is the `ws://` or `wss://` origin the endpoints are reached at (`link_origin`).
    pub fn new(origin: &str, names: Box<Names>, nanos: Box<dyn Fn() -> i64 + Send + Sync>) -> WorldLinks {
        WorldLinks::with_ports(origin, false, names, nanos)
    }

    /// `ports`: whether each endpoint is reached on the port it published, at the origin's host (`link_ports`).
    pub fn with_ports(
        origin: &str,
        ports: bool,
        names: Box<Names>,
        nanos: Box<dyn Fn() -> i64 + Send + Sync>,
    ) -> WorldLinks {
        WorldLinks {
            origin: origin.to_string(),
            ports,
            names,
            nanos,
            read: Mutex::new(Read { names: Arc::new(HashMap::new()), at: 0, ever: false }),
        }
    }

    /// World `number`'s link URL; none for a world no JVM endpoint serves.
    pub fn url(&self, number: i32) -> Option<String> {
        let names = self.names();
        let published = names.get(&number)?;
        let (name, port) = match published.split_once(':') {
            Some((name, port)) => (name, Some(port)),
            None => (published.as_str(), None),
        };
        match port {
            Some(port) if self.ports => Some(format!("{}:{port}/ws/{name}", without_port(&self.origin))),
            _ => Some(format!("{}/ws/{name}", self.origin)),
        }
    }

    fn names(&self) -> Arc<HashMap<i32, String>> {
        let mut read = self.read.lock().expect("the names' lock");
        if read.ever && (self.nanos)().wrapping_sub(read.at) < FRESH_NANOS {
            return read.names.clone();
        }
        // The database out of reach: the names read before stand, and the next caller after a while tries again.
        if let Ok(names) = (self.names)() {
            read.names = Arc::new(names);
        }
        read.at = (self.nanos)();
        read.ever = true;
        read.names.clone()
    }
}

/// `origin` less a trailing `:<digits>`.
fn without_port(origin: &str) -> &str {
    match origin.rsplit_once(':') {
        Some((head, digits)) if !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()) => head,
        _ => origin,
    }
}
