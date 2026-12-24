use crate::api::model::entity::game_object::GameObject;
use crate::api::model::entity::player::player::Player;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.plugins.triggers.OpLocTrigger`.
pub trait OpLocTrigger {
    ///
    /// When a user activates an in-game Object.
    ///
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, _player: Player, _obj: GameObject, _command: String)
    -> ScriptFuture<'a, ()>;
    ///
    /// Prevent a user from activating an in-game object.
    ///
    fn block_op_loc(&self, cx: &Cx, _player: Player, _obj: GameObject, _command: String) -> Result<bool>;
}
