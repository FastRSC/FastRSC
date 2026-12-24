#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.login.ValidatedLogin`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ValidatedLogin(pub Handle);
handle!(ValidatedLogin);
impl ValidatedLogin {
    pub fn response_code(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::login::validated_login::validated_login_response_code(cx, self)
    }
}
