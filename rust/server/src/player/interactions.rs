//! The walk-to handlers (`fastrsc.server.player.Interactions`): a packet that names an NPC or an object sets a
//! follow where upstream sets one and a walk-to action, and the action hands its trigger to the plugin seam on
//! arrival. Upstream's `NpcTalkTo`, `NpcCommand`, `GameObjectAction`, `GameObjectWallAction`, `ItemUseOnPlayer`,
//! `ItemUseOnNpc` and `ItemUseOnObject`; and `PlayerFollowRequest`.

use super::packets::Cx;
use super::player_events::cache_int;
use super::{duels, items, magic, ranged, walking};
use crate::action::walk_to_action::{Arrival, Type};
use crate::action::{actions, following, movement, reach};
use crate::content::{Datum, Trigger, TriggerKind};
use crate::fault::{Fault, Kind};
use crate::model::npc::Interaction;
use crate::model::pid_order::SLOTS;
use crate::model::player::ItemRef;
use crate::model::player::player::{EQUIPMENT_SLOTS, INVENTORY_SIZE};
use crate::model::regions::region_of;
use crate::model::{GameWorld, ItemId, MobRef, NpcId, ObjectId, PlayerId, WorldObject};
use crate::npc::{npc_ai, pathing};
use crate::protocol::inbound::{self, Op};
use crate::view::{self, view_updater};
use fastrsc_java::string as jstr;
use fastrsc_world::defs::Definitions;
use fastrsc_world::map::world_area;
use std::rc::Rc;

/// `ItemId.TINDERBOX`.
const TINDERBOX: i32 = 166;
/// `ItemId.GNOME_BALL`: passed from up to ten tiles away.
const GNOME_BALL: i32 = 981;
/// `ItemId.RESETCRYSTAL`: used on a busy NPC or with none carried all the same.
const RESET_CRYSTAL: i32 = 978;
/// The bankers and the certers, who alone take a note (ItemUseOnNpc.java:59-64).
const TAKES_NOTES: [i32; 19] =
    [95, 224, 268, 540, 617, 225, 226, 227, 466, 467, 299, 341, 369, 370, 267, 348, 778, 823, 824];
/// `NpcId.OGRE_TRAINING_CAMP` and the three battle mages.
const OGRE_TRAINING_CAMP: i32 = 525;
const BATTLE_MAGE_GUTHIX: i32 = 789;
const BATTLE_MAGE_ZAMORAK: i32 = 790;
const BATTLE_MAGE_SARADOMIN: i32 = 791;
const FIGHTING: &str = "You can't do that whilst you are fighting";
const MEMBERS_ONLY: &str = "This feature is only available for members only";

/// NPC_TALK_TO, NPC_COMMAND, NPC_COMMAND2, NPC_ATTACK, PLAYER_ATTACK and PLAYER_FOLLOW.
pub fn handle_target_mob(
    world: &mut GameWorld,
    p: PlayerId,
    t: &inbound::TargetMob,
    cx: &mut Cx<'_>,
) -> Result<(), Fault> {
    let index = t.server_index;
    match t.op {
        Op::NpcTalkTo => talk_to(world, p, index),
        Op::NpcCommand | Op::NpcCommand2 => npc_command(world, p, t.op == Op::NpcCommand, index),
        Op::NpcAttack | Op::PlayerAttack => attack(world, p, t.op == Op::PlayerAttack, index, cx),
        Op::PlayerFollow => follow(world, p, index),
        op => Err(Fault::illegal_argument(format!("not a mob packet: {}", op.name()))),
    }
}

/// OBJECT_COMMAND, OBJECT_COMMAND2, INTERACT_WITH_BOUNDARY and INTERACT_WITH_BOUNDARY2.
pub fn handle_target_object(
    world: &mut GameWorld,
    p: PlayerId,
    t: &inbound::TargetObject,
    _cx: &mut Cx<'_>,
) -> Result<(), Fault> {
    let (x, y) = (t.coord_object.x, t.coord_object.y);
    match t.op {
        Op::ObjectCommand | Op::ObjectCommand2 => object_command(world, p, t.op == Op::ObjectCommand, x, y),
        Op::InteractWithBoundary | Op::InteractWithBoundary2 => {
            boundary_command(world, p, t.op == Op::InteractWithBoundary, x, y, t.direction)
        }
        op => Err(Fault::illegal_argument(format!("not an object packet: {}", op.name()))),
    }
}

pub fn handle_spell(world: &mut GameWorld, p: PlayerId, s: &inbound::Spell, cx: &mut Cx<'_>) -> Result<(), Fault> {
    magic::handle(world, p, s, cx)
}

/// NPC_USE_ITEM and PLAYER_USE_ITEM.
pub fn handle_item_on_mob(
    world: &mut GameWorld,
    p: PlayerId,
    u: &inbound::ItemOnMob,
    _cx: &mut Cx<'_>,
) -> Result<(), Fault> {
    if u.op == Op::PlayerUseItem {
        use_on_player(world, p, u.server_index, u.slot_index)
    } else {
        use_on_npc(world, p, u.server_index, u.slot_index)
    }
}

/// USE_ITEM_ON_SCENERY and USE_WITH_BOUNDARY.
pub fn handle_item_on_object(
    world: &mut GameWorld,
    p: PlayerId,
    u: &inbound::ItemOnObject,
    _cx: &mut Cx<'_>,
) -> Result<(), Fault> {
    let (x, y) = (u.coord_object.x, u.coord_object.y);
    if u.op == Op::UseItemOnScenery {
        use_on_scenery(world, p, x, y, u.slot_id)
    } else {
        use_on_boundary(world, p, x, y, u.direction, u.slot_id, u.item_id)
    }
}

pub fn handle_item_on_ground_item(
    world: &mut GameWorld,
    p: PlayerId,
    u: &inbound::ItemOnGroundItem,
    _cx: &mut Cx<'_>,
) -> Result<(), Fault> {
    use_on_ground_item(world, p, u.ground_item_coord.x, u.ground_item_coord.y, u.slot_index, u.ground_item_id)
}

fn message(world: &mut GameWorld, p: PlayerId, text: &str) -> Result<(), Fault> {
    items::message(world, p, text)
}

fn dispatch(world: &mut GameWorld, kind: TriggerKind, p: PlayerId, data: &[Datum]) -> Result<bool, Fault> {
    world.dispatch(&Trigger { kind, player: p, data })
}

fn busy(world: &GameWorld, p: PlayerId) -> bool {
    world.player(p).mob.busy
}

fn at(world: &GameWorld, m: MobRef) -> (i32, i32) {
    (world.mob(m).x, world.mob(m).y)
}

/// `World.getNpc(index)`: any NPC at that index, seen or not.
pub(super) fn npc(world: &GameWorld, index: i32) -> Option<NpcId> {
    usize::try_from(index).ok().and_then(|i| world.npcs.get(i).copied().flatten())
}

/// `World.getPlayer(index)`: an index past the list throws (World.java:263-265, EntityList.java:75-80).
pub(super) fn player_at(world: &GameWorld, index: i32) -> Result<Option<PlayerId>, Fault> {
    if index < 0 || index as usize >= SLOTS {
        return Err(Fault::index_out_of_bounds(format!("Index {index} out of bounds for length {SLOTS}")));
    }
    Ok(world.roster.slot(index))
}

/// The inventory's item at the slot, none outside it.
fn inventory_slot(world: &GameWorld, p: PlayerId, slot: i32) -> Option<ItemRef> {
    usize::try_from(slot).ok().and_then(|s| world.player(p).inventory.get(s).ok().cloned())
}

/// A packet's opening tests, each handler's own: fighting, a duel past its confirm screen, busy.
fn opening(world: &mut GameWorld, p: PlayerId, reset_path_fighting: bool) -> Result<bool, Fault> {
    if world.player(p).mob.in_combat() {
        message(world, p, FIGHTING)?;
        if reset_path_fighting {
            actions::reset_path(world, p)?;
        }
        return Ok(false);
    }
    if duels::dueling(world, p) {
        return Ok(false);
    }
    if busy(world, p) {
        actions::reset_path(world, p)?;
        return Ok(false);
    }
    Ok(true)
}

fn name_of_npc(world: &GameWorld, n: NpcId) -> Result<String, Fault> {
    world.npc_def(n).name.clone().ok_or_else(Fault::null_pointer)
}

/// `NpcTalkTo.process` (handlers/NpcTalkTo.java:16-78); in a duel past the confirm screen nothing else is done
/// (:24-26).
fn talk_to(world: &mut GameWorld, p: PlayerId, index: i32) -> Result<(), Fault> {
    if !opening(world, p, true)? {
        return Ok(());
    }
    actions::reset_all(world, p)?;
    let Some(n) = npc(world, index) else { return Ok(()) };
    following::set(world, MobRef::Player(p), MobRef::Npc(n), 1, false, true)?;
    let action = world.walk_to_mob(
        MobRef::Npc(n),
        1,
        Box::new(move |w, player| {
            if busy(w, player) || w.player(player).ranging() {
                return Ok(());
            }
            actions::reset_all_but(w, player, true, false)?;
            let other = w.npc(n).interacting_player;
            let npc_busy = w.npc(n).mob.busy;
            if npc_busy || w.game_time() - w.npc(n).mob.combat_timer < i64::from(w.game_tick) * 5 {
                let held = npc_busy
                    && w.npc(n).npc_interaction == Some(Interaction::NpcTalkTo)
                    && other.is_some_and(|o| w.player(o).menu_handler.is_some())
                    && w.npc(n).multi_timeout != -1
                    && w.game_time() - w.npc(n).multi_timeout >= w.scaled_game_ms(20000);
                if let (true, Some(other)) = (held, other) {
                    // A menu another player has held open for twenty seconds is taken from it
                    // (reference NpcTalkTo.java:49-58).
                    w.player_mut(other).multi_ended_early = true;
                    actions::reset_menu_handler(w, other)?;
                    w.set_npc_interacting_player(n, None);
                } else {
                    // The talking player's own dialogue ends when it sees this flag, whether or not this player
                    // comes back.
                    w.npc_mut(n).player_wants_npc = true;
                    let name = name_of_npc(w, n)?;
                    return message(w, player, &format!("{name} is busy at the moment"));
                }
            }
            actions::set_interactions(w, n, player, Interaction::NpcTalkTo);
            let npc = w.npc_mut(n);
            npc.multi_timeout = -1;
            npc.player_wants_npc = false;
            dispatch(w, TriggerKind::TalkNpc, player, &[Datum::Npc(n)])?;
            if !w.config.game.member_world && w.npc_def(n).members {
                message(w, player, "you must be on a members' world to do that")?;
            }
            Ok(())
        }),
    );
    world.set_walk_to_action(p, Some(action));
    Ok(())
}

/// `ItemUseOnPlayer.process` (handlers/ItemUseOnPlayer.java:14-65): the item at the slot, not a note, at a player
/// past its reattack immunity; a follow and a walk to it, then, with the item still carried and the player
/// reachable, `UsePlayer` with the target and the item. In a duel past the confirm screen nothing else is done
/// (:20-22).
fn use_on_player(world: &mut GameWorld, p: PlayerId, server_index: i32, slot: i32) -> Result<(), Fault> {
    if !opening(world, p, false)? {
        return Ok(());
    }
    actions::reset_all(world, p)?;
    let target = player_at(world, server_index)?;
    let item = inventory_slot(world, p, slot);
    let (Some(target), Some(item)) = (target, item.filter(|i| !i.noted())) else {
        return message(world, p, "Nothing interesting happens");
    };
    if !world.can_be_reattacked(target) {
        return actions::reset_path(world, p);
    }
    let radius = if item.id() == GNOME_BALL { 10 } else { 1 };
    // Mob.setFollowing(mob): radius 1, interruptible (Mob.java:1111-1113, :428-430).
    following::set(world, MobRef::Player(p), MobRef::Player(target), 1, true, false)?;
    let action = world.walk_to_mob(
        MobRef::Player(target),
        radius,
        Box::new(move |w, player| {
            actions::reset_path(w, player)?;
            following::reset(w, MobRef::Player(player))?;
            let (px, py) = at(w, MobRef::Player(player));
            let (tx, ty) = at(w, MobRef::Player(target));
            if !inventory_contains(w, player, item.id())
                || !reach::can_reach_mob(w, px, py, tx, ty)?
                || busy(w, player)
                || w.player(player).ranging()
            {
                return Ok(());
            }
            actions::reset_all(w, player)?;
            w.player_mut(player).mob.face(tx, ty);
            if members_only(w, player, &item)? {
                return Ok(());
            }
            dispatch(w, TriggerKind::UsePlayer, player, &[Datum::Player(target), Datum::Item(item.clone())])?;
            Ok(())
        }),
    );
    world.set_walk_to_action(p, Some(action));
    Ok(())
}

/// `ItemUseOnNpc.process` (handlers/ItemUseOnNpc.java:20-85): the NPC and the inventory slot's item (a worn one
/// asked to come off first), a follow and a walk to it, then with the item still carried and neither side busy the
/// interaction, a note refused but to the bankers and the certers, and `UseNpc` with the NPC and the item. In a
/// duel past the confirm screen nothing else is done (:26-28).
fn use_on_npc(world: &mut GameWorld, p: PlayerId, index: i32, slot: i32) -> Result<(), Fault> {
    if !opening(world, p, false)? {
        return Ok(());
    }
    actions::reset_all(world, p)?;
    let n = npc(world, index);
    if world.config.custom.want_equipment_tab && slot > INVENTORY_SIZE as i32 {
        return message(world, p, "Please unequip your item and try again.");
    }
    let (Some(n), Some(item)) = (n, inventory_slot(world, p, slot)) else { return Ok(()) };
    following::set(world, MobRef::Player(p), MobRef::Npc(n), 1, false, true)?;
    let action = world.walk_to_mob(
        MobRef::Npc(n),
        1,
        Box::new(move |w, player| {
            if (!inventory_contains(w, player, item.id())
                || busy(w, player)
                || w.player(player).ranging()
                || w.npc(n).mob.busy)
                && item.id() != RESET_CRYSTAL
            {
                return Ok(());
            }
            actions::reset_all_but(w, player, true, false)?;
            actions::set_interactions(w, n, player, Interaction::NpcUseItem);
            if item.noted() && !TAKES_NOTES.contains(&w.npc(n).id) {
                return message(w, player, "Nothing interesting happens");
            }
            if members_only(w, player, &item)? {
                return Ok(());
            }
            dispatch(w, TriggerKind::UseNpc, player, &[Datum::Npc(n), Datum::Item(item.clone())])?;
            Ok(())
        }),
    );
    world.set_walk_to_action(p, Some(action));
    Ok(())
}

/// `NpcCommand.process` (handlers/NpcCommand.java:16-56).
fn npc_command(world: &mut GameWorld, p: PlayerId, first: bool, index: i32) -> Result<(), Fault> {
    if world.player(p).mob.in_combat() {
        return message(world, p, FIGHTING);
    }
    if busy(world, p) {
        return Ok(());
    }
    world.player_mut(p).click = if first { 0 } else { 1 };
    let Some(n) = npc(world, index) else { return Ok(()) };
    let def = world.npc_def(n);
    let command = if first { &def.command1 } else { &def.command2 };
    let command = jstr::to_lower_case(command.as_deref().ok_or_else(Fault::null_pointer)?);
    let pickpocket = jstr::equals_ignore_case(&command, "pickpocket");
    let gnomeball = jstr::equals_ignore_case(&command, "tackle") || jstr::equals_ignore_case(&command, "pass to");
    let (px, py) = at(world, MobRef::Player(p));
    let (nx, ny) = at(world, MobRef::Npc(n));
    let follow_radius = if pickpocket
        && crate::model::mob::within_range(px, py, nx, ny, 1)
        && reach::adjacent_distance_checked(world, px, py, nx, ny, true)?
    {
        0
    } else {
        1
    };
    if !pickpocket || !world.player(p).mob.at(nx, ny) {
        following::set(world, MobRef::Player(p), MobRef::Npc(n), follow_radius, true, true)?;
    }
    let action = world.walk_to_mob(
        MobRef::Npc(n),
        1,
        Box::new(move |w, player| {
            if busy(w, player) || w.player(player).ranging() {
                return Ok(());
            }
            actions::reset_all_but(w, player, true, false)?;
            let interaction = if gnomeball { Interaction::NpcGnomeballOp } else { Interaction::NpcOp };
            actions::set_interactions(w, n, player, interaction);
            dispatch(w, TriggerKind::OpNpc, player, &[Datum::Npc(n), Datum::Text(command.clone())])?;
            Ok(())
        }),
    );
    world.set_walk_to_action(p, Some(action));
    Ok(())
}

/// `AttackHandler.process` (handlers/AttackHandler.java:23-222); its ranged branch is `Ranged`. In a duel past the
/// confirm screen nothing else is done (:33-35).
fn attack(world: &mut GameWorld, p: PlayerId, player_attack: bool, index: i32, cx: &mut Cx<'_>) -> Result<(), Fault> {
    if world.player(p).mob.in_combat() {
        message(world, p, "You are already busy fighting!")?;
        return actions::reset_path(world, p);
    }
    if duels::dueling(world, p) {
        return Ok(());
    }
    if busy(world, p) {
        return actions::reset_path(world, p);
    }
    actions::reset_all(world, p)?;
    // World.getPlayer throws for an index past the list; World.getNpc catches that (World.java:204-210, :263-265).
    let target =
        if player_attack { player_at(world, index)?.map(MobRef::Player) } else { npc(world, index).map(MobRef::Npc) };
    let n = match target {
        None => return actions::reset_path(world, p),
        Some(MobRef::Player(victim)) if victim == p => return actions::reset_path(world, p),
        Some(MobRef::Player(victim)) => return attack_player(world, p, victim, cx),
        Some(MobRef::Npc(n)) => n,
    };
    let cur_tick = world.tick();
    let npc = world.npc(n);
    let run_tick = npc.mob.ran_away_timer;
    if npc.respawning {
        return Ok(());
    }
    if npc.mob.x == 0 && npc.mob.y == 0 {
        return Ok(());
    }
    let id = npc.id;
    if id == OGRE_TRAINING_CAMP {
        let melee = !ranged::armed(world, p, cx)?;
        let in_pen = world.player(p).in_bounds(663, 531, 668, 535);
        if melee || in_pen {
            return message(world, p, "these ogres are for range combat training only");
        }
    } else if matches!(id, BATTLE_MAGE_GUTHIX | BATTLE_MAGE_ZAMORAK | BATTLE_MAGE_SARADOMIN)
        && (!world.player(p).cache.contains_key("mage_arena") || cache_int(world.player(p), "mage_arena")? < 2)
    {
        return message(world, p, "you are not yet ready to fight the battle mages");
    } else if cur_tick <= run_tick || (cur_tick <= run_tick + 1 && !world.npc(n).finished_path()) {
        // A retreating NPC still moving is out of reach a tick longer (AttackHandler.java:84-88).
        return actions::reset_path(world, p);
    }
    if ranged::armed(world, p, cx)? {
        return ranged::attack(world, p, MobRef::Npc(n), cx);
    }
    following::set(world, MobRef::Player(p), MobRef::Npc(n), 0, false, true)?;
    let radius = world.config.game.pvm_catching_distance;
    let arrival = Arrival::Mob { mob: MobRef::Npc(n), radius, ignore_projectile_allowed: true, r#type: Type::Attack };
    let action = world.walk_to_action(
        arrival,
        Box::new(move |w, player| {
            following::reset(w, MobRef::Player(player))?;
            if w.npc(n).mob.in_combat() {
                return message(w, player, "I can't get close enough");
            }
            if busy(w, player) || w.npc(n).mob.busy || !w.npc_def(n).attackable {
                return Ok(());
            }
            actions::set_interactions(w, n, player, Interaction::NpcAttack);
            dispatch(w, TriggerKind::AttackNpc, player, &[Datum::Npc(n)])?;
            Ok(())
        }),
    );
    world.set_walk_to_action(p, Some(action));
    Ok(())
}

/// `PlayerFollowRequest.process` (PlayerFollowRequest.java:10-34): a follow at radius 1 that a walk interrupts.
fn follow(world: &mut GameWorld, p: PlayerId, index: i32) -> Result<(), Fault> {
    // World.getPlayer: an index past the list throws (PlayerFollowRequest.java:12, World.java:263-265).
    let Some(target) = player_at(world, index)? else {
        let name = world.player_name(p);
        world.log(&format!("player {name} suspicious for tried following null player"));
        return Ok(());
    };
    if world.player(p).mob.in_combat() || duels::dueling(world, p) {
        return Ok(());
    }
    if busy(world, p) {
        return actions::reset_path(world, p);
    }
    // The reattack immunity after a retreat keeps a player from being followed too (Player.java:4552-4554).
    if !world.can_be_reattacked(target) {
        return Ok(());
    }
    actions::reset_all(world, p)?;
    following::set(world, MobRef::Player(p), MobRef::Player(target), 1, true, false)?;
    let name = world.player(target).username.clone();
    message(world, p, &format!("Following {name}"))
}

/// `AttackHandler.process` for a player target (AttackHandler.java:55-63, :92-221).
fn attack_player(world: &mut GameWorld, p: PlayerId, victim: PlayerId, cx: &mut Cx<'_>) -> Result<(), Fault> {
    let (px, py) = at(world, MobRef::Player(p));
    let (vx, vy) = at(world, MobRef::Player(victim));
    // Immune players cannot be attacked until their immunity wears off.
    if !world.can_be_reattacked(victim) {
        if npc_ai::in_wilderness(vx, vy) || world.config.retro.uses_pk_mode {
            actions::reset_path(world, p)?;
        }
        return Ok(());
    }
    if ranged::armed(world, p, cx)? {
        return ranged::attack(world, p, MobRef::Player(victim), cx);
    }
    if !movement::finished_path(world, MobRef::Player(p)) && !movement::finished_path(world, MobRef::Player(victim)) {
        let mut offset = 0;
        if world.pidless_catching && !processed_before(world, p, victim) {
            // The other player has already moved this tick, so the gap is one more than either client shows.
            offset += 1;
        }
        // Point.getDistancePythagoras truncates to an int (Point.java:408-410), so sqrt(5) is 2.
        let d = (f64::from(px - vx).powi(2) + f64::from(py - vy).powi(2)).sqrt() as i32;
        // Authentically an attack while both are moving and more than a couple of tiles apart only resets the path.
        if d > world.config.game.max_pvp_melee_attack_distance + offset {
            return actions::reset_path(world, p);
        }
    }
    following::set(world, MobRef::Player(p), MobRef::Player(victim), 0, false, true)?;
    let radius = world.config.game.pvp_catching_distance;
    let arrival =
        Arrival::Mob { mob: MobRef::Player(victim), radius, ignore_projectile_allowed: true, r#type: Type::Attack };
    let action = world.walk_to_action(
        arrival,
        Box::new(move |w, player| {
            following::reset(w, MobRef::Player(player))?;
            if w.player(victim).mob.in_combat() {
                return message(w, player, "I can't get close enough");
            }
            if busy(w, player) || busy(w, victim) || !check_attack_player(w, player, victim, false)? {
                return Ok(());
            }
            dispatch(w, TriggerKind::AttackPlayer, player, &[Datum::Player(victim)])?;
            Ok(())
        }),
    );
    world.set_walk_to_action(p, Some(action));
    Ok(())
}

/// `Player.checkAttack` (Player.java:872-948): an NPC its definition's attackable flag.
pub fn check_attack(world: &mut GameWorld, p: PlayerId, mob: MobRef, missile: bool) -> Result<bool, Fault> {
    match mob {
        MobRef::Player(victim) => check_attack_player(world, p, victim, missile),
        MobRef::Npc(n) => Ok(world.npc_def(n).attackable),
    }
}

/// `Player.checkAttack` on a player (Player.java:872-948), without PK mode: never one of the same party; a duel's
/// opponent, both fighting in it, may be attacked; else the reattack immunity for melee, then both in the
/// wilderness and within its level of each other.
fn check_attack_player(world: &mut GameWorld, p: PlayerId, victim: PlayerId, missile: bool) -> Result<bool, Fault> {
    let (me, them) = (world.player(p), world.player(victim));
    if let (Some(mine), Some(theirs)) = (&me.party, &them.party)
        && Rc::ptr_eq(mine, theirs)
    {
        message(world, p, "You can't attack your party members")?;
        return Ok(false);
    }
    if me.mob.in_combat()
        && me.duel.active
        && them.mob.in_combat()
        && them.duel.active
        && me.mob.opponent == Some(MobRef::Player(victim))
    {
        return Ok(true);
    }
    if !missile && !world.can_be_reattacked(victim) {
        return Ok(false);
    }
    if world.config.retro.uses_pk_mode {
        return Err(Fault::not_built("PK mode's attack tests are not modelled"));
    }
    let my_wild = npc_ai::wilderness_level(me.mob.x, me.mob.y);
    let victim_wild = npc_ai::wilderness_level(them.mob.x, them.mob.y);
    if my_wild < 1 || victim_wild < 1 {
        message(world, p, "You can't attack other players here. Move to the wilderness")?;
        return Ok(false);
    }
    let comb_diff = (view::combat_level(world, &me.max_level)? - view::combat_level(world, &them.max_level)?).abs();
    for wild in [my_wild, victim_wild] {
        if comb_diff > wild {
            message(world, p, &format!("You can only attack players within {wild} levels of your own here"))?;
            message(world, p, "Move further into the wilderness for less restrictions")?;
            return Ok(false);
        }
    }
    if view::invulnerable_to(world, victim, MobRef::Player(p)) || view::invisible_to(world, victim, MobRef::Player(p)) {
        message(world, p, "You are not allowed to attack that person")?;
        return Ok(false);
    }
    Ok(true)
}

/// `Player.willBeProcessedBefore` (Player.java:4576-4600): first of the two in the order players are processed.
fn processed_before(world: &GameWorld, p: PlayerId, other: PlayerId) -> bool {
    let (mine, theirs) = (world.player(p).index, world.player(other).index);
    if world.shuffle_pid_order {
        for &pid in world.pid.order() {
            if pid == mine {
                return true;
            }
            if pid == theirs {
                return false;
            }
        }
        return false;
    }
    mine < theirs
}

/// `ViewArea.getGameObject(point)`: the first scenery in view on the tile.
fn scenery_at(world: &GameWorld, p: PlayerId, x: i32, y: i32) -> Option<ObjectId> {
    view::object_in_view(world, MobRef::Player(p), x, y, false, 0)
}

/// `ViewArea.getWallObjectWithDir`: the first boundary in view on the tile with that direction.
fn boundary_at(world: &GameWorld, p: PlayerId, x: i32, y: i32, dir: i32) -> Option<ObjectId> {
    view::object_in_view(world, MobRef::Player(p), x, y, true, dir)
}

fn object(world: &GameWorld, o: ObjectId) -> &WorldObject {
    world.scenery_changes.get(o)
}

/// `Reach.atObject` of the player where it stands.
fn at_object(world: &GameWorld, p: PlayerId, o: ObjectId) -> Result<bool, Fault> {
    let player = world.player(p);
    reach::at_object(world, player.mob.x, player.mob.y, object(world, o), player.walk_queue.is_empty())
}

/// `GroundItemTake.process` (handlers/GroundItemTake.java:17-104): a walk onto the item's tile, or next to it where
/// scenery stands there or an NPC there blocks, then the take trigger if the item is still there and reachable.
/// `Region.getPlayer(x, y, player, true)` finds only the player itself (Region.java:228-235), out of combat by then,
/// so it never widens the walk. In a duel past the confirm screen nothing else is done (:23-25).
pub fn take(world: &mut GameWorld, p: PlayerId, x: i32, y: i32, item_id: i32, _cx: &mut Cx<'_>) -> Result<(), Fault> {
    if !opening(world, p, false)? {
        return Ok(());
    }
    actions::reset_all(world, p)?;
    if x < 0 || y < 0 {
        return Ok(());
    }
    if item_id < 0 || item_id as usize >= world.image.definitions.items.len() {
        return Ok(());
    }
    let Some(g) = view::visible_ground_item(world, MobRef::Player(p), Some(p), item_id, x, y)? else {
        return actions::reset_path(world, p);
    };
    let mut distance = i32::from(scenery_on_tile(world, x, y));
    if pathing::blocks_player(world, p, x, y)? {
        distance = 1;
    }
    let (ix, iy) = (world.ground.get(g).x, world.ground.get(g).y);
    let action = world.walk_to_item(
        Arrival::Point { x: ix, y: iy, radius: distance },
        g,
        Box::new(move |w, player| {
            if view_updater::item_invisible_to(w, w.ground.get(g), Some(w.player(player)))? {
                return Ok(());
            }
            let (px, py) = at(w, MobRef::Player(player));
            let item = w.ground.get(g);
            // The item's own region, so an item over a region edge, beside the taker, is taken,
            // a deliberate deviation (design §2, U33).
            if busy(w, player)
                || w.player(player).ranging()
                || item.removed
                || region_item(w, region_of(x, y), item_id, x, y)?.is_none()
                || !reach::can_reach_item(w, px, py, item.x, item.y)?
                || item.amount < 1
            {
                return Ok(());
            }
            let me = w.player(player);
            let belongs = item.belongs_to(w, me);
            let iron = (1..=4).contains(&me.iron_man);
            if npc_ai::in_wilderness(item.x, item.y) && !belongs && item.player_kill && iron {
                return message(w, player, "You're an Ironman, so you can't loot items from players.");
            }
            if !belongs && iron {
                return message(
                    w,
                    player,
                    "You're an Ironman, so you can't take items that other players have dropped.",
                );
            }
            if !belongs && item.transfer_ironman {
                return message(w, player, "That belongs to a Transfer Ironman player.");
            }
            // GroundItemTake.java:93-97.
            if items::is_cert(item.id) && me.cache.contains_key("cert_optout") && item.owner != 0 && !belongs {
                return message(w, player, "You have opted out of taking certs that other players have dropped.");
            }
            actions::reset_all(w, player)?;
            dispatch(w, TriggerKind::TakeObj, player, &[Datum::GroundItem(g)])?;
            Ok(())
        }),
    );
    world.set_walk_to_action(p, Some(action));
    Ok(())
}

/// `ItemUseOnGroundItem.process` (handlers/ItemUseOnGroundItem.java:20-87): the inventory item and the first ground
/// item of the id on the tile, seen or not ([`region_item`]); neither noted; a walk onto the item's tile for a
/// tinderbox, else next to it; on arrival, the item still there and reachable, the members test, then `UseObj`
/// through the seam. In a duel past the confirm screen nothing else is done (:23-25).
fn use_on_ground_item(
    world: &mut GameWorld,
    p: PlayerId,
    x: i32,
    y: i32,
    slot: i32,
    ground_item_id: i32,
) -> Result<(), Fault> {
    if !opening(world, p, false)? {
        return Ok(());
    }
    actions::reset_all(world, p)?;
    if world.config.custom.want_equipment_tab && slot > INVENTORY_SIZE as i32 {
        return message(world, p, "Please unequip your item and try again.");
    }
    let Some(my_item) = inventory_slot(world, p, slot) else { return Ok(()) };
    // The item's own region here and on arrival, so an item over a region edge from the player is used on,
    // a deliberate deviation (design §2, U33).
    let Some(g) = region_item(world, region_of(x, y), ground_item_id, x, y)? else {
        let name = world.player_name(p);
        world.log(&format!("player {name} suspicious for item use on ground item null item"));
        return actions::reset_path(world, p);
    };
    let item = world.ground.get(g);
    let (ix, iy, id) = (item.x, item.y, item.id);
    if my_item.noted() || item.noted {
        return message(world, p, "Nothing interesting happens");
    }
    let firemaking = my_item.id() == TINDERBOX;
    let action = world.walk_to_item(
        Arrival::Point { x: ix, y: iy, radius: i32::from(!firemaking) },
        g,
        Box::new(move |w, player| {
            let (px, py) = at(w, MobRef::Player(player));
            if busy(w, player)
                || w.player(player).ranging()
                || region_item(w, region_of(ix, iy), ground_item_id, ix, iy)?.is_none()
                || !reach::can_reach_item(w, px, py, ix, iy)?
            {
                return Ok(());
            }
            let members = |id: i32| items::def(w, id).map(|d| d.is_members_only).ok_or_else(Fault::null_pointer);
            if (members(my_item.id())? || members(id)?) && !w.config.game.member_world {
                return message(w, player, MEMBERS_ONLY);
            }
            dispatch(w, TriggerKind::UseObj, player, &[Datum::GroundItem(g), Datum::Item(my_item.clone())])?;
            Ok(())
        }),
    );
    world.set_walk_to_action(p, Some(action));
    Ok(())
}

/// `Region.getGameObject(tile, player)`: scenery whose tile it is (Region.java:194-210).
pub(super) fn scenery_on_tile(world: &GameWorld, x: i32, y: i32) -> bool {
    world.regions.objects(region_of(x, y)).iter().any(|&o| {
        let o = object(world, o);
        o.r#type() == 0 && o.x() == x && o.y() == y
    })
}

/// `Region.getItem(id, tile, player)` (Region.java:241-248): the first of the id on the tile, in the order the items
/// were placed, looked for in `region`; an item over its edge is not in it. Whether the player can see it is not
/// asked: the observer is an `Entity`, so its test is `Entity.isInvisibleTo(Entity)`, which always answers false
/// (Entity.java:181-183), not the `Player` overload of `GroundItem` (GroundItem.java:147).
fn region_item(world: &GameWorld, region: i32, id: i32, x: i32, y: i32) -> Result<Option<ItemId>, Fault> {
    // A tile off the map names a region the list of lists does not have.
    if !(0..world_area::REGIONS).contains(&region) {
        return Err(Fault::new(
            Kind::Runtime,
            "java.lang.IndexOutOfBoundsException",
            Some(format!("Index {region} out of bounds for length {}", world_area::REGIONS)),
        ));
    }
    Ok(world.regions.items(region).iter().copied().find(|&g| {
        let g = world.ground.get(g);
        g.id == id && g.x == x && g.y == y
    }))
}

/// `GameObjectAction.process` (handlers/GameObjectAction.java:21-84). In a duel past the confirm screen nothing
/// else is done (:29-31).
fn object_command(world: &mut GameWorld, p: PlayerId, first: bool, x: i32, y: i32) -> Result<(), Fault> {
    if !opening(world, p, false)? {
        return Ok(());
    }
    world.player_mut(p).click = if first { 0 } else { 1 };
    actions::reset_all(world, p)?;
    if x < 0 || y < 0 {
        return Ok(());
    }
    if scenery_at(world, p, x, y).is_none() {
        return Ok(());
    }
    // The scenery on the clicked tile is looked up again at each arrival test and acted on as it is then,
    // a deliberate deviation (design §2, U234): a rock emptied during the walk is an empty rock on arrival, and a
    // tile whose scenery is gone ends the action and the walk at once.
    let ready = Rc::new(move |w: &mut GameWorld, player: PlayerId| match scenery_at(w, player, x, y) {
        None => Ok(true),
        Some(now) => at_object(w, player, now),
    });
    let action = world.walk_to_action(
        Arrival::Own(ready),
        Box::new(move |w, player| {
            actions::reset_path(w, player)?;
            let Some(now) = scenery_at(w, player, x, y) else { return Ok(()) };
            let def = w.image.definitions.scenery(object(w, now).id());
            let commands = def.map(|d| (d.command1.clone(), d.command2.clone()));
            if busy(w, player) || !at_object(w, player, now)? {
                return Ok(());
            }
            let Some((command1, command2)) = commands else { return Ok(()) };
            actions::reset_all(w, player)?;
            let command = if w.player(player).click == 0 { command1 } else { command2 };
            let command = jstr::to_lower_case(command.as_deref().ok_or_else(Fault::null_pointer)?);
            let direction = w.player(player).mob.sprite;
            if dispatch(w, TriggerKind::OpLoc, player, &[Datum::Object(now), Datum::Text(command)])? {
                w.player_mut(player).mob.set_sprite(direction);
            }
            Ok(())
        }),
    );
    world.set_walk_to_action(p, Some(action));
    Ok(())
}

/// `GameObjectWallAction.process` (handlers/GameObjectWallAction.java:15-86). In a duel past the confirm screen
/// nothing else is done (:22-24).
fn boundary_command(world: &mut GameWorld, p: PlayerId, first: bool, x: i32, y: i32, dir: i32) -> Result<(), Fault> {
    if !opening(world, p, false)? {
        return Ok(());
    }
    actions::reset_all(world, p)?;
    world.player_mut(p).click = if first { 0 } else { 1 };
    if x < 0 || y < 0 || dir < 0 {
        return Ok(());
    }
    let Some(o) = boundary_at(world, p, x, y, dir) else { return Ok(()) };
    let action = world.walk_to_action(
        Arrival::Object { object: o },
        Box::new(move |w, player| {
            let target = object(w, o);
            let (ox, oy) = (target.x(), target.y());
            let def = w.image.definitions.boundary(target.id());
            let commands = def.map(|d| (d.command1.clone(), d.command2.clone()));
            let (false, false, Some((command1, command2))) = (busy(w, player), w.player(player).ranging(), commands)
            else {
                return Ok(());
            };
            let click = w.player(player).click;
            if dispatch(w, TriggerKind::OpBound, player, &[Datum::Object(o), Datum::Int(click)])? {
                return Ok(());
            }
            // GameObjectWallAction.java:76-83 and EntityHandler.java:968-977: nobody blocked, so the default ran;
            // then the tile's tele point for the command.
            actions::reset_all(w, player)?;
            let command = if w.player(player).click == 0 { command1 } else { command2 };
            let command = jstr::to_lower_case(command.as_deref().ok_or_else(Fault::null_pointer)?);
            let to = match w.image.definitions.object_tele_points.get(&Definitions::tile_key(ox, oy)) {
                None => None,
                Some(point) => {
                    let named = point.command.as_deref().ok_or_else(Fault::null_pointer)?;
                    jstr::equals_ignore_case(named, &command).then_some((i32::from(point.x), i32::from(point.y)))
                }
            };
            if let Some((tx, ty)) = to {
                walking::teleport(w, player, tx, ty, false)?;
            }
            Ok(())
        }),
    );
    world.set_walk_to_action(p, Some(action));
    Ok(())
}

/// `ItemUseOnObject.process` for 115 USE_ITEM_ON_SCENERY (handlers/ItemUseOnObject.java:80-95, :132-157): the
/// scenery in view on the tile and the slot's item, a note refused but on the Seers party hall's chests, then
/// `handleObject`. A 115 slot past the inventory's is an equipment slot on a tab world.
fn use_on_scenery(world: &mut GameWorld, p: PlayerId, x: i32, y: i32, slot: i32) -> Result<(), Fault> {
    if !use_on_object_allowed(world, p)? {
        return Ok(());
    }
    let Some(o) = scenery_at(world, p, x, y) else { return actions::reset_path(world, p) };
    let inventory = INVENTORY_SIZE as i32;
    let item = if world.config.custom.want_equipment_tab && slot > inventory {
        let worn = (slot - inventory) as usize;
        if worn < EQUIPMENT_SLOTS { world.player(p).equipment[worn].clone() } else { None }
    } else {
        inventory_slot(world, p, slot)
    };
    let Some(item) = item else { return Ok(()) };
    let target = object(world, o);
    let (id, ox, oy) = (target.id(), target.x(), target.y());
    let party_chest = (id == 18 || id == 17)
        && (490..=500).contains(&ox)
        && ((1408..=1415).contains(&oy) || (464..=471).contains(&oy));
    if item.noted() && !party_chest {
        return message(world, p, "Nothing interesting happens");
    }
    // handleObject (ItemUseOnObject.java:46-78): two of the scenery take the item from two tiles off with no walk.
    if (id == 226 || id == 232) && within_range(world, p, o, 2)? {
        actions::reset_path(world, p)?;
        actions::reset_all(world, p)?;
        if dispatch(world, TriggerKind::UseLoc, p, &[Datum::Object(o), Datum::Item(item.clone())])? {
            return Ok(());
        }
    }
    let action = world.walk_to_action(
        Arrival::Object { object: o },
        Box::new(move |w, player| {
            actions::reset_path(w, player)?;
            if view::object_of_id_in_view(w, MobRef::Player(player), id, ox, oy).is_none()
                || busy(w, player)
                || w.player(player).ranging()
                || !inventory_contains(w, player, item.id())
                || !at_object(w, player, o)?
            {
                return Ok(());
            }
            actions::reset_all(w, player)?;
            if members_only(w, player, &item)? {
                return Ok(());
            }
            dispatch(w, TriggerKind::UseLoc, player, &[Datum::Object(o), Datum::Item(item.clone())])?;
            Ok(())
        }),
    );
    world.set_walk_to_action(p, Some(action));
    Ok(())
}

/// `ItemUseOnObject.process` for 161 USE_WITH_BOUNDARY (handlers/ItemUseOnObject.java:80-131): the boundary in view
/// on the tile with the direction and the slot's item, or with slot -1 on a tab world the worn item of the id, a
/// custom client's only (:113-124), not a note, then `handleDoor`.
fn use_on_boundary(
    world: &mut GameWorld,
    p: PlayerId,
    x: i32,
    y: i32,
    dir: i32,
    slot: i32,
    item_id: i32,
) -> Result<(), Fault> {
    if !use_on_object_allowed(world, p)? {
        return Ok(());
    }
    let Some(o) = boundary_at(world, p, x, y, dir) else { return actions::reset_path(world, p) };
    let item = if world.config.custom.want_equipment_tab && slot == -1 {
        if !world.player(p).profile.equipment_tab {
            return message(world, p, "only custom clients can use items from the equipment slots.");
        }
        let worn = items::equipment_slot_of(world.player(p), item_id);
        if worn == -1 {
            return Ok(());
        }
        world.player(p).equipment[worn as usize].clone()
    } else {
        inventory_slot(world, p, slot)
    };
    let Some(item) = item.filter(|i| !i.noted()) else { return Ok(()) };
    // handleDoor (ItemUseOnObject.java:17-44).
    let action = world.walk_to_action(
        Arrival::Object { object: o },
        Box::new(move |w, player| {
            actions::reset_path(w, player)?;
            let target = object(w, o);
            let now = boundary_at(w, player, target.x(), target.y(), target.direction());
            if busy(w, player)
                || w.player(player).ranging()
                || !carries_unnoted(w, player, item.id())
                || !now.is_some_and(|now| same_object(object(w, now), target))
            {
                return Ok(());
            }
            actions::reset_all(w, player)?;
            if members_only(w, player, &item)? {
                return Ok(());
            }
            dispatch(w, TriggerKind::UseBound, player, &[Datum::Object(o), Datum::Item(item.clone())])?;
            Ok(())
        }),
    );
    world.set_walk_to_action(p, Some(action));
    Ok(())
}

/// `ItemUseOnObject.process`'s opening tests (ItemUseOnObject.java:80-95), then its `resetAll`.
fn use_on_object_allowed(world: &mut GameWorld, p: PlayerId) -> Result<bool, Fault> {
    if !opening(world, p, false)? {
        return Ok(false);
    }
    actions::reset_all(world, p)?;
    Ok(true)
}

fn members_only(world: &mut GameWorld, p: PlayerId, item: &ItemRef) -> Result<bool, Fault> {
    let members = items::def(world, item.id()).ok_or_else(Fault::null_pointer)?.is_members_only;
    if members && !world.config.game.member_world {
        message(world, p, MEMBERS_ONLY)?;
        return Ok(true);
    }
    Ok(false)
}

/// `GameObject.equals` (GameObject.java:167-176).
fn same_object(a: &WorldObject, b: &WorldObject) -> bool {
    a.x() == b.x() && a.y() == b.y() && a.id() == b.id() && a.direction() == b.direction() && a.r#type() == b.r#type()
}

/// `Inventory.contains(item)`, which is `hasCatalogID(id)`: one of the id in the inventory, noted or not, else on a
/// tab world worn (Inventory.java:582-587, :650-662).
fn inventory_contains(world: &GameWorld, p: PlayerId, id: i32) -> bool {
    let player = world.player(p);
    player.inventory.iter().any(|i| i.id() == id)
        || world.config.custom.want_equipment_tab && items::equipment_slot_of(player, id) != -1
}

/// `CarriedItems.hasCatalogID(id)`: an unnoted one in the inventory, else worn (CarriedItems.java:46-65).
fn carries_unnoted(world: &GameWorld, p: PlayerId, id: i32) -> bool {
    let player = world.player(p);
    player.inventory.iter().any(|i| i.id() == id && !i.noted()) || items::equipment_slot_of(player, id) != -1
}

/// `Entity.withinRange(gameObject, radius)` (Entity.java:54-56): the object's closest covered tile by the sum of
/// the axes, the last tile in its order unless an earlier is strictly closer (GameObject.java:115-143), within the
/// radius on both axes.
fn within_range(world: &GameWorld, p: PlayerId, o: ObjectId, radius: i32) -> Result<bool, Fault> {
    let b = reach::boundary(world, object(world, o))?;
    let (px, py) = at(world, MobRef::Player(p));
    let (mut best_x, mut best_y) = (b[2], b[3]);
    let mut best = (best_x - px).abs() + (best_y - py).abs();
    for x in b[0]..=b[2] {
        for y in b[1]..=b[3] {
            let d = (x - px).abs() + (y - py).abs();
            if d < best {
                best = d;
                best_x = x;
                best_y = y;
            }
        }
    }
    Ok((px - best_x).abs() <= radius && (py - best_y).abs() <= radius)
}
