use crate::api::login::validated_login::ValidatedLogin;
use crate::api::model::entity::player::player::Player;
use crate::api::server::Server;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.login.LoginRequest`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct LoginRequest(pub Handle);
handle!(LoginRequest);
impl LoginRequest {
    pub fn new_with(
        cx: &Cx,
        _server: Server,
        _username: Option<&str>,
        _ip: Option<&str>,
        _client_version: i32,
        _hooks: Rc<dyn LoginRequestHooks>,
    ) -> Result<LoginRequest> {
        crate::eng::api::login::login_request::login_request_new_with(
            cx,
            _server,
            _username,
            _ip,
            _client_version,
            _hooks,
        )
    }
    pub fn validate_login(self, cx: &Cx) -> Result<ValidatedLogin> {
        crate::eng::api::login::login_request::login_request_validate_login(cx, self)
    }
}
/// What an anonymous class of `LoginRequest` overrides; `this` is the object made.
pub trait LoginRequestHooks {
    /// The binary name of the Java anonymous class: `getClass().getName()`.
    fn java_class(&self) -> &'static str;
    fn loading_complete(&self, cx: &Cx, this: LoginRequest, _loaded_player: Player) -> Result<()>;
    fn login_validated(&self, cx: &Cx, this: LoginRequest, _response: i32) -> Result<()>;
}
