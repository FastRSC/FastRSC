//! `PlayerData`'s fields.

use super::*;
use crate::api::database::struct_::player_data::PlayerData;
use crate::cx::Cx;
use crate::fault::Result;

pub fn player_data_creation_date(cx: &Cx, this: PlayerData) -> Result<i64> {
    Ok(cx.content().heap.get::<PlayerDataObj>(this.0)?.creation_date)
}

pub fn player_data_former_name(cx: &Cx, this: PlayerData) -> Result<Option<String>> {
    Ok(cx.content().heap.get::<PlayerDataObj>(this.0)?.former_name.clone())
}

pub fn player_data_group_id(cx: &Cx, this: PlayerData) -> Result<i32> {
    Ok(cx.content().heap.get::<PlayerDataObj>(this.0)?.group_id)
}

pub fn player_data_login_date(cx: &Cx, this: PlayerData) -> Result<i64> {
    Ok(cx.content().heap.get::<PlayerDataObj>(this.0)?.login_date)
}

pub fn player_data_player_id(cx: &Cx, this: PlayerData) -> Result<i32> {
    Ok(cx.content().heap.get::<PlayerDataObj>(this.0)?.player_id)
}

pub fn player_data_total_level(cx: &Cx, this: PlayerData) -> Result<i32> {
    Ok(cx.content().heap.get::<PlayerDataObj>(this.0)?.total_level)
}

pub fn player_data_username(cx: &Cx, this: PlayerData) -> Result<Option<String>> {
    Ok(cx.content().heap.get::<PlayerDataObj>(this.0)?.username.clone())
}
