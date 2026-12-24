//! The combat scripts upstream loads from `event/rsc/impl/combat/scripts/all` (CombatScriptLoader.java), each
//! drawing on (`combat-script:<name>`, attacker). The ones that only test and draw are here. Each casts its victim
//! to a player (CombatScriptLoader.java:65-106); nothing sets an NPC on an NPC, so the guards on that cast are never
//! reached.

use super::{ATTACK, DEFENSE, PRAYER, RANGED, STRENGTH, damage_npc, dragon_breath, gear, hits, poison, stream};
use crate::action::actions;
use crate::event::WorldEvent;
use crate::fault::{Fault, Kind};
use crate::model::{ChatLine, GameWorld, MobRef, NpcId, PlayerId};
use crate::not_built;
use crate::player::experience;
use crate::rng::purpose;
use fastrsc_java::string::to_lower_case;

const BANDIT_AGGRESSIVE: i32 = 232;
const DRAGON: i32 = 196;
const KING_BLACK_DRAGON: i32 = 477;
const MONK_OF_ZAMORAK_AGGRESSIVE: i32 = 293;
const ROWDY_GUARD: i32 = 716;
const ROWDY_SLAVE: i32 = 718;
const SALARIN_THE_TWISTED: i32 = 567;
const SHADOW_SPIDER: i32 = 343;
const SKELETON_MAGE: i32 = 498;
const BLACK_KNIGHT: i32 = 66;
const RAT_TUTORIAL: i32 = 473;
const POISON_SPIDER: i32 = 292;
const DUNGEON_SPIDER: i32 = 656;
const TRIBESMAN: i32 = 421;
const JUNGLE_SAVAGE: i32 = 776;
const SILVERLIGHT: i32 = 52;
const ANTI_DRAGON_BREATH_SHIELD: i32 = 420;
const DEMONS: [i32; 5] = [35, 645, 646, 647, 769];
/// `CombatEvent.poisonedWeapons` (CombatEvent.java:30).
const POISONED_WEAPONS: [i32; 8] = [560, 559, 561, 565, 562, 564, 563, 1448];

fn npc(world: &GameWorld, m: MobRef, ids: &[i32]) -> bool {
    matches!(m, MobRef::Npc(n) if ids.contains(&world.npc(n).id))
}

fn named(world: &GameWorld, n: NpcId, part: &str) -> bool {
    to_lower_case(&super::npc_name(world, n)).contains(part)
}

/// `SilverlightEffect.shouldExecute` (SilverlightEffect.java:12-29): a demon, and the player wields Silverlight.
fn silverlight(world: &GameWorld, player: MobRef, npc: MobRef) -> bool {
    let (MobRef::Player(p), MobRef::Npc(n)) = (player, npc) else { return false };
    (named(world, n, "demon") || DEMONS.contains(&world.npc(n).id)) && gear::equipped(world, p, SILVERLIGHT)
}

/// A script's cast of a mob that is the other kind.
fn class_cast(what: &str) -> Fault {
    Fault::new(Kind::Runtime, "java.lang.ClassCastException", Some(what.to_string()))
}

/// `SilverlightEffect.executeScript` (SilverlightEffect.java:31-41): the demon's attack, defense and strength to
/// their maximum less 15%, each through `Skills.setLevel`'s resync (Skills.java:106-122).
fn silverlight_effect(world: &mut GameWorld, attacker: MobRef, defender: MobRef) -> Result<(), Fault> {
    let p = match (attacker, defender) {
        (MobRef::Player(p), _) | (_, MobRef::Player(p)) => p,
        _ => return Err(class_cast("an Npc is not a Player")),
    };
    let n = match (defender, attacker) {
        (MobRef::Npc(n), _) | (_, MobRef::Npc(n)) => n,
        _ => return Err(class_cast("a Player is not an Npc")),
    };
    for i in 0..3 {
        let npc = world.npc_mut(n);
        let max_stat = npc.max_level[i];
        npc.level[i] = 0.max(max_stat.wrapping_sub((f64::from(max_stat) * 0.15) as i32));
        let now = world.game_time();
        if let Some(restore) = &mut world.stat_restore {
            restore.resync_stat(&world.npc_arena[n.0 as usize], now);
        }
    }
    actions::message(world, p, "As you strike the demon with silverlight he appears to weaken a lot")
}

fn aggro_pending(world: &GameWorld, attacker: MobRef, ids: &[i32]) -> Option<NpcId> {
    match attacker {
        MobRef::Npc(n) if ids.contains(&world.npc(n).id) && !world.npc(n).executed_aggro_script => Some(n),
        _ => None,
    }
}

/// The `OnCombatStartScript`s (CombatScriptLoader.java:66-79), in the iteration order of the `HashMap` keyed by
/// their class names, each on its own stream of the attacker: Silverlight, Salarin, DragonFireBreath, SkeletonMage,
/// the shadow spider's drain, Bandit, Elvarg's drain, Rowdy, the KBD's drain, MonkZamorak. Whatever one throws is
/// logged and ends the loop, and the fight starts without the scripts after it (CombatScriptLoader.java:65-75): the
/// breath's draw of a max hit of 0 or less, for one. A guard fastrsc reaches all the same goes where every refusal
/// goes.
pub fn on_start(world: &mut GameWorld, attacker: MobRef, defender: MobRef) -> Result<(), Fault> {
    match start_scripts(world, attacker, defender) {
        Err(e) if e.kind != Kind::Unsupported => {
            let (a, d) = (not_built::who(world, Some(attacker)), not_built::who(world, Some(defender)));
            world.engine_exception(&format!("the combat start scripts of {a} on {d} threw: {e}"));
            Ok(())
        }
        other => other,
    }
}

fn start_scripts(world: &mut GameWorld, attacker: MobRef, defender: MobRef) -> Result<(), Fault> {
    if silverlight(world, attacker, defender) || silverlight(world, defender, attacker) {
        silverlight_effect(world, attacker, defender)?;
    }
    if let Some(n) = aggro_pending(world, attacker, &[SALARIN_THE_TWISTED]) {
        salarin(world, n, defender)?;
    }
    let dragon = match (attacker, defender) {
        (MobRef::Npc(n), MobRef::Player(_)) | (MobRef::Player(_), MobRef::Npc(n)) => Some(n),
        _ => None,
    };
    if let Some(dragon) = dragon
        && (named(world, dragon, "dragon") || world.npc(dragon).id == DRAGON)
    {
        dragon_breath::breathe(world, attacker, defender, dragon)?;
    }
    if let Some(n) = aggro_pending(world, attacker, &[SKELETON_MAGE]) {
        curse(world, n, defender, "i infect your body with rot", "SkeletonMage")?;
    }
    if npc(world, attacker, &[SHADOW_SPIDER]) || npc(world, defender, &[SHADOW_SPIDER]) {
        shadow_spider_drain(world, attacker, defender)?;
    }
    if let Some(n) = aggro_pending(world, attacker, &[BANDIT_AGGRESSIVE]) {
        yell(world, n, defender, "You shall not pass", "a bandit's script")?;
    }
    let the_npc = if attacker.is_player() { defender } else { attacker };
    if npc(world, the_npc, &[DRAGON]) {
        prayer_drain(world, attacker, defender, true)?;
    }
    if let Some(n) = aggro_pending(world, attacker, &[ROWDY_GUARD, ROWDY_SLAVE]) {
        rowdy(world, n, defender)?;
    }
    if npc(world, the_npc, &[KING_BLACK_DRAGON]) {
        prayer_drain(world, attacker, defender, false)?;
    }
    if let Some(n) = aggro_pending(world, attacker, &[MONK_OF_ZAMORAK_AGGRESSIVE]) {
        curse(world, n, defender, "A curse be upon you", "MonkZamorak")?;
    }
    Ok(())
}

/// `ElvargPrayerDrain` and `KingBlackDragonPrayerDrain` (scripts/all/ElvargPrayerDrain.java:29-45,
/// KingBlackDragonPrayerDrain.java:25-35): the player's prayer, whichever side it is on.
fn prayer_drain(world: &mut GameWorld, attacker: MobRef, defender: MobRef, elvarg: bool) -> Result<(), Fault> {
    let p = match (attacker, defender) {
        (MobRef::Player(p), _) | (_, MobRef::Player(p)) => p,
        _ => return Ok(()),
    };
    let prayer = world.player(p).level[PRAYER];
    // a deliberate deviation (design §2, U228): Jagex's drains, as the recordings show: Elvarg's at a player behind
    // the anti-dragon breath shield takes 80% of the prayer, rounded down, at any level, and the King Black Dragon's
    // 96%, each sent even when nothing is taken.
    if elvarg && gear::equipped(world, p, ANTI_DRAGON_BREATH_SHIELD) {
        dragon_breath::lower(world, p, PRAYER, 80)?;
    } else if !elvarg {
        dragon_breath::lower(world, p, PRAYER, 96)?;
        // a deliberate deviation (design §2, U228): at a player who opened on it without the shield, the breath's half
        // of the ranged level, sent after the prayer as Jagex's were.
        if dragon_breath::halves_the_ranged_level(world, attacker, p) {
            dragon_breath::lower(world, p, RANGED, 50)?;
        }
    } else if prayer >= 30 {
        experience::set_level(world, p, PRAYER, (f64::from(prayer) * 0.2).ceil() as i32, true)?;
    } else if prayer > 2 {
        experience::set_level(world, p, PRAYER, 2, true)?;
    } else if prayer == 2 {
        experience::set_level(world, p, PRAYER, 1, true)?;
    }
    Ok(())
}

/// `ShadowSpiderPrayerDrain` (scripts/all/ShadowSpiderPrayerDrain.java:20-32): halved, even for the one who opened.
fn shadow_spider_drain(world: &mut GameWorld, attacker: MobRef, defender: MobRef) -> Result<(), Fault> {
    let p = match (attacker, defender) {
        (MobRef::Npc(_), MobRef::Player(d)) => d,
        (MobRef::Player(a), _) => a,
        _ => return Ok(()),
    };
    let halved = fastrsc_java::number::round(f64::from(world.player(p).level[PRAYER]) / 2.0) as i32;
    experience::set_level(world, p, PRAYER, halved, true)?;
    actions::quest_message(world, p, "The spider drains your prayer")
}

/// `CombatAggroScript`s: Bandit, BlackKnight, MonkZamorak, Rowdy, Salarin, SkeletonMage. Each tests its own NPC, so
/// their order does not matter.
pub fn on_aggro(world: &mut GameWorld, n: NpcId, victim: MobRef) -> Result<(), Fault> {
    let m = MobRef::Npc(n);
    if aggro_pending(world, m, &[BANDIT_AGGRESSIVE]).is_some() {
        yell(world, n, victim, "You shall not pass", "a bandit's script")?;
    }
    if aggro_pending(world, m, &[ROWDY_GUARD, ROWDY_SLAVE]).is_some() {
        rowdy(world, n, victim)?;
    }
    if aggro_pending(world, m, &[BLACK_KNIGHT]).is_some() {
        yell(world, n, victim, "Die intruder!!", "BlackKnight's script")?;
    }
    if aggro_pending(world, m, &[MONK_OF_ZAMORAK_AGGRESSIVE]).is_some() {
        curse(world, n, victim, "A curse be upon you", "MonkZamorak")?;
    }
    if aggro_pending(world, m, &[SALARIN_THE_TWISTED]).is_some() {
        salarin(world, n, victim)?;
    }
    if aggro_pending(world, m, &[SKELETON_MAGE]).is_some() {
        curse(world, n, victim, "i infect your body with rot", "SkeletonMage")?;
    }
    Ok(())
}

/// The script's victim as a player; `(Player) victim` throws for an NPC, and either loader's catch ends the rest of
/// its loop (CombatScriptLoader.java:65-75, :96-106).
fn player_victim(victim: MobRef, script: &str) -> Result<PlayerId, Fault> {
    match victim {
        MobRef::Player(p) => Ok(p),
        MobRef::Npc(_) => Err(not_built::unreachable(&format!(
            "nothing sets an NPC on an NPC, so {script} has a player for its victim"
        ))),
    }
}

/// The stats a script lowers, each to `lowered(level, max)`, never below 0; a client without single stat updates is
/// sent every stat once, after them.
fn lower_stats(
    world: &mut GameWorld,
    p: PlayerId,
    stats: &[usize],
    lower_by: impl Fn(i32, i32) -> i32,
) -> Result<(), Fault> {
    let send_update = experience::single_stat_updates(world, p);
    for &stat in stats {
        let player = world.player(p);
        let by = lower_by(player.level[stat], player.max_level[stat]);
        let to = 0.max(player.level[stat].wrapping_sub(by));
        experience::set_level(world, p, stat, to, send_update)?;
    }
    if !send_update {
        experience::send_stats(world, p)?;
    }
    Ok(())
}

/// `MonkZamorak` and `SkeletonMage` (scripts/all/MonkZamorak.java:14-34, SkeletonMage.java:14-34), as the aggro and
/// the start script: the NPC's line straight onto its update flags, then attack, defense and strength each lowered
/// by a twentieth of its maximum plus 20, rounded up, never below 0. A client without single stat updates is sent
/// every stat once, after the three.
fn curse(world: &mut GameWorld, n: NpcId, victim: MobRef, line: &str, script: &str) -> Result<(), Fault> {
    let p = player_victim(victim, &format!("{script}'s script"))?;
    world.npc_mut(n).mob.chat = Some(ChatLine::said(line.to_string(), Some(victim)));
    actions::message(world, p, "You feel slightly weakened")?;
    lower_stats(world, p, &[ATTACK, DEFENSE, STRENGTH], |_, max| (f64::from(max.wrapping_add(20)) * 0.05).ceil() as i32)
}

/// `SalarinTheTwistedDrain` (scripts/all/SalarinTheTwistedDrain.java:20-38), as the aggro and the start script: his
/// line, then attack and strength each lowered by half the current level plus 20, rounded down; to a client without
/// single stat updates every stat once, after the two (:36-47).
fn salarin(world: &mut GameWorld, n: NpcId, victim: MobRef) -> Result<(), Fault> {
    let p = player_victim(victim, "SalarinTheTwistedDrain's script")?;
    world.npc_mut(n).mob.chat = Some(ChatLine::said("Amshalaraz Nithcosh dimarilo".to_string(), Some(victim)));
    actions::message(world, p, "You suddenly feel much weaker")?;
    lower_stats(world, p, &[ATTACK, STRENGTH], |level, _| (f64::from(level.wrapping_add(20)) * 0.5).floor() as i32)
}

/// `npcYell` (Functions.java:1858-1864): the line set on an event of its own, run in the next event pass.
/// `Bandit.executeScript` (scripts/all/Bandit.java:15-21) fires both as the aggro script and as the start script:
/// the aggro search starts the fight before it runs the aggro scripts (NpcBehavior.java:126-128), so a bandit that
/// reaches its target at once yells twice, the second line replacing the first. `BlackKnight.executeScript`
/// (scripts/all/BlackKnight.java:13-20) is the other.
fn yell(world: &mut GameWorld, n: NpcId, victim: MobRef, line: &'static str, script: &str) -> Result<(), Fault> {
    let p = player_victim(victim, script)?;
    world.hold_player(p);
    world.add_event(WorldEvent::of("NPC Yell", 0, move |w: &mut GameWorld| {
        w.npc_mut(n).mob.chat = Some(ChatLine::said(line.to_string(), Some(MobRef::Player(p))));
        w.release_player(p);
        Ok(())
    }));
    Ok(())
}

/// A Rowdy Guard's line (Rowdy.java:21).
pub fn rowdy_spotted(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    actions::message(world, p, "A nearby guard spots you and decides to give you some trouble.")
}

/// `Rowdy.executeScript` (scripts/all/Rowdy.java:14-28), as the aggro and the start script: the player told, then
/// the NPC's yell, which `npcYell` sets on an event of its own (Functions.java:1858-1864).
fn rowdy(world: &mut GameWorld, n: NpcId, victim: MobRef) -> Result<(), Fault> {
    let p = player_victim(victim, "Rowdy's script")?;
    let line = if world.npc(n).id == ROWDY_GUARD {
        rowdy_spotted(world, p)?;
        "Hey you, are you looking for trouble?"
    } else {
        actions::message(world, p, "A boisterous looking slave looks like he wants to give you some trouble.")?;
        "Oi You! Are you looking at me?"
    };
    yell(world, n, victim, line, "Rowdy's script")
}

/// The `CombatSideEffectScript`s, on every hit on a player: `PlayerPoisonScript` draws first in its chain
/// (PlayerPoisonScript.java:25-26), `NpcPoisonPlayerScript` last (NpcPoisonPlayerScript.java:20-27).
pub fn side_effects(world: &mut GameWorld, hitter: MobRef, target: MobRef) -> Result<(), Fault> {
    let MobRef::Player(tp) = target else { return Ok(()) };
    match hitter {
        MobRef::Player(hp) => {
            let s = stream(world, &purpose::PLAYER_POISON_SCRIPT, hitter);
            let roll = 1 + world.streams.next_int_below(s, 4)?;
            if roll == 1 && !world.player(hp).duel.active && wears_poisoned(world, hp)? && !world.antidote_protected(tp)
            {
                world.player_mut(tp).mob.poison_damage = 48;
                poison::start(world, target);
            }
        }
        MobRef::Npc(n) => {
            if world.antidote_protected(tp) {
                return Ok(());
            }
            let id = world.npc(n).id;
            let poisoner = named(world, n, "poison") || id == DUNGEON_SPIDER || id == TRIBESMAN || id == JUNGLE_SAVAGE;
            if !poisoner {
                return Ok(());
            }
            let s = stream(world, &purpose::NPC_POISON_PLAYER_SCRIPT, hitter);
            if world.streams.next_int_below(s, 100)? >= 90 {
                // Poison.npcData, 38 for any NPC it leaves out (constants/Poison.java:13-19).
                world.player_mut(tp).mob.poison_damage =
                    if matches!(id, POISON_SPIDER | TRIBESMAN | JUNGLE_SAVAGE) { 68 } else { 38 };
                poison::start(world, target);
            }
        }
    }
    Ok(())
}

/// The `CombatScript`s: only `TutorialIslandRat`, whose rat, once its victim is at 3 hits or fewer, deals itself all
/// its hits (TutorialIslandRat.java:10-27, `Mob.damage`).
pub fn on_hit(world: &mut GameWorld, attacker: MobRef, victim: MobRef) -> Result<(), Fault> {
    if let MobRef::Npc(rat) = attacker
        && world.npc(rat).id == RAT_TUTORIAL
        && hits(world, victim) <= 3
    {
        let all = world.npc(rat).level[super::HITS];
        damage_npc(world, rat, all)?;
    }
    Ok(())
}

/// `PlayerPoisonScript.shouldExecute` past its roll (PlayerPoisonScript.java:30-52): anything worn named poisoned.
fn wears_poisoned(world: &GameWorld, p: PlayerId) -> Result<bool, Fault> {
    let player = world.player(p);
    let poisoned = |id: i32| {
        Ok::<bool, Fault>(to_lower_case(gear::def(world, id)?.name.as_deref().unwrap_or("")).contains("poisoned"))
    };
    if world.config.custom.want_equipment_tab {
        for i in player.equipment.iter().flatten() {
            if poisoned(i.id())? {
                return Ok(true);
            }
        }
        return Ok(false);
    }
    for i in player.inventory.iter() {
        if poisoned(i.id())? && i.wielded() {
            return Ok(true);
        }
    }
    Ok(false)
}

pub fn poisoned_weapon(world: &GameWorld, p: PlayerId) -> bool {
    POISONED_WEAPONS.iter().any(|&id| gear::equipped(world, p, id))
}
