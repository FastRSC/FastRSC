// Translated from fastrsc/content/api/content/party/PartyRank.java by tools/content-tools (RustPort); not edited by hand.

#[allow(unused_imports)]
use crate::prelude::*;

java_enum!(PartyRank { NORMAL, LEADER, GENERAL });
impl PartyRank {
    pub const fn rank_index(self) -> i32 {
        match self {
            PartyRank::NORMAL => 0,
            PartyRank::LEADER => 1,
            PartyRank::GENERAL => 2,
        }
    }
    pub fn get_rank_for(cx: &Cx, rank_id: i32) -> Result<PartyRank> {
        return Ok(PartyRank::values().get(rank_id)?);
    }
    pub const fn get_rank_index(self) -> i32 {
        self.rank_index()
    }
}
