//! An NPC ranging a mob (`fastrsc.server.combat.NpcRanging`), which only
//! content starts (`::npcrangeevent`, `::npcrangeevent2`, Admins.java:2594, :2839). Here the NPC is the shooter, a
//! deliberate deviation (design §2, U75).

use super::{formula, hits, osrs_formula, projectiles, stream};
use crate::action::{actions, movement, reach};
use crate::event::{Body, Dedup, EventId, GameEvent};
use crate::fault::Fault;
use crate::model::{GameWorld, MobRef, NpcId, mob};
use crate::npc::npc_ai;
use crate::rng::purpose;

/// `Prayers.PROTECT_FROM_MISSILES`.
const PROTECT_FROM_MISSILES: usize = 13;
/// `ItemId.LONGBOW` and `ItemId.BRONZE_ARROWS`, the shot's bow and arrows (RangeEventNpc.java:88).
const LONGBOW: i32 = 188;
const BRONZE_ARROWS: i32 = 11;
/// `KillType.RANGED`.
const KILL_RANGED: i32 = 2;

/// `RangeUtils.doRangedDamage` (RangeUtils.java:233-239): the bow's aim, the ammunition's power.
pub fn ranged_damage(
    world: &mut GameWorld,
    attacker: MobRef,
    bow_id: i32,
    arrow_id: i32,
    victim: MobRef,
    skill_cape: bool,
) -> Result<i32, Fault> {
    if world.config.game.osrs_combat_ranged {
        return osrs_formula::ranged_damage(world, attacker, bow_id, arrow_id, victim, skill_cape);
    }
    formula::do_ranged_damage(world, attacker, bow_id, arrow_id, victim, skill_cape)
}

/// `new RangeEventNpc(world, owner, victim)` (RangeEventNpc.java:21-24), every tick, never a duplicate, then
/// `Mob.setRangeEventNpc` (Mob.java:885-891): the last one stopped, this one the NPC's and in the store. The event
/// holds its victim.
pub fn start(world: &mut GameWorld, owner: NpcId, victim: MobRef) {
    start_named(world, owner, victim, "Range Event NPC");
}

/// [`start`] of an event the store names `name`: content's `RangeEventNpc` is named by its class
/// (GameEvent.java:69-75).
pub fn start_named(world: &mut GameWorld, owner: NpcId, victim: MobRef, name: &str) {
    world.reset_range_npc(owner);
    world.hold_mob(Some(victim));
    let event = GameEvent::new(
        Some(MobRef::Npc(owner)),
        name,
        Dedup::AllowMultiple,
        1,
        Box::new(RangeEventNpc { owner, victim }),
    )
    .on_stop(Box::new(Release { victim: Some(victim) }));
    let id = world.events.make(event);
    world.npc_mut(owner).range_event_npc = Some(id);
    world.add_made_event(id);
}

/// The victim let go at the event's first stop.
struct Release {
    victim: Option<MobRef>,
}

impl crate::event::Stopper for Release {
    fn stopped(&mut self, world: &mut GameWorld) {
        world.release_mob(self.victim.take());
    }
}

struct RangeEventNpc {
    owner: NpcId,
    victim: MobRef,
}

impl Body for RangeEventNpc {
    fn run(&mut self, id: EventId, world: &mut GameWorld) -> Result<(), Fault> {
        run(world, id, self.owner, self.victim)
    }
}

/// `RangeEventNpc.run` (RangeEventNpc.java:34-113) of the event `id`, the engine's or one content made.
pub fn run(world: &mut GameWorld, id: EventId, owner: NpcId, victim: MobRef) -> Result<(), Fault> {
    let me = MobRef::Npc(owner);
    let view_range = world.config.client.view_distance.wrapping_mul(8).wrapping_sub(1);
    let (o, v) = (world.mob(me), world.mob(victim));
    let (ox, oy, vx, vy) = (o.x, o.y, v.x, v.y);
    let logged_out = matches!(victim, MobRef::Player(p) if !world.player(p).logged_in);
    if logged_out || hits(world, victim) <= 0 || !mob::within_range(ox, oy, vx, vy, view_range) {
        world.reset_range_npc(owner);
        return Ok(());
    }
    if o.in_combat() {
        world.reset_range_npc(owner);
        return Ok(());
    }
    let loc = world.npc(owner).loc;
    if vx < loc.min_x - 9 || vx > loc.max_x + 9 || vy < loc.min_y - 9 || vy > loc.max_y + 9 {
        world.reset_range_npc(owner);
        return Ok(());
    }
    let owner_wild = npc_ai::in_wilderness(ox, oy);
    let victim_wild = npc_ai::in_wilderness(vx, vy);
    let unreachable = !o.within_range_of(v, 5);
    // The third branch (:65-68) repeats the second's test, so it never runs.
    if unreachable && owner_wild == victim_wild {
        movement::walk_to_entity(world, me, vx, vy)?;
        let at = world.mob(me);
        if reach::next_step(world, at.x, at.y, vx, vy)?.is_none() {
            // A player victim alone, a deliberate deviation (design §2, U75).
            if let MobRef::Player(target) = victim {
                actions::message(world, target, "You got away")?;
            }
            world.reset_range_npc(owner);
        }
        return Ok(());
    }
    movement::reset_path(world, me)?;
    if !reach::path(world, ox, oy, vx, vy)? {
        world.reset_range_npc(owner);
        world.stop_event(id);
        return Ok(());
    }
    world.npc_mut(owner).mob.face(vx, vy);
    world.events.set_delay_ticks(id, 3);
    let name = format!("[NPC:{}:{} @ ({ox}, {oy})]", world.npc(owner).index, super::npc_name(world, owner));
    if let MobRef::Player(target) = victim
        && super::prayer(world, target, PROTECT_FROM_MISSILES)
    {
        actions::message(world, target, &format!("{name} is trying to shoot you!"))?;
        world.stop_event(id);
        return Ok(());
    }
    let damage = ranged_damage(world, me, LONGBOW, BRONZE_ARROWS, victim, false)?;
    // Formulae.loseArrow (Formulae.java:651-653): lost 6 in 7.
    let s = stream(world, &purpose::AMMO_DROP, me);
    if world.streams.next_int_below(s, 7)? != 0 {
        drop_arrow(world, vx, vy)?;
    }
    if let MobRef::Player(target) = victim {
        actions::message(world, target, &format!("{name} is shooting at you!"))?;
    }
    projectiles::fire(world, me, victim, damage, 2, true, Dedup::OnePerMob)?;
    world.npc_mut(owner).mob.kill_type = KILL_RANGED;
    Ok(())
}

/// One arrow onto a stack of bronze arrows on the victim's tile that every player sees, else one arrow no one owns,
/// a deliberate deviation (design §2, U75).
fn drop_arrow(world: &mut GameWorld, x: i32, y: i32) -> Result<(), Fault> {
    let mut stack = None;
    for &g in world.ground.at(x, y) {
        let item = world.ground.get(g);
        if item.x == x && item.y == y && item.id == BRONZE_ARROWS && seen_by_every_player(world, g)? {
            stack = Some(g);
            break;
        }
    }
    match stack {
        None => {
            world.drop_item(BRONZE_ARROWS, 1, false, None, x, y, false, 200);
        }
        Some(g) => {
            let item = world.ground.get_mut(g);
            item.amount = item.amount.wrapping_add(1);
            world.ground.touched(g);
        }
    }
    Ok(())
}

/// `GroundItem.isInvisibleTo` of no player in particular (GroundItem.java:147-166): an item no one owns at once, an
/// owned one when its owner's time runs out, never one only its owner sees. The views' test, of which this is the
/// part with no viewer.
fn seen_by_every_player(world: &GameWorld, g: crate::model::ItemId) -> Result<bool, Fault> {
    let item = world.ground.get(g);
    if item.owner == 0 {
        return Ok(true);
    }
    let def = super::gear::def(world, item.id)?;
    if (def.is_members_only && !world.config.game.member_world) || def.is_untradable {
        return Ok(false);
    }
    // 64 s at the authentic tick, as many ticks on any other: invisible while now - spawned <= 64 s.
    Ok(world.game_time() > item.spawned_time + world.scaled_game_ms(64000))
}
