use crate::api::model::entity::player::player::Player;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.plugins.triggers.PlayerLoginTrigger`.
pub trait PlayerLoginTrigger {
    ///
    /// Called when player logins
    ///
    fn on_player_login<'a>(&'a self, cx: &'a Cx, _player: Player) -> ScriptFuture<'a, ()>;
    fn block_player_login(&self, cx: &Cx, _player: Player) -> Result<bool>;
}
