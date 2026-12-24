//! `ClanPlayer` (content/clan/ClanPlayer.java): a view over the engine's member.

use crate::api::content::clan::clan_player::ClanPlayer;
use crate::cx::Cx;
use crate::fault::Result;

/// The member's name, which is all a view reads of it.
pub(crate) struct ClanPlayerObj {
    pub username: String,
}

/// `new ClanPlayer(member)`.
pub(crate) fn view(cx: &Cx, username: String) -> ClanPlayer {
    cx.content().heap.alloc(ClanPlayerObj { username })
}

pub fn clan_player_get_username(cx: &Cx, this: ClanPlayer) -> Result<String> {
    Ok(cx.content().heap.get::<ClanPlayerObj>(this.0)?.username.clone())
}
