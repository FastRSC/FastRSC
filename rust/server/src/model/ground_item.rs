//! An item on the ground.

use super::player::{Party, Player};
use super::{GameWorld, PlayerId};
use fastrsc_world::spawn::ItemLoc;
use std::cell::Cell;
use std::rc::Rc;

/// An item on the ground. `owner` is the dropping player's username hash, 0 for none; another player sees it once it
/// is older than 64 s of game time (`GroundItem.java:129, :165`).
#[derive(Clone, Debug)]
pub struct GroundItem {
    pub id: i32,
    pub amount: i32,
    pub noted: bool,
    pub owner: i64,
    pub spawned_time: i64,
    pub x: i32,
    pub y: i32,
    /// Taken or gone: still in a view until the next update removes it there.
    pub removed: bool,
    /// The `npcdrop` attribute: an NPC dropped it (Npc.java:410).
    pub npc_drop: bool,
    /// The `isTransferIronmanItem` attribute: a Transfer Ironman owns it (GroundItem.java:68-73).
    pub transfer_ironman: bool,
    /// The player whose pack or stake it left, none when it came from the world (an NPC's drop, a spawn), and the
    /// save pass it left in (`GameWorld.savePass`): taken by another before that player is saved without it, the two
    /// are saved together (docs/item-integrity.md §14).
    pub from: Option<Rc<Source>>,
    pub left_at: i64,
    /// Its number in the world's audit log, which the lines of its leaving a pack and of its taking share; 0 before
    /// either.
    pub number: i64,
    /// How many items had been placed in its region before it ([`super::Regions::items_placed`]), set as it is
    /// placed.
    pub placed: i64,
    /// The world spawn it stands for, none for a drop.
    pub loc: Option<ItemLoc>,
    /// The `killedByMob` attribute: the username hash of a player whose death left it to the world, -1 for none
    /// (Inventory.java:518).
    pub killed_by_mob: i64,
    /// The `playerKill` attribute: a player's death left it to the killer (Inventory.java:531).
    pub player_kill: bool,
    /// The `killerHash` attribute: the killer's username hash, -1 for none (Inventory.java:532).
    pub killer_hash: i64,
    /// Content's attributes of it (Entity.java:24).
    pub attributes: super::mob::Attributes,
}

impl GroundItem {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: i32,
        amount: i32,
        noted: bool,
        owner: i64,
        spawned_time: i64,
        x: i32,
        y: i32,
        loc: Option<ItemLoc>,
    ) -> GroundItem {
        GroundItem {
            id,
            amount,
            noted,
            owner,
            spawned_time,
            x,
            y,
            removed: false,
            npc_drop: false,
            transfer_ironman: false,
            from: None,
            left_at: 0,
            number: 0,
            placed: 0,
            loc,
            killed_by_mob: -1,
            player_kill: false,
            killer_hash: -1,
            attributes: Default::default(),
        }
    }
}

/// A player whose pack or stake an item left, as the item keeps it: the player while it is in the world, then only
/// its character's id, so an item and the events and logs holding it do not keep a player gone from the world.
#[derive(Debug)]
pub struct Source {
    player: Cell<Option<PlayerId>>,
    database_id: Cell<i64>,
}

impl Source {
    /// A player's own, made with the player: `database_id` follows the player's while it is in the world
    /// ([`Source::stored`]).
    pub fn new() -> Source {
        Source { player: Cell::new(None), database_id: Cell::new(0) }
    }

    /// The player's handle, once the arena has given it.
    pub fn of(&self, player: PlayerId) {
        self.player.set(Some(player));
    }

    /// The player; none once it has left the world.
    pub fn player(&self) -> Option<PlayerId> {
        self.player.get()
    }

    /// The player's `databaseId` as it stands, written through by whoever sets it.
    pub fn stored(&self, database_id: i64) {
        self.database_id.set(database_id);
    }

    pub fn database_id(&self) -> i64 {
        self.database_id.get()
    }

    /// The player has left the world.
    pub fn gone(&self) {
        self.player.set(None);
    }
}

impl Default for Source {
    fn default() -> Source {
        Source::new()
    }
}

impl GroundItem {
    /// To a member of a party of more than one whose leader shares loot, an item whose owner is online and in the
    /// same party; an iron man's own death pile only, if it is one; else the owner's or nobody's. The owner's test is
    /// a deliberate deviation (design §2, U160).
    pub fn belongs_to(&self, world: &GameWorld, p: &Player) -> bool {
        if shares_loot(p)
            && let Some(online) = world.online_player(self.owner)
            && Party::same(&world.player(online).party, &p.party)
        {
            return true;
        }
        if p.iron_man != 0 && self.killed_by_mob != -1 {
            return self.killed_by_mob == p.username_hash;
        }
        p.username_hash == self.owner || self.owner == 0
    }
}

/// `p` is a member of a party of more than one whose leader shares loot (GroundItem.java:108-111).
pub fn shares_loot(p: &Player) -> bool {
    p.party.as_ref().is_some_and(|party| {
        let party = party.borrow();
        party.members.len() > 1 && party.leader.as_ref().is_some_and(|l| l.borrow().share_loot > 0)
    })
}
