#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.content.party.PartyInvite`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct PartyInvite(pub Handle);
handle!(PartyInvite);
impl PartyInvite {
    pub fn accept(self, cx: &Cx) -> Result<()> {
        crate::eng::api::content::party::party_invite::party_invite_accept(cx, self)
    }
}
