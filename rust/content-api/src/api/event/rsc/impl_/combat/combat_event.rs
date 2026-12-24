use crate::api::model::entity::mob::Mob;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.event.rsc.impl.combat.CombatEvent`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct CombatEvent(pub Handle);
handle!(CombatEvent);
impl CombatEvent {
    pub fn get_attacker(self, cx: &Cx) -> Result<Option<Mob>> {
        crate::eng::api::event::rsc::impl_::combat::combat_event::combat_event_get_attacker(cx, self)
    }
    pub fn get_victim(self, cx: &Cx) -> Result<Option<Mob>> {
        crate::eng::api::event::rsc::impl_::combat::combat_event::combat_event_get_victim(cx, self)
    }
    pub fn reset_combat(self, cx: &Cx) -> Result<()> {
        crate::eng::api::event::rsc::impl_::combat::combat_event::combat_event_reset_combat(cx, self)
    }
}
