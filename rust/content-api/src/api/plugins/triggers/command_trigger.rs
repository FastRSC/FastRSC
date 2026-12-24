use crate::api::model::entity::player::player::Player;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.plugins.triggers.CommandTrigger`.
pub trait CommandTrigger {
    fn on_command<'a>(
        &'a self,
        cx: &'a Cx,
        _player: Player,
        _cmd: String,
        _args: Arr<Option<String>>,
    ) -> ScriptFuture<'a, ()>;
    fn block_command(&self, cx: &Cx, _player: Player, _cmd: String, _args: Arr<Option<String>>) -> Result<bool>;
}
