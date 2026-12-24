use crate::api::model::entity::player::player::Player;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.plugins.triggers.PlayerDeathTrigger`.
pub trait PlayerDeathTrigger {
    ///
    /// Called on a players death
    ///
    /// @param player
    ///
    fn on_player_death<'a>(&'a self, cx: &'a Cx, _player: Player) -> ScriptFuture<'a, ()>;
    ///
    /// Return true to prevent the default action on death (stake item drop, wild item drop etc)
    ///
    /// @param player
    /// @return
    ///
    fn block_player_death(&self, cx: &Cx, _player: Player) -> Result<bool>;
}
