use crate::api::model::entity::player::player::Player;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.model.GlobalMessage`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct GlobalMessage(pub Handle);
handle!(GlobalMessage);
impl GlobalMessage {
    pub fn new(cx: &Cx, _player: Player, _message: &str) -> Result<GlobalMessage> {
        crate::eng::api::model::global_message::global_message_new(cx, _player, _message)
    }
}
