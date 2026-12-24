//! A player's logout in the tick's logout phase (`PlayerTick.processLogout`, `logout`).
//!
//! Not built, each refusing where it is reached: a scenery morph taken back, the party's loss of the player. The fishing trawler and the queued sleep
//! words are content's and the moderators', and no world without them has a player on either.

use crate::action::actions;
use crate::event::{Body, Dedup, EventId, GameEvent};
use crate::fault::Fault;
use crate::model::player::player::Force;
use crate::model::player::player_cache::CacheValue;
use crate::model::{GameWorld, MobRef, PlayerId};
use crate::player::walking;
use crate::protocol::outbound::{CantLogout, LogoutConfirm, Outbound};

/// `Player.processLogout`: the unregister request decided (`UnregisterRequest.executeUnregisterRequest`,
/// UnregisterRequest.java:47-80), then `World.unregisterPlayer` once. True when the player logged out this tick: the
/// logout confirm has been written alone on its frames, which its connection then closes behind
/// (`ActionSender.sendLogoutRequestConfirm`, ActionSender.java:1130-1152), so what the tick queued for the player
/// never goes out.
pub fn process_logout(world: &mut GameWorld, p: PlayerId) -> Result<bool, Fault> {
    if world.player(p).unregister_requested {
        world.player_mut(p).unregister_requested = false;
        let force = world.player(p).unregister_force;
        if force == Some(Force::Forced) || world.can_logout(p, 0) {
            world.player_mut(p).request_taken();
            update_cache_timers(world, p)?;
            super::sleep::alert_queued_sleepword_cancelled_by_logout(world, p)?;
            world.player_mut(p).unregistering = true;
        } else if force == Some(Force::WaitUntilCombatEnds) {
            world.player_mut(p).request_taken();
            if world.player(p).unregister_event.is_none() {
                wait_out_the_fight(world, p);
            }
        } else {
            // FAIL_IN_COMBAT: refused, and a client from 115 on is told (UnregisterRequest.java:74-78).
            world.player_mut(p).send(&Outbound::CantLogout(CantLogout {}))?;
            world.player_mut(p).request_refused();
        }
    }
    let player = world.player(p);
    if player.unregistering && player.logged_in && !player.logout_queued {
        logout(world, p)?;
        return Ok(true);
    }
    Ok(false)
}

/// The "Unregister Player" event (UnregisterRequest.java:52-71): every tick of the player's own, a forced unregister
/// once the player could log out, or a minute on out of a duel, or ten minutes on at all. A `DelayedEvent` of 500 ms
/// (DelayedEvent.java:15-17).
fn wait_out_the_fight(world: &mut GameWorld, p: PlayerId) {
    let ticks = i64::from((500.0 / f64::from(world.game_tick)).ceil() as i32);
    let hash = world.player(p).username_hash;
    let event = GameEvent::new(
        Some(MobRef::Player(p)),
        "Unregister Player",
        Dedup::AllowMultiple,
        ticks,
        Box::new(Unregister { player: p, start: world.game_time() }),
    );
    let id = world.events.make(event.of_player(hash));
    world.player_mut(p).unregister_event = Some(id);
    world.add_made_event(id);
}

struct Unregister {
    player: PlayerId,
    start: i64,
}

impl Body for Unregister {
    fn run(&mut self, id: EventId, world: &mut GameWorld) -> Result<(), Fault> {
        let waited = world.game_time() - self.start;
        let player = world.player(self.player);
        let duelling = player.mob.in_combat() && player.duel.active;
        if world.can_logout(self.player, 0) || (!duelling && waited > 60000) || waited > 600000 {
            world.player_mut(self.player).unregister(Force::Forced);
            world.stop_event(id);
        }
        Ok(())
    }
}

/// `updateCacheTimersForLogout` (Player.java:980-993): the time played, the skull's and the charge's time left, the
/// OpenPK points and the spell timer into the cache.
fn update_cache_timers(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    let now = world.game_time();
    let player = world.player_mut(p);
    let total = match player.cache.get("total_played") {
        Some(CacheValue::Long(l)) => *l,
        _ => 0,
    };
    player.cache.put("total_played", CacheValue::Long(total + now - player.session_start));
    player.session_start = now;
    if let Some(e) = world.player(p).skull_event {
        remaining(world, p, "skull_remaining", e)?;
    }
    if let Some(e) = world.player(p).charge_event {
        remaining(world, p, "charge_remaining", e)?;
    }
    let points = world.config.custom.want_openpk_points;
    let player = world.player_mut(p);
    if points {
        player.cache.put("openpk_points", CacheValue::Long(player.open_pk_points));
    }
    player.cache.put("last_spell_cast", CacheValue::Long(player.last_spell_cast));
    Ok(())
}

/// `updateSkullRemaining` and `updateChargeRemaining` (Player.java:995-1009): the time left as the event counts it.
/// `Cache.getLong` throws on a missing or non-Long key, and the logout stage fails with it.
fn remaining(world: &mut GameWorld, p: PlayerId, key: &str, event: crate::event::EventId) -> Result<(), Fault> {
    let kept = match world.player(p).cache.get(key) {
        Some(CacheValue::Long(l)) => *l,
        _ => return Err(Fault::illegal_argument(format!("Object found, but not a Long: {key}"))),
    };
    let left = world.events.ticks_before_run(event).unwrap_or(0) * i64::from(world.game_tick);
    if kept <= 0 {
        world.player_mut(p).cache.remove(key);
    } else if left > 0 {
        world.player_mut(p).cache.put(key, CacheValue::Long(left));
    }
    Ok(())
}

/// `Point.inMageArenaLogOutZone` (Point.java:434-455), its empty boxes included.
fn in_mage_arena_log_out_zone(world: &GameWorld, p: PlayerId) -> bool {
    let p = world.player(p);
    let bottom = 141;
    p.in_bounds(221, 113, 235, bottom)
        || p.in_bounds(220, 114, 220, bottom)
        || p.in_bounds(218, 116, 219, bottom)
        || p.in_bounds(217, 117, 217, bottom)
        || p.in_bounds(215, 118, 216, bottom)
        || p.in_bounds(214, 119, 214, bottom)
        || p.in_bounds(213, 120, 213, bottom)
        || p.in_bounds(236, 114, 236, bottom)
        || p.in_bounds(237, 115, 239, bottom)
        || p.in_bounds(240, 117, 240, bottom)
        || p.in_bounds(241, 118, 241, bottom)
        || p.in_bounds(242, 120, 242, bottom)
        || p.in_bounds(243, 122, 243, bottom)
        || p.in_bounds(244, 123, 244, bottom)
        || p.in_bounds(245, 127, 241, 130)
        || p.in_bounds(245, 137, 241, bottom)
}

/// `Player.teleport(x, y, false)` out of combat (Player.java:2932-2950), without its world info.
fn logout_teleport(world: &mut GameWorld, p: PlayerId, x: i32, y: i32) -> Result<(), Fault> {
    walking::morph_walk(world, p, x, y)?;
    let now = world.game_time();
    let player = world.player_mut(p);
    player.appearance_changed = true;
    player.mob.teleporting = true;
    player.mob.x = x;
    player.mob.y = y;
    player.last_moved = now;
    world.regions.moved_player(&mut world.players, p);
    walking::reset(world, p)
}

/// `World.unloadPlayers`'s logout of a player still in the world (World.java:432-437, :863-880): the confirm alone
/// on the player's frames, then what a logout resets; nothing for a player already logged out.
pub fn logout_now(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    if !world.player(p).logout_queued {
        logout(world, p)?;
    }
    Ok(())
}

/// `Player.logout` (Player.java:2718-2764).
fn logout(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    // World.unregisterPlayer takes a scenery morph back before the player's logout (World.java:876-877).
    if world.player(p).scenery_morph >= 0 {
        world.scenery_morph_reset(p)?;
    }
    let player = world.player_mut(p);
    player.out.discard();
    for a in &mut player.attached {
        a.out.discard();
    }
    player.send(&Outbound::LogoutConfirm(LogoutConfirm {}))?;
    // The confirm is written alone and the channel closed behind it (ActionSender.java:1130-1153), so what the
    // resets queue for this player is never written, nor ISAAC-encoded. Every session of the character is sent its
    // confirm and closed, a deliberate deviation (design §2, D-attach).
    let confirm = player.out.take();
    let confirms: Vec<Vec<u8>> = player.attached.iter_mut().map(|a| a.out.take()).collect();
    actions::reset_all(world, p)?;
    // A player unregistered in a fight, by force or with a menu open, has the fight ended, its opponent's side too
    // (Player.java:2730-2733).
    if world.player(p).mob.opponent.is_some() {
        world.reset_combat(MobRef::Player(p))?;
    }
    let player = world.player_mut(p);
    player.out.discard();
    player.out.raw(&confirm);
    for (a, confirm) in player.attached.iter_mut().zip(&confirms) {
        a.out.discard();
        a.out.raw(confirm);
    }
    // The last opponent is forgotten, and its own last opponent if that is this account (Player.java:2735-2740;
    // Player.equals, :1032-1038).
    let hash = world.player(p).username_hash;
    if let Some(last) = world.player(p).mob.last_opponent {
        let back = match last {
            MobRef::Player(o) => world.players.try_get(o.0).and_then(|o| o.mob.last_opponent),
            MobRef::Npc(n) => world.npc(n).mob.last_opponent,
        };
        if let Some(MobRef::Player(b)) = back
            && world.players.try_get(b.0).is_some_and(|b| b.username_hash == hash)
        {
            match last {
                MobRef::Player(o) => world.player_mut(o).mob.last_opponent = None,
                MobRef::Npc(n) => world.npc_mut(n).mob.last_opponent = None,
            }
        }
    }
    world.player_mut(p).mob.last_opponent = None;
    // The Mage Arena and Iban's chamber put a player who logs out there elsewhere (Player.java:2753-2758). The world
    // info this teleport sends is queued behind the confirm on a closing channel, so never written.
    if in_mage_arena_log_out_zone(world, p) {
        logout_teleport(world, p, 228, 109)?;
    }
    if world.player(p).in_bounds(794, 3463, 807, 3475) {
        logout_teleport(world, p, 791, 3469)?;
    }
    // Unregistering, the player is no longer online to the party: it is dropped from it untold (Party.java:61-67).
    if let Some(party) = world.player(p).party.clone() {
        let username = world.player(p).username.clone();
        super::parties::remove_player(world, &party, Some(&username))?;
    }
    // The kitten's growth and the gnome ball's progress, as the session's attributes hold them, else 0
    // (Player.java:2754-2760; Entity.getAttribute, Entity.java:84-90).
    for key in ["kitten_events", "kitten_hunger", "kitten_loneliness", "gnomeball_goals", "gnomeball_npc"] {
        let player = world.player_mut(p);
        let held = match player.mob.attributes.get(&key.to_string()) {
            None => 0,
            Some(v) => *v
                .downcast_ref::<i32>()
                .ok_or_else(|| Fault::new(crate::fault::Kind::Runtime, "java.lang.ClassCastException", None))?,
        };
        player.cache.put(key, CacheValue::Int(held));
    }
    world.player_mut(p).logout_queued = true;
    Ok(())
}
