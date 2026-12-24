//! `CharacterCreateRequest` (login/CharacterCreateRequest.java), kept for the signature of `::simregister`, which
//! this server refuses before its plugin runs (UnsupportedCommands).

use crate::api::login::character_create_request::CharacterCreateRequest;
use crate::api::server::Server;
use crate::cx::Cx;
use crate::fault::{Fault, Result};
use fastrsc_server::not_built::unreachable;

/// `new CharacterCreateRequest(server, username, ip, clientVersion)` (CharacterCreateRequest.java:13-15).
pub fn character_create_request_new(
    _cx: &Cx,
    _server: Server,
    _username: Option<&str>,
    _ip: Option<&str>,
    _client_version: i32,
) -> Result<CharacterCreateRequest> {
    Err(Fault::from(unreachable(
        "::simregister, the only caller, is refused before its plugin runs (UnsupportedCommands)",
    )))
}

/// `validateRegister` (CharacterCreateRequest.java:17-19).
pub fn character_create_request_validate_register(_cx: &Cx, _this: CharacterCreateRequest) -> Result<i8> {
    Err(Fault::from(unreachable("no CharacterCreateRequest is ever made")))
}
