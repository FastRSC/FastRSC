//! The WebSocket port's wire, as upstream's pipeline serves it (net/RSCMultiPortDecoder.java:54-67, Netty 4.1.33):
//!
//! - TLS where the first five bytes are a TLS record, else plain, on the one port (`OptionalSslHandler`);
//! - the HTTP upgrade on `/`, any case (`HttpRequestHandler`, `WebSocketServerProtocolHandler("/", "binary", true)`),
//!   or on the path `ws_server_path` names, for a proxy that routes by path and cannot rewrite it,
//!   a deliberate deviation (design §2, D-ws-server-path);
//! - any `Origin`, or with `ws_origins` set, a browser's from those alone,
//!   a deliberate deviation (design §2, D-ws-origins);
//! - `permessage-deflate` or `deflate-frame`, whichever the client offers first
//!   (`WebSocketServerCompressionHandler`); to a bot link `permessage-deflate` alone, while the links holding a
//!   compressor are fewer than [`Options::bot_deflates`]'s permits, and only until its own zstd is granted
//!   ([`Link::stop_deflating`]), a deliberate deviation (design §2, D-browser-link);
//! - a binary frame's payload into the stream, frame and message boundaries carrying nothing; a text message echoed
//!   upper-cased (`WebSocketFrameHandler`, net/WebSocketFrameHandler.java:27-39);
//! - pings answered, a close echoed and the connection closed.
//!
//! Where Netty's pipeline breaks RFC 6455 and RFC 7692, the wire keeps to them,
//! a deliberate deviation (design §2, D-ws-close):
//! a server's close sends a Close frame and waits [`CLOSE_WAIT`] for the peer's before the socket closes; a message
//! fragmented across continuation frames is read as one, as an intermediary may fragment a message as it likes
//! (RFC 6455 §5.4); and `server_max_window_bits` under 15 is declined.
//!
//! A bot link ([`BOT_SUBPROTOCOL`]) is fastrsc's own wire, and keeps to the RFCs strictly: version 13 alone, `Upgrade`
//! and `Connection` checked, a key of 16 bytes; a text frame closes it with 1003, a frame past the limit with 1009
//! (docs/bot-transport.md §3.1). With `upstream_websocket: false` it is the port's one wire: any other upgrade is
//! refused, a deliberate deviation (design §2, D-ws-bot-links-only).
//!
//! Outbound, one binary frame per flush: upstream sends one per packet (net/RSCProtocolWebEncoder.java:16-20), and
//! both web clients join frames into one stream, so no client can tell.
//!
//! The wire here moves no bytes itself: [`handshake`] reads a request's head out of a buffer and makes its answer, and
//! a [`Link`] is fed what the socket read and appends what is to be written, so that the transport's shards, the
//! launcher and the tests drive it alike.

mod deflate;
pub mod handshake;
mod link;

pub use deflate::Deflate;
pub use handshake::{Handshake, HttpConn, HttpService, Options, Permits, Route, Routes, Upgraded};
pub use link::{Asked, Flow, HELD_KEPT, Link, binary};

use std::time::Duration;

/// `HttpObjectAggregator(65536)` and the frame decoder's `maxFramePayloadLength`.
pub const MAX_LENGTH: usize = 65536;

/// The bot transport's subprotocol (docs/bot-transport.md §3.1), which names the transport and not its protocol, so a
/// link of another is told so.
pub const BOT_SUBPROTOCOL: &str = "fastrsc-bot.1";

/// A map link's subprotocol (docs/2026-11-24-world-map.md §7.1): the bot transport's framing for a page's live map,
/// which is never a game session. Served wherever [`BOT_SUBPROTOCOL`] is, held to its rules, with no
/// `permessage-deflate`: its frames go as they were made, once for every link of an audience. Plain alone: one that
/// came over TLS is refused, 403. A deliberate deviation (design §2, D-map-link).
pub const MAP_SUBPROTOCOL: &str = "fastrsc-map.1";

/// Whether `subprotocol` is a link of the bot transport's: a bot link's or a map link's.
pub fn transport_link(subprotocol: Option<&str>) -> bool {
    matches!(subprotocol, Some(BOT_SUBPROTOCOL) | Some(MAP_SUBPROTOCOL))
}

/// `SslHandler`'s default `handshakeTimeoutMillis` (Netty 4.1.33).
pub const HANDSHAKE_TIMEOUT: Duration = Duration::from_millis(10_000);
/// How long a Close this side sent waits for the peer's before the socket closes anyway (RFC 6455 §7.1.1).
pub const CLOSE_WAIT: Duration = Duration::from_millis(2_000);

/// RFC 6455 §7.4.1's status codes this side sends.
pub const NORMAL: u16 = 1000;
pub const GOING_AWAY: u16 = 1001;
pub const PROTOCOL_ERROR: u16 = 1002;
pub const UNSUPPORTED_DATA: u16 = 1003;
pub const INVALID_PAYLOAD: u16 = 1007;
pub const TOO_BIG: u16 = 1009;
pub const INTERNAL_ERROR: u16 = 1011;

/// Whether a connection's first five bytes open a TLS record: its content type, 20 to 23, and major version 3
/// (`SslHandler.isEncrypted`).
pub fn is_tls(first: &[u8]) -> bool {
    first.len() >= 5 && (20..=23).contains(&first[0]) && first[1] == 3
}
