//! `Mob.setFollowing` and `Mob.resetFollowing` (Mob.java:427-477, :626-664): a follow is an event of the follower's,
//! run every tick from the one it was set in, that walks towards the followed mob whenever the last path is done.

use super::{actions, movement, reach};
use crate::event::{Body, Dedup, EventId, GameEvent};
use crate::fault::Fault;
use crate::model::{GameWorld, MobRef, PlayerId, mob};

/// The de-duplication name: every follow comes from one anonymous class (Mob.java:440).
const NAME: &str = "Mob$FollowEvent";

fn view_range(world: &GameWorld) -> i32 {
    world.config.client.view_distance * 8 - 1
}

/// `Mob.setFollowing(mob, radius, canInterrupt, stopAtEnd)`.
pub fn set(
    world: &mut GameWorld,
    follower: MobRef,
    target: MobRef,
    radius: i32,
    can_interrupt: bool,
    stop_at_end: bool,
) -> Result<(), Fault> {
    if world.mob(follower).is_following() {
        reset(world, follower)?;
    }
    if stop_at_end {
        world.mob_mut(follower).end_follow_radius = radius;
    }
    world.set_following(follower, Some(target));
    // The event's handle on its target is the follower's: both go at the reset.
    let mut e = GameEvent::new(
        Some(follower),
        NAME,
        Dedup::OnePerMob,
        0,
        Box::new(FollowEvent { follower, target, radius, can_interrupt }),
    );
    if let MobRef::Player(p) = follower {
        e = e.of_player(world.player(p).username_hash);
    }
    let id = world.events.make(e);
    if let Some(old) = world.mob_mut(follower).follow_event.replace(id) {
        world.events.release(old);
    }
    world.add_made_event(id);
    Ok(())
}

/// `Mob.resetFollowing()`: [`reset_telling`], a moderator told its spirit left (Mob.java:663-665).
pub fn reset(world: &mut GameWorld, m: MobRef) -> Result<(), Fault> {
    reset_telling(world, m, true)
}

/// `Mob.resetFollowing(tellLeft)` (Mob.java:626-661): the follow's event out of the store at once, the automatic
/// possession stopped, then a possession: the moderator told, made visible again only after an NPC's, and its event
/// stopped; then the path reset.
pub fn reset_telling(world: &mut GameWorld, m: MobRef, tell_left: bool) -> Result<(), Fault> {
    world.set_following(m, None);
    world.mob_mut(m).end_follow_radius = -1;
    if let Some(e) = world.mob_mut(m).follow_event.take() {
        world.stop_event(e);
        world.events.remove(e);
        world.events.release(e);
    }
    if let Some(e) = world.mob_mut(m).lain_event.take() {
        world.stop_event(e);
        world.events.release(e);
    }
    let mut told = Ok(());
    if let Some(e) = world.mob(m).possession_event {
        if tell_left && let MobRef::Player(p) = m {
            match world.mob(m).possessing {
                Some(MobRef::Player(_)) => {
                    let name = world.mob(m).possessing_username.clone().unwrap_or_else(|| "null".to_string());
                    told = left(world, p, &name);
                }
                Some(MobRef::Npc(n)) => {
                    let name = world.npc_def(n).name.clone().unwrap_or_else(|| "null".to_string());
                    told = left(world, p, &name);
                    let player = world.player_mut(p);
                    player.appearance_changed = true;
                    player.cache.put("invisible", crate::model::player::CacheValue::Bool(false));
                }
                None => return Err(Fault::null_pointer()),
            }
        }
        world.stop_event(e);
        world.events.release(e);
        let mob = world.mob_mut(m);
        mob.possession_event = None;
        mob.possessing_username = None;
        world.set_possessing(m, None);
    }
    movement::reset_path(world, m)?;
    told
}

fn left(world: &mut GameWorld, p: PlayerId, name: &str) -> Result<(), Fault> {
    actions::message(world, p, &format!("Your spirit has left @mag@{name}@whi@ and returned to your body."))
}

/// `Mob.withinRange(Entity)`: within the view distance (Mob.java:367-372).
pub fn in_view(world: &GameWorld, a: MobRef, b: MobRef) -> bool {
    let (a, b) = (world.mob(a), world.mob(b));
    mob::within_range(a.x, a.y, b.x, b.y, view_range(world))
}

struct FollowEvent {
    follower: MobRef,
    target: MobRef,
    radius: i32,
    can_interrupt: bool,
}

impl Body for FollowEvent {
    fn run(&mut self, id: EventId, world: &mut GameWorld) -> Result<(), Fault> {
        let (follower, target) = (self.follower, self.target);
        let event = world.events.get(id).expect("the event runs");
        let times_ran = event.times_ran();
        if event.delay_ticks() == 0 {
            world.events.set_delay_ticks(id, 1);
        }
        if world.mob(target).removed || world.mob(follower).in_combat() {
            return reset(world, follower);
        }
        let duel_active = matches!(follower, MobRef::Player(p) if world.player(p).duel.active);
        let should_interrupt = self.can_interrupt && !duel_active && world.mob(follower).busy;
        let (f, t) = (world.mob(follower), world.mob(target));
        let (fx, fy, tx, ty) = (f.x, f.y, t.x, t.y);
        let should_stop_walking = f.within_range_of(t, self.radius)
            && reach::adjacent_distance(world, fx, fy, tx, ty, true, false)?
            && times_ran >= 1;
        if !in_view(world, follower, target) || should_interrupt {
            if !world.mob(target).is_following() {
                reset(world, follower)?;
            }
        } else if (self.radius > 0 && movement::next_movement(world, follower)? == (tx, ty)) || should_stop_walking {
            movement::reset_path(world, follower)?;
        } else if movement::finished_path(world, follower) {
            movement::walk_to_entity(world, follower, tx, ty)?;
        }
        Ok(())
    }
}

/// The end of a follow that stops on arrival, after the follower's step (`Player.updatePosition`,
/// Player.java:2443-2450): in range once the event has run, and the first step towards the target open.
pub fn end_on_arrival(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    let player = world.player(p);
    if !player.mob.is_following() || player.mob.end_follow_radius <= -1 {
        return Ok(());
    }
    let event = player.mob.follow_event.and_then(|e| world.events.get(e)).ok_or_else(Fault::null_pointer)?;
    if event.times_ran() < 1 {
        return Ok(());
    }
    let target = world.mob(player.mob.following.expect("following"));
    let (x, y, tx, ty) = (player.mob.x, player.mob.y, target.x, target.y);
    if player.mob.within_range_of(target, player.mob.end_follow_radius)
        && reach::adjacent_distance(world, x, y, tx, ty, true, false)?
    {
        reset(world, MobRef::Player(p))?;
        movement::reset_path(world, MobRef::Player(p))?;
    }
    Ok(())
}
