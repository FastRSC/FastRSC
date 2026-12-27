//! What the engine knows of the network: a connection as the game thread sees it, a decoded packet, and the events
//! of a connection in the order the network saw them. The transport itself (sockets, threads, the frame decoder) is
//! the daemon's, which adapts its own connections to these.

pub mod bot_notes;
#[cfg(feature = "host")]
pub mod bot_watch;
#[cfg(feature = "host")]
pub mod disk_lists;
pub mod engine_frames;
#[cfg(feature = "host")]
pub mod engine_inproc;
#[cfg(feature = "host")]
pub mod engine_link;
#[cfg(feature = "host")]
pub mod engine_links;
#[cfg(feature = "host")]
pub mod engine_socket;
#[cfg(feature = "host")]
pub mod engine_world;
pub mod hosted_engine;
#[cfg(feature = "host")]
pub mod hosted_memory_asks;
#[cfg(feature = "host")]
pub mod hosted_seat;
#[cfg(feature = "host")]
pub mod hosted_users;
#[cfg(feature = "host")]
pub mod map_control;
#[cfg(feature = "host")]
pub mod map_controls;
#[cfg(feature = "host")]
pub mod map_endpoint;
#[cfg(feature = "host")]
pub mod map_link;
#[cfg(feature = "host")]
pub mod map_links;
#[cfg(feature = "host")]
pub mod map_started;
pub mod packet_filter;
pub mod pcap;

use fastrsc_prelogin::families::OpcodeCheck;
use fastrsc_prelogin::frame_reader::{Client, Framing};
use fastrsc_prelogin::isaac::Isaac;

/// The world as its bot transport serves it (`BotTransport.World`, docs/bot-transport.md): the tick's flush point,
/// and the map controls' news of the game (`BotTransport.World.controls`, docs/2026-11-24-world-map.md §7.8). Game
/// thread. A deliberate deviation (design §2, D-bot-transport).
pub trait BotWorld {
    /// The tick's updates start: what the world writes to a channel now waits for the flush point.
    fn tick_started(&self);

    /// The world's tick is `tick` from now on.
    fn at_tick(&self, _tick: i64) {}

    /// After the updates: each hosted-family channel sent its SEAT, of what `seats` says of its player; then every
    /// link sends what the world wrote as one batch.
    fn flush_point(&self, seats: &mut dyn crate::net::hosted_engine::TickHooks);

    /// A player of `hash` joined the world: a takeover's map controls control it from now on.
    /// A deliberate deviation (design §2, D-map-control).
    fn joined(&self, hash: i64);

    /// The player of `hash` left the world: its map controls end with it.
    fn left(&self, hash: i64);

    /// The session the map started for `hash` is logged out for a direct login of its character, here or with
    /// `elsewhere` on another world.
    fn taken_over(&self, hash: i64, elsewhere: bool);

    /// A website session's news from the bus, for the map links of the world's transport
    /// (`maps()::session`, GameServer.java:722).
    fn map_session(&self, s: crate::social::map_session::MapSession);
}

/// One client connection, as the game thread uses it.
pub trait Connection {
    /// The accept ordinal on this boot, from 0.
    fn ordinal(&self) -> u32;

    /// The client's IP address, as text.
    fn host_address(&self) -> String;

    /// The connection as Java's `toString` names it in a line that logs it: a hosted seat's own; its ordinal for any
    /// other.
    fn describe(&self) -> String {
        format!("connection {}", self.ordinal())
    }

    /// Hands bytes to the writer, in order.
    fn write(&self, bytes: Vec<u8>);

    /// Hands the first `length` bytes of `buf` to the writer, in order with every other write, and gives `buf` to
    /// `sent` once they are written and it is no longer read, on any thread; or never, where the writer keeps it.
    fn write_lent(&self, mut buf: Vec<u8>, length: usize, _sent: Box<dyn FnOnce(Vec<u8>) + Send>) {
        buf.truncate(length);
        self.write(buf);
    }

    /// Upstream's `Channel.close()`.
    fn close(&self);

    /// Closes once everything written before is out: the logout's `writeAndFlush(...).addListener(CLOSE)`
    /// (ActionSender.java:1146).
    fn close_after_writes(&self);

    /// Marks whether a player is in the world on this connection; a packet read from now on is a player's.
    fn joined(&self, joined: bool);

    /// The player the connection now carries, which the transport names in what it logs of it.
    fn named(&self, _player: &str) {}

    /// An ISAAC family's player joins: its inbound frames are ISAAC-decoded from the next on, under the family's
    /// check.
    fn authentic(&self, isaac: Isaac, check: Option<OpcodeCheck>);

    /// A family without ISAAC joins: its inbound frames are its framing's from the next on.
    fn plain(&self, framing: Framing);

    /// The bytes handed to the writer so far, and whether the server has asked to close: a test host's fences.
    fn bytes_written(&self) -> u64 {
        0
    }

    fn closing(&self) -> bool {
        false
    }

    /// The client's port, by which a test host names the connection.
    fn client_port(&self) -> u16 {
        0
    }

    /// The decoder's `authenticClient` as it stands.
    fn client(&self) -> Client;

    /// Whether the connection came over WebSocket.
    fn web_socket(&self) -> bool {
        false
    }

    /// Whether the connection is a channel of a bot transport link, a deliberate deviation (design §2, D-bot-transport).
    fn bot_channel(&self) -> bool {
        false
    }

    /// Whether the connection is a browser link's channel: a bot channel whose player is held to
    /// `max_players_per_ip` and counted in it. A deliberate deviation (design §2, D-browser-link).
    fn browser_channel(&self) -> bool {
        false
    }

    /// Whether the connection is a map control: a bot channel a map link's right opened, logged in with no
    /// credential of its own. A deliberate deviation (design §2, D-map-control).
    fn map_channel(&self) -> bool {
        false
    }

    /// Whether the connection speaks the hosted protocol (docs/hosted-engine.md, docs/self-hosted-bots.md §3): its
    /// bytes are typed records to an engine and typed commands from it, and its player is sent no client's view.
    /// A deliberate deviation (design §2, D-hosted-engine).
    fn hosted(&self) -> bool {
        false
    }

    /// Whether it is a hosted seat of a trusted link, our own engine's (docs/self-hosted-bots.md §3.4): a bot channel
    /// to the login opened by a hosted token alone, held to no per-IP count and to no packet filter, whose engine makes
    /// its views. A hosted-family channel of the launcher link is hosted and not trusted. D-hosted-engine.
    fn trusted(&self) -> bool {
        false
    }

    /// A hosted seat's engine checks its player's views (docs/hosted-engine.md §6), asked before the player joined:
    /// the server then keeps the whole view of it, as a socket player's. D-hosted-engine.
    fn views_checked(&self) -> bool {
        false
    }

    /// What a hosted seat's bot cares about of the world (docs/hosted-engine.md §8), a bit each: the records of the
    /// rest are not written to it. Every bit for any other connection. D-hosted-engine.
    fn interests(&self) -> i32 {
        0xFF
    }

    /// A hosted seat's close that follows is for `code`, the CLOSED control's reason its engine is told
    /// (docs/hosted-engine.md §2); nothing for any other connection. D-hosted-engine.
    fn closing_for(&self, _code: i32) {}

    /// The CLOSED code of its player's logout (`EngineFrames.closedCode`), as the player keeps it from now on
    /// ([`crate::model::Player::closed_code`]): a hosted seat reads it as it closes, which its engine is told unless
    /// [`Connection::closing_for`] gave one (GameServer.java:663-667); nothing for any other connection.
    /// D-hosted-engine.
    fn closes_with(&self, _code: std::sync::Arc<std::sync::atomic::AtomicI32>) {}

    /// The memory of a hosted seat's bot, which its player's saves take (docs/hosted-engine.md §10); none for any other
    /// connection. D-hosted-engine.
    #[cfg(feature = "host")]
    fn hosted_memory(&self) -> Option<std::sync::Arc<dyn crate::persist::hosted_memory::Source>> {
        None
    }

    /// What a WebSocket's opening said of its client, for the login history; none for a plain socket.
    fn handshake(&self) -> Option<Handshake> {
        None
    }
}

/// `Wire.Handshake` as the login history reads it: whether it came over TLS, and its User-Agent, Origin and
/// X-Forwarded-For headers as sent.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Handshake {
    pub tls: bool,
    pub user_agent: Option<String>,
    pub origin: Option<String>,
    pub forwarded_for: Option<String>,
}

/// The transport's wakes of its writers, which a tick holds while it hands its bytes to one connection after another
/// (`SocketTransport.holdWakes`, `wakeHeld`).
pub trait Wakes {
    /// From now until [`Wakes::wake_held`] on this thread, bytes handed over wake their writer only now and then.
    fn hold(&self);

    /// The tick's bytes are all handed over.
    fn wake_held(&self);
}

/// A decoded packet: its opcode, its payload, the length its header gave, and whether a player was in the world on
/// its connection when it was read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    pub opcode: i32,
    pub payload: Vec<u8>,
    pub length: i32,
    pub joined: bool,
    /// A hosted bot's engine sent it (docs/hosted-engine.md): its opcode is a typed command's kind and its payload the
    /// command's fields, read with the hosted decoder into the record the custom parser makes.
    /// A deliberate deviation (design §2, D-hosted-engine).
    pub hosted: bool,
    /// A recorded custom client's packet played on a hosted seat (docs/hosted-engine.md §4, the relabel replay): read
    /// with the custom parser when it is handled, made into the command that reads into the same record, and read
    /// again as that command. Only a host with the test capability makes one. D-hosted-engine.
    pub relabel: bool,
    /// A map control sent it (docs/2026-11-24-world-map.md §7.8): the custom client's command, whatever the session's
    /// family. A deliberate deviation (design §2, D-map-control).
    pub map: bool,
}

impl Frame {
    /// A socket's packet.
    pub fn read(opcode: i32, payload: Vec<u8>, length: i32, joined: bool) -> Frame {
        Frame { opcode, payload, length, joined, hosted: false, relabel: false, map: false }
    }
}

/// What the network tells a world, in the order it saw it. A connection is named by its ordinal after its
/// [`NetEvent::Accepted`], which comes before anything else of it.
pub enum NetEvent {
    Accepted(Box<dyn Connection>),
    Read(u32, Frame),
    /// The connection's session id timer ran: the id the world gave it is the connection's from here, after every
    /// read before it (RSCSessionIdSender.java:29).
    SessionIdDecided(u32),
    /// The read side ended: the peer closed, or the server did and the socket is gone.
    Closed(u32),
}
