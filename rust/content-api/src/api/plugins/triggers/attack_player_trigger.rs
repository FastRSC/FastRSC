use crate::api::model::entity::player::player::Player;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.plugins.triggers.AttackPlayerTrigger`.
pub trait AttackPlayerTrigger {
    fn on_attack_player<'a>(&'a self, cx: &'a Cx, _player: Player, _affectedmob: Player) -> ScriptFuture<'a, ()>;
    ///
    /// Return true if you wish to prevent a user from attacking a mob
    ///
    fn block_attack_player(&self, cx: &Cx, _player: Player, _affectedmob: Player) -> Result<bool>;
}
