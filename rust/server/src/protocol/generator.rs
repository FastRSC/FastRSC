//! A family's encoding of the engine's messages, upstream's `PayloadGenerator`
//! (net/rsc/generators/PayloadGenerator.java): stateless, one for every client of the family.

use super::client_profile::Family;
use super::outbound::Outbound;
use super::outbox::Outbox;
use crate::fault::Fault;

/// [`Generator::opcode`]'s answer for a friend list the family sends as one update per friend, each its own packet.
pub const EACH: i32 = -2;

pub trait Generator {
    /// The opcode `p` goes out as; -1 when the family's map has none, and the client is sent nothing
    /// (ActionSender.java:93-111); [`EACH`] for an [`Outbound::FriendList`] sent as its updates.
    fn opcode(&self, p: &Outbound) -> i32;

    /// The generator an [`Outbound::ServerMessage`]'s payload is kept under ([`super::outbox::Kept`]), named by its
    /// family: this one, or one every generator of the family shares when the family makes one a client, all
    /// writing a message alike.
    fn message_writer(&self) -> Family;

    /// Whether this is a hosted seat's generator ([`super::hosted_generator`]), which is no client family's: the
    /// outbox keeps none of its messages' payloads under a family and puts none of its frames off, as the Java keys
    /// them by the generator itself and defers only the custom client's.
    fn hosted(&self) -> bool {
        false
    }

    /// What a hosted seat's bot cares about ([`super::hosted_generator`]'s interests); everything for a client's.
    fn hosted_interests(&self) -> i32 {
        super::hosted_generator::ALL
    }

    /// Writes `p`'s payload into `o`, its frame begun; false when the client is sent nothing for it after all.
    fn write(&self, p: &Outbound, o: &mut Outbox) -> Result<bool, Fault>;

    /// `p`'s frames into `o`: its one frame, a friend list's updates for [`EACH`], nothing where the family maps
    /// none. A family whose `ActionSender` sends it another packet first overrides it.
    fn send(&self, p: &Outbound, o: &mut Outbox) -> Result<(), Fault> {
        send_default(self, p, o)
    }
}

/// [`Generator::send`] as the trait gives it, for an override to fall back on.
pub fn send_default<G: Generator + ?Sized>(g: &G, p: &Outbound, o: &mut Outbox) -> Result<(), Fault> {
    let opcode = g.opcode(p);
    if opcode == EACH {
        let Outbound::FriendList(list) = p else {
            panic!("only a friend list is sent as each of its updates, not {}", p.name());
        };
        for u in &list.friends {
            g.send(&Outbound::FriendUpdate(u.clone()), o)?;
        }
        return Ok(());
    }
    if opcode < 0 {
        return Ok(());
    }
    let mut o = o.begun(opcode);
    if g.write(p, &mut o)? {
        o.end();
    } else {
        o.cancel();
    }
    Ok(())
}
