//! `ValidatedLogin` (login/ValidatedLogin.java), kept for the signature of `::simlogin`: none is ever made.

use crate::api::login::validated_login::ValidatedLogin;
use crate::cx::Cx;
use crate::fault::{Fault, Result};

/// `responseCode` (ValidatedLogin.java:11).
pub fn validated_login_response_code(_cx: &Cx, _this: ValidatedLogin) -> Result<i32> {
    Err(Fault::from(fastrsc_server::not_built::unreachable(
        "no ValidatedLogin is ever made (LoginRequest.validateLogin)",
    )))
}
