use crate::api::content::minigame::combatodyssey::tier::Tier;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.content.minigame.combatodyssey.CombatOdysseyData`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct CombatOdysseyData(pub Handle);
handle!(CombatOdysseyData);
impl CombatOdysseyData {
    pub fn get_tier(self, cx: &Cx, _tier: i32) -> Result<Option<Tier>> {
        crate::eng::api::content::minigame::combatodyssey::combat_odyssey_data::combat_odyssey_data_get_tier(
            cx, self, _tier,
        )
    }
}
