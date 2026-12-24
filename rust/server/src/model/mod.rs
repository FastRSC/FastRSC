//! One world's state, owned by its game thread. Entities live in the world's arenas and are named by handles: an
//! entity upstream compares by identity keeps its handle for as long as anything may still hold it.

pub mod arena;
pub mod collision;
pub mod game_world;
pub mod ground_item;
pub mod ground_items;
pub mod mob;
pub mod npc;
pub mod pid_order;
pub mod player;
pub mod players_by_hash;
pub mod regions;
pub mod scenery_changes;
pub mod scenery_ledger;
pub mod shop;
pub mod snapshots;
pub mod world_object;

pub use collision::Collision;
pub use game_world::GameWorld;
pub use ground_item::GroundItem;
pub use ground_items::GroundItems;
pub use mob::{ChatLine, CombatState, Mob, Projectile};
pub use npc::Npc;
pub use pid_order::PidOrder;
pub use player::Player;
pub use players_by_hash::PlayersByHash;
pub use regions::Regions;
pub use scenery_changes::SceneryChanges;
pub use scenery_ledger::SceneryLedger;
pub use shop::Shop;
pub use snapshots::Snapshots;
pub use world_object::WorldObject;

/// An NPC object: its place in the world's NPC arena, which it keeps from its making, whatever its server index
/// becomes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NpcId(pub u32);

/// A player object: one session's player, in the world's player arena ([`arena`]): held by the world's list while
/// the player is in it, and by whatever else keeps the handle past a tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PlayerId(pub(crate) arena::Slot);

/// A registered scenery or boundary object: its place in the world's object arena.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ObjectId(pub u32);

/// An item on the ground, in the world's ground item arena ([`arena`]): held by its tile while it lies there, by
/// the removal log while that keeps it, and by whatever else keeps the handle past a tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ItemId(pub(crate) arena::Slot);

impl ItemId {
    /// What `System.identityHashCode` is read for: telling two items apart without reading either.
    pub fn bits(self) -> u64 {
        self.0.bits()
    }

    /// The item [`ItemId::bits`] names: how the content, which holds no object of the engine's, names one.
    pub fn from_bits(bits: u64) -> ItemId {
        ItemId(arena::Slot::from_bits(bits))
    }
}

impl PlayerId {
    /// The player as one number: how the content, which holds no object of the engine's, names one.
    pub fn bits(self) -> u64 {
        self.0.bits()
    }

    /// The player [`PlayerId::bits`] names.
    pub fn from_bits(bits: u64) -> PlayerId {
        PlayerId(arena::Slot::from_bits(bits))
    }
}

/// A mob, upstream's `Mob` reference: a player or an NPC.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MobRef {
    Player(PlayerId),
    Npc(NpcId),
}

impl MobRef {
    pub fn is_player(self) -> bool {
        matches!(self, MobRef::Player(_))
    }
}
