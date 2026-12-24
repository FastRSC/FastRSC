//! `CombatEvent` (event/rsc/impl/combat/CombatEvent.java): a view over the engine's fight.

use crate::api::event::rsc::impl_::combat::combat_event::CombatEvent;
use crate::api::model::entity::mob::Mob;
use crate::cx::Cx;
use crate::eng::{engine, handles, world};
use crate::fault::Result;
use fastrsc_server::combat::{self, Fight};
use fastrsc_server::event::EventId;
use fastrsc_server::model::MobRef;

/// The engine's combat event and its two mobs, which it holds for as long as it is the combat event of either.
pub(crate) struct CombatEventObj {
    pub event: EventId,
    pub fight: Fight,
}

/// `Mob.getCombatEvent` (Mob.java:976-978): a view of the mob's combat event, null for none.
pub(crate) fn of(cx: &Cx, m: MobRef) -> Option<CombatEvent> {
    let (event, fight) = world(cx, |w| {
        let e = w.mob(m).combat_event?;
        Some((e, *w.fights.get(&e)?))
    })?;
    Some(cx.content().heap.alloc(CombatEventObj { event, fight }))
}

fn obj(cx: &Cx, this: CombatEvent) -> Result<std::rc::Rc<CombatEventObj>> {
    cx.content().heap.get::<CombatEventObj>(this.0)
}

/// `CombatEvent.getAttacker` (CombatEvent.java:379-381).
pub fn combat_event_get_attacker(cx: &Cx, this: CombatEvent) -> Result<Option<Mob>> {
    Ok(Some(handles::mob(obj(cx, this)?.fight.attacker)))
}

/// `CombatEvent.getVictim` (CombatEvent.java:383-385).
pub fn combat_event_get_victim(cx: &Cx, this: CombatEvent) -> Result<Option<Mob>> {
    Ok(Some(handles::mob(obj(cx, this)?.fight.defender)))
}

/// `CombatEvent.resetCombat` (CombatEvent.java:311-364), the engine's.
pub fn combat_event_reset_combat(cx: &Cx, this: CombatEvent) -> Result<()> {
    let o = obj(cx, this)?;
    engine(cx, |w| combat::reset_combat(w, o.event, o.fight))
}
