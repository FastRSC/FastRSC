//! Upstream's `CombatFormula` (event/rsc/impl/combat/CombatFormula.java) on the keyed streams. Melee: the accuracy
//! roll on (`melee-accuracy`, attacker), two draws for its `Math.random()`; the damage roll on (`melee-damage`,
//! attacker), drawn on a miss too and not at all for a max roll of 0 or less. Ranged: accuracy on
//! (`ranged-accuracy`, attacker), damage on (`ranged-damage`, attacker) only on a hit.

use super::{ATTACK, ATTACK_CAPE, DEFENSE, DEFENSE_CAPE, RANGED, STRENGTH, STRENGTH_CAPE, cape, gear, level, stream};
use crate::action::actions;
use crate::fault::Fault;
use crate::model::{GameWorld, MobRef};
use crate::rng::{StreamId, purpose};

/// `Prayers`: the three of each kind, weakest first.
pub const THICK_SKIN: usize = 0;
pub const BURST_OF_STRENGTH: usize = 1;
pub const CLARITY_OF_THOUGHT: usize = 2;
pub const ROCK_SKIN: usize = 3;
pub const SUPERHUMAN_STRENGTH: usize = 4;
pub const IMPROVED_REFLEXES: usize = 5;
pub const STEEL_SKIN: usize = 9;
pub const ULTIMATE_STRENGTH: usize = 10;
pub const INCREDIBLE_REFLEXES: usize = 11;

/// A mob's equipment points: aim, power, armour; an NPC's are all 0 (Npc.java:278-288).
pub fn points(world: &GameWorld, m: MobRef) -> Result<[i32; 3], Fault> {
    match m {
        MobRef::Player(p) => gear::points(world, p),
        MobRef::Npc(_) => Ok([0; 3]),
    }
}

/// `doMeleeDamage` (CombatFormula.java:154-191): the accuracy and damage rolls; a hit on a player tracked against
/// its source, the defense cape's roll halving it; then the hitter's attack cape rolling the accuracy again after
/// each miss it catches, and the strength cape's roll on a damage of half the maximum or more, adding a fifth of the
/// maximum to a hit. Each cape rolls only when worn (SkillCapes.java:27-59, :77-135).
pub fn do_melee_damage(world: &mut GameWorld, source: MobRef, victim: MobRef) -> Result<i32, Fault> {
    let mut is_hit = melee_accuracy(world, source, victim)?;
    let was_hit = is_hit;
    let mut damage = melee_damage(world, source)?;
    if let MobRef::Player(v) = victim
        && is_hit
    {
        let damage_to_player = damage;
        let mut blocked = 0;
        if cape(world, v, DEFENSE_CAPE, purpose::CAPE_DEFENSE, 35)? && damage_to_player > 0 {
            damage /= 2;
            blocked = damage;
        }
        world.track_damage(v, source, damage_to_player, blocked);
    }
    if let MobRef::Player(p) = source {
        while !is_hit && cape(world, p, ATTACK_CAPE, purpose::CAPE_ATTACK, 35)? {
            is_hit = melee_accuracy(world, source, victim)?;
        }
        if !was_hit && is_hit {
            actions::message(world, p, "@red@Your Attack cape has prevented a zero hit")?;
        }
        let maximum = f64::from(max_roll(world, source)?.wrapping_add(320)) / 640.0;
        // strengthCape rolls before it tests the hit (SkillCapes.java:121-127).
        if f64::from(damage) >= maximum * 0.5 && cape(world, p, STRENGTH_CAPE, purpose::CAPE_STRENGTH, 35)? && is_hit {
            damage = (f64::from(damage) + maximum * 0.2) as i32;
            actions::message(world, p, "@ora@Your Strength cape has granted you a critical hit")?;
        }
    }
    Ok(if is_hit { damage } else { 0 })
}

/// `doRangedDamage` (CombatFormula.java:202-215), its accuracy `getRangedAccuracy` (:270-273): the accuracy roll on
/// (`ranged-accuracy`, attacker), then on a hit only the damage on (`ranged-damage`, attacker); with the ranged cape
/// U[0, 2 × max hit − 1].
pub fn do_ranged_damage(
    world: &mut GameWorld,
    source: MobRef,
    bow_id: i32,
    arrow_id: i32,
    victim: MobRef,
    skill_cape: bool,
) -> Result<i32, Fault> {
    let bonus = if source.is_player() { 8 } else { 0 };
    let accuracy =
        f64::from(level(world, source, RANGED).wrapping_add(bonus).wrapping_mul(ranged_aim(bow_id) + 1 + 64));
    let defence = defence(world, victim)?;
    let s = stream(world, &purpose::RANGED_ACCURACY, source);
    if !hit(world, accuracy, defence, s) {
        return Ok(0);
    }
    let max_roll = ranged_max_roll(world, source, bow_id, arrow_id);
    let s = stream(world, &purpose::RANGED_DAMAGE, source);
    if skill_cape {
        let max_hit = max_roll.wrapping_add(320) / 640;
        return world.streams.next_int_below(s, max_hit.wrapping_mul(2));
    }
    Ok(world.streams.next_int_below(s, max_roll)?.wrapping_add(320) / 640)
}

/// `getRangedDamage` (CombatFormula.java:239-244).
fn ranged_max_roll(world: &GameWorld, source: MobRef, bow_id: i32, arrow_id: i32) -> i32 {
    let bonus = if source.is_player() { 8 } else { 0 };
    let power =
        if world.config.retro.retro_ranged_damage { ranged_power_retro(bow_id) } else { ranged_power(arrow_id) };
    level(world, source, RANGED).wrapping_add(bonus).wrapping_mul(power + 1 + 64)
}

/// `rangedPowerRetro` (CombatFormula.java:338-350).
fn ranged_power_retro(bow_id: i32) -> i32 {
    match bow_id {
        189 => 14,
        188 => 20,
        60 | 59 => 22,
        _ => 0,
    }
}

/// `rangedPower` (CombatFormula.java:355-443): by the ammunition, or the thrown item.
fn ranged_power(arrow_id: i32) -> i32 {
    match arrow_id {
        1013 | 1122 | 11 | 574 => 15,
        1015 | 1123 => 17,
        638 | 639 | 190 | 592 => 20,
        1024 | 1124 => 22,
        640 | 641 | 1068 | 1125 | 1076 | 1128 => 25,
        1069 | 1126 => 27,
        1070 | 1127 | 642 | 643 | 786 | 1075 | 1129 => 30,
        644 | 645 | 1077 | 1130 | 1081 | 1132 => 35,
        646 | 647 | 1078 | 1131 => 40,
        1079 | 1133 => 45,
        1080 | 1134 | 1449 | 1450 | 1451 | 1452 => 50,
        827 | 1135 => 29,
        1088 | 1136 => 37,
        1089 | 1137 => 46,
        1090 | 1138 => 53,
        1091 | 1139 => 61,
        1092 | 1140 => 69,
        _ => 0,
    }
}

/// `rangedAim` (CombatFormula.java:448-538): by the bow, or the thrown item.
fn ranged_aim(bow_id: i32) -> i32 {
    match bow_id {
        189 => 10,
        60 | 59 => 12,
        188 | 649 => 15,
        651 | 648 => 20,
        1013 | 1122 | 653 | 650 => 25,
        1015 | 1123 | 1076 | 1128 | 655 | 652 => 30,
        1024 | 1124 | 1075 | 1129 | 657 | 654 => 35,
        1068 | 1125 | 1081 | 1132 | 1077 | 1130 | 656 | 1453 => 40,
        1069 | 1126 | 1078 | 1131 => 45,
        1070 | 1127 | 1079 | 1133 => 50,
        1080 | 1134 => 55,
        827 | 1135 => 25,
        1088 | 1136 => 33,
        1089 | 1137 => 41,
        1090 | 1138 => 49,
        1091 | 1139 => 57,
        1092 | 1140 => 65,
        _ => 0,
    }
}

/// `calculateAccuracy` (CombatFormula.java:109-123): a hit on `r <= hitChance`, two draws.
fn hit(world: &mut GameWorld, accuracy: f64, defence: f64, s: StreamId) -> bool {
    let hit_chance = if accuracy > defence {
        1.0 - ((defence + 2.0) / (2.0 * (accuracy + 1.0)))
    } else {
        accuracy / (2.0 * (defence + 1.0))
    };
    world.streams.next_double(s) <= hit_chance
}

/// The chance `hit` rolls against, for the formula's tables.
pub fn hit_chance(world: &GameWorld, source: MobRef, victim: MobRef) -> Result<f64, Fault> {
    let (accuracy, defence) = (accuracy(world, source)?, defence(world, victim)?);
    Ok(if accuracy > defence {
        1.0 - ((defence + 2.0) / (2.0 * (accuracy + 1.0)))
    } else {
        accuracy / (2.0 * (defence + 1.0))
    })
}

/// `calculateMeleeDamage` (CombatFormula.java:32-36).
fn melee_damage(world: &mut GameWorld, source: MobRef) -> Result<i32, Fault> {
    let max_roll = max_roll(world, source)?;
    if max_roll <= 0 {
        return Ok(0);
    }
    let s = stream(world, &purpose::MELEE_DAMAGE, source);
    Ok(world.streams.next_int_below(s, max_roll)?.wrapping_add(320) / 640)
}

/// `calculateMeleeAccuracy` and `calculateAccuracy` (CombatFormula.java:109-136): a hit on `r <= hitChance`.
fn melee_accuracy(world: &mut GameWorld, source: MobRef, victim: MobRef) -> Result<bool, Fault> {
    let (accuracy, defence) = (accuracy(world, source)?, defence(world, victim)?);
    let s = stream(world, &purpose::MELEE_ACCURACY, source);
    Ok(hit(world, accuracy, defence, s))
}

/// `(floor(level × prayer) + bonus + style) × (points + 64)`, the three rolls' shape.
fn roll(world: &GameWorld, m: MobRef, skill: usize, prayers: [usize; 3], points: i32) -> f64 {
    let style = style_bonus(world, m, skill);
    let prayer = prayer_bonus(world, m, prayers[0], prayers[1], prayers[2]);
    let bonus = if m.is_player() { 8 } else { 0 };
    ((f64::from(level(world, m, skill)) * prayer).floor() + f64::from(bonus) + f64::from(style))
        * f64::from(points.wrapping_add(64))
}

/// `getMeleeDamage` (CombatFormula.java:222-231).
pub fn max_roll(world: &GameWorld, source: MobRef) -> Result<i32, Fault> {
    let power = points(world, source)?[1];
    Ok(roll(world, source, STRENGTH, [BURST_OF_STRENGTH, SUPERHUMAN_STRENGTH, ULTIMATE_STRENGTH], power) as i32)
}

/// `getMeleeDefence` (CombatFormula.java:252-260).
fn defence(world: &GameWorld, m: MobRef) -> Result<f64, Fault> {
    let armour = points(world, m)?[2];
    Ok(roll(world, m, DEFENSE, [THICK_SKIN, ROCK_SKIN, STEEL_SKIN], armour))
}

/// `getMeleeAccuracy` (CombatFormula.java:281-290).
fn accuracy(world: &GameWorld, m: MobRef) -> Result<f64, Fault> {
    let aim = points(world, m)?[0];
    Ok(roll(world, m, ATTACK, [CLARITY_OF_THOUGHT, IMPROVED_REFLEXES, INCREDIBLE_REFLEXES], aim))
}

/// `styleBonus` (CombatFormula.java:299-309): controlled 1 to each, the style's own skill 3.
pub fn style_bonus(world: &GameWorld, m: MobRef, skill: usize) -> i32 {
    let MobRef::Player(p) = m else { return 0 };
    let style = world.player(p).combat_style;
    if style == 0 {
        return 1;
    }
    if (skill == ATTACK && style == 2) || (skill == DEFENSE && style == 3) || (skill == STRENGTH && style == 1) {
        3
    } else {
        0
    }
}

/// `addPrayers` (CombatFormula.java:317-331): the strongest active of the three.
pub fn prayer_bonus(world: &GameWorld, m: MobRef, p1: usize, p2: usize, p3: usize) -> f64 {
    if let MobRef::Player(p) = m {
        if super::prayer(world, p, p3) {
            return 1.15;
        }
        if super::prayer(world, p, p2) {
            return 1.1;
        }
        if super::prayer(world, p, p1) {
            return 1.05;
        }
    }
    1.0
}
