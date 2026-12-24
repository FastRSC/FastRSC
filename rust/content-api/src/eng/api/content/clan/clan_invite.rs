//! `ClanInvite` (content/clan/ClanInvite.java): the invitation the engine's `Clans` holds for the invited player.

use crate::api::content::clan::clan::Clan;
use crate::api::content::clan::clan_invite::ClanInvite;
use crate::api::model::entity::player::player::Player;
use crate::cx::Cx;
use crate::eng::{engine, handles};
use crate::fault::{Fault, Result};
use fastrsc_server::player::clans;

/// `ClanInvite.invited`.
pub(crate) struct ClanInviteObj {
    pub invited: Player,
}

/// `new ClanInvite(invited)`.
pub(crate) fn view(cx: &Cx, invited: Player) -> ClanInvite {
    cx.content().heap.alloc(ClanInviteObj { invited })
}

/// `ClanInvite.createClanInvite` (ClanInvite.java:18-70).
pub fn create_clan_invite(cx: &Cx, player: Player, invited: Option<Player>) -> Result<()> {
    let p = handles::player_id(player)?;
    let invited = handles::player_id(invited.ok_or_else(Fault::null)?)?;
    engine(cx, |w| clans::create_invite(w, p, invited))
}

/// `ClanInvite.createClanJoinRequest` (ClanInvite.java:71-84).
pub fn create_clan_join_request(cx: &Cx, c: Option<Clan>, requestor: Player) -> Result<()> {
    let p = handles::player_id(requestor)?;
    let c = cx.content().heap.get::<super::clan::ClanObj>(c.ok_or_else(Fault::null)?.0)?.clan.clone();
    engine(cx, |w| clans::join_request(w, c, p))
}

/// `ClanInvite.accept` (ClanInvite.java:99-108).
pub fn clan_invite_accept(cx: &Cx, this: ClanInvite) -> Result<()> {
    let p = handles::player_id(cx.content().heap.get::<ClanInviteObj>(this.0)?.invited)?;
    engine(cx, |w| clans::accept(w, p))
}
