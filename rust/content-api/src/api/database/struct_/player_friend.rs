#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.database.struct.PlayerFriend`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct PlayerFriend(pub Handle);
handle!(PlayerFriend);
impl PlayerFriend {
    pub fn former_name(self, cx: &Cx) -> Result<Option<String>> {
        crate::eng::api::database::struct_::player_friend::player_friend_former_name(cx, self)
    }
    pub fn player_name(self, cx: &Cx) -> Result<Option<String>> {
        crate::eng::api::database::struct_::player_friend::player_friend_player_name(cx, self)
    }
}
