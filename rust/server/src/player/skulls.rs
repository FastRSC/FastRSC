//! A player's skull: `Player.setSkulledOn`, `addSkull` and `removeSkull` (Player.java:745-760, :2885-2899).

use crate::combat::party_update;
use crate::event::{Body, Dedup, EventId, GameEvent};
use crate::fault::Fault;
use crate::model::player::CacheValue;
use crate::model::{GameWorld, MobRef, PlayerId};

const SKULL_MS: i64 = 1_200_000;

/// `setSkulledOn`: the victim notes the attack; the attacker is skulled unless the victim attacked it within twenty
/// minutes; the victim's appearance counts as changed.
pub fn set_skulled_on(world: &mut GameWorld, attacker: PlayerId, victim: PlayerId) -> Result<(), Fault> {
    let now = world.game_time();
    let attacker_hash = world.player(attacker).username_hash;
    let victim_hash = world.player(victim).username_hash;
    world.player_mut(victim).attacked_by.put(attacker_hash, now);
    let last = world.player(attacker).attacked_by.get(&victim_hash).copied().unwrap_or(0);
    if now - last > SKULL_MS {
        add_skull(world, attacker, SKULL_MS)?;
        // The time less the victim's last attack, 0 for none (Player.java:2896): the time a skull was taken where
        // the victim never attacked, a stored stamp on the wall clock; otherwise the time since that attack, a
        // duration on the game clock it was measured on.
        let stamp = if last == 0 { world.wall_time() } else { now - last };
        let cache = &mut world.player_mut(attacker).cache;
        cache.put("skull_remaining", CacheValue::Long(SKULL_MS));
        cache.put("last_skull", CacheValue::Long(stamp));
    }
    world.player_mut(victim).appearance_changed = true;
    Ok(())
}

/// `addSkull`: a skull already worn keeps its event; a new one changes the appearance. The party is told either
/// way, and again as the skull comes off (Player.java:745-750, :756-760).
pub fn add_skull(world: &mut GameWorld, p: PlayerId, time_left_ms: i64) -> Result<(), Fault> {
    if world.player(p).skull_event.is_none() {
        // A DelayedEvent's milliseconds, as ticks rounded up (DelayedEvent.java:15-17).
        let ticks = i64::from((time_left_ms as f64 / f64::from(world.game_tick)).ceil() as i32);
        let hash = world.player(p).username_hash;
        let event = GameEvent::new(
            Some(MobRef::Player(p)),
            "Player Add Skull",
            Dedup::AllowMultiple,
            ticks,
            Box::new(SkullEvent { player: p }),
        )
        .of_player(hash);
        let id = world.events.make(event);
        world.player_mut(p).skull_event = Some(id);
        world.add_made_event(id);
        world.player_mut(p).appearance_changed = true;
    }
    party_update(world, p)
}

/// `removeSkull`: the event stopped, the saved time gone, the appearance changed either way.
pub fn remove_skull(world: &mut GameWorld, p: PlayerId) {
    if let Some(e) = world.player_mut(p).skull_event.take() {
        world.stop_event(e);
        world.events.release(e);
    }
    let player = world.player_mut(p);
    player.cache.remove("skull_remaining");
    player.appearance_changed = true;
}

struct SkullEvent {
    player: PlayerId,
}

impl Body for SkullEvent {
    fn run(&mut self, _id: EventId, world: &mut GameWorld) -> Result<(), Fault> {
        remove_skull(world, self.player);
        party_update(world, self.player)
    }
}
