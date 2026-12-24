use crate::api::content::party::party_rank::PartyRank;
use crate::api::model::entity::player::player::Player;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.content.party.PartyPlayer`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct PartyPlayer(pub Handle);
handle!(PartyPlayer);
impl PartyPlayer {
    pub fn get_player_reference(self, cx: &Cx) -> Result<Option<Player>> {
        crate::eng::api::content::party::party_player::party_player_get_player_reference(cx, self)
    }
    pub fn get_rank(self, cx: &Cx) -> Result<PartyRank> {
        crate::eng::api::content::party::party_player::party_player_get_rank(cx, self)
    }
    pub fn get_share_exp(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::content::party::party_player::party_player_get_share_exp(cx, self)
    }
    pub fn get_share_loot(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::content::party::party_player::party_player_get_share_loot(cx, self)
    }
    pub fn set_share_exp(self, cx: &Cx, _share_exp: i32) -> Result<()> {
        crate::eng::api::content::party::party_player::party_player_set_share_exp(cx, self, _share_exp)
    }
    pub fn set_share_loot(self, cx: &Cx, _share_loot: i32) -> Result<()> {
        crate::eng::api::content::party::party_player::party_player_set_share_loot(cx, self, _share_loot)
    }
}
