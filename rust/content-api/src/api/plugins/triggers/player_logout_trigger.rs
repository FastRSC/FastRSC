use crate::api::model::entity::player::player::Player;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.plugins.triggers.PlayerLogoutTrigger`.
pub trait PlayerLogoutTrigger {
    ///
    /// Called when player logs out (by themself, or when they're logged out by a timeout, mod etc)
    ///
    fn on_player_logout<'a>(&'a self, cx: &'a Cx, _player: Player) -> ScriptFuture<'a, ()>;
    fn block_player_logout(&self, cx: &Cx, _player: Player) -> Result<bool>;
}
