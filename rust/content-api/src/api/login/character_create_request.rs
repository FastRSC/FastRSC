use crate::api::server::Server;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.login.CharacterCreateRequest`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct CharacterCreateRequest(pub Handle);
handle!(CharacterCreateRequest);
impl CharacterCreateRequest {
    pub fn new(
        cx: &Cx,
        _server: Server,
        _username: Option<&str>,
        _ip: Option<&str>,
        _client_version: i32,
    ) -> Result<CharacterCreateRequest> {
        crate::eng::api::login::character_create_request::character_create_request_new(
            cx,
            _server,
            _username,
            _ip,
            _client_version,
        )
    }
    pub fn validate_register(self, cx: &Cx) -> Result<i8> {
        crate::eng::api::login::character_create_request::character_create_request_validate_register(cx, self)
    }
}
