use crate::api::content::clan::clan::Clan;
use crate::api::model::entity::player::player::Player;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.content.clan.ClanInvite`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ClanInvite(pub Handle);
handle!(ClanInvite);
impl ClanInvite {
    pub fn accept(self, cx: &Cx) -> Result<()> {
        crate::eng::api::content::clan::clan_invite::clan_invite_accept(cx, self)
    }
}
pub fn create_clan_invite(cx: &Cx, _player: Player, _invited: Option<Player>) -> Result<()> {
    crate::eng::api::content::clan::clan_invite::create_clan_invite(cx, _player, _invited)
}
pub fn create_clan_join_request(cx: &Cx, _c: Option<Clan>, _requestor: Player) -> Result<()> {
    crate::eng::api::content::clan::clan_invite::create_clan_join_request(cx, _c, _requestor)
}
