//! `PartyInvite` (content/party/PartyInvite.java): a view of the invitation the engine's parties hold for a player.

use crate::api::content::party::party_invite::PartyInvite;
use crate::api::model::entity::player::player::Player;
use crate::cx::Cx;
use crate::eng::{engine, handles, world};
use crate::fault::{Fault, Result};
use fastrsc_server::player::parties;

pub(crate) struct PartyInviteObj {
    pub invited: Player,
}

/// `new PartyInvite(invited)`.
pub(crate) fn view(cx: &Cx, invited: Player) -> PartyInvite {
    cx.content().heap.alloc(PartyInviteObj { invited })
}

/// `PartyInvite.accept` (PartyInvite.java:159-168), the engine's (`Parties.accept`) of the invitation the player
/// holds.
pub fn party_invite_accept(cx: &Cx, this: PartyInvite) -> Result<()> {
    let p = handles::player_id(cx.content().heap.get::<PartyInviteObj>(this.0)?.invited)?;
    let invite = world(cx, |w| w.player(p).party_invite.clone()).ok_or_else(Fault::null)?;
    engine(cx, |w| parties::accept(w, &invite))
}
