//! `ChatMessage` (model/entity/update/ChatMessage.java): a line over a mob's head, as content makes it.

use crate::api::model::entity::mob::Mob;
use crate::api::model::entity::player::player::Player;
use crate::api::model::entity::update::chat_message::ChatMessage;
use crate::cx::Cx;
use crate::fault::Result;

pub(crate) struct Line {
    pub message: String,
    pub recipient: Option<Mob>,
    pub typed: bool,
}

/// `new ChatMessage(sender, message, recipient)` (the facade's ChatMessage.java:17-23): said, not typed.
pub fn chat_message_new(cx: &Cx, _sender: Option<Mob>, message: &str, recipient: Option<Mob>) -> Result<ChatMessage> {
    Ok(cx.content().heap.alloc(Line { message: message.to_string(), recipient, typed: false }))
}

/// `new ChatMessage(sender, message)` (ChatMessage.java:36-41): typed, to no one.
pub fn chat_message_new_player_str(cx: &Cx, _sender: Option<Player>, read_string: &str) -> Result<ChatMessage> {
    Ok(cx.content().heap.alloc(Line { message: read_string.to_string(), recipient: None, typed: true }))
}

pub fn chat_message_get_message_string(cx: &Cx, this: ChatMessage) -> Result<String> {
    Ok(cx.content().heap.get::<Line>(this.0)?.message.clone())
}
