//! OpenPK's points options (`fastrsc.server.player.Points`), interface option 13 on a world with
//! `want_openpk_points` (`handlePoints`, InterfaceOptionHandler.java:738-1026): a stat's experience traded for
//! points at four experience a point, or points for experience, and points for coins at the conf's ratio. The
//! presets have no case and do nothing.

use super::packets::Cx;
use super::{experience, items, xp};
use crate::fault::Fault;
use crate::login::skill_table::{self, HITS};
use crate::model::player::player::INVENTORY_SIZE;
use crate::model::{GameWorld, PlayerId};
use crate::npc::npc_ai;
use crate::protocol::outbound;

// `PointsOptions` (constants/custom/PointsOptions.java).
pub const REDUCE_DEFENSE: i32 = 0;
pub const INCREASE_DEFENSE: i32 = 1;
pub const INCREASE_ATTACK: i32 = 2;
pub const INCREASE_STRENGTH: i32 = 3;
pub const INCREASE_RANGED: i32 = 4;
pub const INCREASE_PRAYER: i32 = 5;
pub const INCREASE_MAGIC: i32 = 6;
pub const REDUCE_ATTACK: i32 = 7;
pub const REDUCE_STRENGTH: i32 = 8;
pub const REDUCE_RANGED: i32 = 9;
pub const REDUCE_PRAYER: i32 = 10;
pub const REDUCE_MAGIC: i32 = 11;
pub const POINTS_TO_GP: i32 = 12;

/// The least amount whose experience, four times it, wraps an `int`. fastrsc refuses it as a negative amount is
/// refused, a deliberate deviation (design §2, U4).
pub const WRAPPING_AMOUNT: i32 = 1 << 29;
const COINS: i32 = 10;

/// Whether the amount is refused before the option is looked at: a negative one, or one whose experience wraps.
pub fn refused(option: i32, amount: i32) -> bool {
    amount < 0 || option <= REDUCE_MAGIC && amount >= WRAPPING_AMOUNT
}

fn skill(world: &GameWorld, name: &str) -> usize {
    world.skills.index(name) as usize
}

/// `handlePoints` (InterfaceOptionHandler.java:738-963); a preset (13 to 18) has no case.
pub fn handle(world: &mut GameWorld, p: PlayerId, option: i32, amount: i32, cx: &mut Cx<'_>) -> Result<(), Fault> {
    if refused(option, amount) {
        return items::message(world, p, "Please enter a positive number.");
    }
    let (attack, defense, strength) = (skill(world, "Attack"), skill(world, "Defense"), skill(world, "Strength"));
    let (ranged, prayer, magic) = (skill(world, "Ranged"), skill(world, "Prayer"), skill(world, "Magic"));
    match option {
        REDUCE_DEFENSE => reduce_melee(world, p, defense, amount, cx),
        INCREASE_DEFENSE => increase_melee(world, p, defense, amount),
        INCREASE_ATTACK => increase_melee(world, p, attack, amount),
        INCREASE_STRENGTH => increase_melee(world, p, strength, amount),
        INCREASE_RANGED => increase(world, p, ranged, amount),
        INCREASE_PRAYER => {
            let points = amount * 4;
            if !increase_allowed(world, p, points, prayer)? {
                return Ok(());
            }
            experience::add_experience(world, p, prayer, points)?;
            clamp_prayer(world, p, prayer)?;
            subtract_points(world, p, i64::from(amount))
        }
        INCREASE_MAGIC => increase(world, p, magic, amount),
        REDUCE_ATTACK => reduce_melee(world, p, attack, amount, cx),
        REDUCE_STRENGTH => reduce_melee(world, p, strength, amount, cx),
        REDUCE_RANGED => reduce(world, p, ranged, amount, cx),
        REDUCE_PRAYER => {
            let points = amount * 4;
            if !reduce_allowed(world, p, points, prayer)? {
                return Ok(());
            }
            let left = world.player(p).xp[prayer] - i64::from(points);
            experience::set_experience(world, p, prayer, left)?;
            clamp_prayer(world, p, prayer)?;
            add_points(world, p, i64::from(amount))?;
            crate::login::world_entry::check_equipment(world, p, cx.seams.as_entry())
        }
        REDUCE_MAGIC => reduce(world, p, magic, amount, cx),
        POINTS_TO_GP => points_to_gp(world, p, amount),
        _ => Ok(()),
    }
}

/// A melee stat's reduce (InterfaceOptionHandler.java:746-763, :845-863, :864-882): the hits a third as much, kept
/// at 10 and 1,154.
fn reduce_melee(world: &mut GameWorld, p: PlayerId, stat: usize, amount: i32, cx: &mut Cx<'_>) -> Result<(), Fault> {
    let points = amount * 4;
    if !reduce_allowed(world, p, points, stat)? {
        return Ok(());
    }
    let left = world.player(p).xp[stat] - i64::from(points);
    experience::set_experience(world, p, stat, left)?;
    let hits = world.player(p).xp[HITS] - i64::from(points / 3);
    experience::set_experience(world, p, HITS, hits)?;
    // A deliberate deviation (design §2, U100): a hits maximum below 10 is set back to 10 by its experience, 4616.
    if world.player(p).max_level[HITS] < 10 {
        experience::set_experience(world, p, HITS, 4616)?;
    }
    if world.player(p).xp[HITS] < 1154 {
        experience::set_experience(world, p, HITS, 1154)?;
    }
    add_points(world, p, i64::from(amount))?;
    crate::login::world_entry::check_equipment(world, p, cx.seams.as_entry())
}

/// Ranged's or magic's reduce (InterfaceOptionHandler.java:883-893, :918-928).
fn reduce(world: &mut GameWorld, p: PlayerId, stat: usize, amount: i32, cx: &mut Cx<'_>) -> Result<(), Fault> {
    let points = amount * 4;
    if !reduce_allowed(world, p, points, stat)? {
        return Ok(());
    }
    let left = world.player(p).xp[stat] - i64::from(points);
    experience::set_experience(world, p, stat, left)?;
    add_points(world, p, i64::from(amount))?;
    crate::login::world_entry::check_equipment(world, p, cx.seams.as_entry())
}

/// A melee stat's increase (InterfaceOptionHandler.java:765-800): the hits a third as much.
fn increase_melee(world: &mut GameWorld, p: PlayerId, stat: usize, amount: i32) -> Result<(), Fault> {
    let points = amount * 4;
    if !increase_allowed(world, p, points, stat)? {
        return Ok(());
    }
    experience::add_experience(world, p, stat, points)?;
    experience::add_experience(world, p, HITS, points / 3)?;
    subtract_points(world, p, i64::from(amount))
}

/// Ranged's or magic's increase (InterfaceOptionHandler.java:801-811, :834-844).
fn increase(world: &mut GameWorld, p: PlayerId, stat: usize, amount: i32) -> Result<(), Fault> {
    let points = amount * 4;
    if !increase_allowed(world, p, points, stat)? {
        return Ok(());
    }
    experience::add_experience(world, p, stat, points)?;
    subtract_points(world, p, i64::from(amount))
}

/// The prayer kept to its maximum, which is kept at 1 at least (InterfaceOptionHandler.java:819-829, :902-912).
fn clamp_prayer(world: &mut GameWorld, p: PlayerId, prayer: usize) -> Result<(), Fault> {
    let player = world.player(p);
    let mut max = player.max_level[prayer];
    let current = player.level[prayer];
    if max < 1 {
        // `Skills.setSkill` (Skills.java:100-104): the current level and the experience, the maximum left alone.
        let player = world.player_mut(p);
        player.level[prayer] = 1;
        player.xp[prayer] = 0;
        experience::send_stat(world, p, prayer)?;
        max = 1;
    }
    if current > max {
        experience::set_level(world, p, prayer, max, true)?;
    } else if current < 0 {
        experience::set_level(world, p, prayer, 0, true)?;
    }
    Ok(())
}

fn send_points(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    let amount = world.player(p).open_pk_points;
    world.player_mut(p).send(&outbound::OpenPkPoints { amount }.into())
}

/// `addOpenPkPoints`, then `sendPoints`: the count goes out twice (Player.java:3084-3087, ActionSender.java:481-485).
fn add_points(world: &mut GameWorld, p: PlayerId, amount: i64) -> Result<(), Fault> {
    experience::add_open_pk_points(world, p, amount)?;
    send_points(world, p)
}

/// `subtractOpenPkPoints`, then `sendPoints` (Player.java:3089-3092).
fn subtract_points(world: &mut GameWorld, p: PlayerId, amount: i64) -> Result<(), Fault> {
    let player = world.player_mut(p);
    player.open_pk_points = player.open_pk_points.wrapping_sub(amount);
    send_points(world, p)?;
    send_points(world, p)
}

/// `checkReduceLevelReqs` (InterfaceOptionHandler.java:965-991), on the game clock as the reference reads it.
fn reduce_allowed(world: &mut GameWorld, p: PlayerId, points: i32, stat: usize) -> Result<bool, Fault> {
    if !common(world, p)? {
        return Ok(false);
    }
    if world.player(p).xp[stat] < i64::from(points) {
        items::message(world, p, "You do not have that much exp in that stat")?;
        return Ok(false);
    }
    if points > cap(world) {
        items::message(world, p, "You cannot decrease your exp that much")?;
        return Ok(false);
    }
    Ok(true)
}

/// `checkIncreaseLevelReqs` (InterfaceOptionHandler.java:992-1025); the warning past the cap is only logged.
fn increase_allowed(world: &mut GameWorld, p: PlayerId, points: i32, stat: usize) -> Result<bool, Fault> {
    if !common(world, p)? {
        return Ok(false);
    }
    let player = world.player(p);
    if player.open_pk_points < i64::from(points / 4) {
        items::message(world, p, "You do not have enough points")?;
        return Ok(false);
    }
    let cap = i64::from(cap(world));
    let held = player.xp[stat];
    if i64::from(points) > cap || xp::add(xp::uncapped(&world.config), held, i64::from(points)) > cap {
        items::message(world, p, "You cannot increase your exp that much")?;
        return Ok(false);
    }
    if held >= cap {
        if held > cap {
            let line = format!(
                "Player {} has exp higher than the exp cap for stat {stat} , this shouldn't be possible...",
                player.username
            );
            world.log(&line);
        }
        items::message(world, p, "You have reached the maximum exp for that stat")?;
        return Ok(false);
    }
    Ok(true)
}

/// The checks both share (InterfaceOptionHandler.java:966-981, :993-1008).
fn common(world: &mut GameWorld, p: PlayerId) -> Result<bool, Fault> {
    let player = world.player(p);
    let refusal = if npc_ai::in_wilderness(player.mob.x, player.mob.y) {
        "You cannot do that in the wilderness"
    } else if player.duel.active {
        "You cannot do that while dueling"
    } else if player.mob.in_combat() {
        "You cannot do that whilst fighting"
    } else if world.game_time() - player.mob.combat_timer < 10000 {
        "You must be out of combat for 10 seconds before changing stats"
    } else {
        return Ok(true);
    };
    items::message(world, p, refusal)?;
    Ok(false)
}

/// `Skills.originalCurveExperienceArray[PLAYER_LEVEL_LIMIT - 2]`: the experience of the top level.
fn cap(world: &GameWorld) -> i32 {
    skill_table::curve((world.config.game.player_level_limit - 2) as usize)
}

/// POINTS_TO_GP (InterfaceOptionHandler.java:930-961): at most what fits an `int` of coins at the ratio, into the
/// inventory, or onto the ground for 145 ticks, the player's; the points taken at the ratio.
fn points_to_gp(world: &mut GameWorld, p: PlayerId, amount: i32) -> Result<(), Fault> {
    let player = world.player(p);
    if player.duel.active {
        return items::message(world, p, "You cannot do that while dueling");
    }
    if player.mob.in_combat() {
        return items::message(world, p, "You cannot do that whilst fighting");
    }
    let ratio = world.config.custom.openpk_points_to_gp_ratio;
    let mut coins = amount;
    if i64::from(coins) * i64::from(ratio) > i64::from(i32::MAX) {
        coins = i32::MAX / ratio;
        items::message(world, p, "You can't convert that many points at once!")?;
        items::message(world, p, &format!("Your converted points has been adjusted to {coins}"))?;
    }
    if world.player(p).open_pk_points < i64::from(coins) * i64::from(ratio) {
        return items::message(world, p, "You do not have enough points!");
    }
    let free = INVENTORY_SIZE as i32 - world.player(p).inventory.len() as i32;
    if free >= items::required_inventory_slots(world, p, COINS, coins, false) {
        let _ = items::inventory_add(world, p, COINS, coins, false, false)?;
        crate::login::world_entry::send_inventory(world, p)?;
    } else {
        let (x, y) = (world.player(p).mob.x, world.player(p).mob.y);
        let g = world.drop_item(COINS, coins, false, Some(p), x, y, false, 145);
        world.left(g, p, crate::audit::audit_log::OVERFLOW);
        items::message(world, p, "You don't have room to hold the gp. It falls to the ground!")?;
    }
    subtract_points(world, p, i64::from(coins) * i64::from(ratio))
}
