use crate::api::model::entity::game_object::GameObject;
use crate::api::model::entity::player::player::Player;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.plugins.triggers.OpBoundTrigger`.
pub trait OpBoundTrigger {
    fn on_op_bound<'a>(&'a self, cx: &'a Cx, _player: Player, _obj: GameObject, _click: i32) -> ScriptFuture<'a, ()>;
    fn block_op_bound(&self, cx: &Cx, _player: Player, _obj: GameObject, _click: i32) -> Result<bool>;
}
