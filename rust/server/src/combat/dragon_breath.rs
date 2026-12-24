//! `DragonFireBreath` (event/rsc/impl/combat/scripts/all/DragonFireBreath.java), a fight's start script for any NPC
//! called a dragon: it breathes when it opens on the player, or when the player opens on Elvarg or the King Black
//! Dragon. Its draws are on (`combat-script:DragonFireBreath`, the attacker).

use super::{ATTACK, DEFENSE, DEFENSE_CAPE, HITS, RANGED, STRENGTH, damage_player, gear, stream};
use crate::action::actions;
use crate::fault::{Fault, Kind};
use crate::model::{GameWorld, MobRef, NpcId, PlayerId};
use crate::player::experience;
use crate::rng::purpose;

const DRAGON: i32 = 196;
const RED_DRAGON: i32 = 201;
const BLUE_DRAGON: i32 = 202;
const BABY_BLUE_DRAGON: i32 = 203;
const BLACK_DRAGON: i32 = 291;
const KING_BLACK_DRAGON: i32 = 477;
const ANTI_DRAGON_BREATH_SHIELD: i32 = 420;
const DRAGON_SCALE_MAIL: i32 = 1368;
const DRAGON_SCALE_MAIL_TOP: i32 = 1537;
const DRAGON_PLATE_MAIL_BODY: i32 = 1427;
const DRAGON_PLATE_MAIL_TOP: i32 = 1428;
const DRAGON_KITE_SHIELD: i32 = 1426;

/// "You are fried", at a hit of 25, or of 20 from under 25 of two fifths of the maximum hits.
fn fried(world: &mut GameWorld, p: PlayerId, fire_damage: i32) -> Result<(), Fault> {
    if fire_damage >= 25 || (fire_damage >= 20 && world.player(p).max_level[HITS].wrapping_mul(2) / 5 < 25) {
        actions::message(world, p, "You are fried")?;
    }
    Ok(())
}

/// A dragon's fire breath (`DragonBreath.breathe`). Its tests of a victim that is Elvarg or the King Black Dragon
/// read only an NPC victim's id; a player victim is neither, a deliberate deviation (design §2, U174).
pub fn breathe(world: &mut GameWorld, attacker: MobRef, victim: MobRef, dragon: NpcId) -> Result<(), Fault> {
    let player = match (attacker, victim) {
        (MobRef::Player(p), _) | (_, MobRef::Player(p)) => p,
        _ => return Err(Fault::new(Kind::Runtime, "java.lang.ClassCastException", None)),
    };
    let victim_id = match victim {
        MobRef::Npc(n) => world.npc(n).id,
        MobRef::Player(_) => -1,
    };
    if attacker.is_player() && victim_id != DRAGON && victim_id != KING_BLACK_DRAGON {
        return Ok(());
    }
    let dragon_id = world.npc(dragon).id;
    actions::quest_message(world, player, "The dragon breathes fire at you")?;
    if !world.player(player).ranging()
        && !dragon_armour(world, player)
        && jagex_breath(world, player, dragon_id, attacker.is_player())?
    {
        return Ok(());
    }
    let hits = world.player(player).level[HITS];
    let mut max_hit = match dragon_id {
        BABY_BLUE_DRAGON => (f64::from(hits.wrapping_mul(10)) / 100.0).floor() as i32,
        BLUE_DRAGON => 50,
        RED_DRAGON | BLACK_DRAGON => 55,
        _ => 65,
    };
    let mut reduction = 1.0_f64;
    for (worn, less, line) in [
        (&[ANTI_DRAGON_BREATH_SHIELD][..], 0.8, "Your shield prevents some of the damage from the flames"),
        (
            &[DRAGON_SCALE_MAIL, DRAGON_SCALE_MAIL_TOP][..],
            0.1,
            "Your scale mail prevents some of the damage from the flames",
        ),
        (&[DRAGON_PLATE_MAIL_BODY][..], 0.15, "Your armour prevents some of the damage from the flames"),
        (&[DRAGON_PLATE_MAIL_TOP][..], 0.15, "Your armour prevents some of the damage from the flames"),
        (&[DRAGON_KITE_SHIELD][..], 0.6, "Your kite shield prevents some of the damage from the flames"),
        (&[DEFENSE_CAPE][..], 0.25, "@blu@Your Defense cape prevents some of the damage from the flames"),
    ] {
        if worn.iter().any(|&id| gear::equipped(world, player, id)) {
            reduction -= less;
            actions::quest_message(world, player, line)?;
        }
    }
    reduction = fastrsc_java::number::round(reduction * 100.0) as f64 / 100.0;
    max_hit = (f64::from(max_hit) * reduction).ceil() as i32;
    let crit_value = 0.25;
    let ranging = world.player(player).ranging();
    // Assigned in each branch, as the Java assigns it.
    #[allow(clippy::needless_late_init)]
    let fire_damage;
    if (ranging && (dragon_id == DRAGON || dragon_id == KING_BLACK_DRAGON))
        || (reduction <= crit_value
            && (matches!(dragon_id, DRAGON | BLUE_DRAGON | RED_DRAGON | BLACK_DRAGON)
                || victim_id == KING_BLACK_DRAGON))
    {
        fire_damage = base_dependent_fire_damage(world, reduction, dragon_id, player);
    } else if dragon_id == BABY_BLUE_DRAGON {
        // With the shield a baby blue's breath mostly lands as 0, else between 1 and the max (:76-85).
        if reduction <= crit_value {
            let s = stream(world, &purpose::DRAGON_FIRE_BREATH, attacker);
            if world.streams.next_double(s) < reduction {
                max_hit = 1 + world.streams.next_int_below(s, max_hit)?;
            } else {
                max_hit = 0;
            }
        }
        fire_damage = max_hit;
    } else {
        let s = stream(world, &purpose::DRAGON_FIRE_BREATH, attacker);
        fire_damage = world.player(player).level[HITS].min(world.streams.next_int_below(s, max_hit.wrapping_add(1))?);
    }
    fried(world, player, fire_damage)?;
    damage_player(world, player, fire_damage)?;
    if dragon_id == KING_BLACK_DRAGON && (ranging || attacker.is_player()) {
        let to = world.player(player).level[RANGED].wrapping_sub(super::levels_to_reduce_attack_kbd(world, player)?);
        experience::set_level(world, player, RANGED, to, true)?;
    }
    Ok(())
}

/// Jagex's breath at a fight's start where the recordings pin it, a deliberate deviation (design §2, U228): a share
/// of the current Hits, and for the blue and black dragons and the King Black Dragon without the shield a share of
/// each of defence, attack and strength, in that order, each rounded down: the King Black Dragon behind the
/// anti-dragon breath shield 15%, whoever attacked, and no ranged levels; the King Black Dragon at a player who
/// opened on it without the shield 20% and 2% of each, and half the ranged level after its prayer drain
/// ([`halves_the_ranged_level`]); the King Black Dragon opening on a player without the shield 35% and 10% of each,
/// and no ranged levels; a blue dragon at a player without it 15% and 2% of each; a black one 20% and 5%; a baby
/// blue dragon behind it nothing, with no hit shown. False leaves the breath to the script's own, the cases no
/// recording pins.
fn jagex_breath(world: &mut GameWorld, player: PlayerId, dragon_id: i32, player_opened: bool) -> Result<bool, Fault> {
    let shield = gear::equipped(world, player, ANTI_DRAGON_BREATH_SHIELD);
    let (percentage, melee) = if dragon_id == KING_BLACK_DRAGON && shield {
        (15, 0)
    } else if dragon_id == KING_BLACK_DRAGON && player_opened {
        (20, 2)
    } else if dragon_id == KING_BLACK_DRAGON {
        (35, 10)
    } else if dragon_id == BLUE_DRAGON && !shield {
        (15, 2)
    } else if dragon_id == BLACK_DRAGON && !shield {
        (20, 5)
    } else if dragon_id == BABY_BLUE_DRAGON && shield {
        (-1, 0)
    } else {
        return Ok(false);
    };
    if shield {
        actions::quest_message(world, player, "Your shield prevents some of the damage from the flames")?;
    }
    if percentage < 0 {
        return Ok(true);
    }
    let fire_damage = world.player(player).level[HITS].wrapping_mul(percentage) / 100;
    fried(world, player, fire_damage)?;
    damage_player(world, player, fire_damage)?;
    if melee > 0 {
        for stat in [DEFENSE, ATTACK, STRENGTH] {
            lower(world, player, stat, melee)?;
        }
    }
    Ok(true)
}

/// Whether the King Black Dragon's prayer drain is followed by half the ranged level, Jagex's breath at a player who
/// opened on it without the shield (U228): the levels are sent defence, attack, strength, prayer, ranged, as at a
/// shooter or caster (U229), the breath's before the drain's and the ranged level after it.
pub fn halves_the_ranged_level(world: &GameWorld, attacker: MobRef, player: PlayerId) -> bool {
    attacker == MobRef::Player(player)
        && !world.player(player).ranging()
        && !dragon_armour(world, player)
        && !gear::equipped(world, player, ANTI_DRAGON_BREATH_SHIELD)
}

/// The level lowered by `percentage` of its current value, rounded down.
pub fn lower(world: &mut GameWorld, player: PlayerId, stat: usize, percentage: i32) -> Result<(), Fault> {
    let level = world.player(player).level[stat];
    experience::set_level(world, player, stat, level.wrapping_sub(level.wrapping_mul(percentage) / 100), true)
}

/// The custom pieces that lower a breath (DragonFireBreath.java:47-67), which no recording shows.
fn dragon_armour(world: &GameWorld, player: PlayerId) -> bool {
    [
        DRAGON_SCALE_MAIL,
        DRAGON_SCALE_MAIL_TOP,
        DRAGON_PLATE_MAIL_BODY,
        DRAGON_PLATE_MAIL_TOP,
        DRAGON_KITE_SHIELD,
        DEFENSE_CAPE,
    ]
    .iter()
    .any(|&id| gear::equipped(world, player, id))
}

/// `baseDependentFireDamage` (DragonFireBreath.java:104-128): a share of the player's hits.
fn base_dependent_fire_damage(world: &GameWorld, reduction: f64, npc_id: i32, player: PlayerId) -> i32 {
    let percentage = if reduction == 1.0 {
        20
    } else {
        match npc_id {
            DRAGON | BLACK_DRAGON => 8 + (10.0 * reduction) as i32,
            KING_BLACK_DRAGON => 3 + (5.0 * reduction) as i32,
            RED_DRAGON => 2 + (5.0 * reduction) as i32,
            BLUE_DRAGON => 4 + (5.0 * reduction) as i32,
            _ => 0,
        }
    };
    (f64::from(world.player(player).level[HITS].wrapping_mul(percentage)) / 100.0).floor() as i32
}
