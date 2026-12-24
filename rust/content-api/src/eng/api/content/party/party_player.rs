//! `PartyPlayer` (content/party/PartyPlayer.java): a view of the engine's member.

use crate::api::content::party::party_player::PartyPlayer;
use crate::api::content::party::party_rank::PartyRank;
use crate::api::model::entity::player::player::Player;
use crate::cx::Cx;
use crate::eng::handles;
use crate::fault::Result;
use fastrsc_server::model::player::party::MemberRef;

pub(crate) struct PartyPlayerObj {
    pub member: MemberRef,
}

/// `new PartyPlayer(world, member)`.
pub(crate) fn view(cx: &Cx, member: MemberRef) -> PartyPlayer {
    cx.content().heap.alloc(PartyPlayerObj { member })
}

fn member(cx: &Cx, this: PartyPlayer) -> Result<MemberRef> {
    Ok(cx.content().heap.get::<PartyPlayerObj>(this.0)?.member.clone())
}

/// `PartyPlayer.getPlayerReference` (PartyPlayer.java:36-38): null while the member is not attached.
pub fn party_player_get_player_reference(cx: &Cx, this: PartyPlayer) -> Result<Option<Player>> {
    Ok(member(cx, this)?.borrow().player.map(handles::player))
}

pub fn party_player_get_rank(cx: &Cx, this: PartyPlayer) -> Result<PartyRank> {
    let rank = member(cx, this)?.borrow().rank;
    PartyRank::get_rank_for(cx, rank)
}

pub fn party_player_get_share_loot(cx: &Cx, this: PartyPlayer) -> Result<i32> {
    Ok(member(cx, this)?.borrow().share_loot)
}

pub fn party_player_get_share_exp(cx: &Cx, this: PartyPlayer) -> Result<i32> {
    Ok(member(cx, this)?.borrow().share_exp)
}

pub fn party_player_set_share_loot(cx: &Cx, this: PartyPlayer, share_loot: i32) -> Result<()> {
    member(cx, this)?.borrow_mut().share_loot = share_loot;
    Ok(())
}

pub fn party_player_set_share_exp(cx: &Cx, this: PartyPlayer, share_exp: i32) -> Result<()> {
    member(cx, this)?.borrow_mut().share_exp = share_exp;
    Ok(())
}
