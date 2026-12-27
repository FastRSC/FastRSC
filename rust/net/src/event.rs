//! What the network threads and a world share: a connection, the events of it in the order they were seen, and the
//! transport that accepts connections and moves their bytes off the game thread.

use crate::frame::Frame;
use crate::ws::Handshake;
use fastrsc_prelogin::families::OpcodeCheck;
use fastrsc_prelogin::frame_reader::{Client, Framing};
use fastrsc_prelogin::isaac::Isaac;
use std::any::Any;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// One client connection, as the network threads and the game thread share it: the accept ordinal, the bytes handled
/// so far, whether it has closed, and the outbound path. The world's view of the connection (its pre-login state, its
/// player) lives on the game thread, not here.
pub trait Connection: Send + Sync {
    /// The accept ordinal on this boot, from 0.
    fn ordinal(&self) -> u32;

    /// The client's port, which the harness names the connection by.
    fn client_port(&self) -> u16;

    /// The client's IP address, as text ([`crate::trusted::host_address`]).
    fn host_address(&self) -> String;

    /// The connection as Java's `toString` names it in a line that logs it: a bot channel's and a hosted seat's own;
    /// its ordinal for any other.
    fn describe(&self) -> String {
        format!("connection {}", self.ordinal())
    }

    /// When its socket was accepted, before any PROXY header, TLS or WebSocket opening: when upstream's channel becomes
    /// active (RSCConnectionHandler.java:37).
    fn accepted(&self) -> Instant;

    /// Wire bytes of every packet decoded and queued to the world so far.
    fn bytes_handled(&self) -> u64;

    /// Whether the read side has ended and the world has been told.
    fn closed(&self) -> bool;

    /// Hands bytes to the writer, in order. Game thread.
    fn write(&self, bytes: Vec<u8>);

    /// Hands the first `length` bytes of `buf` to the writer, in order with every other write, and gives `buf` to
    /// `sent` once they are written and it is no longer read; on any thread. Game thread.
    fn write_lent(&self, buf: Vec<u8>, length: usize, sent: Box<dyn FnOnce(Vec<u8>) + Send>) {
        self.write(buf[..length].to_vec());
        sent(buf);
    }

    /// Bytes handed to the writer so far, read on the game thread or after it handed them.
    fn bytes_written(&self) -> u64;

    /// Whether the server asked to close the connection, or it has ended.
    fn closing(&self) -> bool;

    /// Upstream's `Channel.close()`: what was written before goes as far as the kernel takes it at once, the rest is
    /// dropped, and the connection ends, as Netty 4.1.33's `AbstractChannel.AbstractUnsafe.close` fails what the
    /// outbound buffer still holds. Game thread.
    fn close(&self);

    /// Closes once everything written before is out: the logout's `writeAndFlush(...).addListener(CLOSE)`
    /// (ActionSender.java:1146), which waits on a peer however slow. Game thread.
    fn close_after_writes(&self);

    /// Marks whether a player is in the world on this connection; a packet read from now on is a player's.
    fn joined(&self, joined: bool);

    /// The player the connection now carries, which the transport names in what it logs of it.
    fn named(&self, _player: &str) {}

    /// An ISAAC family's player joins: its inbound frames are ISAAC-decoded from the next on, under the family's check
    /// ([`crate::frame::FrameDecoder::authentic`]).
    fn authentic(&self, isaac: Isaac, check: Option<OpcodeCheck>);

    /// A family without ISAAC joins: its inbound frames are its framing's from the next on
    /// ([`crate::frame::FrameDecoder::plain`]).
    fn plain(&self, framing: Framing);

    /// The decoder's `authenticClient` as it stands ([`crate::frame::FrameDecoder::client`]).
    fn client(&self) -> Client;

    /// Whether the connection is a channel of a bot transport link (docs/bot-transport.md): admitted with no per-IP
    /// connection count or session id, logged in by a login token alone, its player counted against the host's bot cap
    /// rather than `max_players_per_ip`, a deliberate deviation (design §2, D-bot-transport).
    fn bot_channel(&self) -> bool {
        false
    }

    /// Whether the connection is a channel of a browser link, one the website's browser token signed in (one
    /// character's): a bot channel whose player is held to `max_players_per_ip` and counted in it, as a socket's.
    /// A deliberate deviation (design §2, D-browser-link).
    fn browser_channel(&self) -> bool {
        false
    }

    /// Whether the connection is a map control (docs/2026-11-24-world-map.md §7.8): a bot channel a map link's right
    /// opened, the character played from the map, logged in with no credential of its own, its player held to
    /// `max_players_per_ip` and counted in it, as a socket's. A deliberate deviation (design §2, D-map-control).
    fn map_channel(&self) -> bool {
        false
    }

    /// Whether the connection is a hosted-family channel (docs/self-hosted-bots.md §3): a bot channel whose bytes are
    /// a seat's typed records and commands. A deliberate deviation (design §2, D-hosted-family).
    fn hosted(&self) -> bool {
        false
    }

    /// What a hosted-family channel's bot cares about of the world, a bit each; every bit for any other connection.
    fn interests(&self) -> i32 {
        0xFF
    }

    /// A hosted-family channel's close that follows is for `code`, the CLOSED control's; nothing for any other.
    fn closing_for(&self, _code: i32) {}

    /// The CLOSED code of its player's logout, which a hosted-family channel reads as it closes unless
    /// [`Connection::closing_for`] gave one; nothing for any other connection.
    fn closes_with(&self, _code: Arc<std::sync::atomic::AtomicI32>) {}

    /// Whether the connection came over WebSocket.
    fn web_socket(&self) -> bool {
        false
    }

    /// What a WebSocket's opening said of the client; none for TCP, or before it opened.
    fn handshake(&self) -> Option<Arc<Handshake>> {
        None
    }

    /// What its port's [`crate::socket::Opener`] said of it; none for a port without one.
    fn opened(&self) -> Option<Arc<dyn Any + Send + Sync>> {
        None
    }
}

/// What the network threads tell a world, in the order they saw it.
#[derive(Clone)]
pub enum NetEvent {
    Accepted(Arc<dyn Connection>),
    Read(Arc<dyn Connection>, Frame),
    /// The connection's session id timer ran ([`crate::gate::PreLoginGate`]): the id the world gave it is the
    /// connection's from here, after every read before it (RSCSessionIdSender.java:29).
    SessionIdDecided(Arc<dyn Connection>),
    /// The read side ended: the peer closed, or the server did and the socket is gone.
    Closed(Arc<dyn Connection>),
}

impl NetEvent {
    pub fn connection(&self) -> &Arc<dyn Connection> {
        match self {
            NetEvent::Accepted(c) | NetEvent::Read(c, _) | NetEvent::SessionIdDecided(c) | NetEvent::Closed(c) => c,
        }
    }
}

/// Where a transport's events go, on the thread that saw each.
pub type Sink = Arc<dyn Fn(NetEvent) + Send + Sync>;

/// Accepts client connections and moves their bytes, off the game thread. Every event goes to the sink in the order it
/// happened on its connection; a connection's [`NetEvent::Accepted`] comes before anything else of it.
pub trait Transport {
    fn start(&self, port: u16, sink: Sink) -> std::io::Result<()>;

    fn port(&self) -> u16;

    /// The connection from `client_port` to this transport's `listen_port`, once accepted and until forgotten. A client
    /// port names a connection only together with the port it reached, and only until the host is done with it: the
    /// system hands a client port out again once its connection has closed.
    fn connection_from(&self, listen_port: u16, client_port: u16) -> Option<Arc<dyn Connection>>;

    /// Every connection a test host may still ask about, accepted and not forgotten.
    fn host_connections(&self) -> Vec<Arc<dyn Connection>>;

    /// Waits until the connection from `client_port` to `listen_port` is accepted; none on timeout.
    fn await_accepted(&self, listen_port: u16, client_port: u16, timeout: Duration) -> Option<Arc<dyn Connection>>;

    /// The host is done with the connection from `client_port` to `listen_port`, which has ended: a later one from
    /// that port is a new connection, which [`Transport::await_accepted`] waits for.
    fn forget(&self, listen_port: u16, client_port: u16);

    fn close(&self);
}
