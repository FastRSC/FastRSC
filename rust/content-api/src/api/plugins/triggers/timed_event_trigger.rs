use crate::api::model::entity::player::player::Player;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.plugins.triggers.TimedEventTrigger`.
pub trait TimedEventTrigger {
    fn on_timed_event<'a>(&'a self, cx: &'a Cx, _player: Player) -> ScriptFuture<'a, ()>;
    fn block_timed_event(&self, cx: &Cx, _player: Player) -> Result<bool>;
}
