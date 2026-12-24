//! `PlayerIps`'s fields.

use super::*;
use crate::api::database::struct_::player_ips::PlayerIps;
use crate::cx::Cx;
use crate::fault::Result;

pub fn player_ips_creation_ip(cx: &Cx, this: PlayerIps) -> Result<Option<String>> {
    Ok(cx.content().heap.get::<PlayerIpsObj>(this.0)?.creation_ip.borrow().clone())
}

pub fn player_ips_set_creation_ip(cx: &Cx, this: PlayerIps, value: Option<String>) -> Result<()> {
    *cx.content().heap.get::<PlayerIpsObj>(this.0)?.creation_ip.borrow_mut() = value;
    Ok(())
}

pub fn player_ips_login_ip(cx: &Cx, this: PlayerIps) -> Result<Option<String>> {
    Ok(cx.content().heap.get::<PlayerIpsObj>(this.0)?.login_ip.borrow().clone())
}

pub fn player_ips_set_login_ip(cx: &Cx, this: PlayerIps, value: Option<String>) -> Result<()> {
    *cx.content().heap.get::<PlayerIpsObj>(this.0)?.login_ip.borrow_mut() = value;
    Ok(())
}
