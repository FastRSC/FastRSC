//! What a viewer's client draws over the mobs in its lists, and the chat lines waiting for room: the rules the hosted
//! engine's model of a seat's client keeps too (`fastrsc_engine_link::overheads`), on the world's ids.

use crate::model::{ChatLine, MobRef, NpcId, PlayerId};
use crate::protocol::client_profile::ClientProfile;
pub use fastrsc_engine_link::overheads::{BARS, BUBBLES, CHAT, KINDS, PINNED, PROJECTILES, Speaker, Stamps, WINDOW};

/// A viewer's entries and its lines waiting. Game thread. Deliberate deviations (design §2, U254, U255, U256, U261).
pub type Overheads = fastrsc_engine_link::overheads::Overheads<PlayerId, NpcId, ChatLine>;

/// The slots of `kind` the client of `profile` has.
pub fn slots(kind: usize, profile: &ClientProfile) -> i32 {
    all_slots(profile)[kind]
}

/// The slots of every kind the client of `profile` has.
pub fn all_slots(profile: &ClientProfile) -> [i32; KINDS] {
    fastrsc_engine_link::overheads::slots(profile.overhead_slots, profile.projectile_slots)
}

/// A waiting line's speaker, of the world's mob.
pub fn speaker(m: MobRef) -> Speaker<PlayerId, NpcId> {
    match m {
        MobRef::Player(p) => Speaker::Player(p),
        MobRef::Npc(n) => Speaker::Npc(n),
    }
}
