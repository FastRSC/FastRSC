//! Ranged attacks (`fastrsc.server.player.Ranged`): the ranged branch of `AttackHandler`
//! (handlers/AttackHandler.java:132-221), `RangeEvent` for bows and crossbows and `ThrowingEvent` for thrown weapons
//! (event/rsc/impl/projectile), and `RangeUtils`' ammunition rules, drops, poison and the dragons' opening breath.
//! The hit lands through [`crate::combat::projectiles`].

use super::packets::Cx;
use super::{experience, interactions, items, skulls, walking};
use crate::action::walk_to_action::{Arrival, Type};
use crate::action::{actions, following, reach};
use crate::audit::audit_log;
use crate::combat::{self, npc_ranging, poison, projectiles};
use crate::content::{Datum, Trigger, TriggerKind};
use crate::event::{Body, Dedup, EventId, GameEvent, Stopper};
use crate::fault::Fault;
use crate::model::player::player::INVENTORY_SIZE;
use crate::model::{GameWorld, MobRef, PlayerId, mob};
use crate::rng::purpose;
use crate::view;
use fastrsc_java::string as jstr;
use std::any::Any;
use std::cell::RefCell;
use std::rc::Rc;

const RANGED: usize = 4;
/// `Prayers.PROTECT_FROM_MISSILES`.
const PROTECT_FROM_MISSILES: usize = 13;
/// `RangeUtils.WEARABLE_ARROWS_ID`, `WEARABLE_BOLTS_ID`.
const WEARABLE_ARROWS_ID: i32 = 1000;
const WEARABLE_BOLTS_ID: i32 = 1001;
/// `Equipment.EquipmentSlot.SLOT_AMMO`.
const SLOT_AMMO: usize = 12;
/// `Mob.DEFAULT_PROJECTILE_RADIUS` (Mob.java:41).
const DEFAULT_PROJECTILE_RADIUS: i32 = 5;
/// `KillType.RANGED`.
const KILL_RANGED: i32 = 2;

const BRONZE_ARROWS: i32 = 11;
const CROSSBOW_BOLTS: i32 = 190;
const DRAGON_BOLTS: i32 = 1451;
const POISON_DRAGON_BOLTS: i32 = 1452;
const DRAGON_CROSSBOW: i32 = 1453;
const DRAGON_LONGBOW: i32 = 1454;
const RANGED_CAPE: i32 = 1524;
const RING_OF_AVARICE: i32 = 1319;

/// `RangeUtils.SHORT_BOWS` (RangeUtils.java:33-44).
const SHORT_BOWS: [i32; 6] = [189, 649, 651, 653, 655, 657];
/// `Formulae.arrowIDs` and `boltIDs` (Formulae.java:18-52), in their order.
const ARROW_IDS: [i32; 15] = [1450, 1449, 723, 647, 646, 645, 644, 643, 642, 641, 640, 639, 638, 574, 11];
const BOLT_IDS: [i32; 5] = [786, 592, 190, 1451, 1452];
/// `RangeUtils.THROWING_DARTS` (RangeUtils.java:92-105).
const THROWING_DARTS: [i32; 12] = [1013, 1015, 1024, 1068, 1069, 1070, 1122, 1123, 1124, 1125, 1126, 1127];
/// `RangeUtils.POISONED_ITEMS` (RangeUtils.java:107-141): of the poisoned arrows and bolts only the dragon ones are
/// in it.
const POISONED_ITEMS: [i32; 27] = [
    1122, 1135, 560, 1128, 1123, 1136, 559, 1129, 1124, 1137, 561, 1130, 1125, 1138, 562, 1131, 1126, 1139, 564, 1133,
    1127, 1140, 563, 1134, 1450, 1452, 1448,
];

const BASIC: &[i32] = &[11, 574, 638, 639];
const STEEL: &[i32] = &[640, 641];
const MITHRIL: &[i32] = &[642, 643];
const ADDY: &[i32] = &[644, 645];
const ICE: &[i32] = &[723];
const RUNE: &[i32] = &[646, 647];
const DRAGON: &[i32] = &[1449, 1450];
const BASIC_BOLTS: &[i32] = &[190, 592, 786];
const DRAGON_BOLT_KINDS: &[i32] = &[1451, 1452];

/// `RangeUtils.ALLOWED_PROJECTILES` (RangeUtils.java:66-90): what each bow and crossbow fires.
fn allowed(weapon_id: i32) -> &'static [&'static [i32]] {
    match weapon_id {
        189 | 188 => &[BASIC],
        649 | 648 => &[BASIC, STEEL],
        651 | 650 => &[BASIC, STEEL, MITHRIL],
        653 | 652 => &[BASIC, STEEL, MITHRIL, ADDY],
        655 => &[BASIC, STEEL, MITHRIL, ADDY, ICE],
        654 | 657 | 656 => &[BASIC, STEEL, MITHRIL, ADDY, RUNE, ICE],
        1454 => &[BASIC, STEEL, MITHRIL, ADDY, RUNE, DRAGON, ICE],
        60 | 59 => &[BASIC_BOLTS],
        1453 => &[BASIC_BOLTS, DRAGON_BOLT_KINDS],
        _ => &[],
    }
}

/// `ProjectileFailureReason`'s lines (ProjectileFailureReason.java:3-16).
const OUT_OF_AMMO: &str = "I've run out of ammo!";
const BOLTS_TOO_POWERFUL: &str = "Your bolts are too powerful for your crossbow.";
const ARROWS_TOO_POWERFUL: &str = "Your arrows are too powerful for your Bow.";
const NOT_ENOUGH_AMMO_ARROWS: &str = "You don't have enough ammo in your quiver";
const BOLTS_WONT_FIT_DRAGON_CROSSBOW: &str = "Your bolts will not fit in the dragon crossbow.";
const ARROWS_WONT_FIT_DRAGON_LONGBOW: &str = "Your arrows will not fit the dragon longbow.";
const CANT_FIRE_ARROWS_WITH_CROSSBOW: &str = "You can't fire arrows with a crossbow";
const CANT_FIRE_BOLTS_WITH_BOW: &str = "You can't fire bolts with a bow";
const CANT_GET_CLOSE_ENOUGH: &str = "I can't get close enough";
const CANT_GET_CLEAR_SHOT: &str = "I can't get a clear shot from here";
const NO_AMMO_EQUIPPED: &str = "you don't have any ammo equipped";

/// The streams' purposes (rng-streams §6).
const CAPE_RANGED: &str = "cape-ranged";
const RANGED_XP: &str = "ranged-xp";

const BOWS: [i32; 13] = [188, 189, 648, 649, 650, 651, 652, 653, 654, 655, 656, 657, 1454];
const CROSSBOWS: [i32; 3] = [59, 60, 1453];
/// `Formulae.throwingIDs` (Formulae.java:18-52), in its order.
const THROWING_IDS: [i32; 38] = [
    1075, 1076, 1077, 1078, 1079, 1080, 1081, 1013, 1015, 1122, 1123, 1124, 1125, 1126, 1127, 1128, 1129, 1130, 1131,
    1132, 1133, 1134, 1070, 1069, 1068, 1024, 827, 1088, 1089, 1090, 1091, 1092, 1135, 1136, 1137, 1138, 1139, 1140,
];

fn weapon_slot(world: &GameWorld, id: i32) -> Result<bool, Fault> {
    Ok(items::def(world, id).ok_or_else(Fault::null_pointer)?.worn_item_index == 4)
}

/// `Player.getRangeEquip` (Player.java:1426-1449): the first bow or crossbow worn, -1 for none.
pub fn range_equip(world: &GameWorld, p: PlayerId) -> i32 {
    let player = world.player(p);
    let bow = |id: i32| CROSSBOWS.contains(&id) || BOWS.contains(&id);
    if world.config.custom.want_equipment_tab {
        player.equipment.iter().flatten().map(|i| i.id()).find(|id| bow(*id)).unwrap_or(-1)
    } else {
        player.inventory.iter().filter(|i| i.wielded()).map(|i| i.id()).find(|id| bow(*id)).unwrap_or(-1)
    }
}

/// `Player.getThrowingEquip` (Player.java:1451-1471): the first thrown weapon worn, -1 for none; without the tab, a
/// wielded item in the weapon slot while the worn weapon is a thrown one.
pub fn throwing_equip(world: &GameWorld, p: PlayerId) -> Result<i32, Fault> {
    let player = world.player(p);
    if world.config.custom.want_equipment_tab {
        return Ok(player
            .equipment
            .iter()
            .flatten()
            .map(|i| i.id())
            .find(|id| THROWING_IDS.contains(id))
            .unwrap_or(-1));
    }
    for i in player.inventory.iter().filter(|i| i.wielded()) {
        if THROWING_IDS.contains(&equipped_weapon(world, p)?) && weapon_slot(world, i.id())? {
            return Ok(i.id());
        }
    }
    Ok(-1)
}

/// `Player.getEquippedWeaponID` without the tab: the wielded item in the weapon slot, -1 for none.
fn equipped_weapon(world: &GameWorld, p: PlayerId) -> Result<i32, Fault> {
    for i in world.player(p).inventory.iter().filter(|i| i.wielded()) {
        if weapon_slot(world, i.id())? {
            return Ok(i.id());
        }
    }
    Ok(-1)
}

/// Whether the attack handler takes the ranged branch (AttackHandler.java:92).
pub fn armed(world: &mut GameWorld, p: PlayerId, _cx: &mut Cx<'_>) -> Result<bool, Fault> {
    Ok(range_equip(world, p) >= 0 || throwing_equip(world, p)? >= 0)
}

/// `Player.getProjectileRadius` (Player.java:3917-3921): a crossbow or short bow reaches a tile less.
fn projectile_radius(world: &GameWorld, p: PlayerId) -> i32 {
    let weapon_id = range_equip(world, p);
    let short_radius = CROSSBOWS.contains(&weapon_id) || SHORT_BOWS.contains(&weapon_id);
    if short_radius { DEFAULT_PROJECTILE_RADIUS - 1 } else { DEFAULT_PROJECTILE_RADIUS }
}

fn message(world: &mut GameWorld, p: PlayerId, text: &str) -> Result<(), Fault> {
    items::message(world, p, text)
}

fn at(world: &GameWorld, m: MobRef) -> (i32, i32) {
    (world.mob(m).x, world.mob(m).y)
}

const RANGE_EVENT: &str = "RangeEvent";
const THROWING_EVENT: &str = "ThrowingEvent";

/// The ranged branch of `AttackHandler.process` (AttackHandler.java:132-221).
pub fn attack(world: &mut GameWorld, p: PlayerId, target: MobRef, _cx: &mut Cx<'_>) -> Result<(), Fault> {
    if !interactions::check_attack(world, p, target, true)? {
        return Ok(());
    }
    actions::reset_path(world, p)?;
    let radius = projectile_radius(world, p);
    following::set(world, MobRef::Player(p), target, radius, false, false)?;
    let arrival = Arrival::Mob { mob: target, radius, ignore_projectile_allowed: false, r#type: Type::Attack };
    let action = world.walk_to_action(
        arrival,
        Box::new(move |w, player| {
            if w.player(player).mob.busy || w.player(player).mob.in_combat() {
                return Ok(());
            }
            following::reset(w, MobRef::Player(player))?;
            if let MobRef::Player(victim) = target {
                skulls::set_skulled_on(w, player, victim)?;
                w.trade_reset_all(victim)?;
                if w.player(victim).menu_handler.is_some() {
                    actions::reset_menu_handler(w, victim)?;
                }
                if w.player(victim).accessing_bank {
                    actions::reset_bank(w, victim)?;
                }
                actions::reset_shop(w, victim)?;
            }
            // Authentically the player always faced north-west.
            let (x, y) = at(w, MobRef::Player(player));
            w.player_mut(player).mob.face(x + 1, y - 1);
            let bow = range_equip(w, player) > 0;
            let name = if bow { RANGE_EVENT } else { THROWING_EVENT };
            let e = match find(w, player, name) {
                Some((existing, shot)) => {
                    resume(w, player, existing, &shot, target);
                    existing
                }
                None => start(w, player, target, bow),
            };
            let me = w.player_mut(player);
            let had = if bow { me.range_event.replace(e) } else { me.throwing_event.replace(e) };
            // The event the player had, if another, is let go of.
            if let Some(had) = had.filter(|had| *had != e) {
                w.events.release(had);
            }
            Ok(())
        }),
    );
    world.set_walk_to_action(p, Some(action));
    Ok(())
}

/// What `RangeEvent` and `ThrowingEvent` share: the target, and whether the first projectile is out. The event
/// holds its target while it runs.
struct Shot {
    target: MobRef,
    delivered_first_projectile: bool,
    held: bool,
}

type Shared = Rc<RefCell<Shot>>;

/// The target let go when the shooting stops.
struct Release(Shared);

impl Stopper for Release {
    fn stopped(&mut self, world: &mut GameWorld) {
        let mut shot = self.0.borrow_mut();
        if std::mem::replace(&mut shot.held, false) {
            world.release_mob(Some(shot.target));
        }
    }
}

/// A new shooting of the player's, in the store.
fn start(world: &mut GameWorld, p: PlayerId, target: MobRef, bow: bool) -> EventId {
    let shot: Shared = Rc::new(RefCell::new(Shot { target, delivered_first_projectile: false, held: true }));
    world.hold_mob(Some(target));
    let (name, body): (&str, Box<dyn Body>) = if bow {
        (RANGE_EVENT, Box::new(RangeEvent { p, shot: shot.clone() }))
    } else {
        (THROWING_EVENT, Box::new(ThrowingEvent { p, shot: shot.clone() }))
    };
    let hash = world.player(p).username_hash;
    let event = GameEvent::new(Some(MobRef::Player(p)), name, Dedup::OnePerMob, 1, body)
        .of_player(hash)
        .on_stop(Box::new(Release(shot)));
    let id = world.events.make(event);
    world.add_made_event(id);
    id
}

/// The first event of the kind among the player's, a stopped one still in the store included.
fn find(world: &GameWorld, p: PlayerId, name: &str) -> Option<(EventId, Shared)> {
    world.events.player_events(p).into_iter().find_map(|e| {
        let event = world.events.get(e)?;
        if event.name() != name {
            return None;
        }
        Some((e, event.shared()?.downcast::<RefCell<Shot>>().ok()?))
    })
}

/// `reTarget` on a new target, then `restart` (RangeEvent.java:54-65, ThrowingEvent.java:47-58).
fn resume(world: &mut GameWorld, p: PlayerId, e: EventId, shot: &Shared, target: MobRef) {
    let old = shot.borrow().target;
    if old != target {
        world.hold_mob(Some(target));
        if std::mem::replace(&mut shot.borrow_mut().held, true) {
            world.release_mob(Some(old));
        }
        shot.borrow_mut().target = target;
        world.events.set_delay_ticks(e, 2);
        let current_tick = world.tick();
        let me = world.player_mut(p);
        if me.can_range_again > current_tick + 1 {
            me.can_range_again = current_tick + 1;
        }
    } else if !std::mem::replace(&mut shot.borrow_mut().held, true) {
        world.hold_mob(Some(target));
    }
    world.restart_event(e);
}

/// `player.withinRange(target)`: within `VIEW_DISTANCE * 8 - 1`.
fn in_view(world: &GameWorld, p: PlayerId, target: MobRef) -> bool {
    let view_range = world.config.client.view_distance.wrapping_mul(8).wrapping_sub(1);
    let ((px, py), (tx, ty)) = (at(world, MobRef::Player(p)), at(world, target));
    mob::within_range(px, py, tx, ty, view_range)
}

/// The plugin triggers before a shot: true when a plugin took it (RangeEvent.java:111-129).
fn triggered(world: &mut GameWorld, p: PlayerId, target: MobRef) -> Result<bool, Fault> {
    let (kind, datum) = match target {
        MobRef::Player(tp) => (TriggerKind::PlayerRangePlayer, Datum::Player(tp)),
        MobRef::Npc(n) => (TriggerKind::PlayerRangeNpc, Datum::Npc(n)),
    };
    world.dispatch(&Trigger { kind, player: p, data: &[datum] })
}

fn logged_out(world: &GameWorld, m: MobRef) -> bool {
    matches!(m, MobRef::Player(tp) if !world.player(tp).logged_in)
}

fn protected_from_missiles(world: &GameWorld, m: MobRef) -> bool {
    matches!(m, MobRef::Player(tp) if combat::prayer(world, tp, PROTECT_FROM_MISSILES))
}

/// `RangeEvent` (event/rsc/impl/projectile/RangeEvent.java): a bow or crossbow's shots.
struct RangeEvent {
    p: PlayerId,
    shot: Shared,
}

impl Body for RangeEvent {
    /// `RangeEvent.run` (RangeEvent.java:67-171).
    fn run(&mut self, id: EventId, world: &mut GameWorld) -> Result<(), Fault> {
        let p = self.p;
        let target = self.shot.borrow().target;
        let me = MobRef::Player(p);
        if world.player(p).can_range_again > world.tick() {
            return Ok(());
        }
        let weapon_id = range_equip(world, p);
        if weapon_id == -1
            || world.player(p).mob.in_combat()
            || !world.player(p).logged_in
            || combat::hits(world, target) <= 0
            || logged_out(world, target)
            || (target.is_player() && !interactions::check_attack(world, p, target, true)?)
            || !in_view(world, p, target)
        {
            world.reset_range_player(p);
            return Ok(());
        }
        let radius = if CROSSBOWS.contains(&weapon_id) || SHORT_BOWS.contains(&weapon_id) { 4 } else { 5 };
        let ((px, py), (tx, ty)) = (at(world, me), at(world, target));
        if !world.player(p).mob.within_range_of(world.mob(target), radius) {
            if reach::next_step(world, px, py, tx, ty)?.is_none() {
                return reset(world, p, Some(CANT_GET_CLOSE_ENOUGH));
            }
            return walking::walk_to_entity(world, p, tx, ty);
        }
        if !world.player(p).walk_queue.is_empty() {
            actions::reset_path(world, p)?;
        }
        if !reach::path(world, px, py, tx, ty)? {
            return reset(world, p, Some(CANT_GET_CLEAR_SHOT));
        }
        if world.config.custom.want_ranged_face_player {
            world.player_mut(p).mob.face(tx, ty);
        } else {
            world.player_mut(p).mob.face(px + 1, py - 1);
        }
        if protected_from_missiles(world, target) {
            return message(world, p, "Player has a protection from missiles prayer active!");
        }
        if triggered(world, p, target)? {
            return reset(world, p, None);
        }
        let is_crossbow = CROSSBOWS.contains(&weapon_id);
        let ammo_id = if world.config.custom.want_equipment_tab {
            take_ammo_from_equipment(world, p, weapon_id, is_crossbow)?
        } else {
            take_ammo_from_inventory(world, p, weapon_id, is_crossbow)?
        };
        if ammo_id == -1 {
            actions::sound(world, p, "outofammo")?;
            return reset(world, p, Some(OUT_OF_AMMO));
        }
        let skill_cape = ranged_cape(world, p)?;
        let mut delay = 3;
        if skill_cape {
            items::quest_message(world, p, "@gre@Your Ranged cape activates, letting you shoot two arrows at once!")?;
            delay = 1;
        }
        let damage = npc_ranging::ranged_damage(world, me, weapon_id, ammo_id, target, skill_cape)?;
        if (target.is_player() || world.config.retro.ranged_gives_xp_hit) && damage > 0 {
            let xp = ranged_hit_experience(world, p, target, damage)?;
            experience::award(world, p, RANGED, xp, true, false)?;
        }
        apply_dragon_fire_breath(world, p, target, self.shot.borrow().delivered_first_projectile)?;
        arrow_loss_and_drop(world, p, target, ammo_id, false)?;
        apply_poison(world, p, target, POISONED_ITEMS.contains(&ammo_id))?;
        world.player_mut(p).mob.kill_type = KILL_RANGED;
        self.shot.borrow_mut().delivered_first_projectile = true;
        world.events.set_delay_ticks(id, delay);
        world.player_mut(p).can_range_again = world.tick() + delay;
        actions::sound(world, p, "shoot")?;
        projectiles::fire(world, me, target, damage, 2, true, Dedup::OnePerMob)
    }

    fn shared(&self) -> Option<Rc<dyn Any>> {
        Some(self.shot.clone())
    }
}

/// `takeAmmoFromInventory` (RangeEvent.java:173-207): the first kind carried in the ammunition list's order.
fn take_ammo_from_inventory(
    world: &mut GameWorld,
    p: PlayerId,
    weapon_id: i32,
    is_crossbow: bool,
) -> Result<i32, Fault> {
    let kinds: &[i32] = if is_crossbow { &BOLT_IDS } else { &ARROW_IDS };
    for &ammo_id in kinds {
        if last_index_by_id(world, p, ammo_id) == -1 {
            continue;
        }
        if !world.config.game.member_world && ammo_id != BRONZE_ARROWS && ammo_id != CROSSBOW_BOLTS {
            reset(world, p, Some(NOT_ENOUGH_AMMO_ARROWS))?;
            return Ok(-1);
        }
        if !is_crossbow && !can_fire(weapon_id, ammo_id) {
            reset(world, p, Some(ARROWS_TOO_POWERFUL))?;
            return Ok(-1);
        }
        let _ = items::carried_remove(world, p, ammo_id, 1, false, true)?;
        return Ok(ammo_id);
    }
    Ok(-1)
}

/// `takeAmmoFromEquipment` (RangeEvent.java:209-261): the ammunition slot. Its dragon crossbow and longbow lines
/// compare the ammunition's id with the weapons', so they never show.
fn take_ammo_from_equipment(
    world: &mut GameWorld,
    p: PlayerId,
    weapon_id: i32,
    is_crossbow: bool,
) -> Result<i32, Fault> {
    let Some(ammo) = world.player(p).equipment[SLOT_AMMO].clone() else {
        reset(world, p, Some(NO_AMMO_EQUIPPED))?;
        return Ok(-1);
    };
    let Some(wearable_id) = items::def(world, ammo.id()).map(|d| d.wearable_id) else {
        reset(world, p, Some(NO_AMMO_EQUIPPED))?;
        return Ok(-1);
    };
    if is_crossbow && wearable_id == WEARABLE_ARROWS_ID {
        reset(world, p, Some(CANT_FIRE_ARROWS_WITH_CROSSBOW))?;
        return Ok(-1);
    }
    if !is_crossbow && wearable_id == WEARABLE_BOLTS_ID {
        reset(world, p, Some(CANT_FIRE_BOLTS_WITH_BOW))?;
        return Ok(-1);
    }
    let ammo_id = ammo.id();
    if !can_fire(weapon_id, ammo_id) {
        let line = match ammo_id {
            DRAGON_BOLTS | POISON_DRAGON_BOLTS => BOLTS_TOO_POWERFUL,
            DRAGON_CROSSBOW => BOLTS_WONT_FIT_DRAGON_CROSSBOW,
            DRAGON_LONGBOW => ARROWS_WONT_FIT_DRAGON_LONGBOW,
            _ => ARROWS_TOO_POWERFUL,
        };
        reset(world, p, Some(line))?;
        return Ok(-1);
    }
    let _ = items::equipment_remove(world, p, &ammo, 1, true)?;
    items::send_equipment_slot(world, p, SLOT_AMMO as i32)?;
    Ok(ammo_id)
}

/// `ThrowingEvent` (event/rsc/impl/projectile/ThrowingEvent.java): thrown knives, darts and spears.
struct ThrowingEvent {
    p: PlayerId,
    shot: Shared,
}

impl Body for ThrowingEvent {
    /// `ThrowingEvent.run` (ThrowingEvent.java:74-222).
    fn run(&mut self, id: EventId, world: &mut GameWorld) -> Result<(), Fault> {
        let p = self.p;
        let target = self.shot.borrow().target;
        let me = MobRef::Player(p);
        if world.player(p).can_range_again > world.tick() {
            return Ok(());
        }
        let throwing_id = throwing_equip(world, p)?;
        if !world.player(p).logged_in
            || world.player(p).mob.in_combat()
            || logged_out(world, target)
            || combat::hits(world, target) <= 0
            || !interactions::check_attack(world, p, target, true)?
            || !in_view(world, p, target)
        {
            world.reset_range_player(p);
            return Ok(());
        }
        let ((px, py), (tx, ty)) = (at(world, me), at(world, target));
        // `canReach` (ThrowingEvent.java:64-72): three tiles, four for a dart.
        let radius = if THROWING_DARTS.contains(&throwing_equip(world, p)?) { 4 } else { 3 };
        if !world.player(p).mob.within_range_of(world.mob(target), radius) {
            walking::walk_to_entity(world, p, tx, ty)?;
            if reach::next_step(world, px, py, tx, ty)?.is_none() && throwing_id != -1 {
                message(world, p, CANT_GET_CLOSE_ENOUGH)?;
                world.reset_range_player(p);
            }
            return Ok(());
        }
        actions::reset_path(world, p)?;
        if !reach::path(world, px, py, tx, ty)? {
            message(world, p, CANT_GET_CLEAR_SHOT)?;
            world.reset_range_player(p);
            return Ok(());
        }
        // Authentically the player always faced north-west.
        world.player_mut(p).mob.face(px + 1, py - 1);
        if protected_from_missiles(world, target) {
            return message(world, p, "Player has a protection from missiles prayer active!");
        }
        if triggered(world, p, target)? {
            world.reset_range_player(p);
            return Ok(());
        }
        if throwing_id == -1 {
            actions::sound(world, p, "outofammo")?;
            message(world, p, OUT_OF_AMMO)?;
            world.reset_range_player(p);
            return Ok(());
        }
        if world.config.custom.want_equipment_tab {
            let slot = items::equipment_slot_of(world.player(p), throwing_id);
            let worn = usize::try_from(slot).ok().and_then(|s| world.player(p).equipment[s].clone());
            let Some(worn) = worn else { return Ok(()) };
            let _ = items::equipment_remove(world, p, &worn, 1, true)?;
        } else {
            if last_index_by_id(world, p, throwing_id) < 0 {
                return Ok(());
            }
            let _ = items::carried_remove(world, p, throwing_id, 1, false, true)?;
        }
        let skill_cape = ranged_cape(world, p)?;
        let mut delay = 3;
        if skill_cape {
            items::quest_message(world, p, "@gre@Your Ranged cape activates, letting you shoot two arrows at once!")?;
            delay = 1;
        }
        let damage = npc_ranging::ranged_damage(world, me, throwing_id, throwing_id, target, skill_cape)?;
        apply_dragon_fire_breath(world, p, target, self.shot.borrow().delivered_first_projectile)?;
        if (target.is_player() || world.config.retro.ranged_gives_xp_hit) && damage > 0 {
            let xp = ranged_hit_experience(world, p, target, damage)?;
            experience::award(world, p, RANGED, xp, true, false)?;
        }
        arrow_loss_and_drop(world, p, target, throwing_id, true)?;
        actions::sound(world, p, "shoot")?;
        let thrown = items::def(world, throwing_id).ok_or_else(Fault::null_pointer)?;
        let poisoned = jstr::to_lower_case(thrown.name.as_deref().ok_or_else(Fault::null_pointer)?).contains("poison");
        apply_poison(world, p, target, poisoned)?;
        world.events.set_delay_ticks(id, delay);
        world.player_mut(p).can_range_again = world.tick() + delay;
        world.player_mut(p).mob.kill_type = KILL_RANGED;
        projectiles::fire(world, me, target, damage, 2, true, Dedup::OnePerMob)?;
        self.shot.borrow_mut().delivered_first_projectile = true;
        Ok(())
    }

    fn shared(&self) -> Option<Rc<dyn Any>> {
        Some(self.shot.clone())
    }
}

/// `RangeEvent.reset` (RangeEvent.java:263-271): the reason's line, if any, then `resetRange`.
fn reset(world: &mut GameWorld, p: PlayerId, reason: Option<&str>) -> Result<(), Fault> {
    if let Some(text) = reason {
        message(world, p, text)?;
    }
    world.reset_range_player(p);
    Ok(())
}

/// `Inventory.getLastIndexById(id)`: either notedness (Inventory.java:624-638).
fn last_index_by_id(world: &GameWorld, p: PlayerId, id: i32) -> i32 {
    world.player(p).inventory.iter().rposition(|i| i.id() == id).map_or(-1, |i| i as i32)
}

/// `RangeUtils.canFire` (RangeUtils.java:228-231).
fn can_fire(weapon_id: i32, arrow_id: i32) -> bool {
    allowed(weapon_id).iter().any(|kinds| kinds.contains(&arrow_id))
}

fn stream(world: &mut GameWorld, purpose: &'static str, p: PlayerId) -> crate::rng::StreamId {
    let hash = world.player(p).username_hash;
    world.streams.stream(purpose, hash)
}

/// `SkillCapes.shouldActivate(player, RANGED_CAPE)` (SkillCapes.java:27-59, :161-167): on custom-sprite worlds
/// without OpenPK points, worn, one U[1,99] roll on (`cape-ranged`, wearer) every shot, 10 of 99.
fn ranged_cape(world: &mut GameWorld, p: PlayerId) -> Result<bool, Fault> {
    combat::cape(world, p, RANGED_CAPE, CAPE_RANGED, 10)
}

/// `Formulae.rangedHitExperience` (Formulae.java:256-276): a third of sixteen a hit point, the hits the target had
/// left capping the damage; its rounding one draw on (`ranged-xp`, shooter) unless the sum divides by twelve.
fn ranged_hit_experience(world: &mut GameWorld, p: PlayerId, target: MobRef, damage: i32) -> Result<i32, Fault> {
    if !target.is_player() && !world.config.retro.ranged_gives_xp_hit {
        return Ok(0);
    }
    let constrained_dmg = combat::hits(world, target).min(damage);
    let total_xp = 16_i32.wrapping_mul(constrained_dmg);
    let base_xp = total_xp / 3;
    let remainder = total_xp % 12;
    if remainder == 0 {
        return Ok(base_xp);
    }
    let s = stream(world, RANGED_XP, p);
    let zero = world.streams.next_int_below(s, 3)? == 0;
    if remainder <= 6 {
        return Ok(base_xp + i32::from(zero));
    }
    Ok(base_xp + i32::from(!zero))
}

/// `RangeUtils.applyDragonFireBreath` (RangeUtils.java:156-183): only at a shooting's first projectile.
fn apply_dragon_fire_breath(
    world: &mut GameWorld,
    p: PlayerId,
    target: MobRef,
    delivered_first: bool,
) -> Result<(), Fault> {
    if let MobRef::Npc(npc) = target
        && !delivered_first
    {
        combat::breathe_at_shooter(world, p, npc)?;
    }
    Ok(())
}

/// `RangeUtils.handleArrowLossAndDrop` (RangeUtils.java:185-205) and its thrown form (ThrowingEvent.java:187-199):
/// `Formulae.loseArrow`, one U[0,6] draw on (`ammo-drop`, shooter), drops the ammunition at the target's tile 6
/// times in 7; onto a stack of it there the shooter can see, except a thrown item that does not stack.
fn arrow_loss_and_drop(world: &mut GameWorld, p: PlayerId, target: MobRef, id: i32, thrown: bool) -> Result<(), Fault> {
    let s = stream(world, purpose::AMMO_DROP.player, p);
    if world.streams.next_int_below(s, 7)? == 0 {
        return Ok(());
    }
    let (tx, ty) = at(world, target);
    let on_floor = view::visible_ground_item(world, target, Some(p), id, tx, ty)?;
    if ring_of_avarice(world, p, id)? {
        return Ok(());
    }
    let stack = match on_floor {
        Some(g) => {
            let floor_id = world.ground.get(g).id;
            let stacks = items::def(world, floor_id).ok_or_else(Fault::null_pointer)?.is_stackable;
            (!(thrown && !stacks)).then_some(g)
        }
        None => None,
    };
    match stack {
        None => {
            let g = world.drop_item(id, 1, false, Some(p), tx, ty, false, 200);
            world.left(g, p, audit_log::AMMUNITION);
        }
        Some(g) => {
            let item = world.ground.get_mut(g);
            item.amount = item.amount.wrapping_add(1);
            world.ground.touched(g);
            let pair = world.audit_number_of(g);
            world.audit_side(p, audit_log::INVENTORY, id, false, -1, audit_log::AMMUNITION, pair);
        }
    }
    Ok(())
}

/// `DropTable.handleRingOfAvarice` (DropTable.java:241-264) for one piece of ammunition: worn, a stackable one goes
/// onto the inventory where it holds the id, else onto the same item worn in the equipment tab (no update sent),
/// else into a free slot; a full inventory gets the line and the ammunition falls.
fn ring_of_avarice(world: &mut GameWorld, p: PlayerId, id: i32) -> Result<bool, Fault> {
    if !items::has_equipped(world, p, RING_OF_AVARICE)
        || !items::def(world, id).ok_or_else(Fault::null_pointer)?.is_stackable
    {
        return Ok(false);
    }
    if world.player(p).inventory.iter().any(|carried| carried.id() == id) {
        // Onto the stack carried; one only noted wants a slot, and a full inventory drops it, as upstream
        // (DropTable.java:247).
        let _ = items::inventory_add(world, p, id, 1, false, true)?;
        return Ok(true);
    }
    if world.config.custom.want_equipment_tab {
        let slot = items::equipment_slot_of(world.player(p), id);
        if slot != -1 {
            let worn = world.player(p).equipment[slot as usize].clone().ok_or_else(Fault::null_pointer)?;
            worn.set_amount(worn.amount().wrapping_add(1));
            world.audit_moved(p, audit_log::EQUIPMENT, id, false, 1);
            return Ok(true);
        }
    }
    if INVENTORY_SIZE as i32 - world.player(p).inventory.len() as i32 > 0 {
        let _ = items::inventory_add(world, p, id, 1, false, true)?;
        return Ok(true);
    }
    message(world, p, "Your ring of Avarice tried to activate, but your inventory was full.")?;
    Ok(false)
}

/// `RangeUtils.applyPoison` (RangeUtils.java:211-226) and the thrown form (ThrowingEvent.java:201-214): a player
/// hit 1 in 8, an NPC under 10 poison 1 in 50 where NPCs can be poisoned, each draw on (`poison-proc`, shooter).
fn apply_poison(world: &mut GameWorld, p: PlayerId, target: MobRef, poisoned: bool) -> Result<(), Fault> {
    if poisoned && target.is_player() {
        let s = stream(world, purpose::POISON_PROC.player, p);
        if world.streams.next_int_below(s, 8)? == 0 {
            poison_target(world, p, target, 20)?;
        }
    }
    if world.config.custom.want_poison_npcs
        && poisoned
        && !target.is_player()
        && poison::current_power(world, target) < 10
    {
        let s = stream(world, purpose::POISON_PROC.player, p);
        if world.streams.next_int_below(s, 50)? == 0 {
            poison_target(world, p, target, 60)?;
        }
    }
    Ok(())
}

/// `RangeUtils.poisonTarget` (RangeUtils.java:143-154): no antidote test; the shooter told of an NPC.
fn poison_target(world: &mut GameWorld, p: PlayerId, target: MobRef, power: i32) -> Result<(), Fault> {
    world.mob_mut(target).poison_damage = power;
    poison::start(world, target);
    if let MobRef::Npc(n) = target
        && world.config.custom.want_poison_npcs
    {
        let name = world.npc_def(n).name.clone().unwrap_or_else(|| "null".to_string());
        message(world, p, &format!("@gr3@You @gr2@have @gr1@poisioned @gr2@the {name}!"))?;
    }
    Ok(())
}
