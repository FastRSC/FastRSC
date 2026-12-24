use crate::api::content::party::party_player::PartyPlayer;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.content.party.Party`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Party(pub Handle);
handle!(Party);
impl Party {
    pub fn get_player(self, cx: &Cx, _username: &str) -> Result<Option<PartyPlayer>> {
        crate::eng::api::content::party::party::party_get_player(cx, self, _username)
    }
    pub fn get_players(self, cx: &Cx) -> Result<List<PartyPlayer>> {
        crate::eng::api::content::party::party::party_get_players(cx, self)
    }
    pub fn remove_player(self, cx: &Cx, _username: &str) -> Result<()> {
        crate::eng::api::content::party::party::party_remove_player(cx, self, _username)
    }
    pub fn send_party(self, cx: &Cx) -> Result<()> {
        crate::eng::api::content::party::party::party_send_party(cx, self)
    }
}
