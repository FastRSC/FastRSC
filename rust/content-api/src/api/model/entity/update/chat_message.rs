use crate::api::model::entity::mob::Mob;
use crate::api::model::entity::player::player::Player;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.model.entity.update.ChatMessage`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ChatMessage(pub Handle);
handle!(ChatMessage);
impl ChatMessage {
    pub fn get_message_string(self, cx: &Cx) -> Result<String> {
        crate::eng::api::model::entity::update::chat_message::chat_message_get_message_string(cx, self)
    }
    pub fn new(cx: &Cx, _sender: Option<Mob>, _message: &str, _recipient: Option<Mob>) -> Result<ChatMessage> {
        crate::eng::api::model::entity::update::chat_message::chat_message_new(cx, _sender, _message, _recipient)
    }
    pub fn new_player_str(cx: &Cx, _sender2: Option<Player>, _read_string: &str) -> Result<ChatMessage> {
        crate::eng::api::model::entity::update::chat_message::chat_message_new_player_str(cx, _sender2, _read_string)
    }
}
