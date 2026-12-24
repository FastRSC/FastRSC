//! Upstream's `OSRSCombatFormula` (event/rsc/impl/combat/OSRSCombatFormula.java), picked by `osrs_combat_melee`
//! (CombatEvent.java:184-188) and `osrs_combat_ranged` (RangeUtils.java:233-239), on the RSC formula's streams: the
//! hit on (`melee-accuracy` or `ranged-accuracy`, attacker), one `Math.random()`; the damage U[0, max hit] on
//! (`melee-damage` or `ranged-damage`, attacker), drawn on a melee miss too and for ranged only on a hit
//! (OSRSCombatFormula.java:20-29).

use super::formula::{self, points, prayer_bonus, style_bonus};
use super::{ATTACK, ATTACK_CAPE, DEFENSE, RANGED, STRENGTH, STRENGTH_CAPE, cape, level, stream};
use crate::action::actions;
use crate::fault::Fault;
use crate::model::{GameWorld, MobRef};
use crate::rng::purpose;

/// `Melee.doMeleeDamage` (OSRSCombatFormula.java:145-173): an NPC under 5 strength never rolls; then the hit and the
/// damage, the attack cape re-rolling the hit after each miss it catches, and the strength cape on a damage of half
/// the max hit or more adding a fifth of it. A hit on a player is not tracked against its source and the defense
/// cape never rolls, unlike the RSC formula (CombatFormula.java:158-173).
pub fn melee_damage(world: &mut GameWorld, attacker: MobRef, defender: MobRef) -> Result<i32, Fault> {
    if !attacker.is_player() && level(world, attacker, STRENGTH) < 5 {
        return Ok(0);
    }
    let hit_chance = melee_hit_chance(melee_attack_roll(world, attacker)?, melee_defence_roll(world, defender)?);
    let mut is_hit = roll_hit(world, hit_chance, &purpose::MELEE_ACCURACY, attacker);
    let was_hit = is_hit;
    let max_hit = melee_max_hit(world, attacker)?;
    let mut damage = roll_damage(world, max_hit, &purpose::MELEE_DAMAGE, attacker)?;
    if let MobRef::Player(p) = attacker {
        while !is_hit && cape(world, p, ATTACK_CAPE, purpose::CAPE_ATTACK, 35)? {
            is_hit = roll_hit(world, hit_chance, &purpose::MELEE_ACCURACY, attacker);
        }
        if !was_hit && is_hit {
            actions::message(world, p, "@red@Your Attack cape has prevented a zero hit")?;
        }
        let max_hit = melee_max_hit(world, attacker)?;
        // strengthCape rolls before it tests the hit (SkillCapes.java:121-127).
        if f64::from(damage) >= f64::from(max_hit) - (f64::from(max_hit) * 0.5)
            && cape(world, p, STRENGTH_CAPE, purpose::CAPE_STRENGTH, 35)?
            && is_hit
        {
            damage = (f64::from(damage) + f64::from(max_hit) * 0.2) as i32;
            actions::message(world, p, "@ora@Your Strength cape has granted you a critical hit")?;
        }
    }
    Ok(if is_hit { damage } else { 0 })
}

/// `Ranged.doRangedDamage` (OSRSCombatFormula.java:256-259): the hit, then on a hit the damage up to the max hit,
/// doubled with the ranged cape.
pub fn ranged_damage(
    world: &mut GameWorld,
    attacker: MobRef,
    bow_id: i32,
    arrow_id: i32,
    defender: MobRef,
    skill_cape: bool,
) -> Result<i32, Fault> {
    let ranged = level(world, attacker, RANGED);
    let hit_chance = ranged_hit_chance(ranged_attack_roll(ranged, bow_id), ranged_defence_roll(world, defender));
    if !roll_hit(world, hit_chance, &purpose::RANGED_ACCURACY, attacker) {
        return Ok(0);
    }
    let max_hit = ranged_max_hit(ranged, arrow_id).wrapping_mul(if skill_cape { 2 } else { 1 });
    roll_damage(world, max_hit, &purpose::RANGED_DAMAGE, attacker)
}

/// `rollHit` (OSRSCombatFormula.java:20-22): `hitChance >= Math.random()`.
fn roll_hit(world: &mut GameWorld, hit_chance: f64, purpose: &purpose::Combat, attacker: MobRef) -> bool {
    let s = stream(world, purpose, attacker);
    hit_chance >= world.streams.next_double(s)
}

/// `rollDamage` through `DataConversions.random(0, maxHit)` (DataConversions.java:493-495).
fn roll_damage(world: &mut GameWorld, max_hit: i32, purpose: &purpose::Combat, attacker: MobRef) -> Result<i32, Fault> {
    let s = stream(world, purpose, attacker);
    world.streams.next_int_below(s, max_hit.wrapping_add(1))
}

/// `(int) (level × prayer) + style + 8`, the effective level of each roll.
fn effective(world: &GameWorld, m: MobRef, skill: usize, prayers: [usize; 3]) -> i32 {
    ((f64::from(level(world, m, skill)) * prayer_bonus(world, m, prayers[0], prayers[1], prayers[2])) as i32)
        .wrapping_add(style_bonus(world, m, skill))
        .wrapping_add(8)
}

/// `calcEffectiveStrength` and `calcMaxHit` (OSRSCombatFormula.java:44-64).
pub fn melee_max_hit(world: &GameWorld, m: MobRef) -> Result<i32, Fault> {
    let strength = effective(
        world,
        m,
        STRENGTH,
        [formula::BURST_OF_STRENGTH, formula::SUPERHUMAN_STRENGTH, formula::ULTIMATE_STRENGTH],
    );
    Ok(max_hit_of(strength, points(world, m)?[1]))
}

pub fn max_hit_of(effective_strength: i32, power: i32) -> i32 {
    effective_strength.wrapping_mul(power.wrapping_add(64)).wrapping_add(320) / 640
}

/// `calcEffectiveAttackLevel` and `calcAttackRoll` (OSRSCombatFormula.java:75-92).
pub fn melee_attack_roll(world: &GameWorld, m: MobRef) -> Result<i32, Fault> {
    let attack = effective(
        world,
        m,
        ATTACK,
        [formula::CLARITY_OF_THOUGHT, formula::IMPROVED_REFLEXES, formula::INCREDIBLE_REFLEXES],
    );
    Ok(attack.wrapping_mul(points(world, m)?[0].wrapping_add(64)))
}

/// `calcDefenseRoll` (OSRSCombatFormula.java:120-126): an NPC's from its defense level alone, a player's from
/// `calcEffectiveDefense` (:103-110) and its armour.
pub fn melee_defence_roll(world: &GameWorld, m: MobRef) -> Result<i32, Fault> {
    if !m.is_player() {
        return Ok(level(world, m, DEFENSE).wrapping_add(9).wrapping_mul(64));
    }
    let defence = effective(world, m, DEFENSE, [formula::THICK_SKIN, formula::ROCK_SKIN, formula::STEEL_SKIN]);
    Ok(defence.wrapping_mul(points(world, m)?[2].wrapping_add(64)))
}

/// `Melee.calcHitChance` (OSRSCombatFormula.java:134-143), its lower branch one minus the usual chance.
pub fn melee_hit_chance(attack_roll: i32, defence_roll: i32) -> f64 {
    let (a, d) = (f64::from(attack_roll), f64::from(defence_roll));
    if attack_roll > defence_roll { 1.0 - ((d + 2.0) / (2.0 * (a + 1.0))) } else { 1.0 - (a / (2.0 * (d + 1.0))) }
}

/// `Ranged.calcMaxHit` (OSRSCombatFormula.java:186-199): rounded to the nearest.
pub fn ranged_max_hit(ranged_level: i32, arrow_id: i32) -> i32 {
    (0.5 + ((f64::from(ranged_level.wrapping_add(8)) * (f64::from(ranged_power(arrow_id)) + 64.0)) / 640.0)) as i32
}

/// `Ranged.calcAttackRoll` (OSRSCombatFormula.java:207-220).
pub fn ranged_attack_roll(ranged_level: i32, bow_id: i32) -> i32 {
    ranged_level.wrapping_add(8).wrapping_mul(ranged_aim(bow_id) + 64)
}

/// `Ranged.calcDefenseRoll` (OSRSCombatFormula.java:227-229): a player's armour and style are not read.
fn ranged_defence_roll(world: &GameWorld, m: MobRef) -> i32 {
    level(world, m, DEFENSE).wrapping_add(9).wrapping_mul(64)
}

/// `Ranged.calcHitChance` (OSRSCombatFormula.java:237-246).
pub fn ranged_hit_chance(attack_roll: i32, defence_roll: i32) -> f64 {
    let (a, d) = (f64::from(attack_roll), f64::from(defence_roll));
    if attack_roll > defence_roll { 1.0 - ((d + 2.0) / (2.0 * a + 1.0)) } else { a / (2.0 * d + 1.0) }
}

/// `Ranged.rangedPower` (OSRSCombatFormula.java:264-345): by the ammunition, or the thrown item.
pub fn ranged_power(arrow_id: i32) -> i32 {
    match arrow_id {
        1013 | 1122 => 1,
        1015 | 1123 => 2,
        1076 | 1128 | 1024 | 1124 => 3,
        1075 | 1129 => 4,
        11 | 574 | 1077 | 1130 => 7,
        1081 | 1132 => 8,
        1068 | 1125 => 9,
        190 | 592 | 827 | 1135 | 638 | 639 | 1078 | 1131 => 10,
        1079 | 1133 => 14,
        1088 | 1136 | 640 | 641 => 16,
        1069 | 1126 => 17,
        1089 | 1137 | 642 | 643 | 786 => 22,
        1080 | 1134 => 24,
        1070 | 1127 => 26,
        1090 | 1138 | 644 | 645 => 31,
        1091 | 1139 | 646 | 647 => 49,
        1092 | 1140 | 1449 | 1450 => 60,
        1451 | 1452 => 122,
        _ => 0,
    }
}

/// `Ranged.rangedAim` (OSRSCombatFormula.java:350-432): by the bow, or the thrown item.
pub fn ranged_aim(bow_id: i32) -> i32 {
    match bow_id {
        1013 | 1122 | 1015 | 1123 | 1024 | 1124 | 1068 | 1125 | 1069 | 1126 | 1070 | 1127 => 1,
        1076 | 1128 => 4,
        1075 | 1129 => 5,
        60 | 59 => 6,
        189 | 1077 | 1130 => 8,
        188 | 1081 | 1132 => 10,
        1078 | 1131 => 11,
        649 => 14,
        1079 | 1133 => 15,
        827 | 1135 | 648 => 16,
        651 => 20,
        1088 | 1136 | 650 => 22,
        1080 | 1134 => 25,
        653 => 29,
        1089 | 1137 | 652 => 31,
        655 => 47,
        1090 | 1138 | 654 => 49,
        657 => 69,
        1091 | 1139 | 656 => 71,
        1092 | 1140 => 93,
        1453 => 94,
        _ => 0,
    }
}
