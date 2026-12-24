//! `PlayerLoginData`'s fields.

use super::*;
use crate::api::database::struct_::player_login_data::PlayerLoginData;
use crate::cx::Cx;
use crate::fault::Result;

pub fn player_login_data_password(cx: &Cx, this: PlayerLoginData) -> Result<Option<String>> {
    Ok(cx.content().heap.get::<PlayerLoginDataObj>(this.0)?.password.clone())
}

pub fn player_login_data_salt(cx: &Cx, this: PlayerLoginData) -> Result<Option<String>> {
    Ok(cx.content().heap.get::<PlayerLoginDataObj>(this.0)?.salt.clone())
}
