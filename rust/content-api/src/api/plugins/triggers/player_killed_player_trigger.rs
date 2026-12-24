use crate::api::model::entity::player::player::Player;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.plugins.triggers.PlayerKilledPlayerTrigger`.
pub trait PlayerKilledPlayerTrigger {
    fn on_player_killed_player<'a>(&'a self, cx: &'a Cx, _killer: Player, _killed: Player) -> ScriptFuture<'a, ()>;
    ///
    /// Return true to prevent the default action on a players death (no loot) //yeah. well. i still think it should control whole death.
    ///
    fn block_player_killed_player(&self, cx: &Cx, _killer: Player, _killed: Player) -> Result<bool>;
}
