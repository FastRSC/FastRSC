//! `fastrsc.server.login.AdminOnlyNames`: the names only an Admin or the operator gives, the engine's.

use crate::cx::Cx;
use crate::fault::Result;

/// `holds(name)` (AdminOnlyNames.java:22-31).
pub fn holds(_cx: &Cx, name: &str) -> Result<bool> {
    Ok(fastrsc_server::login::admin_only_names::holds(name))
}
