//! A packet the parser throws on: a read past its payload, an opcode outside the family's map, an option the parser
//! has no case for. Nothing catches it before `guardPlayer` (Player.java:2512, Server.java:673-685), which skips the
//! rest of the player's tick and counts it.

use crate::fault::{Fault, Kind};

/// The exception's class name.
pub const MALFORMED_PACKET: &str = "fastrsc.server.protocol.MalformedPacket";

/// A `MalformedPacket` with `message`.
pub fn malformed(message: impl Into<String>) -> Fault {
    Fault::new(Kind::Runtime, MALFORMED_PACKET, Some(message.into()))
}
