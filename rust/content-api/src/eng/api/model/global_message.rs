//! `GlobalMessage` (model/GlobalMessage.java): a line for the global-message phase and its sender.

use crate::api::model::entity::player::player::Player;
use crate::api::model::global_message::GlobalMessage;
use crate::cx::Cx;
use crate::fault::Result;

pub(crate) struct Line {
    pub player: Player,
    pub message: String,
}

/// `new GlobalMessage(player, message)` (GlobalMessage.java:11-14).
pub fn global_message_new(cx: &Cx, player: Player, message: &str) -> Result<GlobalMessage> {
    Ok(cx.content().heap.alloc(Line { player, message: message.to_string() }))
}
