//! `HpUpdate` (model/entity/update/HpUpdate.java): a party member's health shown to the party, by the server index
//! the player had as it was made.

use crate::api::model::entity::player::player::Player;
use crate::api::model::entity::update::hp_update::HpUpdate;
use crate::cx::Cx;
use crate::eng::{handles, world};
use crate::fault::Result;
use fastrsc_server::model::{GameWorld, PlayerId};

pub(crate) struct Shown {
    pub player: PlayerId,
    pub index: i32,
}

/// `new HpUpdate(player, damage)` (HpUpdate.java:11-15).
pub fn hp_update_new(cx: &Cx, player: Player, _damage: i32) -> Result<HpUpdate> {
    let p = handles::player_id(player)?;
    let index = world(cx, |w: &mut GameWorld| w.player(p).index);
    Ok(cx.content().heap.alloc(Shown { player: p, index }))
}
