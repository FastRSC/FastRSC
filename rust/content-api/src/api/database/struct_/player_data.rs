#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.database.struct.PlayerData`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct PlayerData(pub Handle);
handle!(PlayerData);
impl PlayerData {
    pub fn creation_date(self, cx: &Cx) -> Result<i64> {
        crate::eng::api::database::struct_::player_data::player_data_creation_date(cx, self)
    }
    pub fn former_name(self, cx: &Cx) -> Result<Option<String>> {
        crate::eng::api::database::struct_::player_data::player_data_former_name(cx, self)
    }
    pub fn group_id(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::database::struct_::player_data::player_data_group_id(cx, self)
    }
    pub fn login_date(self, cx: &Cx) -> Result<i64> {
        crate::eng::api::database::struct_::player_data::player_data_login_date(cx, self)
    }
    pub fn player_id(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::database::struct_::player_data::player_data_player_id(cx, self)
    }
    pub fn total_level(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::database::struct_::player_data::player_data_total_level(cx, self)
    }
    pub fn username(self, cx: &Cx) -> Result<Option<String>> {
        crate::eng::api::database::struct_::player_data::player_data_username(cx, self)
    }
}
