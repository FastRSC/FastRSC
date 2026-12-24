//! A ranged or magic hit in flight: upstream's `ProjectileEvent` (event/rsc/impl/projectile/ProjectileEvent.java),
//! the projectile shown the tick it is fired and its damage the next tick of the caster's own.

use super::{
    HITS, RING_OF_RECOIL, check_ring_of_life, gear, hits, kill, party_update, recoil_share, reset_range, subtract_hits,
};
use crate::action::actions;
use crate::event::{Body, Dedup, EventId, GameEvent};
use crate::fault::Fault;
use crate::model::{CombatState, GameWorld, MobRef, PlayerId, Projectile};
use crate::npc::npc_ai::State;
use crate::player::{experience, skulls};

/// A custom projectile's landing.
pub type Effect = Box<dyn FnMut(&mut GameWorld) -> Result<(), Fault>>;

/// The store's de-duplication name of every `ProjectileEvent`, the engine's and content's alike.
pub const EVENT_NAME: &str = "ProjectileEvent";

/// An event `owner` owns, a player's under its hash, into the store. The event holds the mobs it names.
fn add_owned(world: &mut GameWorld, owner: MobRef, name: &str, dedup: Dedup, body: Box<dyn Body>) {
    let mut event = GameEvent::new(Some(owner), name, dedup, 1, body);
    if let MobRef::Player(p) = owner {
        event = event.of_player(world.player(p).username_hash);
    }
    world.add_event(event);
}

/// `new ProjectileEvent(world, caster, opponent, damage, type)` then its `add` (ProjectileEvent.java:25-53): the
/// constructor shows the projectile and, between players, skulls the caster and warns the target whether or not the
/// store takes the event, which it refuses while the caster's last projectile has yet to land. Without `chase` an
/// NPC hit and still standing does not turn on the caster. Any mob may cast; an NPC does through content
/// (`::shootme`, Admins.java:2555) and its ranging event ([`super::npc_ranging`]). The cannon's is
/// `Dedup::AllowMultiple` (FireCannonEvent.java:90-91), so a shot lands even while the caster's last is in flight.
pub fn fire(
    world: &mut GameWorld,
    caster: MobRef,
    opponent: MobRef,
    damage: i32,
    r#type: i32,
    chase: bool,
    dedup: Dedup,
) -> Result<(), Fault> {
    launch(world, caster, opponent, r#type)?;
    world.hold_mob(Some(caster));
    world.hold_mob(Some(opponent));
    let body = ProjectileEvent { caster, opponent, damage, r#type, chase };
    add_owned(world, caster, EVENT_NAME, dedup, Box::new(body));
    Ok(())
}

/// The constructor's part of a `ProjectileEvent` (ProjectileEvent.java:39-53), and of the `CustomProjectileEvent`
/// built on it: the projectile shown, and from a player at a player the skull, out of a duel, and the warning.
pub fn launch(world: &mut GameWorld, caster: MobRef, opponent: MobRef, r#type: i32) -> Result<(), Fault> {
    show(world, caster, opponent, r#type);
    if let (MobRef::Player(cp), MobRef::Player(target)) = (caster, opponent) {
        if !world.player(cp).duel.active {
            skulls::set_skulled_on(world, cp, target)?;
        }
        let name = world.player(cp).username.clone();
        actions::message(world, target, &format!("Warning! {name} is shooting at you!"))?;
    }
    Ok(())
}

/// `sendProjectile` (ProjectileEvent.java:55-58, BenignProjectileEvent.java:30-33): the caster's projectile this
/// tick.
pub fn show(world: &mut GameWorld, caster: MobRef, opponent: MobRef, r#type: i32) {
    world.mob_mut(caster).projectile = Some(Projectile { victim: opponent, r#type });
}

/// `ProjectileEvent.action` (ProjectileEvent.java:59-75): in range of 15, the damage, then a player target's ring of
/// recoil, or with hits left its ring of life.
pub fn land(
    world: &mut GameWorld,
    caster: MobRef,
    opponent: MobRef,
    damage: i32,
    r#type: i32,
    chase: bool,
) -> Result<(), Fault> {
    if !world.mob(caster).within_range_of(world.mob(opponent), 15) {
        return Ok(());
    }
    let damage = projectile_damage(world, caster, opponent, damage, r#type, chase)?;
    if let MobRef::Player(target) = opponent {
        if gear::equipped(world, target, RING_OF_RECOIL) {
            recoil(world, caster, target, damage, r#type)?;
        } else if hits(world, opponent) > 0 {
            check_ring_of_life(world, target, caster)?;
        }
    }
    Ok(())
}

/// A `CustomProjectileEvent` (CustomProjectileEvent.java): a spell's projectile of no damage, shown and warned of
/// as any, whose landing runs the spell's own effect at any range, then turns an NPC on the caster as a hit does.
/// `name` is the event's class, upstream's anonymous one per cast site, which the store de-duplicates by.
pub fn fire_effect(
    world: &mut GameWorld,
    caster: PlayerId,
    opponent: MobRef,
    name: &str,
    r#type: i32,
    chase: bool,
    effect: Effect,
) -> Result<(), Fault> {
    launch(world, MobRef::Player(caster), opponent, r#type)?;
    world.hold_mob(Some(MobRef::Player(caster)));
    world.hold_mob(Some(opponent));
    let body = EffectEvent { caster, opponent, chase, effect };
    add_owned(world, MobRef::Player(caster), name, Dedup::OnePerMob, Box::new(body));
    Ok(())
}

/// `CustomProjectileEvent.action`'s end (CustomProjectileEvent.java:19-30): an NPC a player's effect landed on turns
/// on the player unless it already chases or fights, or has run away.
pub fn chase_after_effect(world: &mut GameWorld, caster: MobRef, opponent: MobRef, chase: bool) {
    if let (MobRef::Npc(n), MobRef::Player(_)) = (opponent, caster) {
        let npc = world.npc(n);
        if npc.state != State::Aggro && !npc.mob.in_combat() && npc.mob.combat_state != CombatState::Running && chase {
            // Npc.setChasing: NpcBehavior.setChasing (NpcBehavior.java:426-429).
            world.npc_mut(n).state = State::Aggro;
            world.set_npc_target(n, Some(caster));
        }
    }
}

/// `ProjectileEvent`: a `SingleTickEvent` of one tick, one per caster unless its strategy allows more.
struct ProjectileEvent {
    caster: MobRef,
    opponent: MobRef,
    damage: i32,
    r#type: i32,
    chase: bool,
}

impl Body for ProjectileEvent {
    /// `action`, then `SingleTickEvent.run`'s stop (SingleTickEvent.java:20-24).
    fn run(&mut self, id: EventId, world: &mut GameWorld) -> Result<(), Fault> {
        let landed = land(world, self.caster, self.opponent, self.damage, self.r#type, self.chase);
        world.release_mob(Some(self.caster));
        world.release_mob(Some(self.opponent));
        landed?;
        world.stop_event(id);
        Ok(())
    }
}

struct EffectEvent {
    caster: PlayerId,
    opponent: MobRef,
    chase: bool,
    effect: Effect,
}

impl Body for EffectEvent {
    fn run(&mut self, id: EventId, world: &mut GameWorld) -> Result<(), Fault> {
        let caster = MobRef::Player(self.caster);
        let done = (self.effect)(world);
        if done.is_ok() {
            chase_after_effect(world, caster, self.opponent, self.chase);
        }
        world.release_mob(Some(caster));
        world.release_mob(Some(self.opponent));
        done?;
        world.stop_event(id);
        Ok(())
    }
}

/// `recoilDamage` (ProjectileEvent.java:77-108): the melee ring's share and count, the hits taken from the caster
/// straight, with no combat round; its death is the caster killed by the wearer, and a player caster left standing
/// has its ring of life tried.
fn recoil(world: &mut GameWorld, caster: MobRef, wearer: PlayerId, damage: i32, r#type: i32) -> Result<(), Fault> {
    let Some(reflected) = recoil_share(world, wearer, damage)? else { return Ok(()) };
    subtract_hits(world, caster, reflected);
    world.mob_mut(caster).damage_update = reflected;
    if hits(world, caster) <= 0 {
        if r#type == 2 || r#type == 5 {
            world.reset_range_player(wearer);
        }
        kill(world, caster, Some(MobRef::Player(wearer)))?;
    } else if let MobRef::Player(cp) = caster {
        check_ring_of_life(world, cp, MobRef::Player(wearer))?;
    }
    Ok(())
}

/// `projectileDamage` (ProjectileEvent.java:111-177): the damage the recoil reads back, clamped to the hits an NPC
/// had when a player's magic or ranged hit it.
fn projectile_damage(
    world: &mut GameWorld,
    caster: MobRef,
    opponent: MobRef,
    mut damage: i32,
    r#type: i32,
    chase: bool,
) -> Result<i32, Fault> {
    if caster.is_player() && world.mob(opponent).removed && r#type == 2 {
        reset_range(world, caster);
    }
    let last_hits = hits(world, opponent);
    subtract_hits(world, opponent, damage);
    world.mob_mut(opponent).damage_update = damage;
    if let (MobRef::Player(cp), MobRef::Npc(n)) = (caster, opponent) {
        let hash = world.player(cp).username_hash;
        if r#type == 1 || r#type == 4 {
            damage = damage.min(last_hits);
            world.npc_mut(n).add_mage_damage(hash, damage);
        } else if r#type == 2 || r#type == 5 {
            damage = damage.min(last_hits);
            world.npc_mut(n).add_range_damage(hash, damage);
        }
    }
    if let MobRef::Player(target) = opponent {
        experience::send_one_stat(world, target, HITS)?;
        party_update(world, target)?;
    }
    if hits(world, opponent) <= 0 {
        if caster.is_player() && (r#type == 2 || r#type == 5) {
            reset_range(world, caster);
        }
        kill(world, opponent, Some(caster))?;
    } else {
        chase_after_effect(world, caster, opponent, chase);
    }
    Ok(damage)
}
