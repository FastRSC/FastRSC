#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.database.struct.LinkedPlayer`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct LinkedPlayer(pub Handle);
handle!(LinkedPlayer);
impl LinkedPlayer {
    pub fn banned(self, cx: &Cx) -> Result<i64> {
        crate::eng::api::database::struct_::linked_player::linked_player_banned(cx, self)
    }
    pub fn global_mute(self, cx: &Cx) -> Result<i64> {
        crate::eng::api::database::struct_::linked_player::linked_player_global_mute(cx, self)
    }
    pub fn group_id(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::database::struct_::linked_player::linked_player_group_id(cx, self)
    }
    pub fn mute_expires(self, cx: &Cx) -> Result<i64> {
        crate::eng::api::database::struct_::linked_player::linked_player_mute_expires(cx, self)
    }
    pub fn username(self, cx: &Cx) -> Result<Option<String>> {
        crate::eng::api::database::struct_::linked_player::linked_player_username(cx, self)
    }
}
