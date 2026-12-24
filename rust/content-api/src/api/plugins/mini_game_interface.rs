use crate::api::model::entity::player::player::Player;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.plugins.MiniGameInterface`.
pub trait MiniGameInterface {
    fn get_mini_game_id(&self, cx: &Cx) -> Result<i32>;
    fn get_mini_game_name(&self, cx: &Cx) -> Result<Option<String>>;
    fn is_members(&self, cx: &Cx) -> Result<bool>;
    ///
    /// Runs inside {@code Player.sendMiniGameComplete} (Player.java:2770-2786), on the task of the plugin that completes
    /// the minigame, so it takes that plugin's script (codemod {@code SCRIPTED_CORE}).
    ///
    fn handle_reward(&self, cx: &Cx, _player: Player) -> Result<()>;
}
