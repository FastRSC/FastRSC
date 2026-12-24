use crate::api::server::Server;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.util.RandomUsername`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct RandomUsername(pub Handle);
handle!(RandomUsername);
pub fn get_random_unused_username(cx: &Cx, _server: Server) -> Result<String> {
    crate::eng::api::util::random_username::get_random_unused_username(cx, _server)
}
