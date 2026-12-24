//! `LinkedPlayer`'s fields.

use super::*;
use crate::api::database::struct_::linked_player::LinkedPlayer;
use crate::cx::Cx;
use crate::fault::Result;

pub fn linked_player_banned(cx: &Cx, this: LinkedPlayer) -> Result<i64> {
    Ok(cx.content().heap.get::<LinkedPlayerObj>(this.0)?.banned)
}

pub fn linked_player_global_mute(cx: &Cx, this: LinkedPlayer) -> Result<i64> {
    Ok(cx.content().heap.get::<LinkedPlayerObj>(this.0)?.global_mute)
}

pub fn linked_player_group_id(cx: &Cx, this: LinkedPlayer) -> Result<i32> {
    Ok(cx.content().heap.get::<LinkedPlayerObj>(this.0)?.group_id)
}

pub fn linked_player_mute_expires(cx: &Cx, this: LinkedPlayer) -> Result<i64> {
    Ok(cx.content().heap.get::<LinkedPlayerObj>(this.0)?.mute_expires)
}

pub fn linked_player_username(cx: &Cx, this: LinkedPlayer) -> Result<Option<String>> {
    Ok(cx.content().heap.get::<LinkedPlayerObj>(this.0)?.username.clone())
}
