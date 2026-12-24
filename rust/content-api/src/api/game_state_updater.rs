use crate::api::model::entity::player::player::Player;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.GameStateUpdater`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct GameStateUpdater(pub Handle);
handle!(GameStateUpdater);
impl GameStateUpdater {
    pub fn update_npc_appearances(self, cx: &Cx, _player: Player) -> Result<()> {
        crate::eng::api::game_state_updater::game_state_updater_update_npc_appearances(cx, self, _player)
    }
    pub fn update_player_appearances(self, cx: &Cx, _player: Player) -> Result<()> {
        crate::eng::api::game_state_updater::game_state_updater_update_player_appearances(cx, self, _player)
    }
}
