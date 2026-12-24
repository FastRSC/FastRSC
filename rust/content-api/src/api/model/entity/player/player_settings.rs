use crate::api::model::entity::player::player::Player;
use crate::api::model::player_appearance::PlayerAppearance;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.model.entity.player.PlayerSettings`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct PlayerSettings(pub Handle);
handle!(PlayerSettings);
impl PlayerSettings {
    pub fn get_appearance(self, cx: &Cx) -> Result<PlayerAppearance> {
        crate::eng::api::model::entity::player::player_settings::player_settings_get_appearance(cx, self)
    }
    pub fn get_privacy_setting(self, cx: &Cx, _i: i32, _custom_client: bool) -> Result<i8> {
        crate::eng::api::model::entity::player::player_settings::player_settings_get_privacy_setting(
            cx,
            self,
            _i,
            _custom_client,
        )
    }
    pub fn set_appearance(self, cx: &Cx, _pa: PlayerAppearance) -> Result<()> {
        crate::eng::api::model::entity::player::player_settings::player_settings_set_appearance(cx, self, _pa)
    }
    pub fn toggle_block_chat(self, cx: &Cx, _player: Player) -> Result<()> {
        crate::eng::api::model::entity::player::player_settings::player_settings_toggle_block_chat(cx, self, _player)
    }
    pub fn toggle_block_duel(self, cx: &Cx, _player: Player) -> Result<()> {
        crate::eng::api::model::entity::player::player_settings::player_settings_toggle_block_duel(cx, self, _player)
    }
    pub fn toggle_block_private(self, cx: &Cx, _player: Player) -> Result<()> {
        crate::eng::api::model::entity::player::player_settings::player_settings_toggle_block_private(cx, self, _player)
    }
    pub fn toggle_block_trade(self, cx: &Cx, _player: Player) -> Result<()> {
        crate::eng::api::model::entity::player::player_settings::player_settings_toggle_block_trade(cx, self, _player)
    }
}
pub const PRIVACY_BLOCK_PRIVATE_MESSAGES: i32 = 1;

/// `fastrsc.content.api.model.entity.player.PlayerSettings.BlockingMode`.
java_enum!(BlockingMode { None, NonFriends, All });
impl BlockingMode {
    pub fn id(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::model::entity::player::player_settings::blocking_mode_id(cx, self)
    }
}
