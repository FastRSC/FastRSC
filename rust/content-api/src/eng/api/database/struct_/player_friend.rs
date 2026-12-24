//! `PlayerFriend`'s fields.

use super::*;
use crate::api::database::struct_::player_friend::PlayerFriend;
use crate::cx::Cx;
use crate::fault::Result;

pub fn player_friend_former_name(cx: &Cx, this: PlayerFriend) -> Result<Option<String>> {
    Ok(cx.content().heap.get::<PlayerFriendObj>(this.0)?.former_name.clone())
}

pub fn player_friend_player_name(cx: &Cx, this: PlayerFriend) -> Result<Option<String>> {
    Ok(cx.content().heap.get::<PlayerFriendObj>(this.0)?.player_name.clone())
}
