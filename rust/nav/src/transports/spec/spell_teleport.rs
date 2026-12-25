//! `openrsc.nav.transports.spec.SpellTeleport`.

use std::sync::Arc;

use fastrsc_game_data::server_data::ServerData;

use super::transport_spec::{Spec, TransportSpec};
use crate::transport::Transport;
use crate::transports::spell_transport::{RuneCost, SpellTransport};

/// A cast's cost, in the planner's units of 10 per walked tile.
pub const COST: i32 = 10;

/// What a cast's runes weigh ([`Transport::price`]): two hundred walked tiles.
pub const PRICE: i32 = 2000;

/// A teleport spell: cast from anywhere, it needs the Magic level and the runes, spends the runes and lands on a fixed
/// tile. `requires_quest_complete` is the quest id a quest spell needs, or `-1`, and `scroll_key` the cache key its
/// reward scroll stores, or none.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpellTeleport {
    pub spell_id: i32,
    pub magic_level: i32,
    pub runes: RuneCost,
    pub dest_x: i32,
    pub dest_z: i32,
    pub cost: i32,
    pub requires_quest_complete: i32,
    pub scroll_key: Option<String>,
}

pub fn spell(spell_id: i32, magic_level: i32, runes: RuneCost, dest_x: i32, dest_z: i32) -> Spec {
    Arc::new(SpellTeleport {
        spell_id,
        magic_level,
        runes,
        dest_x,
        dest_z,
        cost: COST,
        requires_quest_complete: -1,
        scroll_key: None,
    })
}

/// A spell the server refuses until the reward scroll of quest `quest_id` is read, which stores cache key
/// `scroll_key`.
///
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/net/rsc/handlers/SpellHandler.java#L1839>.
pub fn quest_spell(
    spell_id: i32,
    magic_level: i32,
    runes: RuneCost,
    dest_x: i32,
    dest_z: i32,
    quest_id: i32,
    scroll_key: &str,
) -> Spec {
    Arc::new(SpellTeleport {
        spell_id,
        magic_level,
        runes,
        dest_x,
        dest_z,
        cost: COST,
        requires_quest_complete: quest_id,
        scroll_key: Some(scroll_key.to_string()),
    })
}

impl TransportSpec for SpellTeleport {
    fn expand(&self, _env: &ServerData, id: &str) -> Vec<Box<dyn Transport>> {
        vec![Box::new(
            SpellTransport::new(
                self.spell_id,
                self.magic_level,
                self.runes.clone(),
                self.dest_x,
                self.dest_z,
                self.cost,
                PRICE,
                self.requires_quest_complete,
                self.scroll_key.clone(),
            )
            .with_placement(id),
        )]
    }
}
