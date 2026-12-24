#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.server.net.ClientAddresses`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ClientAddresses(pub Handle);
handle!(ClientAddresses);
pub fn same_hold(cx: &Cx, _a: Option<&str>, _b: Option<&str>) -> Result<bool> {
    crate::eng::ext::fastrsc::server::net::client_addresses::same_hold(cx, _a, _b)
}
