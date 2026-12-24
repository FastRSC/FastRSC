//! `fastrsc.server.net.ClientAddresses`, as content reaches it.

use crate::cx::Cx;
use crate::fault::Result;

/// `sameHold(a, b)` (ClientAddresses.java:366-374): whether a ban or mute of one holds the other; false for a null.
pub fn same_hold(_cx: &Cx, a: Option<&str>, b: Option<&str>) -> Result<bool> {
    Ok(match (a, b) {
        (Some(a), Some(b)) => fastrsc_addresses::client_addresses::same_hold(a, b),
        _ => false,
    })
}
