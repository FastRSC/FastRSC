#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.server.login.AdminOnlyNames`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct AdminOnlyNames(pub Handle);
handle!(AdminOnlyNames);
pub fn holds(cx: &Cx, _name: &str) -> Result<bool> {
    crate::eng::ext::fastrsc::server::login::admin_only_names::holds(cx, _name)
}
