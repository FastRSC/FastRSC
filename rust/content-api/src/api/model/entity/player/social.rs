use crate::api::model::entity::player::player::Player;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.model.entity.player.Social`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Social(pub Handle);
handle!(Social);
impl Social {
    pub fn is_friends_with(self, cx: &Cx, _username_hash: i64) -> Result<bool> {
        crate::eng::api::model::entity::player::social::social_is_friends_with(cx, self, _username_hash)
    }
    pub fn is_ignoring(self, cx: &Cx, _username_hash: i64) -> Result<bool> {
        crate::eng::api::model::entity::player::social::social_is_ignoring(cx, self, _username_hash)
    }
    pub fn message_player_off_tutorial_if_they_are_eligible_for_global_chat(
        self,
        cx: &Cx,
        _player: Option<Player>,
    ) -> Result<()> {
        crate::eng::api::model::entity::player::social::social_message_player_off_tutorial_if_they_are_eligible_for_global_chat(cx, self, _player)
    }
    pub fn toggle_global_friend(self, cx: &Cx, _player: Player) -> Result<()> {
        crate::eng::api::model::entity::player::social::social_toggle_global_friend(cx, self, _player)
    }
}
