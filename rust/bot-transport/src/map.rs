//! Where the map's links meet the bot transport (docs/2026-11-24-world-map.md §7): a WebSocket upgraded with
//! `fastrsc-map.1` on the JVM's endpoint is handed to the transport's [`MapLinks`]. A deliberate deviation (design §2,
//! D-map-control).
//!
//! The links themselves, their hub and each world's map controls are the server's (`fastrsc_server::net::map_links`,
//! installed with `MapLinks::install`), which this crate cannot name: until they are installed, [`NotBuilt`] stands in
//! and refuses each link. What they need of the transport is here: a session the map starts is
//! [`crate::BotTransport::start_map`], carried by a [`crate::Carrier`] whose `map` is true, and one held since its
//! last control ended is taken up with [`crate::BotChannel::resume`].

use fastrsc_net::Log;
use fastrsc_net::socket::PendingLink;

pub trait MapLinks: Send + Sync {
    /// A map link the endpoint upgraded, not yet read or written, its client `host` as the transport resolved it;
    /// `secure` when it came over TLS, from a trusted proxy that ended it, or from loopback. On the link's shard; what
    /// it does not start is closed.
    fn take(&self, link: PendingLink, host: String, secure: bool);

    /// The transport stops: every map link ended.
    fn close(&self);
}

/// No map links installed: each is closed as it comes, and the log says so.
pub struct NotBuilt {
    pub log: Log,
}

impl MapLinks for NotBuilt {
    fn take(&self, link: PendingLink, host: String, _secure: bool) {
        (self.log)(&format!("refusing a map link from {host}: map links are not built"));
        drop(link);
    }

    fn close(&self) {}
}
