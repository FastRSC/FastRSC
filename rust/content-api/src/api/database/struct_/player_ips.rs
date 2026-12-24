#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.database.struct.PlayerIps`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct PlayerIps(pub Handle);
handle!(PlayerIps);
impl PlayerIps {
    pub fn creation_ip(self, cx: &Cx) -> Result<Option<String>> {
        crate::eng::api::database::struct_::player_ips::player_ips_creation_ip(cx, self)
    }
    pub fn set_creation_ip(self, cx: &Cx, _value: Option<String>) -> Result<()> {
        crate::eng::api::database::struct_::player_ips::player_ips_set_creation_ip(cx, self, _value)
    }
    pub fn login_ip(self, cx: &Cx) -> Result<Option<String>> {
        crate::eng::api::database::struct_::player_ips::player_ips_login_ip(cx, self)
    }
    pub fn set_login_ip(self, cx: &Cx, _value: Option<String>) -> Result<()> {
        crate::eng::api::database::struct_::player_ips::player_ips_set_login_ip(cx, self, _value)
    }
}
