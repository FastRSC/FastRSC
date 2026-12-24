//! The prayers (`fastrsc.server.player.Prayers`): `PrayerHandler` (handlers/PrayerHandler.java) for 60
//! PRAYER_ACTIVATED and 254 PRAYER_DEACTIVATED, `Prayers.setPrayer` (model/entity/player/Prayers.java), and the
//! drain `PrayerDrainEvent` runs every tick (event/rsc/impl/PrayerDrainEvent.java).

use super::experience;
use super::packets::Cx;
use crate::action::actions;
use crate::fault::Fault;
use crate::model::player::duel::NO_PRAYER;
use crate::model::{GameWorld, PlayerId};
use crate::protocol::outbound::PrayersActive;

pub const THICK_SKIN: i32 = 0;
pub const BURST_OF_STRENGTH: i32 = 1;
pub const CLARITY_OF_THOUGHT: i32 = 2;
pub const ROCK_SKIN: i32 = 3;
pub const SUPERHUMAN_STRENGTH: i32 = 4;
pub const IMPROVED_REFLEXES: i32 = 5;
pub const PROTECT_ITEMS: i32 = 8;
pub const STEEL_SKIN: i32 = 9;
pub const ULTIMATE_STRENGTH: i32 = 10;
pub const INCREDIBLE_REFLEXES: i32 = 11;
pub const PROTECT_FROM_MISSILES: i32 = 13;
/// `Skill.PRAYER`.
const PRAYER: usize = 5;
/// `IronmanMode.Ultimate`.
const ULTIMATE_IRON_MAN: i32 = 2;
const RUN_OUT: &str = "You have run out of prayer points. Return to a church to recharge";

fn out_of_bounds(index: usize, length: usize) -> Fault {
    Fault::index_out_of_bounds(format!("Index {index} out of bounds for length {length}"))
}

fn on(world: &GameWorld, p: PlayerId, id: i32) -> Result<bool, Fault> {
    let prayers = &world.player(p).prayers;
    prayers.get(id as usize).copied().ok_or_else(|| out_of_bounds(id as usize, prayers.len()))
}

/// `PrayerHandler.process` (PrayerHandler.java:73-115).
pub fn handle(
    world: &mut GameWorld,
    p: PlayerId,
    activate: bool,
    prayer_id: i32,
    _cx: &mut Cx<'_>,
) -> Result<(), Fault> {
    if !(THICK_SKIN..=PROTECT_FROM_MISSILES).contains(&prayer_id) {
        return Ok(());
    }
    if world.config.retro.lacks_prayers {
        return actions::message(world, p, "World does not feature prayers!");
    }
    let player = world.player(p);
    if player.duel.active && player.duel.options[NO_PRAYER] {
        return actions::message(world, p, "Prayers cannot be used during this duel!");
    }
    if prayer_id == PROTECT_ITEMS && player.iron_man == ULTIMATE_IRON_MAN {
        return actions::message(world, p, "Ultimate Ironmen cannot protect items.");
    }
    if !activate {
        return deactivate(world, p, prayer_id, true);
    }
    let prayers = &world.image.definitions.prayers;
    let def = prayers.get(prayer_id as usize).ok_or_else(|| out_of_bounds(prayer_id as usize, prayers.len()))?;
    if player.max_level[PRAYER] < def.req_level {
        return actions::message(world, p, "Your prayer ability is not high enough to use this prayer");
    }
    if player.level[PRAYER] <= 0 {
        return actions::message(world, p, RUN_OUT);
    }
    self::activate(world, p, prayer_id)
}

/// `activatePrayer` (PrayerHandler.java:16-65): the other two of its kind off, unsent, then it on and sent.
fn activate(world: &mut GameWorld, p: PlayerId, id: i32) -> Result<(), Fault> {
    if on(world, p, id)? {
        return Ok(());
    }
    let others = match id {
        THICK_SKIN => Some((ROCK_SKIN, STEEL_SKIN)),
        BURST_OF_STRENGTH => Some((SUPERHUMAN_STRENGTH, ULTIMATE_STRENGTH)),
        CLARITY_OF_THOUGHT => Some((IMPROVED_REFLEXES, INCREDIBLE_REFLEXES)),
        ROCK_SKIN => Some((THICK_SKIN, STEEL_SKIN)),
        SUPERHUMAN_STRENGTH => Some((BURST_OF_STRENGTH, ULTIMATE_STRENGTH)),
        IMPROVED_REFLEXES => Some((CLARITY_OF_THOUGHT, INCREDIBLE_REFLEXES)),
        STEEL_SKIN => Some((THICK_SKIN, ROCK_SKIN)),
        ULTIMATE_STRENGTH => Some((BURST_OF_STRENGTH, SUPERHUMAN_STRENGTH)),
        INCREDIBLE_REFLEXES => Some((CLARITY_OF_THOUGHT, IMPROVED_REFLEXES)),
        _ => None,
    };
    if let Some((a, b)) = others {
        deactivate(world, p, a, false)?;
        deactivate(world, p, b, false)?;
    }
    set(world, p, id, true, true)
}

fn deactivate(world: &mut GameWorld, p: PlayerId, id: i32, update: bool) -> Result<(), Fault> {
    if !on(world, p, id)? {
        return Ok(());
    }
    set(world, p, id, false, update)
}

fn send(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    let active = world.player(p).prayers.clone();
    actions::send(world, p, PrayersActive { active })
}

/// `Prayers.setPrayer`: the flag, then all fourteen sent when asked.
pub fn set(world: &mut GameWorld, p: PlayerId, id: i32, to: bool, update: bool) -> Result<(), Fault> {
    let prayers = &mut world.player_mut(p).prayers;
    let length = prayers.len();
    *prayers.get_mut(id as usize).ok_or_else(|| out_of_bounds(id as usize, length))? = to;
    if update {
        send(world, p)?;
    }
    Ok(())
}

/// `Prayers.resetPrayers`: every one off, then all sent.
pub fn reset(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    world.player_mut(p).prayers.fill(false);
    send(world, p)
}

/// The prayer drain (`Prayers.drain`), every tick from the one a prayer is put on: the active
/// prayers' drain rates added to the count, and a point lost for each time it passes 300 + 10 times the prayer
/// bonus, the rest kept. At none left every prayer goes off before the level drops to 0, and the count starts again.
///
/// Jagex's drain, a deliberate deviation (design §2, U200): a point every 5.17 ticks at rate 60 and bonus 1, every
/// 1.63 at rate 190. Jagex's count is carried across prayers put off and on, other prayers added, the bonus
/// changing, potions, altars and deaths; only the login and running out start it at 0.
pub fn drain(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    let mut total_drain_rate = 0i32;
    for i in THICK_SKIN..=PROTECT_FROM_MISSILES {
        if on(world, p, i)? {
            let prayers = &world.image.definitions.prayers;
            let def = prayers.get(i as usize).ok_or_else(|| out_of_bounds(i as usize, prayers.len()))?;
            total_drain_rate = total_drain_rate.wrapping_add(def.drain_rate);
        }
    }
    if total_drain_rate == 0 {
        return Ok(());
    }
    let point = 10i32.wrapping_mul(prayer_points(world, p)?).wrapping_add(300);
    let player = world.player_mut(p);
    player.prayer_drain = player.prayer_drain.wrapping_add(total_drain_rate);
    let mut lost = 0i32;
    while player.prayer_drain > point {
        player.prayer_drain = player.prayer_drain.wrapping_sub(point);
        lost += 1;
    }
    if lost == 0 {
        return Ok(());
    }
    let level = player.level[PRAYER].wrapping_sub(lost);
    if level > 0 {
        return experience::set_level(world, p, PRAYER, level, true);
    }
    player.prayer_drain = 0;
    reset(world, p)?;
    actions::message(world, p, RUN_OUT)?;
    experience::set_level(world, p, PRAYER, 0, true)
}

/// `Player.getPrayerPoints`: the worn prayer bonus, at least 1 (Player.java:1646-1649, Equipment.java:773-877).
fn prayer_points(world: &GameWorld, p: PlayerId) -> Result<i32, Fault> {
    let player = world.player(p);
    let bonus = |id: i32| world.image.definitions.item(id).map(|d| d.prayer_bonus).ok_or_else(Fault::null_pointer);
    let mut prayer = 1i32;
    if world.config.custom.want_equipment_tab {
        for i in player.equipment.iter().flatten() {
            prayer = prayer.wrapping_add(bonus(i.id())?);
        }
    } else {
        for i in player.inventory.iter().filter(|i| i.wielded()) {
            prayer = prayer.wrapping_add(bonus(i.id())?);
        }
    }
    Ok(prayer.max(1))
}
