#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.content.clan.ClanPlayer`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ClanPlayer(pub Handle);
handle!(ClanPlayer);
impl ClanPlayer {
    pub fn get_username(self, cx: &Cx) -> Result<String> {
        crate::eng::api::content::clan::clan_player::clan_player_get_username(cx, self)
    }
}
