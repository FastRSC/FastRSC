//! `LoginRequest` (login/LoginRequest.java), kept for the signature of `::simlogin`, which this server refuses
//! before its plugin runs (UnsupportedCommands).

use crate::api::login::login_request::{LoginRequest, LoginRequestHooks};
use crate::api::login::validated_login::ValidatedLogin;
use crate::api::server::Server;
use crate::cx::Cx;
use crate::fault::{Fault, Result};
use fastrsc_server::not_built::unreachable;
use std::rc::Rc;

/// `new LoginRequest(server, username, ip, clientVersion) { ... }` (LoginRequest.java:14-16).
pub fn login_request_new_with(
    _cx: &Cx,
    _server: Server,
    _username: Option<&str>,
    _ip: Option<&str>,
    _client_version: i32,
    _hooks: Rc<dyn LoginRequestHooks>,
) -> Result<LoginRequest> {
    Err(Fault::from(unreachable(
        "::simlogin, the only caller, is refused before its plugin runs (UnsupportedCommands)",
    )))
}

/// `validateLogin` (LoginRequest.java:22-24).
pub fn login_request_validate_login(_cx: &Cx, _this: LoginRequest) -> Result<ValidatedLogin> {
    Err(Fault::from(unreachable("no LoginRequest is ever made")))
}
