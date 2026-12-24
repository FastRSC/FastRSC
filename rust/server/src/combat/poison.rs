//! Poison: `Mob.startPoisonEvent`, `getCurrentPoisonPower` and `cure` (Mob.java:896-945), and the `PoisonEvent`
//! (event/rsc/impl/PoisonEvent.java) that deals it every 32 ticks.

use super::{damage_npc, damage_player};
use crate::action::actions;
use crate::event::{Body, Dedup, EventId, GameEvent};
use crate::fault::Fault;
use crate::model::player::CacheValue;
use crate::model::{GameWorld, MobRef};

/// `Mob.startPoisonEvent`: a running poison cured first, then a new event at the mob's poison damage, a player's in
/// its own tick, an NPC's in the event phase.
pub fn start(world: &mut GameWorld, m: MobRef) {
    if world.mob(m).poison_event.is_some() {
        cure(world, m);
    }
    let power = world.mob(m).poison_damage;
    let mut event =
        GameEvent::new(Some(m), "Poison Event", Dedup::AllowMultiple, 32, Box::new(PoisonEvent { owner: m, power }));
    if let MobRef::Player(p) = m {
        event = event.of_player(world.player(p).username_hash);
    }
    let id = world.events.make(event);
    world.mob_mut(m).poison_event = Some(id);
    world.add_made_event(id);
}

/// `setPoisonPower` on the running event, as a login's `poisoned` key sets it (Player.java:2081-2084).
pub fn set_power(world: &mut GameWorld, m: MobRef, power: i32) -> Result<(), Fault> {
    let event = world.mob(m).poison_event.and_then(|e| world.events.get_mut(e)).ok_or_else(Fault::null_pointer)?;
    event.set_poison_power(power);
    Ok(())
}

/// `Mob.getCurrentPoisonPower`: the running event's power, 0 for none.
pub fn current_power(world: &GameWorld, m: MobRef) -> i32 {
    world.current_poison_power(world.mob(m))
}

/// `Mob.cure`: the running event stopped and forgotten, and a player's `poisoned` key with it.
pub fn cure(world: &mut GameWorld, m: MobRef) {
    if let Some(e) = world.mob_mut(m).poison_event.take() {
        world.stop_event(e);
        world.events.release(e);
        if let MobRef::Player(p) = m {
            world.player_mut(p).cache.remove("poisoned");
        }
    }
}

/// `PoisonEvent`: 32 ticks, never a duplicate.
struct PoisonEvent {
    owner: MobRef,
    power: i32,
}

impl Body for PoisonEvent {
    /// Under 10 the mob is cured; else a tenth of the power lost, the power down by two (PoisonEvent.java:22-35).
    fn run(&mut self, _id: EventId, world: &mut GameWorld) -> Result<(), Fault> {
        if self.power < 10 {
            cure(world, self.owner);
            return Ok(());
        }
        let damage = fastrsc_java::number::round(f64::from(self.power / 10)) as i32;
        self.power = self.power.wrapping_sub(2);
        match self.owner {
            MobRef::Player(p) => {
                actions::message(
                    world,
                    p,
                    &format!("@gr3@You @gr2@are @gr1@poisioned! @gr2@You @gr3@lose @gr2@{damage} @gr1@health."),
                )?;
                world.player_mut(p).cache.put("poisoned", CacheValue::Int(self.power));
                damage_player(world, p, damage)
            }
            MobRef::Npc(n) => damage_npc(world, n, damage),
        }
    }

    fn poison_power(&self) -> Option<i32> {
        Some(self.power)
    }

    fn set_poison_power(&mut self, power: i32) {
        self.power = power;
    }
}
