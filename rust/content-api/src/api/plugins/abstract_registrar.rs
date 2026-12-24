use crate::api::server::Server;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.plugins.AbstractRegistrar`.
pub trait AbstractRegistrar {
    fn init(&self, cx: &Cx, _server: Server) -> Result<()>;
}
