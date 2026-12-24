use crate::api::model::entity::player::player::Player;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.plugins.triggers.PlayerRangePlayerTrigger`.
pub trait PlayerRangePlayerTrigger {
    ///
    /// Called when a player ranges another player
    ///
    fn on_player_range_player<'a>(&'a self, cx: &'a Cx, _player: Player, _affected_mob: Player)
    -> ScriptFuture<'a, ()>;
    ///
    /// Return true if you wish to prevent a user from ranging a player
    ///
    fn block_player_range_player(&self, cx: &Cx, _player: Player, _affected_mob: Player) -> Result<bool>;
}
