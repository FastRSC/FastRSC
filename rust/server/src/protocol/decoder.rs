//! One family's parser: a frame into its record, as upstream's `PayloadParser.parse` reads it. Runs on the game
//! thread as the player's packets are processed (Player.java:2486-2514), since state at that moment decides three
//! opcodes.

use super::inbound::Inbound;
use super::parse_context::ParseContext;
use crate::fault::Fault;
use crate::net::Frame;

pub trait Decoder {
    /// The record, or none where upstream's parse returns null (nothing processed, a menu left open:
    /// Player.java:2515). An error, a `MalformedPacket`, where upstream's parse throws.
    fn decode(&self, f: &Frame, c: &dyn ParseContext) -> Result<Option<Inbound>, Fault>;
}
