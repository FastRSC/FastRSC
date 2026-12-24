#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.database.struct.PlayerLoginData`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct PlayerLoginData(pub Handle);
handle!(PlayerLoginData);
impl PlayerLoginData {
    pub fn password(self, cx: &Cx) -> Result<Option<String>> {
        crate::eng::api::database::struct_::player_login_data::player_login_data_password(cx, self)
    }
    pub fn salt(self, cx: &Cx) -> Result<Option<String>> {
        crate::eng::api::database::struct_::player_login_data::player_login_data_salt(cx, self)
    }
}
