#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.server.social.Backbone.Account`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct BackboneAccount(pub Handle);
handle!(BackboneAccount);
impl BackboneAccount {
    pub fn group_id(self, cx: &Cx) -> Result<i32> {
        crate::eng::ext::fastrsc::server::social::backbone::backbone_account_group_id(cx, self)
    }
    pub fn username(self, cx: &Cx) -> Result<String> {
        crate::eng::ext::fastrsc::server::social::backbone::backbone_account_username(cx, self)
    }
}
