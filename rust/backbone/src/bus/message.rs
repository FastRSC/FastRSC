//! `fastrsc.backbone.bus.Message`: one message between worlds: its sender, its destination, a kind the receiver
//! dispatches on, and a body that is all data.

/// `to` for every world of the deployment but the sender.
pub const EVERY_WORLD: i32 = 0;
/// `to` for every world of the deployment, the sender too: a sender that applies its own messages in the bus's order,
/// among every other world's, reads them back.
pub const ALL_WORLDS: i32 = -1;
/// The bus's own kind: a world declared down.
pub const WORLD_DOWN: i32 = 0;

/// A keyed message: the bus keeps the latest per (kind, key, scope), and a world that joins reads them before it
/// follows the bus. A message with a lower epoch than the one kept changes nothing; a retire removes what is kept.
/// `scope` is a second part of the key: a presence's realm, 0 for any other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Key {
    pub key: i64,
    pub scope: i32,
    pub epoch: i64,
    pub retire: bool,
}

/// `id`: the bus's order, assigned when the message is written, 0 before; `from` and `instance`: the sending world's
/// number and instance; `to`: the receiving world's number, [`EVERY_WORLD`] or [`ALL_WORLDS`]; `kind`: what the body
/// is, 0 the bus's own world-down; `key`: for a keyed message, what the bus keeps for worlds that join later.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Message {
    pub id: i64,
    pub from: i32,
    pub instance: i64,
    pub to: i32,
    pub kind: i32,
    pub body: Vec<u8>,
    pub key: Option<Key>,
}

impl Message {
    /// A message to post: the bus fills in the id and the sender. Kind 0 is the bus's own: a programming bug.
    pub fn of(to: i32, kind: i32, body: Vec<u8>) -> Message {
        assert!(kind != WORLD_DOWN, "kind 0 is the bus's own");
        Message { id: 0, from: 0, instance: 0, to, kind, body, key: None }
    }

    /// This message keyed: kept for worlds that join later under `key` and `scope` at `epoch`, or retiring it.
    pub fn keyed(mut self, key: i64, scope: i32, epoch: i64, retire: bool) -> Message {
        self.key = Some(Key { key, scope, epoch, retire });
        self
    }

    /// As written: its id and its sender filled in.
    pub fn sent(&self, id: i64, from: i32, instance: i64) -> Message {
        Message { id, from, instance, ..self.clone() }
    }

    /// Whether the world `world` receives this message.
    pub fn reaches(&self, world: i32) -> bool {
        self.to == ALL_WORLDS || self.from != world && (self.to == EVERY_WORLD || self.to == world)
    }
}
