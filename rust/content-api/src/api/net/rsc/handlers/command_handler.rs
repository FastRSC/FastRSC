use crate::api::model::entity::player::player::Player;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.net.rsc.handlers.CommandHandler`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct CommandHandler(pub Handle);
handle!(CommandHandler);
pub async fn handle_command_string(cx: &Cx, _player: Player, _s: Option<&str>) -> Result<()> {
    crate::eng::api::net::rsc::handlers::command_handler::handle_command_string(cx, _player, _s).await
}
