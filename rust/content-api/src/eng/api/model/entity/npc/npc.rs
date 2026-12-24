//! `Npc` (model/entity/npc/Npc.java): the engine's NPC.

use crate::api::external::npc_def::NPCDef;
use crate::api::model::entity::entity::Entity;
use crate::api::model::entity::mob::Mob;
use crate::api::model::entity::npc::npc::Npc;
use crate::api::model::entity::player::player::Player;
use crate::api::model::point::Point;
use crate::api::model::skills::Skills;
use crate::api::model::world::world::World;
use crate::api::server_configuration::ServerConfiguration;
use crate::cx::Cx;
use crate::eng::api::model::entity::entity;
use crate::eng::api::model::point;
use crate::eng::handles::{self, Tag};
use crate::eng::{engine, world};
use crate::fault::{Fault, Result};
use crate::handle::{FromObj, Obj};
use fastrsc_server::combat;
use fastrsc_server::model::{GameWorld, MobRef, NpcId};
use fastrsc_server::npc::npc_ai::State;

pub fn npc_get_id(cx: &Cx, this: Npc) -> Result<i32> {
    let n = handles::npc_id(this)?;
    Ok(world(cx, |w| w.npc(n).id))
}

pub fn npc_get_index(cx: &Cx, this: Npc) -> Result<i32> {
    let n = handles::npc_id(this)?;
    Ok(world(cx, |w| w.npc(n).index))
}

pub fn npc_get_location(cx: &Cx, this: Npc) -> Result<Option<Point>> {
    let n = handles::npc_id(this)?;
    Ok(Some(world(cx, |w| point::of(w.npc(n).mob.x, w.npc(n).mob.y))))
}

pub fn npc_get_x(cx: &Cx, this: Npc) -> Result<i32> {
    let n = handles::npc_id(this)?;
    Ok(world(cx, |w| w.npc(n).mob.x))
}

pub fn npc_get_y(cx: &Cx, this: Npc) -> Result<i32> {
    let n = handles::npc_id(this)?;
    Ok(world(cx, |w| w.npc(n).mob.y))
}

pub fn npc_is_removed(cx: &Cx, this: Npc) -> Result<bool> {
    let n = handles::npc_id(this)?;
    Ok(world(cx, |w| w.npc(n).mob.removed))
}

pub fn npc_get_world(_cx: &Cx, this: Npc) -> Result<World> {
    handles::npc_id(this)?;
    Ok(World(handles::make(Tag::World, 0)))
}

pub fn npc_get_skills(_cx: &Cx, this: Npc) -> Result<Skills> {
    let n = handles::npc_id(this)?;
    Ok(Skills(handles::make(Tag::NpcSkills, u64::from(n.0))))
}

pub fn npc_get_config(_cx: &Cx, this: Npc) -> Result<ServerConfiguration> {
    handles::npc_id(this)?;
    Ok(ServerConfiguration(handles::make(Tag::Config, 0)))
}

/// `Npc.getDef` (Npc.java:1101-1103): the definition of its id.
pub fn npc_get_def(cx: &Cx, this: Npc) -> Result<Option<NPCDef>> {
    let n = handles::npc_id(this)?;
    Ok(world(cx, |w| {
        let id = w.npc(n).id;
        w.image.definitions.npc(id).map(|_| NPCDef(handles::make(Tag::NpcDef, id as u64)))
    }))
}

/// The view's `killed` (content-api's Mob.java:37): its own field, which the engine's death leaves alone.
pub fn npc_killed(cx: &Cx, this: Npc) -> Result<bool> {
    let n = handles::npc_id(this)?;
    Ok(world(cx, |w| w.npc(n).mob.view_killed))
}

pub fn npc_set_killed(cx: &Cx, this: Npc, value: bool) -> Result<()> {
    let n = handles::npc_id(this)?;
    world(cx, |w| w.npc_mut(n).mob.view_killed = value);
    Ok(())
}

/// `Mob.damage` of an NPC (Mob.java:910-926), the engine's.
pub fn npc_damage(cx: &Cx, this: Npc, damage: i32) -> Result<()> {
    let n = handles::npc_id(this)?;
    engine(cx, |w| combat::damage_npc(w, n, damage))
}

/// `Mob.startCombat` (Mob.java:726-822), the engine's.
pub fn npc_start_combat(cx: &Cx, this: Npc, victim: Option<Mob>) -> Result<()> {
    let n = handles::npc_id(this)?;
    let victim = handles::mob_ref(victim.ok_or_else(Fault::null)?)?;
    engine(cx, |w| combat::start_combat(w, MobRef::Npc(n), victim))
}

/// `Npc.remove` (Npc.java:1173-1190), the engine's.
pub fn npc_remove(cx: &Cx, this: Npc) -> Result<()> {
    let n = handles::npc_id(this)?;
    engine(cx, |w| w.remove_npc(n))
}

/// `Mob.setLocation(point, teleported)` of an NPC (Mob.java:667-677): a move of a tile at most, not a teleport, as
/// a step, any other as a teleport.
pub(crate) fn set_location(w: &mut GameWorld, n: NpcId, x: i32, y: i32, teleported: bool) {
    let npc = w.npc_mut(n);
    if !teleported && npc.mob.x.wrapping_sub(x).wrapping_abs() <= 1 && npc.mob.y.wrapping_sub(y).wrapping_abs() <= 1 {
        npc.mob.has_moved = true;
    } else {
        npc.mob.teleporting = true;
    }
    npc.mob.x = x;
    npc.mob.y = y;
    w.regions.moved(&mut w.npc_arena, n);
}

/// `Npc.teleport` (Npc.java:1335-1337): through a point, so each coordinate through `short` and never negative.
pub fn npc_teleport(cx: &Cx, this: Npc, x: i32, y: i32) -> Result<()> {
    let n = handles::npc_id(this)?;
    let (x, y) = point::xy(point::location(cx, x, y)?)?;
    world(cx, |w| set_location(w, n, x, y, true));
    Ok(())
}

pub fn npc_set_location_point_bool(cx: &Cx, this: Npc, at: Option<Point>, teleported: bool) -> Result<()> {
    let n = handles::npc_id(this)?;
    let (x, y) = point::xy(at.ok_or_else(Fault::null)?)?;
    world(cx, |w| set_location(w, n, x, y, teleported));
    Ok(())
}

/// `Mob.face(Entity)` (Mob.java:401-412).
pub fn npc_face(cx: &Cx, this: Npc, entity: Option<Entity>) -> Result<()> {
    let n = handles::npc_id(this)?;
    if let Some((x, y)) = entity::facing(cx, entity)? {
        world(cx, |w| w.npc_mut(n).mob.face(x, y));
    }
    Ok(())
}

pub fn npc_is_busy(cx: &Cx, this: Npc) -> Result<bool> {
    let n = handles::npc_id(this)?;
    Ok(world(cx, |w| w.npc(n).mob.busy))
}

/// `Mob.setBusy` of an NPC (Mob.java:1103-1105).
pub fn npc_set_busy(cx: &Cx, this: Npc, busy: bool) -> Result<()> {
    let n = handles::npc_id(this)?;
    world(cx, |w| w.npc_mut(n).mob.busy = busy);
    Ok(())
}

pub fn npc_in_combat(cx: &Cx, this: Npc) -> Result<bool> {
    let n = handles::npc_id(this)?;
    Ok(world(cx, |w| w.npc(n).mob.in_combat()))
}

/// `Npc.getCombatStyle` (Npc.java:217-219).
pub fn npc_get_combat_style(_cx: &Cx, this: Npc) -> Result<i32> {
    handles::npc_id(this)?;
    Ok(0)
}

/// `Mob.setCombatStyle` of an NPC (Mob.java:988-990): a field nothing reads.
pub fn npc_set_combat_style(_cx: &Cx, this: Npc, _style: i32) -> Result<()> {
    handles::npc_id(this)?;
    Ok(())
}

/// `Mob.setCombatTimer` (Mob.java:996-998): on the game clock.
pub fn npc_set_combat_timer(cx: &Cx, this: Npc, delay: i32) -> Result<()> {
    let n = handles::npc_id(this)?;
    world(cx, |w| w.npc_mut(n).mob.combat_timer = w.game_time() + i64::from(delay));
    Ok(())
}

/// `Mob.resetPath` (Mob.java:1117-1119), the engine's.
pub fn npc_reset_path(cx: &Cx, this: Npc) -> Result<()> {
    let n = handles::npc_id(this)?;
    engine(cx, |w| fastrsc_server::action::movement::reset_path(w, MobRef::Npc(n)))
}

/// `Mob.resetCombatEvent` (Mob.java:824-828), the engine's.
pub fn npc_reset_combat_event(cx: &Cx, this: Npc) -> Result<()> {
    let n = handles::npc_id(this)?;
    engine(cx, |w| w.reset_combat(MobRef::Npc(n)))
}

pub fn npc_within_range_entity(cx: &Cx, this: Npc, e: Option<Entity>) -> Result<bool> {
    handles::npc_id(this)?;
    entity::within_view_range(cx, this.0, e)
}

pub fn npc_within_range_entity_i32(cx: &Cx, this: Npc, e: Option<Entity>, radius: i32) -> Result<bool> {
    handles::npc_id(this)?;
    entity::within_range_entity(cx, this.0, e, radius)
}

pub fn npc_within_range_point_i32(cx: &Cx, this: Npc, at: Option<Point>, radius: i32) -> Result<bool> {
    handles::npc_id(this)?;
    entity::within_range_point(cx, this.0, at, radius)
}

/// `Npc.setShouldRespawn` (Npc.java:1323-1325).
pub fn npc_set_should_respawn(cx: &Cx, this: Npc, respawn: bool) -> Result<()> {
    let n = handles::npc_id(this)?;
    world(cx, |w| w.npc_mut(n).should_respawn = respawn);
    Ok(())
}

/// `Npc.setChasing(Player)` (Npc.java:1339-1343): aggressive, the player its target; with no player it is left
/// aggressive, the state set before the player is read.
pub fn npc_set_chasing(cx: &Cx, this: Npc, player: Option<Player>) -> Result<()> {
    let n = handles::npc_id(this)?;
    world(cx, |w| w.npc_mut(n).state = State::Aggro);
    let target = handles::player_id(player.ok_or_else(Fault::null)?)?;
    world(cx, |w| w.set_npc_target(n, Some(MobRef::Player(target))));
    Ok(())
}

pub fn npc_is_chasing(cx: &Cx, this: Npc) -> Result<bool> {
    let n = handles::npc_id(this)?;
    Ok(world(cx, |w| w.npc(n).state == State::Aggro))
}

/// `Mob.setUnregistering` of an NPC (Mob.java:1193-1195).
pub fn npc_set_unregistering(cx: &Cx, this: Npc, unregistering: bool) -> Result<()> {
    let n = handles::npc_id(this)?;
    world(cx, |w| w.npc_mut(n).unregistering = unregistering);
    Ok(())
}

/// `Npc.setInteractingPlayer` (Npc.java:1396-1398).
pub fn npc_set_interacting_player(cx: &Cx, this: Npc, player: Option<Player>) -> Result<()> {
    let n = handles::npc_id(this)?;
    let player = player.map(handles::player_id).transpose()?;
    world(cx, |w| w.set_npc_interacting_player(n, player));
    Ok(())
}

/// `Mob.getCombatLevel` of an NPC (Mob.java:1177-1179), the engine's, of its maxima.
pub fn npc_get_combat_level(cx: &Cx, this: Npc) -> Result<i32> {
    let n = handles::npc_id(this)?;
    engine(cx, |w| fastrsc_server::view::combat_level(w, &w.npc(n).max_level))
}

pub fn npc_get_attribute<T: FromObj>(cx: &Cx, this: Npc, string: &str, fail: Option<T>) -> Result<Option<T>> {
    entity::get_attribute(cx, MobRef::Npc(handles::npc_id(this)?), string, fail)
}

pub fn npc_get_attribute_str<T: FromObj>(cx: &Cx, this: Npc, string: &str) -> Result<Option<T>> {
    entity::get_attribute(cx, MobRef::Npc(handles::npc_id(this)?), string, None)
}

pub fn npc_set_attribute(cx: &Cx, this: Npc, string: &str, object: Obj) -> Result<()> {
    entity::set_attribute(cx, MobRef::Npc(handles::npc_id(this)?), string, object);
    Ok(())
}

pub fn npc_get_update_flags(
    _cx: &Cx,
    this: Npc,
) -> Result<crate::api::model::entity::update::update_flags::UpdateFlags> {
    Ok(crate::eng::api::model::entity::update::update_flags::of(MobRef::Npc(handles::npc_id(this)?)))
}

pub fn npc_get_view_area(_cx: &Cx, this: Npc) -> Result<Option<crate::api::model::view_area::ViewArea>> {
    Ok(Some(crate::eng::api::model::view_area::of(MobRef::Npc(handles::npc_id(this)?))))
}

/// `new Npc(world, id, x, y, radius)` (Npc.java:83-85): one that roams the square of that radius.
pub fn npc_new(cx: &Cx, world_: World, id: i32, x: i32, y: i32, radius: i32) -> Result<Npc> {
    npc_new_world_i32_i32_i32_i32_i32_i32_i32(cx, world_, id, x, y, x - radius, x + radius, y - radius, y + radius)
}

/// `new Npc(world, id, startX, startY, minX, maxX, minY, maxY)` (Npc.java:88-91): the engine's, in its region and
/// not yet registered.
#[allow(clippy::too_many_arguments)]
pub fn npc_new_world_i32_i32_i32_i32_i32_i32_i32(
    cx: &Cx,
    _world: World,
    id: i32,
    start_x: i32,
    start_y: i32,
    min_x: i32,
    max_x: i32,
    min_y: i32,
    max_y: i32,
) -> Result<Npc> {
    let loc = fastrsc_world::spawn::NpcLoc { id, start_x, start_y, min_x, max_x, min_y, max_y };
    Ok(handles::npc(world(cx, |w: &mut GameWorld| w.new_npc(loc))))
}

/// `Npc.getLoc` (Npc.java:199-204): the NPC's spawn.
pub fn npc_get_loc(_cx: &Cx, this: Npc) -> Result<Option<crate::api::external::npc_loc::NPCLoc>> {
    let n = handles::npc_id(this)?;
    Ok(Some(crate::api::external::npc_loc::NPCLoc(handles::make(Tag::NpcLoc, u64::from(n.0)))))
}

/// `Npc.killedBy` (Npc.java:110-112), the engine's death.
pub fn npc_killed_by(cx: &Cx, this: Npc, mob: Option<Mob>) -> Result<()> {
    let n = handles::npc_id(this)?;
    let killer = mob.map(handles::mob_ref).transpose()?;
    engine(cx, |w| fastrsc_server::npc::npc_death::killed_by(w, n, killer))
}

/// `Npc.initializeTalkScript` (Npc.java:122-134), the engine's: the talk begins in an event of its own.
pub fn npc_initialize_talk_script(cx: &Cx, this: Npc, player: Player) -> Result<()> {
    let (n, p) = (handles::npc_id(this)?, handles::player_id(player)?);
    world(cx, |w: &mut GameWorld| fastrsc_server::player::packets::initialize_talk_script(w, n, p));
    Ok(())
}

/// `Npc.displayNpcTeleportBubble` (Npc.java:189-194): a bubble for every player in view, and the NPC teleporting.
pub fn npc_display_npc_teleport_bubble(cx: &Cx, this: Npc, x: i32, y: i32) -> Result<()> {
    let n = handles::npc_id(this)?;
    let view = crate::eng::api::model::view_area::of(MobRef::Npc(n));
    for player in crate::eng::api::model::view_area::view_area_get_players_in_view(cx, view)?.to_vec() {
        crate::eng::api::net::rsc::action_sender::send_tele_bubble(cx, Some(player), x, y, false)?;
    }
    world(cx, |w: &mut GameWorld| w.npc_mut(n).mob.teleporting = true);
    Ok(())
}

/// `NpcInteraction` as the engine names it.
pub(crate) fn interaction(
    interaction: crate::api::model::entity::npc::npc_interaction::NpcInteraction,
) -> fastrsc_server::model::npc::Interaction {
    use crate::api::model::entity::npc::npc_interaction::NpcInteraction as I;
    use fastrsc_server::model::npc::Interaction as E;
    match interaction {
        I::NPC_ATTACK => E::NpcAttack,
        I::NPC_TALK_TO => E::NpcTalkTo,
        I::NPC_OP => E::NpcOp,
        I::NPC_USE_ITEM => E::NpcUseItem,
        I::NPC_KILL => E::NpcKill,
        I::NPC_CAST_SPELL => E::NpcCastSpell,
        I::NPC_GNOMEBALL_OP => E::NpcGnomeballOp,
    }
}

/// `Mob.setNpcInteraction` of an NPC (Mob.java:462-469).
pub fn npc_set_npc_interaction(
    cx: &Cx,
    this: Npc,
    of: Option<crate::api::model::entity::npc::npc_interaction::NpcInteraction>,
) -> Result<()> {
    let n = handles::npc_id(this)?;
    world(cx, |w: &mut GameWorld| w.npc_mut(n).npc_interaction = of.map(interaction));
    Ok(())
}

/// `Mob.walk` of an NPC (Mob.java:356-362), the engine's, a walk that does not hold.
pub fn npc_walk(cx: &Cx, this: Npc, x: i32, y: i32) -> Result<()> {
    let n = handles::npc_id(this)?;
    engine(cx, |w| fastrsc_server::npc::pathing::walk(w, n, x, y, false))
}

/// `Mob.getCombatEvent` of an NPC (Mob.java:976-978).
pub fn npc_get_combat_event(
    cx: &Cx,
    this: Npc,
) -> Result<Option<crate::api::event::rsc::impl_::combat::combat_event::CombatEvent>> {
    let n = handles::npc_id(this)?;
    Ok(crate::eng::api::event::rsc::impl_::combat::combat_event::of(cx, MobRef::Npc(n)))
}

/// `Mob.setRangeEventNpc` (Mob.java:885-891), the engine's (`NpcRanging.start`).
pub fn npc_set_range_event_npc(
    cx: &Cx,
    this: Npc,
    event: crate::api::event::rsc::impl_::projectile::range_event_npc::RangeEventNpc,
) -> Result<()> {
    let n = handles::npc_id(this)?;
    crate::eng::api::event::rsc::impl_::projectile::range_event_npc::set(cx, n, event)
}

/// `Npc.getBehavior` (Npc.java:242-247): a view of the engine's NPC AI for this NPC, one per NPC.
pub fn npc_get_behavior(
    _cx: &Cx,
    this: Npc,
) -> Result<Option<crate::api::model::entity::npc::npc_behavior::NpcBehavior>> {
    let n = handles::npc_id(this)?;
    Ok(Some(crate::api::model::entity::npc::npc_behavior::NpcBehavior(handles::make(Tag::NpcBehavior, u64::from(n.0)))))
}

/// `Mob.getUUID` (Mob.java:167, :972-974): one random UUID per mob, made on first use.
pub fn npc_get_uuid(cx: &Cx, this: Npc) -> Result<Option<crate::ext::java::util::uuid::UUID>> {
    Ok(Some(crate::eng::ext::java::util::uuid::of_mob(cx, Mob(this.0))?))
}

/// `Npc.calculateCustomKingBlackDragonDropTest` (Npc.java:114-116).
pub fn calculate_custom_king_black_dragon_drop_test(
    _cx: &Cx,
    _owner: Option<Player>,
    _ring_of_wealth: bool,
) -> Result<crate::lang::List<crate::api::model::container::item::Item>> {
    Err(Fault::from(fastrsc_server::not_built::unreachable(
        "::droptest, the only caller, is refused before its plugin runs (UnsupportedCommands)",
    )))
}

/// `Npc.walkToRespawn` (Npc.java:250-252): `Mob.walkToEntityAStar(startX, startY)` (Mob.java:699-713), a search 20
/// tiles deep: the walk reset, then the A* search's path, or, with none found, the straight walk of `walkToEntity`
/// (Mob.java:715-721, the engine's).
pub fn npc_walk_to_respawn(cx: &Cx, this: Npc) -> Result<()> {
    let n = handles::npc_id(this)?;
    let m = MobRef::Npc(n);
    engine(cx, |w| {
        let (x, y) = (w.npc(n).loc.start_x, w.npc(n).loc.start_y);
        fastrsc_server::action::movement::reset_path(w, m)?;
        let start = (w.npc(n).mob.x, w.npc(n).mob.y);
        match crate::eng::api::model::a_star_pathfinder::find_path(w, start, (x, y), 20) {
            None => fastrsc_server::action::movement::walk_to_entity(w, m, x, y),
            Some(waypoints) => {
                if waypoints.len() > fastrsc_server::model::npc::MAX_PATH {
                    return Err(fastrsc_server::not_built::unreachable(&format!(
                        "content walks an NPC over a handful of fixed points (SheepHerder.java:795-805), never more \
                         than {} waypoints (Path.java:201-205 lets an A* path reach 51)",
                        fastrsc_server::model::npc::MAX_PATH
                    )));
                }
                let npc = w.npc_mut(n);
                for (k, (x, y)) in waypoints.iter().enumerate() {
                    npc.path[k] = fastrsc_world::map::world_area::pack(*x, *y);
                }
                npc.path_head = 0;
                npc.path_len = waypoints.len();
                npc.walk_holds = false;
                Ok(())
            }
        }
    })
}
