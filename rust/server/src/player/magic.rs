//! Spells (`fastrsc.server.player.Magic` and `Spells`): upstream's `SpellHandler`
//! (net/rsc/handlers/SpellHandler.java) for the custom client: casts on oneself (the teleports, Bones to Bananas,
//! Charge), on a player or an NPC (the combat spells, the stat curses, Crumble Undead, Iban Blast, the god spells),
//! on an inventory item (the enchantments, the talismans' curses, alchemy, Superheat), on a ground item
//! (Telekinetic Grab), on scenery (the orbs) and on the ground; a cast on a boundary is refused with upstream's
//! line. Each hands its trigger to the plugin seam where upstream does: `SpellNpc`, `SpellPlayer`, `SpellInv`,
//! `SpellLoc`. Spell failure draws on (`spell-fail`, caster), damage on (`magic-damage`, caster).
//!
//! The link of a taker to the player an item left is the store's, which this engine keeps none of.

use super::packets::Cx;
use super::player_events::{add_charge, cache_int};
use super::{experience, interactions, items};
use crate::action::walk_to_action::{Arrival, Type};
use crate::action::{actions, following, reach};
use crate::combat::{self, projectiles};
use crate::content::{Datum, ItemSource, Trigger, TriggerKind};
use crate::event::{Body, Dedup, EventId, GameEvent, WorldEvent};
use crate::fault::Fault;
use crate::model::mob::ChatLine;
use crate::model::npc::Interaction;
use crate::model::player::duel::NO_MAGIC;
use crate::model::player::{CacheValue, ItemRef};
use crate::model::{GameWorld, ItemId, MobRef, NpcId, ObjectId, PlayerId};
use crate::npc::npc_ai;
use crate::persist::game_log_row::Table;
use crate::protocol::inbound::{self, Op};
use crate::protocol::outbound::TeleBubble;
use crate::view::{self, view_updater};
use fastrsc_java::string as jstr;
use fastrsc_world::defs::{RuneCost, SmeltingDef, SpellDef};
use fastrsc_world::spawn::SceneryLoc;
use std::rc::Rc;

/// `Constants.spellMap` (Constants.java:232-281): the client's spell index to `Spells`.
const SPELLS: [&str; 48] = [
    "WIND_STRIKE",
    "CONFUSE",
    "WATER_STRIKE",
    "ENCHANT_LVL1_AMULET",
    "EARTH_STRIKE",
    "WEAKEN",
    "FIRE_STRIKE",
    "BONES_TO_BANANAS",
    "WIND_BOLT",
    "CURSE",
    "LOW_LEVEL_ALCHEMY",
    "WATER_BOLT",
    "VARROCK_TELEPORT",
    "ENCHANT_LVL2_AMULET",
    "EARTH_BOLT",
    "LUMBRIDGE_TELEPORT",
    "TELEKINETIC_GRAB",
    "FIRE_BOLT",
    "FALADOR_TELEPORT",
    "CRUMBLE_UNDEAD",
    "WIND_BLAST",
    "SUPERHEAT_ITEM",
    "CAMELOT_TELEPORT",
    "WATER_BLAST",
    "ENCHANT_LVL3_AMULET",
    "IBAN_BLAST",
    "ARDOUGNE_TELEPORT",
    "EARTH_BLAST",
    "HIGH_LEVEL_ALCHEMY",
    "CHARGE_WATER_ORB",
    "ENCHANT_LVL4_AMULET",
    "WATCHTOWER_TELEPORT",
    "FIRE_BLAST",
    "CLAWS_OF_GUTHIX",
    "SARADOMIN_STRIKE",
    "FLAMES_OF_ZAMORAK",
    "CHARGE_EARTH_ORB",
    "WIND_WAVE",
    "CHARGE_FIRE_ORB",
    "WATER_WAVE",
    "CHARGE_AIR_ORB",
    "VULNERABILITY",
    "ENCHANT_LVL5_AMULET",
    "EARTH_WAVE",
    "ENFEEBLE",
    "FIRE_WAVE",
    "STUN",
    "CHARGE",
];

/// `SpellDamages.modernMagicProjectiles` (SpellDamages.java:76-125), the same against a player and an NPC, by spell
/// index; -1 for a spell it has none for.
fn modern_damage(spell_index: i32) -> f64 {
    const IDS: [i32; 16] = [0, 2, 4, 6, 8, 11, 14, 17, 20, 23, 27, 32, 37, 39, 43, 45];
    const MAX: [f64; 16] = [1.0, 2.0, 3.0, 4.0, 4.5, 5.0, 5.5, 6.0, 6.5, 7.0, 7.5, 8.0, 8.5, 9.0, 9.5, 10.0];
    IDS.iter().position(|&id| id == spell_index).map_or(-1.0, |i| MAX[i])
}

const WIND_STRIKE: i32 = 0;
const CONFUSE: i32 = 1;
const WATER_STRIKE: i32 = 2;
const ENCHANT_LVL1_AMULET: i32 = 3;
const EARTH_STRIKE: i32 = 4;
const WEAKEN: i32 = 5;
const FIRE_STRIKE: i32 = 6;
const BONES_TO_BANANAS: i32 = 7;
const CURSE: i32 = 9;
const LOW_LEVEL_ALCHEMY: i32 = 10;
const VARROCK_TELEPORT: i32 = 12;
const ENCHANT_LVL2_AMULET: i32 = 13;
const LUMBRIDGE_TELEPORT: i32 = 15;
const TELEKINETIC_GRAB: i32 = 16;
const FALADOR_TELEPORT: i32 = 18;
const CRUMBLE_UNDEAD: i32 = 19;
const SUPERHEAT_ITEM: i32 = 21;
const CAMELOT_TELEPORT: i32 = 22;
const ENCHANT_LVL3_AMULET: i32 = 24;
const IBAN_BLAST: i32 = 25;
const ARDOUGNE_TELEPORT: i32 = 26;
const HIGH_LEVEL_ALCHEMY: i32 = 28;
const CHARGE_WATER_ORB: i32 = 29;
const ENCHANT_LVL4_AMULET: i32 = 30;
const WATCHTOWER_TELEPORT: i32 = 31;
const FIRE_BLAST: i32 = 32;
const CLAWS_OF_GUTHIX: i32 = 33;
const SARADOMIN_STRIKE: i32 = 34;
const FLAMES_OF_ZAMORAK: i32 = 35;
const CHARGE_EARTH_ORB: i32 = 36;
const CHARGE_FIRE_ORB: i32 = 38;
const CHARGE_AIR_ORB: i32 = 40;
const VULNERABILITY: i32 = 41;
const ENCHANT_LVL5_AMULET: i32 = 42;
const ENFEEBLE: i32 = 44;
const STUN: i32 = 46;
const CHARGE: i32 = 47;
/// What the chaos gauntlets of Family Crest add to a bolt's maximum, as Jagex's, a
/// deliberate deviation (design §2, U204).
pub const CHAOS_BOLT_BONUS: f64 = 1.5;

const ATTACK: usize = 0;
const DEFENSE: usize = 1;
const STRENGTH: usize = 2;
const HITS: usize = 3;
const PRAYER: usize = 5;
const MAGIC: usize = 6;
const SMITHING: usize = 13;
/// `KillType.MAGIC`.
const KILL_MAGIC: i32 = 1;
/// `Constants.CRUMBLE_UNDEAD_MAX`, and Iban Blast's (CombatFormula.java:96-100).
const CRUMBLE_UNDEAD_MAX: f64 = 8.0;
const IBAN_BLAST_MAX: f64 = 15.0;
/// `Quests.UNDERGROUND_PASS`.
const UNDERGROUND_PASS: i32 = 41;

/// `ItemId`: the runes the elemental staves stand in for, and the staves (SpellHandler.java:65-70).
const FIRE_RUNE: i32 = 31;
const WATER_RUNE: i32 = 32;
const AIR_RUNE: i32 = 33;
const EARTH_RUNE: i32 = 34;
const FIRE_STAVES: [i32; 3] = [197, 615, 682];
const WATER_STAVES: [i32; 3] = [102, 616, 683];
const AIR_STAVES: [i32; 3] = [101, 617, 684];
const EARTH_STAVES: [i32; 3] = [103, 618, 685];
const MAGIC_CAPE: i32 = 1382;
const SMITHING_CAPE: i32 = 1383;
const STAFF_OF_ZAMORAK: i32 = 1216;
const STAFF_OF_GUTHIX: i32 = 1217;
const STAFF_OF_SARADOMIN: i32 = 1218;
const STAFF_OF_IBAN: i32 = 1000;
const GAUNTLETS_OF_CHAOS: i32 = 701;
/// `Gauntlets.CHAOS`, the `famcrest_gauntlets` value of the chaos gauntlets.
const GAUNTLETS_CHAOS: i32 = 2;
/// `ItemId.ZAMORAK_CAPE`, `SARADOMIN_CAPE`, `GUTHIX_CAPE`.
const GOD_CAPES: [i32; 3] = [1213, 1214, 1215];
const COINS: i32 = 10;
const BONES: i32 = 20;
const BANANA: i32 = 249;
const COAL: i32 = 155;
const COPPER_ORE: i32 = 150;
const IRON_ORE: i32 = 151;
const TIN_ORE: i32 = 202;
const ANA_IN_A_BARREL: i32 = 1039;
const KARAMJA_RUM: i32 = 318;
const PLAGUE_SAMPLE: i32 = 812;
/// `ItemSmeltingDef` 9999: iron ore without the coal for steel smelts into iron (SpellHandler.java:1117-1119).
const IRON_SMELT_WITHOUT_COAL: i32 = 9999;

/// Per enchantment tier, the jewellery it takes, in its switch's order, and what each becomes
/// (SpellHandler.java:816-1030).
const ENCHANT_FROM: [&[i32]; 5] =
    [&[302, 1504, 284, 1321], &[303, 1505, 285], &[304, 1506, 286], &[305, 1507, 287], &[610, 543]];
const ENCHANT_TO: [&[i32]; 5] =
    [&[314, 1509, 1314, 1320], &[315, 1510, 1315], &[316, 1511, 1316], &[317, 1512, 1317], &[522, 0]];
const ENCHANT_TYPE: [&[&str]; 5] = [
    &["amulet", "crown", "ring", "ring"],
    &["amulet", "crown", "ring"],
    &["amulet", "crown", "ring"],
    &["amulet", "crown", "ring"],
    &["amulet", ""],
];
const ENCHANT_GEM: [&str; 5] = ["sapphire", "emerald", "ruby", "diamond", "dragonstone"];

/// `buffTalisman`'s talismans, in order; the cursed and enfeebled ones follow the air ones' ids in it
/// (SpellHandler.java:853-907).
const TALISMANS: [i32; 12] = [1300, 1301, 1302, 1303, 1304, 1305, 1306, 1307, 1308, 1309, 1310, 1311];
const CURSED_AIR_TALISMAN: i32 = 1386;
const ENFEEBLED_AIR_TALISMAN: i32 = 1398;

/// `handleChargeOrb`'s obelisks and orbs (SpellHandler.java:1934-1990).
const AIR_OBELISK: i32 = 303;
const WATER_OBELISK: i32 = 300;
const EARTH_OBELISK: i32 = 304;
const FIRE_OBELISK: i32 = 301;
const AIR_ORB: i32 = 626;
const WATER_ORB: i32 = 613;
const EARTH_ORB: i32 = 627;
const FIRE_ORB: i32 = 612;

/// What Telekinetic Grab refuses with "I can't use telekinetic grab on this object" (SpellHandler.java:1181-1206).
const UNGRABBABLE: [i32; 20] =
    [1289, 1156, 991, 992, 993, 994, 1003, 1213, 1214, 1215, 746, 727, 728, 729, 730, 725, 723, 557, 539, 27];
/// The Legends Quest's carved-rock gems, as {id, x, y}, which no grab takes (SpellHandler.java:1218-1226).
const LEGENDS_GEMS: [[i32; 3]; 7] = [
    [894, 471, 3722],
    [163, 474, 3730],
    [162, 471, 3734],
    [161, 466, 3739],
    [164, 460, 3737],
    [892, 464, 3730],
    [893, 469, 3728],
];
const PRESENT: i32 = 980;
const A_BLUE_WIZARDS_HAT: i32 = 1264;
const GERTRUDES_CAT: i32 = 1093;
const PUMPKIN: i32 = 422;

/// `NpcId`.
const DELRITH: i32 = 35;
const LUCIEN_EDGE: i32 = 364;
const CHRONOZON: i32 = 315;
/// `Quests.TEMPLE_OF_IKOV`, `ItemId.PENDANT_OF_ARMADYL`.
const TEMPLE_OF_IKOV: i32 = 27;
const PENDANT_OF_ARMADYL: i32 = 726;
const SALARIN_THE_TWISTED: i32 = 567;
const KOLODIONS_AND_BATTLE_MAGES: [i32; 8] = [713, 757, 758, 759, 760, 789, 790, 791];
/// The NPCs a player may cast at, unattackable as they are, while fighting them (SpellHandler.java:1398-1411).
const FIGHT_BACK: [i32; 10] = [245, 246, 247, 288, 363, 362, 689, 688, 691, 682];

/// The objects the god spells and Charge show where they land (SpellHandler.java:643-662).
const CLAWS_OBJECT: i32 = 1142;
const SARADOMIN_OBJECT: i32 = 1031;
const FLAMES_OBJECT: i32 = 1036;
const CHARGE_OBJECT: i32 = 1147;

/// Six minutes of the charge, in milliseconds of the authentic clock, unscaled (SpellHandler.java:751-752).
const CHARGE_MS: i32 = 6 * 60000;

/// The streams' purposes (rng-streams §6).
const SPELL_FAIL: &str = "spell-fail";
const MAGIC_DAMAGE: &str = "magic-damage";
const CAPE_MAGIC: &str = "cape-magic";
const CAPE_SMITHING: &str = "cape-smithing";

/// A spell's definition and its place in the image's spells.
type Spell = (i32, SpellDef);

fn message(world: &mut GameWorld, p: PlayerId, text: &str) -> Result<(), Fault> {
    items::message(world, p, text)
}

fn quest(world: &mut GameWorld, p: PlayerId, text: &str) -> Result<(), Fault> {
    items::quest_message(world, p, text)
}

fn dispatch(world: &mut GameWorld, kind: TriggerKind, p: PlayerId, data: &[Datum]) -> Result<bool, Fault> {
    world.dispatch(&Trigger { kind, player: p, data })
}

fn name(spell: &SpellDef) -> Result<&str, Fault> {
    spell.name.as_deref().ok_or_else(Fault::null_pointer)
}

fn item_name(world: &GameWorld, id: i32) -> Result<String, Fault> {
    items::def(world, id).ok_or_else(Fault::null_pointer)?.name.clone().ok_or_else(Fault::null_pointer)
}

fn stream(world: &mut GameWorld, purpose: &'static str, p: PlayerId) -> crate::rng::StreamId {
    let hash = world.player(p).username_hash;
    world.streams.stream(purpose, hash)
}

fn at(world: &GameWorld, m: MobRef) -> (i32, i32) {
    (world.mob(m).x, world.mob(m).y)
}

/// An event of the player's, never a duplicate, run in its turn.
fn player_event(world: &mut GameWorld, p: PlayerId, name: &str, ticks: i64, body: Box<dyn Body>) {
    let hash = world.player(p).username_hash;
    let event = GameEvent::new(Some(MobRef::Player(p)), name, Dedup::AllowMultiple, ticks, body).of_player(hash);
    world.add_event(event);
}

/// `GameWorld.free(p, 0)`: the player freed unless it owns a script, which is content's to count; none without it.
fn free(world: &mut GameWorld, p: PlayerId) {
    world.player_mut(p).mob.busy = false;
}

/// `SpellHandler.process` (SpellHandler.java:240-554): the spell index first in every packet, then its target as
/// `PayloadCustomParser` reads it (PayloadCustomParser.java:684-740). The other clients' branch (:261-438) checks
/// the spell inside each case, which differs only for a boundary, never checked (:369-380).
pub fn handle(world: &mut GameWorld, p: PlayerId, b: &inbound::Spell, _cx: &mut Cx<'_>) -> Result<(), Fault> {
    let opcode = b.op;
    let spell_index = b.spell;
    let me = world.player(p);
    if (me.mob.busy && !me.mob.in_combat()) || me.ranging() {
        return Ok(());
    }
    if !can_cast(world, p)? {
        return Ok(());
    }
    // No changing the inventory by magic behind a trade's or a duel's screens (SpellHandler.java:253-257).
    let me = world.player(p);
    if opcode == Op::CastOnInventoryItem && (me.trade.active || (me.duel.active && !me.mob.in_combat())) {
        return Ok(());
    }
    actions::reset_all_except_dueling(world, p)?;
    let checks_first = world.player(p).profile.spell_checks_first;
    // The other clients' branch looks the player up before the spell's checks, so an index past the list throws
    // first (SpellHandler.java:284-285, World.java:263-265).
    if opcode == Op::PlayerCastPvp && !checks_first {
        interactions::player_at(world, b.target_index)?;
    }
    if opcode == Op::CastOnBoundary && !checks_first {
        return message(world, p, "@or1@This type of spell is not yet implemented.");
    }
    let Some(spell) = sanity_checks(world, p, spell_index, opcode)? else { return Ok(()) };
    if !success_check(world, p, &spell.1)? {
        return Ok(());
    }
    let coord = || b.target_coord.ok_or_else(Fault::null_pointer);
    match opcode {
        Op::CastOnSelf => {
            // The boost spells are no index of spellMap, so a custom client never casts one.
            if spell.1.r#type == 0 {
                return teleport(world, p, &spell.1, spell_index);
            }
            ground_cast(world, p, &spell.1, spell_index)
        }
        Op::PlayerCastPvp => {
            if spell.1.r#type == 1 || spell.1.r#type == 2 {
                // World.getPlayer: an index past the list throws (SpellHandler.java:466, World.java:263-265).
                let Some(target) = interactions::player_at(world, b.target_index)? else {
                    return actions::reset_path(world, p);
                };
                if check_cast_on_player(world, p, target, spell_index)? {
                    return Ok(());
                }
                mob_cast(world, p, MobRef::Player(target), spell_index)?;
            }
            Ok(())
        }
        Op::CastOnNpc => {
            if spell.1.r#type == 2 {
                let Some(n) = interactions::npc(world, b.target_index) else {
                    return actions::reset_path(world, p);
                };
                if check_cast_on_npc(world, p, n, &spell.1)? {
                    return Ok(());
                }
                mob_cast(world, p, MobRef::Npc(n), spell_index)?;
            }
            Ok(())
        }
        Op::CastOnInventoryItem => item_cast(world, p, &spell, spell_index, b.target_index),
        Op::CastOnBoundary => message(world, p, "@or1@This type of spell is not yet implemented."),
        Op::CastOnScenery => {
            let c = coord()?;
            scenery_cast(world, p, &spell, spell_index, c.x, c.y)
        }
        Op::CastOnGroundItem => {
            let c = coord()?;
            ground_item_cast(world, p, &spell.1, spell_index, c.x, c.y, b.target_index)
        }
        Op::CastOnLand => ground_cast(world, p, &spell.1, spell_index),
        op => Err(Fault::illegal_state(format!("not a spell opcode: {}", op.name()))),
    }
}

/// `canCast` (SpellHandler.java:91-100): `castTimer` (Player.java:841-844).
fn can_cast(world: &mut GameWorld, p: PlayerId) -> Result<bool, Fault> {
    let between = i64::from(world.config.game.milliseconds_between_casts);
    let hold = if world.config.retro.rapid_cast_spells { 0 } else { between };
    let since = world.wall_time().wrapping_sub(world.player(p).last_spell_cast);
    if since > hold {
        return Ok(true);
    }
    // getSpellWait (Player.java:1571-1573).
    let wait = ((between.wrapping_sub(since) as f64 / 1000.0) as i32).max(1);
    message(world, p, &format!("You need to wait {wait} seconds before you can cast another spell"))?;
    actions::reset_path(world, p)?;
    Ok(false)
}

/// `EntityHandler.getSpellDef(Spells)` (EntityHandler.java:1039-1050): the first definition whose name, without
/// dashes and brackets and with spaces as underscores, is the spell's. A client index outside `spellMap` gives
/// upstream a null spell, on which this lookup throws. A retro book's spell ([`inbound::Spell::RETRO`]) is cast only
/// on a world that defines it, which is not modelled; elsewhere it has no definition, and the cast stops there
/// (SpellHandler.java:189-194).
fn spell_def(world: &GameWorld, spell_index: i32) -> Result<Option<Spell>, Fault> {
    let retro = spell_index.wrapping_sub(inbound::Spell::RETRO);
    if retro >= 0 && (retro as usize) < inbound::Spell::RETRO_SPELLS.len() {
        let spells_name = inbound::Spell::RETRO_SPELLS[retro as usize];
        if spell_def_named(world, spells_name)?.is_some() {
            return Err(Fault::not_built(format!("a retro book's spell, {spells_name}, is not modelled")));
        }
        return Ok(None);
    }
    if spell_index < 0 || spell_index as usize >= SPELLS.len() {
        // getSpellDef calls toString() on the null enum such an index maps to (EntityHandler.java:1044): the
        // packet's handler fails and the player is asked to leave (PayloadProcessorManager.java:166-168).
        return Err(Fault::null_pointer());
    }
    spell_def_named(world, SPELLS[spell_index as usize])
}

/// `Spells.spellDef`: `EntityHandler.getSpellDef(Spells)` (EntityHandler.java:1039-1050) by the `Spells` constant's
/// name; none for none.
pub fn spell_def_named(world: &GameWorld, spells_name: &str) -> Result<Option<Spell>, Fault> {
    for (i, d) in world.image.definitions.spells.iter().enumerate() {
        let plain: String = name(d)?.chars().filter(|c| !matches!(c, '-' | '(' | ')')).collect();
        if jstr::equals_ignore_case(&plain.replace(' ', "_"), spells_name) {
            return Ok(Some((i as i32, d.clone())));
        }
    }
    Ok(None)
}

/// `spellSanityChecks` (SpellHandler.java:189-226).
fn sanity_checks(world: &mut GameWorld, p: PlayerId, spell_index: i32, opcode: Op) -> Result<Option<Spell>, Fault> {
    let Some(spell) = spell_def(world, spell_index)? else { return Ok(None) };
    if spell.1.members && !world.config.game.member_world {
        message(world, p, "You need to login to a members world to use this spell")?;
        actions::reset_path(world, p)?;
        return Ok(None);
    }
    if world.config.retro.divided_good_evil {
        return Err(Fault::not_built("good and evil magic are not modelled"));
    }
    if world.player(p).level[MAGIC] < spell.1.req_level {
        message(world, p, "Your magic ability is not high enough for this spell.")?;
        actions::reset_path(world, p)?;
        return Ok(None);
    }
    if opcode == Op::CastOnSelf && spell.1.r#type == 0 && !can_teleport(world, p, spell_index)? {
        return Ok(None);
    }
    // In a duel only the opponent may be cast on (SpellHandler.java:219-223).
    if opcode != Op::PlayerCastPvp && world.player(p).duel.active {
        message(world, p, "You can't do that during a duel!")?;
        return Ok(None);
    }
    Ok(Some(spell))
}

/// `spellSuccessCheck` (SpellHandler.java:228-238), `Formulae.castSpell` (Formulae.java:209-229): a failure locks
/// casting for twenty seconds of game time.
fn success_check(world: &mut GameWorld, p: PlayerId, spell: &SpellDef) -> Result<bool, Fault> {
    if cast_spell(world, p, spell)? {
        return Ok(true);
    }
    message(world, p, "The spell fails! You may try again in 20 seconds")?;
    items::play_sound(world, p, "spellfail")?;
    world.player_mut(p).last_spell_cast = world.wall_time().wrapping_add(world.scaled_game_ms(20000));
    actions::reset_path(world, p)?;
    Ok(false)
}

fn cast_spell(world: &mut GameWorld, p: PlayerId, spell: &SpellDef) -> Result<bool, Fault> {
    let level_diff = world.player(p).level[MAGIC].wrapping_sub(spell.req_level);
    let magic_equip = items::magic_points(world, p)?;
    if magic_equip >= 30 && level_diff >= 5
        || magic_equip >= 25 && level_diff >= 6
        || magic_equip >= 20 && level_diff >= 7
        || magic_equip >= 15 && level_diff >= 8
        || magic_equip >= 10 && level_diff >= 9
    {
        return Ok(true);
    }
    if level_diff < 0 {
        return Ok(false);
    }
    if level_diff >= 10 {
        return Ok(true);
    }
    // DataConversions.random(0, (levelDiff + 2) * 2).
    let s = stream(world, SPELL_FAIL, p);
    Ok(world.streams.next_int_below(s, (level_diff + 2) * 2 + 1)? != 0)
}

/// What `checkSpellRunes` answers.
enum Runes {
    /// The magic cape spares the runes.
    Spared,
    Take(Vec<RuneCost>),
    /// Its line sent.
    Missing,
}

/// `checkSpellRunes` (SpellHandler.java:110-151): the runes to take in the order upstream's `HashSet` of them
/// iterates; a rune an elemental staff worn stands in for is not among them.
fn check_spell_runes(
    world: &mut GameWorld,
    p: PlayerId,
    spell: &SpellDef,
    roll_magic_cape: bool,
) -> Result<Runes, Fault> {
    if roll_magic_cape && combat::cape(world, p, MAGIC_CAPE, CAPE_MAGIC, 10)? {
        message(world, p, "You manage to cast the spell without using any runes")?;
        return Ok(Runes::Spared);
    }
    let mut consume = Vec::new();
    for e in spell.required_runes.as_ref().ok_or_else(Fault::null_pointer)? {
        if staff_worn(world, p, e.rune) {
            continue;
        }
        if count_unnoted(world, p, e.rune) < e.count {
            message(world, p, "You don't have all the reagents you need for this spell")?;
            return Ok(Runes::Missing);
        }
        consume.push(e.clone());
    }
    // HashSet<SimpleEntry<rune, count>> of default capacity: by (rune ^ count) & 15, then insertion order.
    consume.sort_by_key(|e| bucket(e.rune ^ e.count));
    Ok(Runes::Take(consume))
}

fn bucket(h: i32) -> i32 {
    (h ^ ((h as u32) >> 16) as i32) & 15
}

/// `Spells.checkAndRemoveRunes`: `checkAndRemoveRunes(player, spell, magicCapeActivated)` (SpellHandler.java:
/// 158-177): no `cape_activated` may roll the cape, false checks again without it, true takes nothing. False when
/// the runes are short, its message sent.
pub fn check_and_remove_runes(
    world: &mut GameWorld,
    p: PlayerId,
    spell: &SpellDef,
    cape_activated: Option<bool>,
) -> Result<bool, Fault> {
    if cape_activated != Some(true) {
        match check_spell_runes(world, p, spell, cape_activated.is_none())? {
            Runes::Missing => return Ok(false),
            Runes::Spared => {}
            Runes::Take(runes) => {
                for r in runes {
                    // Counted by checkSpellRunes; upstream reads none of the removals (SpellHandler.java:165).
                    let _ = items::carried_remove(world, p, r.rune, r.count, false, true)?;
                }
            }
        }
    }
    Ok(true)
}

fn staff_worn(world: &GameWorld, p: PlayerId, rune: i32) -> bool {
    let staves: &[i32] = match rune {
        FIRE_RUNE => &FIRE_STAVES,
        WATER_RUNE => &WATER_STAVES,
        AIR_RUNE => &AIR_STAVES,
        EARTH_RUNE => &EARTH_STAVES,
        _ => &[],
    };
    staves.iter().any(|&staff| items::has_equipped(world, p, staff))
}

/// `Inventory.countId(id)`: the unnoted items of the id (Inventory.java:589-605).
fn count_unnoted(world: &GameWorld, p: PlayerId, id: i32) -> i32 {
    items::count_id(world.player(p), id, false)
}

/// `Spells.finalizeSpell`: `finalizeSpell(player, spell, message, giveExp)` (SpellHandler.java:628-641): the sound,
/// the line (none for no message, the default for an empty one), the experience, and the cast timer from now.
pub fn finalize_spell(
    world: &mut GameWorld,
    p: PlayerId,
    spell: &SpellDef,
    line: Option<&str>,
    give_exp: bool,
) -> Result<(), Fault> {
    items::play_sound(world, p, "spellok")?;
    if let Some(line) = line {
        quest(world, p, if jstr::trim(line).is_empty() { "Cast spell successfully" } else { line })?;
    }
    if give_exp {
        experience::award(world, p, MAGIC, spell.exp, true, false)?;
    }
    world.player_mut(p).last_spell_cast = world.wall_time();
    Ok(())
}

/// `Point.inMageArena` (Point.java:422-424).
fn in_mage_arena(world: &GameWorld, m: MobRef) -> bool {
    let (x, y) = at(world, m);
    (217..=239).contains(&x) && (119..=141).contains(&y)
}

/// `Cache.getInt` of a `_casts` key.
fn casts(world: &GameWorld, p: PlayerId, key: &str) -> Result<i32, Fault> {
    cache_int(world.player(p), key)
}

fn learnt(world: &GameWorld, p: PlayerId, spell_name: &str) -> Result<bool, Fault> {
    let key = format!("{spell_name}_casts");
    Ok(world.player(p).cache.contains_key(&key) && casts(world, p, &key)? >= 100)
}

/// `handleGroundCast` (SpellHandler.java:702-758): Bones to Bananas and Charge; any other spell does nothing.
fn ground_cast(world: &mut GameWorld, p: PlayerId, spell: &SpellDef, spell_index: i32) -> Result<(), Fault> {
    if spell_index == BONES_TO_BANANAS {
        bones_to_bananas(world, p, spell)
    } else if spell_index == CHARGE {
        charge(world, p, spell)
    } else {
        Ok(())
    }
}

/// Bones to Bananas (SpellHandler.java:704-723): the runes go first, then each unnoted bone, the last first, a
/// banana for it.
fn bones_to_bananas(world: &mut GameWorld, p: PlayerId, spell: &SpellDef) -> Result<(), Fault> {
    if !check_and_remove_runes(world, p, spell, None)? {
        return Ok(());
    }
    let bone_count = count_unnoted(world, p, BONES);
    if bone_count == 0 {
        return message(world, p, "You aren't holding any bones!");
    }
    for _ in 0..bone_count {
        let last = items::last_index_by_id(world.player(p), BONES, false);
        let bone = slot(world, p, last)?;
        items::inventory_remove_whole(world, p, &bone, true)?;
        let _ = items::inventory_add(world, p, BANANA, 1, false, true)?;
    }
    finalize_spell(world, p, spell, Some(""), true)
}

/// `inventory.get(index)`: an index outside it throws.
fn slot(world: &GameWorld, p: PlayerId, index: i32) -> Result<ItemRef, Fault> {
    let inventory = &world.player(p).inventory;
    match usize::try_from(index) {
        Ok(i) => Ok(inventory.get(i)?.clone()),
        Err(_) => {
            Err(Fault::index_out_of_bounds(format!("Index {index} out of bounds for length {}", inventory.len())))
        }
    }
}

/// Charge (SpellHandler.java:725-757): outside the Mage Arena only once a god spell is learnt and none is half
/// learnt; not where an object stands; six minutes of charge.
fn charge(world: &mut GameWorld, p: PlayerId, spell: &SpellDef) -> Result<(), Fault> {
    if !in_mage_arena(world, MobRef::Player(p)) {
        let mut none = true;
        let mut half_learnt = false;
        for g in ["Flames of Zamorak", "Saradomin strike", "Claws of Guthix"] {
            if world.player(p).cache.contains_key(&format!("{g}_casts")) {
                none = false;
                half_learnt |= !learnt(world, p, g)?;
            }
        }
        if none || half_learnt {
            return message(world, p, "this spell can only be used in the mage arena");
        }
    }
    let (x, y) = at(world, MobRef::Player(p));
    if object_in_view(world, p, x, y).is_some() {
        return message(world, p, "You can't charge power here, please move to a different area");
    }
    if !check_and_remove_runes(world, p, spell, None)? {
        return Ok(());
    }
    message(world, p, "@gre@You feel charged with magic power")?;
    add_charge(world, p, i64::from(CHARGE_MS));
    // Cache.store(String, long): the int widens (Cache.java:74-76).
    world.player_mut(p).cache.put("charge_remaining", CacheValue::Long(i64::from(CHARGE_MS)));
    god_spell_object(world, p, MobRef::Player(p), CHARGE)?;
    finalize_spell(world, p, spell, Some(""), true)
}

/// `ViewArea.getGameObject(location)` (ViewArea.java:36-43): the first object in view on the tile but a boundary.
fn object_in_view(world: &GameWorld, p: PlayerId, x: i32, y: i32) -> Option<ObjectId> {
    view::object_in_view(world, MobRef::Player(p), x, y, false, 0)
}

/// An event that stops and runs its one action.
struct Once<F>(F);

impl<F: FnMut(&mut GameWorld) -> Result<(), Fault> + 'static> Body for Once<F> {
    fn run(&mut self, id: EventId, world: &mut GameWorld) -> Result<(), Fault> {
        world.stop_event(id);
        (self.0)(world)
    }
}

/// `canTeleport` (SpellHandler.java:1819-1853): not from past level 20 of the wilderness, the Fisher King's realm,
/// under the Grand Tree or the moderators' room, nor holding Ana; Ardougne and Watchtower only once learnt. Ana's
/// refusal is Jagex's, a deliberate deviation (design §2, U105): her second line two ticks after the first, both
/// game messages, the player busy between, so a cast then has no answer. The wilderness refusal's two lines come in
/// one tick.
fn can_teleport(world: &mut GameWorld, p: PlayerId, spell_index: i32) -> Result<bool, Fault> {
    let mut can = true;
    let me = world.player(p);
    let mod_room = in_mod_room(world, p);
    let blocked = npc_ai::wilderness_level(me.mob.x, me.mob.y) >= 20
        || in_fisher_king_realm(world, p)
        || me.in_bounds(410, 158, 422, 170)
        || (mod_room && !me.is_admin());
    let ardougne = !me.cache.contains_key("ardougne_scroll") && spell_index == ARDOUGNE_TELEPORT;
    let watchtower = !me.cache.contains_key("watchtower_scroll") && spell_index == WATCHTOWER_TELEPORT;
    if blocked {
        message(world, p, "A mysterious force blocks your teleport spell!")?;
        message(world, p, "You can't use teleport after level 20 wilderness")?;
        can = false;
    } else if count_unnoted(world, p, ANA_IN_A_BARREL) > 0 {
        message(world, p, "You can't teleport while holding Ana,")?;
        world.player_mut(p).mob.busy = true;
        // A player's event counts down first in the tick it is added, after the packets (PlayerTick.processTick),
        // so a countdown of 3 runs two ticks on.
        let body = Once(move |w: &mut GameWorld| {
            message(w, p, "It's just too difficult to concentrate.")?;
            free(w, p);
            Ok(())
        });
        player_event(world, p, "Ana's teleport refusal", 3, Box::new(body));
        can = false;
    } else if ardougne {
        message(world, p, "You don't know how to cast this spell yet")?;
        message(world, p, "You need to do the plague city quest")?;
        can = false;
    } else if watchtower {
        message(world, p, "You cannot cast this spell")?;
        message(world, p, "You need to finish the watchtower quest first")?;
        can = false;
    }
    if mod_room {
        can = false;
    }
    Ok(can)
}

/// `Point.isInFisherKingRealm` (Point.java:360-366).
fn in_fisher_king_realm(world: &GameWorld, p: PlayerId) -> bool {
    let me = world.player(p);
    me.in_bounds(388, 4, 427, 40)
        || me.in_bounds(484, 4, 523, 40)
        || me.in_bounds(411, 976, 519, 984)
        || me.in_bounds(411, 1920, 518, 1925)
        || me.in_bounds(511, 976, 519, 984)
        || me.in_bounds(511, 1920, 518, 1925)
}

/// `Point.inModRoom` (Point.java:264-266).
fn in_mod_room(world: &GameWorld, p: PlayerId) -> bool {
    world.player(p).in_bounds(64, 1639, 80, 1643)
}

/// `handleTeleport` (SpellHandler.java:1855-1897): the runes; Karamja's rum left behind when leaving Karamja or
/// Brimhaven, a plague sample everywhere; the teleport with its bubble.
fn teleport(world: &mut GameWorld, p: PlayerId, spell: &SpellDef, spell_index: i32) -> Result<(), Fault> {
    if !check_and_remove_runes(world, p, spell, None)? {
        return Ok(());
    }
    let karamja = world.player(p).in_bounds(323, 644, 679, 908);
    if karamja || world.player(p).in_bounds(435, 644, 477, 709) {
        while count_unnoted(world, p, KARAMJA_RUM) > 0 {
            let _ = items::carried_remove(world, p, KARAMJA_RUM, 1, false, true)?;
        }
    }
    if karamja && carries(world, p, KARAMJA_RUM) {
        let _ = items::carried_remove(world, p, KARAMJA_RUM, 1, false, true)?;
    }
    if carries(world, p, PLAGUE_SAMPLE) {
        message(world, p, "the plague sample is too delicate...")?;
        message(world, p, "it disintegrates in the crossing")?;
        while count_unnoted(world, p, PLAGUE_SAMPLE) > 0 {
            let _ = items::carried_remove(world, p, PLAGUE_SAMPLE, 1, false, true)?;
        }
    }
    let to = match spell_index {
        VARROCK_TELEPORT => Some((120, 504)),
        LUMBRIDGE_TELEPORT => Some((120, 648)),
        FALADOR_TELEPORT => Some((312, 552)),
        CAMELOT_TELEPORT => Some((456, 456)),
        ARDOUGNE_TELEPORT => Some((588, 621)),
        WATCHTOWER_TELEPORT => Some((493, 3525)),
        _ => None,
    };
    if let Some((x, y)) = to {
        super::walking::teleport(world, p, x, y, true)?;
    }
    finalize_spell(world, p, spell, None, true)
}

/// `CarriedItems.hasCatalogID(id)`: an unnoted one in the inventory, else, on a tab world, worn
/// (CarriedItems.java:46-64).
fn carries(world: &GameWorld, p: PlayerId, id: i32) -> bool {
    if count_unnoted(world, p, id) > 0 {
        return true;
    }
    world.config.custom.want_equipment_tab && items::equipment_slot_of(world.player(p), id) != -1
}

/// `CAST_ON_INVENTORY_ITEM` (SpellHandler.java:490-517): an item spell, or with runecraft Curse and Enfeeble, on the
/// slot's item; a note does nothing; the plugins may take it (`SpellInv`, with the slot, the item's id and the
/// spell's `Spells` name), else `handleItemCast` (SpellHandler.java:760-814), then a worn item is taken off.
fn item_cast(world: &mut GameWorld, p: PlayerId, spell: &Spell, spell_index: i32, inv_index: i32) -> Result<(), Fault> {
    let runecraft = world.config.custom.want_runecraft;
    let (_, spell) = spell;
    if spell.r#type != 3 && !(runecraft && (spell_index == CURSE || spell_index == ENFEEBLE)) {
        return Ok(());
    }
    let item = usize::try_from(inv_index).ok().and_then(|i| world.player(p).inventory.get(i).ok().cloned());
    let Some(item) = item else { return actions::reset_path(world, p) };
    if item.noted() {
        return message(world, p, "Nothing interesting happens");
    }
    let data = [Datum::Int(inv_index), Datum::Int(item.id()), Datum::Text(SPELLS[spell_index as usize].to_string())];
    if dispatch(world, TriggerKind::SpellInv, p, &data)? {
        return Ok(());
    }
    match spell_index {
        ENCHANT_LVL1_AMULET => enchant(world, p, &item, spell, 0)?,
        CURSE | ENFEEBLE => buff_talisman(world, p, &item, spell)?,
        LOW_LEVEL_ALCHEMY => alchemy(world, p, &item, spell, 0.4)?,
        ENCHANT_LVL2_AMULET => enchant(world, p, &item, spell, 1)?,
        SUPERHEAT_ITEM => superheat(world, p, &item, spell)?,
        ENCHANT_LVL3_AMULET => enchant(world, p, &item, spell, 2)?,
        HIGH_LEVEL_ALCHEMY => alchemy(world, p, &item, spell, 0.6)?,
        ENCHANT_LVL4_AMULET => enchant(world, p, &item, spell, 3)?,
        ENCHANT_LVL5_AMULET => enchant(world, p, &item, spell, 4)?,
        _ => {}
    }
    // SpellHandler.java:811-813: a worn item the cast leaves is taken off, the client told; one the cast took is no
    // longer equipped, so unequipItem refuses it (Equipment.java:167-170).
    if item.wielded() {
        let from = if world.config.custom.want_equipment_tab { ItemSource::Equipment } else { ItemSource::Inventory };
        let _ = items::unequip(world, p, &item, from, true, false)?;
    }
    Ok(())
}

fn holds(world: &GameWorld, p: PlayerId, item: &ItemRef) -> bool {
    world.player(p).inventory.index_of(item).is_some()
}

/// `enchantTier*Jewelry` (SpellHandler.java:816-1030): the tier's amulet, or on a tab world its crown and rings
/// too; the runes, then that very item for its enchanted one. The dragonstone tier checks the item before the runes
/// as the others do, and makes nothing it names of a ring (item 0).
fn enchant(world: &mut GameWorld, p: PlayerId, item: &ItemRef, spell: &SpellDef, tier: usize) -> Result<(), Fault> {
    let tab = world.config.custom.want_equipment_tab;
    let which = ENCHANT_FROM[tier].iter().enumerate().position(|(i, &from)| item.id() == from && (i == 0 || tab));
    let Some(which) = which else {
        let what = match (tier, tab) {
            (0, true) => " rings/amulets or opal rings",
            (_, true) => "rings and amulets",
            (_, false) => "amulets",
        };
        let line = format!("This spell can only be used on unenchanted {} {what}", ENCHANT_GEM[tier]);
        return quest(world, p, &line);
    };
    if !check_and_remove_runes(world, p, spell, None)? {
        return Ok(());
    }
    if !holds(world, p, item) {
        return Ok(());
    }
    items::inventory_remove_whole(world, p, item, true)?;
    let _ = items::inventory_add(world, p, ENCHANT_TO[tier][which], 1, false, true)?;
    let line = format!("You succesfully enchant the {}", ENCHANT_TYPE[tier][which]);
    finalize_spell(world, p, spell, Some(&line), true)
}

/// `buffTalisman` (SpellHandler.java:853-907): a talisman, the runes, then the last unnoted talisman of its kind
/// cursed or enfeebled.
fn buff_talisman(world: &mut GameWorld, p: PlayerId, item: &ItemRef, spell: &SpellDef) -> Result<(), Fault> {
    let talisman_index = TALISMANS.iter().position(|&t| item.id() == t);
    let Some(talisman_index) = talisman_index.filter(|_| !item.noted()) else {
        return message(world, p, "Nothing interesting happens");
    };
    if !check_and_remove_runes(world, p, spell, None)? {
        return Ok(());
    }
    let last = items::last_index_by_id(world.player(p), item.id(), false);
    if last == -1 {
        return Ok(());
    }
    let talisman = slot(world, p, last)?;
    let spell_name = name(spell)?;
    let becomes = if jstr::equals_ignore_case(spell_name, "curse") {
        CURSED_AIR_TALISMAN + talisman_index as i32
    } else if jstr::equals_ignore_case(spell_name, "enfeeble") {
        ENFEEBLED_AIR_TALISMAN + talisman_index as i32
    } else {
        return Ok(());
    };
    items::inventory_remove_whole(world, p, &talisman, true)?;
    let _ = items::inventory_add(world, p, becomes, 1, false, true)?;
    let line = format!("You successfully cast {spell_name} on the {}", item_name(world, talisman.id())?);
    finalize_spell(world, p, spell, Some(&line), true)
}

/// `lowLevelAlchemy` and `highLevelAlchemy` (SpellHandler.java:1032-1108): not coins or notes; the runes; Ana keeps
/// her barrel and the caster the experience; else the item's whole amount taken from the last of its id and coins
/// for `share` of its price each.
fn alchemy(world: &mut GameWorld, p: PlayerId, item: &ItemRef, spell: &SpellDef, share: f64) -> Result<(), Fault> {
    if item.id() == COINS {
        return quest(world, p, "That's already made of gold!");
    }
    if world.config.custom.want_openpk_points {
        return Err(Fault::not_built("OpenPK points' alchemy exceptions are not modelled"));
    }
    if item.noted() {
        return message(world, p, "You can't alch noted items");
    }
    if !check_and_remove_runes(world, p, spell, None)? {
        return Ok(());
    }
    if item.id() == ANA_IN_A_BARREL {
        message(world, p, "@gre@Ana: Don't you start casting spells on me!")?;
        return finalize_spell(world, p, spell, None, true);
    }
    if !items::carried_remove(world, p, item.id(), item.amount(), false, true)? {
        return Ok(());
    }
    // The amount as the removal left it on the item cast at.
    let price = items::def(world, item.id()).ok_or_else(Fault::null_pointer)?.default_price;
    let value = (f64::from(price) * share * f64::from(item.amount())) as i32;
    // Upstream reads no answer here either (SpellHandler.java:1066, :1105).
    let _ = items::inventory_add(world, p, COINS, value, false, true)?;
    finalize_spell(world, p, spell, Some("Alchemy spell successful"), true)
}

/// `superheatItem` (SpellHandler.java:1110-1160): an ore but coal; its smelt's other ores carried (iron without the
/// coal for steel smelts as iron), the smithing level; the runes; then the ore, each other ore (half the coal with
/// the smithing cape) for the bar and its smithing experience.
fn superheat(world: &mut GameWorld, p: PlayerId, item: &ItemRef, spell: &SpellDef) -> Result<(), Fault> {
    let image = world.image.clone();
    let smelting = &image.definitions.item_smelting;
    let found: Option<&SmeltingDef> = smelting.get(&item.id());
    let Some(mut def) = found.filter(|_| item.id() != COAL) else {
        return quest(world, p, "This spell can only be used on ore");
    };
    let lower = |world: &GameWorld, id: i32| item_name(world, id).map(|n| jstr::to_lower_case(&n));
    for req in def.req_ores.as_ref().ok_or_else(Fault::null_pointer)? {
        if count_unnoted(world, p, req.ore_id) < req.amount {
            if item.id() == IRON_ORE {
                def = smelting.get(&IRON_SMELT_WITHOUT_COAL).ok_or_else(Fault::null_pointer)?;
                break;
            }
            if item.id() == TIN_ORE || item.id() == COPPER_ORE {
                let other = if item.id() == TIN_ORE { "copper" } else { "tin" };
                return quest(world, p, &format!("You also need some {other} to make bronze"));
            }
            let line = format!(
                "You need {} heaps of {} to smelt {}",
                req.amount,
                lower(world, req.ore_id)?,
                lower(world, item.id())?.replace("ore", "")
            );
            return quest(world, p, &line);
        }
    }
    if world.player(p).level[SMITHING] < def.required_lvl {
        let line = format!(
            "You need to be at least level-{} smithing to smelt {}",
            def.required_lvl,
            lower(world, def.bar_id)?.replace("bar", "")
        );
        return quest(world, p, &line);
    }
    if !check_and_remove_runes(world, p, spell, None)? {
        return Ok(());
    }
    if !holds(world, p, item) {
        return Ok(());
    }
    items::inventory_remove_whole(world, p, item, true)?;
    for req in def.req_ores.as_ref().ok_or_else(Fault::null_pointer)? {
        let mut to_use = req.amount;
        if req.ore_id == COAL && combat::cape(world, p, SMITHING_CAPE, CAPE_SMITHING, 25)? {
            to_use = req.amount / 2;
            message(world, p, "You heat the ore using half the usual amount of coal")?;
        }
        for _ in 0..to_use {
            // Counted above (SpellHandler.java:1153).
            let _ = items::carried_remove(world, p, req.ore_id, 1, false, true)?;
        }
    }
    let bar = jstr::to_lower_case(&item_name(world, def.bar_id)?.replace("bar", ""));
    quest(world, p, &format!("You make a bar of {bar}"))?;
    let _ = items::inventory_add(world, p, def.bar_id, 1, false, true)?;
    experience::award(world, p, SMITHING, def.exp, true, false)?;
    finalize_spell(world, p, spell, None, true)
}

/// `CAST_ON_SCENERY` (SpellHandler.java:522-536): the object in view on the tile; the plugins may take it
/// (`SpellLoc`, with the object and the spell's definition), else `handleChargeOrb` (SpellHandler.java:1934-1990).
fn scenery_cast(
    world: &mut GameWorld,
    p: PlayerId,
    spell: &Spell,
    spell_index: i32,
    x: i32,
    y: i32,
) -> Result<(), Fault> {
    let Some(object) = object_in_view(world, p, x, y) else { return Ok(()) };
    if dispatch(world, TriggerKind::SpellLoc, p, &[Datum::Object(object), Datum::Spell(spell.0)])? {
        return Ok(());
    }
    let (obelisk, orb, element) = match spell_index {
        CHARGE_AIR_ORB => (AIR_OBELISK, AIR_ORB, "air"),
        CHARGE_WATER_ORB => (WATER_OBELISK, WATER_ORB, "water"),
        CHARGE_EARTH_ORB => (EARTH_OBELISK, EARTH_ORB, "earth"),
        CHARGE_FIRE_ORB => (FIRE_OBELISK, FIRE_ORB, "fire"),
        _ => return Ok(()),
    };
    if world.scenery_changes.get(object).id() != obelisk {
        return quest(world, p, &format!("This spell can only be used on {element} obelisks"));
    }
    if !check_and_remove_runes(world, p, &spell.1, None)? {
        return Ok(());
    }
    // Upstream reads no answer here either (SpellHandler.java:1984).
    let _ = items::inventory_add(world, p, orb, 1, false, true)?;
    items::play_sound(world, p, "spellok")?;
    quest(world, p, "You succesfully charge the orb")?;
    experience::award(world, p, MAGIC, spell.1.exp, true, false)?;
    world.player_mut(p).last_spell_cast = world.wall_time();
    Ok(())
}

/// `CAST_ON_GROUND_ITEM` (SpellHandler.java:537-545) and `handleItemCast` on a ground item (SpellHandler.java:
/// 1162-1333): the item in view; a walk to within four tiles of it, where the spell is tried if the item is still
/// there and in sight. Only Telekinetic Grab acts.
fn ground_item_cast(
    world: &mut GameWorld,
    p: PlayerId,
    spell: &SpellDef,
    spell_index: i32,
    x: i32,
    y: i32,
    item_id: i32,
) -> Result<(), Fault> {
    let Some(g) = view::visible_ground_item(world, MobRef::Player(p), Some(p), item_id, x, y)? else {
        return Ok(());
    };
    let item = world.ground.get(g);
    let (ix, iy, id) = (item.x, item.y, item.id);
    let spell = spell.clone();
    let action = world.walk_to_item(
        Arrival::Point { x: ix, y: iy, radius: 4 },
        g,
        Box::new(move |w, player| {
            actions::reset_path(w, player)?;
            if !can_cast(w, player)?
                || view::visible_ground_item(w, MobRef::Player(player), Some(player), id, ix, iy)?.is_none()
                || w.ground.get(g).removed
            {
                return Ok(());
            }
            let (px, py) = at(w, MobRef::Player(player));
            if !reach::path(w, px, py, ix, iy)? {
                quest(w, player, "I can't see the object from here")?;
                return actions::reset_path(w, player);
            }
            actions::reset_all_except_dueling(w, player)?;
            if spell_index == TELEKINETIC_GRAB {
                telekinetic_grab(w, player, &spell, g)?;
            }
            Ok(())
        }),
    );
    world.set_walk_to_action(p, Some(action));
    Ok(())
}

/// Telekinetic Grab (SpellHandler.java:1176-1330).
fn telekinetic_grab(world: &mut GameWorld, p: PlayerId, spell: &SpellDef, g: ItemId) -> Result<(), Fault> {
    if view_updater::item_invisible_to(world, world.ground.get(g), Some(world.player(p)))? {
        return Ok(());
    }
    let item = world.ground.get(g);
    let (id, x, y, amount, noted) = (item.id, item.x, item.y, item.amount, item.noted);
    if LEGENDS_GEMS.iter().any(|gem| id == gem[0] && x == gem[1] && y == gem[2]) {
        return Ok(());
    }
    if id == PRESENT {
        return Ok(());
    }
    if UNGRABBABLE.contains(&id) {
        return quest(world, p, "I can't use telekinetic grab on this object");
    }
    if (490..=500).contains(&x) && (1408..=1415).contains(&y) {
        return message(world, p, "You can't cast this spell within the vicinity of the party hall");
    }
    if (x == 490 || x == 495) && (y == 3520 || y == 3525) {
        return quest(world, p, "I can't see the object from here");
    }
    if id == A_BLUE_WIZARDS_HAT {
        return message(world, p, "The spell fizzles as the magical hat resists your spell.");
    }
    if id == GERTRUDES_CAT {
        return message(world, p, "I can't use telekinetic grab on the cat");
    }
    if id == ANA_IN_A_BARREL {
        return message(world, p, "I can't use telekinetic grab on Ana");
    }
    if id == COINS && x == 358 && y == 3626 {
        return message(world, p, "The coins turn to dust in your inventory...");
    }
    if (97..=106).contains(&x) && (1428..=1440).contains(&y) {
        return message(world, p, "Telekinetic grab cannot be used in here");
    }
    if world.config.events.mice_to_meet_you_event
        && (114..=115).contains(&x)
        && (532..=535).contains(&y)
        && id == PUMPKIN
    {
        // SpellHandler.java:1273-1278. The delay(3) between the lines waits for nothing: the walk's action runs on
        // the game thread, which has no plugin task to pause (Functions.java:160-166, PluginTask.java:28-30).
        message(world, p, "A strange power prevents you from telegrabbing the pumpkin.")?;
        return message(world, p, "@yel@Death: Do NOT cast magic on my belongings!!");
    }
    let me = world.player(p);
    let belongs = item.belongs_to(world, me);
    let iron = (1..=4).contains(&me.iron_man);
    if npc_ai::in_wilderness(x, y) && !belongs && item.player_kill && iron {
        return message(world, p, "You're an Ironman, so you can't loot items from players.");
    }
    if !belongs && iron {
        return message(world, p, "You're an Ironman, so you can't take items that other players have dropped.");
    }
    if !belongs && item.transfer_ironman {
        return message(world, p, "That belongs to a Transfer Ironman player.");
    }
    // SpellHandler.java:1299-1303.
    if items::is_cert(id) && me.cache.contains_key("cert_optout") && item.owner != 0 && !belongs {
        return message(world, p, "You have opted out of taking certs that other players have dropped.");
    }
    if item.removed {
        return Ok(());
    }
    if !check_and_remove_runes(world, p, spell, None)? {
        return Ok(());
    }
    crate::feed::FeedRecorder::with(world, |feed, world| feed.bubble(world, p, x, y, true));
    let (px, py) = at(world, MobRef::Player(p));
    actions::send(world, p, TeleBubble { grab: true, dx: x - px, dy: y - py })?;
    for other in view::players_in_view(world, px, py) {
        let (ox, oy) = at(world, MobRef::Player(other));
        actions::send(world, other, TeleBubble { grab: true, dx: x - ox, dy: y - oy })?;
    }
    world.unregister_item(g);
    finalize_spell(world, p, spell, Some("Spell successful"), true)?;
    let line = format!(
        "{} telegrabbed {} x{amount} from ({x}, {y}) while standing at ({px}, {py})",
        world.player(p).username,
        item_name(world, id)?
    );
    world.game_log(Table::GenericLogs, Some(p), None, &[&line]);
    // Upstream reads no answer here either (SpellHandler.java:1328).
    let _ = items::inventory_add(world, p, id, amount, noted, true)?;
    world.took(p, g);
    Ok(())
}

/// Lucien's refusal's event: his second line, then the caster's two.
struct LucienRefusal {
    p: PlayerId,
    n: NpcId,
    step: i32,
}

impl Body for LucienRefusal {
    fn run(&mut self, id: EventId, world: &mut GameWorld) -> Result<(), Fault> {
        let (p, n) = (self.p, self.n);
        let step = self.step;
        self.step += 1;
        match step {
            0 => {
                if !world.npc(n).mob.removed {
                    world.npc_mut(n).mob.chat =
                        Some(ChatLine::said("I am your friend".to_string(), Some(MobRef::Player(p))));
                }
                world.events.set_delay_ticks(id, 3);
                Ok(())
            }
            1 => {
                message(world, p, "You decide you don't want to attack Lucien really")?;
                world.events.set_delay_ticks(id, 2);
                Ok(())
            }
            _ => {
                world.stop_event(id);
                message(world, p, "He is your friend")?;
                free(world, p);
                Ok(())
            }
        }
    }
}

/// Lucien's refusal of a spell from a player without the Pendant of Armadyl, paced as Jagex's server paces it, a
/// deliberate deviation (design §2, U175): the talk's interaction out of combat and his first line, his second
/// three ticks on, "You decide you don't want to attack Lucien really" three after that and "He is your friend" two
/// after that, both game messages; the caster busy until the last, and staying.
fn lucien_refuses(world: &mut GameWorld, p: PlayerId, n: NpcId) {
    if !world.player(p).mob.in_combat() {
        actions::set_interactions(world, n, p, Interaction::NpcTalkTo);
    }
    if !world.npc(n).mob.removed {
        let line = "I'm sure you don't want to attack me really".to_string();
        world.npc_mut(n).mob.chat = Some(ChatLine::said(line, Some(MobRef::Player(p))));
    }
    world.player_mut(p).mob.busy = true;
    // A player's event counts down first in the tick it is added, after the packets (PlayerTick.processTick), so a
    // countdown of 4 runs three ticks on.
    player_event(world, p, "Lucien's refusal", 4, Box::new(LucienRefusal { p, n, step: 0 }));
}

/// `checkCastOnPlayer` (SpellHandler.java:557-575): a duel with no magic refuses; within spell range the walk
/// stops; the plugins may block (`SpellPlayer`, with the target and the spell's name).
fn check_cast_on_player(world: &mut GameWorld, p: PlayerId, target: PlayerId, spell_index: i32) -> Result<bool, Fault> {
    let me = world.player(p);
    if me.duel.active && me.duel.options[NO_MAGIC] {
        message(world, p, "Magic cannot be used during this duel!")?;
        return Ok(true);
    }
    if me.mob.within_range_of(&world.player(target).mob, world.config.game.spell_range_distance) {
        actions::reset_path(world, p)?;
    }
    let data = [Datum::Player(target), Datum::Text(SPELLS[spell_index as usize].to_string())];
    dispatch(world, TriggerKind::SpellPlayer, p, &data)
}

/// `checkCastOnNpc` (SpellHandler.java:577-622): Delrith turns the spell away, and Lucien after Temple of Ikov or
/// without the pendant; within spell range the walk stops; the interaction is set and the plugins may block.
fn check_cast_on_npc(world: &mut GameWorld, p: PlayerId, n: NpcId, spell: &SpellDef) -> Result<bool, Fault> {
    let id = world.npc(n).id;
    if id == DELRITH {
        message(world, p, "Delrith can not be attacked without the Silverlight sword")?;
        return Ok(true);
    }
    if id == LUCIEN_EDGE {
        let stage = world.player(p).quests().get(&TEMPLE_OF_IKOV).copied().unwrap_or(0);
        if stage == -1 || stage == -2 {
            message(world, p, "You have already completed this quest")?;
            return Ok(true);
        }
        if !items::has_equipped(world, p, PENDANT_OF_ARMADYL) {
            lucien_refuses(world, p, n);
            return Ok(true);
        }
    }
    if world.player(p).mob.within_range_of(&world.npc(n).mob, world.config.game.spell_range_distance) {
        actions::reset_path(world, p)?;
    }
    let spell_name = name(spell)?;
    if id == CHRONOZON && spell_name.contains("blast") {
        // Family Crest: each element's blast marked for Chronozon's death (SpellHandler.java:607-616).
        message(world, p, "chronozon weakens")?;
        let element = jstr::to_lower_case(spell_name.split(' ').next().unwrap_or(""));
        world.player_mut(p).mob.attributes.put(format!("chronoz_{element}"), Rc::new(true));
    }
    actions::set_interactions(world, n, p, Interaction::NpcCastSpell);
    dispatch(world, TriggerKind::SpellNpc, p, &[Datum::Npc(n)])
}

/// `handleMobCast` (SpellHandler.java:1335-1812): a clear shot; at a player in a PvP zone, neither side within its
/// reattack immunity; then a walk to within four tiles with the shot open, where the spell is cast: the dragons
/// breathe, the runes go, the spell's own effect lands.
fn mob_cast(world: &mut GameWorld, p: PlayerId, target: MobRef, spell_index: i32) -> Result<(), Fault> {
    // In a duel, a player other than the opponent is passed over (SpellHandler.java:1336-1341).
    if world.player(p).duel.active
        && let MobRef::Player(other) = target
    {
        let recipient = world.player(p).duel.recipient.ok_or_else(Fault::null_pointer)?;
        let theirs = jstr::to_lower_case(&world.player(recipient).username);
        if theirs != jstr::to_lower_case(&world.player(other).username) {
            return Ok(());
        }
    }
    let (px, py) = at(world, MobRef::Player(p));
    let (tx, ty) = at(world, target);
    if !reach::path(world, px, py, tx, ty)? {
        quest(world, p, "I can't get a clear shot from here")?;
        return actions::reset_path(world, p);
    }
    if let MobRef::Player(other) = target {
        let pk_zone = npc_ai::wilderness_level(px, py) > 0 || world.config.retro.uses_pk_mode;
        if pk_zone && !world.can_be_reattacked(other) {
            actions::reset_path(world, p)?;
            // The caster's own attack timer goes with it (Mob.java:1141-1143).
            world.player_mut(p).mob.ran_away_timer = 0;
            return Ok(());
        }
        if pk_zone && !world.can_be_reattacked(p) {
            return actions::reset_path(world, p);
        }
    }
    let me = world.player(p);
    if !me.mob.within_range_of(world.mob(target), world.config.game.spell_range_distance) && me.mob.in_combat() {
        return Ok(());
    }
    if world.config.retro.block_use_magic_in_combat && me.mob.in_combat() {
        return message(world, p, "You cannot do that whilst fighting!");
    }
    following::set(world, MobRef::Player(p), target, 1, true, false)?;
    let arrival = Arrival::Mob { mob: target, radius: 4, ignore_projectile_allowed: false, r#type: Type::AttackMagic };
    let action = world.walk_to_action(
        arrival,
        Box::new(move |w, player| {
            let (px, py) = at(w, MobRef::Player(player));
            let (tx, ty) = at(w, target);
            if !reach::path(w, px, py, tx, ty)? {
                quest(w, player, "I can't get a clear shot from here")?;
                return actions::reset_path(w, player);
            }
            following::reset(w, MobRef::Player(player))?;
            actions::reset_path(w, player)?;
            let spell = spell_def(w, spell_index)?;
            if !can_cast(w, player)? || combat::hits(w, target) <= 0 {
                return actions::reset_path(w, player);
            }
            if !interactions::check_attack(w, player, target, true)? {
                let MobRef::Npc(n) = target else { return actions::reset_path(w, player) };
                let fighting_back = w.player(player).mob.in_combat() && FIGHT_BACK.contains(&w.npc(n).id);
                if !fighting_back {
                    message(w, player, "I can't attack that")?;
                    return actions::reset_path(w, player);
                }
            }
            let (_, spell) = spell.ok_or_else(Fault::null_pointer)?;
            let cape_activated = match check_spell_runes(w, player, &spell, true)? {
                Runes::Missing => return actions::reset_path(w, player),
                Runes::Spared => true,
                Runes::Take(_) => false,
            };
            let mut chase = true;
            if let MobRef::Npc(n) = target {
                combat::breathe_at_shooter(w, player, n)?;
                if KOLODIONS_AND_BATTLE_MAGES.contains(&w.npc(n).id) && in_mage_arena(w, MobRef::Player(player)) {
                    // The arena's own fight reads the mark (SpellHandler.java:1458-1463).
                    chase = false;
                    w.player_mut(player).mob.attributes.put("maged_kolodion".to_string(), Rc::new(true));
                }
            }
            actions::reset_all_except_dueling(w, player)?;
            cast(w, player, target, spell_index, &spell, cape_activated, chase)
        }),
    );
    world.set_walk_to_action(p, Some(action));
    Ok(())
}

/// The spell's own part of the cast (SpellHandler.java:1471-1810).
fn cast(
    world: &mut GameWorld,
    p: PlayerId,
    target: MobRef,
    spell_index: i32,
    spell: &SpellDef,
    cape_activated: bool,
    chase: bool,
) -> Result<(), Fault> {
    match spell_index {
        CONFUSE | WEAKEN | CURSE | VULNERABILITY | ENFEEBLE | STUN => {
            stat_curse(world, p, target, spell_index, spell, cape_activated, chase)
        }
        CRUMBLE_UNDEAD => crumble_undead(world, p, target, spell, cape_activated, chase),
        IBAN_BLAST => iban_blast(world, p, target, spell, cape_activated, chase),
        CLAWS_OF_GUTHIX | SARADOMIN_STRIKE | FLAMES_OF_ZAMORAK => {
            god_spell(world, p, target, spell_index, spell, cape_activated, chase)
        }
        _ => {
            if !check_and_remove_runes(world, p, spell, Some(cape_activated))? {
                return Ok(());
            }
            if let MobRef::Npc(n) = target
                && world.npc(n).id == SALARIN_THE_TWISTED
                && matches!(spell_index, WIND_STRIKE | WATER_STRIKE | EARTH_STRIKE | FIRE_STRIKE)
            {
                return salarin_strike(world, p, n, spell_index);
            }
            let mut max = modern_damage(spell_index);
            // The chaos gauntlets of Family Crest add to a bolt (SpellHandler.java:1795-1800).
            if items::has_equipped(world, p, GAUNTLETS_OF_CHAOS)
                && cache_int(world.player(p), "famcrest_gauntlets")? == GAUNTLETS_CHAOS
                && name(spell)?.contains("bolt")
            {
                max += CHAOS_BOLT_BONUS;
            }
            let damage = spell_damage(world, p, spell_index, max)?;
            combat::cast_debug(world, p, name(spell)?, damage, target)?;
            projectiles::fire(world, MobRef::Player(p), target, damage, 1, chase, Dedup::OnePerMob)?;
            world.player_mut(p).mob.kill_type = KILL_MAGIC;
            finalize_spell(world, p, spell, Some(""), true)
        }
    }
}

/// A strike at Salarin the Twisted (SpellHandler.java:1743-1790): a fixed first hit, his shout, then a second of
/// U[0, n) a tick later on the caster's own tick, drawn now; the cast timer set with no sound and no experience.
fn salarin_strike(world: &mut GameWorld, p: PlayerId, n: NpcId, spell_index: i32) -> Result<(), Fault> {
    let (first_damage, bound) = match spell_index {
        FIRE_STRIKE => (12, 5),
        EARTH_STRIKE => (11, 4),
        WATER_STRIKE => (10, 3),
        _ => (9, 2),
    };
    let s = stream(world, MAGIC_DAMAGE, p);
    let second = world.streams.next_int_below(s, bound)?;
    world.npc_mut(n).mob.chat = Some(ChatLine::said("Aaarrgh my head".to_string(), Some(MobRef::Player(p))));
    projectiles::fire(world, MobRef::Player(p), MobRef::Npc(n), first_damage, 1, true, Dedup::OnePerMob)?;
    // A MiniEvent of the caster's, one tick of milliseconds (MiniEvent.java:12-14).
    let body = SalarinStrike { p, n, second };
    player_event(world, p, "Salarin the Twisted Strike", 1, Box::new(body));
    quest(world, p, "Cast spell successfully")?;
    world.player_mut(p).last_spell_cast = world.wall_time();
    Ok(())
}

struct SalarinStrike {
    p: PlayerId,
    n: NpcId,
    second: i32,
}

impl Body for SalarinStrike {
    fn run(&mut self, id: EventId, world: &mut GameWorld) -> Result<(), Fault> {
        let npc = world.npc_mut(self.n);
        npc.level[HITS] = 0.max(npc.level[HITS].wrapping_sub(self.second));
        npc.mob.damage_update = self.second;
        if npc.level[HITS] <= 0 {
            combat::kill(world, MobRef::Npc(self.n), Some(MobRef::Player(self.p)))?;
        }
        world.stop_event(id);
        Ok(())
    }
}

/// `Skills.getSkill(stat).getLongName().toLowerCase()` for the combat stats a curse lowers.
const SKILL_NAMES: [&str; 3] = ["attack", "defense", "strength"];

/// The stat curses (SpellHandler.java:1548-1608): the stat lowered by a twentieth or a tenth, rounded up, fixed as
/// the spell is cast and set as it lands; refused while the stat is down already.
fn stat_curse(
    world: &mut GameWorld,
    p: PlayerId,
    target: MobRef,
    spell_index: i32,
    spell: &SpellDef,
    cape_activated: bool,
    chase: bool,
) -> Result<(), Fault> {
    let (lowers_by, stat, line) = match spell_index {
        CONFUSE => (0.05, ATTACK, "Your attack has been reduced by a confuse spell!"),
        WEAKEN => (0.05, STRENGTH, "Your strength has been reduced by a weaken spell!"),
        CURSE => (0.05, DEFENSE, "Your defense has been reduced by a curse spell!"),
        VULNERABILITY => (0.10, DEFENSE, "Your defense has been reduced by a vulnerability spell!"),
        ENFEEBLE => (0.10, STRENGTH, "Your strength has been reduced by an enfeeble spell!"),
        _ => (0.10, ATTACK, "Your attack has been reduced by a stun spell!"),
    };
    let level = combat::level(world, target, stat);
    let lower_by = (f64::from(level) * lowers_by).ceil() as i32;
    let new_stat = level.wrapping_sub(lower_by);
    if level < max_level(world, target, stat) {
        return quest(world, p, &format!("Your opponent already has weakened {}", SKILL_NAMES[stat]));
    }
    if !check_and_remove_runes(world, p, spell, Some(cape_activated))? {
        return Ok(());
    }
    let effect = Box::new(move |w: &mut GameWorld| {
        set_level(w, target, stat, new_stat)?;
        if let MobRef::Player(victim) = target {
            message(w, victim, line)?;
        }
        Ok(())
    });
    projectiles::fire_effect(world, p, target, "CustomProjectileEvent (stat curse)", 1, chase, effect)?;
    finalize_spell(world, p, spell, Some(""), true)
}

/// Crumble Undead (SpellHandler.java:1610-1628): not at a player; at a skeleton, zombie or ghost by name; the
/// damage drawn before the runes are checked, so a cast refused for its runes still draws.
fn crumble_undead(
    world: &mut GameWorld,
    p: PlayerId,
    target: MobRef,
    spell: &SpellDef,
    cape_activated: bool,
    chase: bool,
) -> Result<(), Fault> {
    let MobRef::Npc(n) = target else {
        return message(world, p, "You can not use this spell on a Player");
    };
    let npc_name = jstr::to_lower_case(world.npc_def(n).name.as_deref().ok_or_else(Fault::null_pointer)?);
    if !(npc_name.contains("skeleton") || npc_name.contains("zombie") || npc_name.contains("ghost")) {
        return quest(world, p, "This spell can only be used on skeletons, zombies and ghosts");
    }
    let damage = spell_damage(world, p, CRUMBLE_UNDEAD, CRUMBLE_UNDEAD_MAX)?;
    if !check_and_remove_runes(world, p, spell, Some(cape_activated))? {
        return Ok(());
    }
    projectiles::fire(world, MobRef::Player(p), target, damage, 1, chase, Dedup::OnePerMob)?;
    finalize_spell(world, p, spell, Some(""), true)
}

/// Iban Blast (SpellHandler.java:1630-1653): Underground Pass done, the staff of Iban wielded and charged; a charge
/// spent; up to 15 damage, a projectile of Iban's kind.
fn iban_blast(
    world: &mut GameWorld,
    p: PlayerId,
    target: MobRef,
    spell: &SpellDef,
    cape_activated: bool,
    chase: bool,
) -> Result<(), Fault> {
    if world.player(p).quests().get(&UNDERGROUND_PASS).copied().unwrap_or(0) != -1 {
        return message(world, p, "you need to complete underground pass quest to cast this spell");
    }
    if !items::has_equipped(world, p, STAFF_OF_IBAN) {
        return message(world, p, "you need the staff of iban to cast this spell");
    }
    let key = format!("{}_casts", name(spell)?);
    if world.player(p).cache.contains_key(&key) && casts(world, p, &key)? < 1 {
        message(world, p, "you need to recharge the staff of iban")?;
        return message(world, p, "at iban's temple");
    }
    if !check_and_remove_runes(world, p, spell, Some(cape_activated))? {
        return Ok(());
    }
    if world.player(p).cache.contains_key(&key) {
        let left = casts(world, p, &key)?.wrapping_sub(1);
        world.player_mut(p).cache.put(key, CacheValue::Int(left));
    }
    let damage = magic_damage(world, p, IBAN_BLAST_MAX)?;
    projectiles::fire(world, MobRef::Player(p), target, damage, 4, chase, Dedup::OnePerMob)?;
    finalize_spell(world, p, spell, Some(""), true)
}

/// The god spells (SpellHandler.java:1655-1720): the god's staff wielded; outside the Mage Arena only once learnt;
/// in it, each cast counted towards the hundred; the object and drain where nothing stands on the target's tile; 18
/// at most, 25 charged in a god cape.
fn god_spell(
    world: &mut GameWorld,
    p: PlayerId,
    target: MobRef,
    spell_index: i32,
    spell: &SpellDef,
    cape_activated: bool,
    chase: bool,
) -> Result<(), Fault> {
    let (staff, god) = match spell_index {
        CLAWS_OF_GUTHIX => (STAFF_OF_GUTHIX, "guthix"),
        SARADOMIN_STRIKE => (STAFF_OF_SARADOMIN, "saradomin"),
        _ => (STAFF_OF_ZAMORAK, "zamorak"),
    };
    if !items::has_equipped(world, p, staff) {
        return message(world, p, &format!("you must weild the staff of {god} to cast this spell"));
    }
    if world.config.custom.want_openpk_points {
        return Err(Fault::not_built("OpenPK points' god spell levels are not modelled"));
    }
    let spell_name = name(spell)?;
    let key = format!("{spell_name}_casts");
    let me = MobRef::Player(p);
    if !in_mage_arena(world, me) && !learnt(world, p, spell_name)? {
        message(world, p, "this spell can only be used in the mage arena")?;
        let more = if world.player(p).cache.contains_key(&key) {
            100_i32.wrapping_sub(casts(world, p, &key)?).to_string()
        } else {
            "100".to_string()
        };
        let line = format!("You must learn this spell first, you need {more} more casts in the mage arena");
        return message(world, p, &line);
    }
    if !check_and_remove_runes(world, p, spell, Some(cape_activated))? {
        return Ok(());
    }
    if in_mage_arena(world, me) {
        if world.player(p).cache.contains_key(&key) {
            let done = casts(world, p, &key)?;
            world.player_mut(p).cache.put(key.clone(), CacheValue::Int(done.wrapping_add(1)));
            if done == 99 {
                message(world, p, &format!("Well done .. you can now use the {spell_name} outside the arena"))?;
            }
        } else {
            world.player_mut(p).cache.put(key.clone(), CacheValue::Int(1));
        }
    }
    let mut give_exp = true;
    let (tx, ty) = at(world, target);
    if !interactions::scenery_on_tile(world, tx, ty) {
        if world.config.client.want_bugged_claws_xp
            && spell_index == CLAWS_OF_GUTHIX
            && combat::level(world, target, DEFENSE) < max_level(world, target, DEFENSE)
        {
            give_exp = false;
        }
        god_spell_object(world, p, target, spell_index)?;
    }
    let charged = world.player(p).charge_event.is_some() && GOD_CAPES.iter().any(|&c| items::has_equipped(world, p, c));
    let damage = magic_damage(world, p, if charged { 25.0 } else { 18.0 })?;
    projectiles::fire(world, me, target, damage, 1, chase, Dedup::OnePerMob)?;
    finalize_spell(world, p, spell, Some(""), give_exp)
}

/// `godSpellObject` (SpellHandler.java:643-700): the spell's object on the target's tile for two ticks; then, but
/// for Charge, the stat it drains: Claws of Guthix defense and Flames of Zamorak magic by one and a twentieth, only
/// when not drained already (a player told so), Saradomin strike prayer by one always.
fn god_spell_object(world: &mut GameWorld, p: PlayerId, target: MobRef, spell_index: i32) -> Result<(), Fault> {
    let object_id = match spell_index {
        CLAWS_OF_GUTHIX => CLAWS_OBJECT,
        SARADOMIN_STRIKE => SARADOMIN_OBJECT,
        FLAMES_OF_ZAMORAK => FLAMES_OBJECT,
        _ => CHARGE_OBJECT,
    };
    let (x, y) = at(world, target);
    let o = world.register_scenery(SceneryLoc { id: object_id, x, y, direction: 0, r#type: 0 })?;
    // ObjectRemover: a GameTickEvent of two ticks.
    world.add_event(WorldEvent::of("Object Remover", 2, move |w: &mut GameWorld| w.unregister_scenery(o)));
    if spell_index == CHARGE {
        return Ok(());
    }
    let stat = match spell_index {
        CLAWS_OF_GUTHIX => DEFENSE,
        SARADOMIN_STRIKE => PRAYER,
        _ => MAGIC,
    };
    if let MobRef::Npc(n) = target
        && stat != DEFENSE
    {
        if stat == PRAYER {
            // An NPC's prayer, which nothing reads, and whose setLevel resyncs nothing (Skills.java:114-121).
            return Ok(());
        }
        // An NPC's magic is its minimum level over a maximum of 0 (Skills.java:45-47, :330-341): never weakened by
        // that test, set to 0, and only the restoration's resync shows (Skills.java:114-117).
        npc_stat_set(world, n);
        return Ok(());
    }
    let level = combat::level(world, target, stat);
    let lower_by = if stat == PRAYER { 1 } else { 1 + (f64::from(level) * 0.05) as i32 };
    if stat != PRAYER {
        let what = if stat == DEFENSE { ("defense", "defence") } else { ("magic", "magic") };
        if level < max_level(world, target, stat) {
            return quest(world, p, &format!("Your opponent already has weakened {}", what.0));
        }
        if let MobRef::Player(victim) = target {
            message(world, victim, &format!("Your {} has been reduced by the spell!", what.1))?;
        }
    }
    set_level(world, target, stat, level.wrapping_sub(lower_by))
}

/// `world.npcStatSet`: the NPC's restoration resynced.
fn npc_stat_set(world: &mut GameWorld, n: NpcId) {
    let now = world.game_time();
    if let Some(restore) = &mut world.stat_restore {
        restore.resync_stat(&world.npc_arena[n.0 as usize], now);
    }
}

fn max_level(world: &GameWorld, m: MobRef, stat: usize) -> i32 {
    match m {
        MobRef::Player(p) => world.player(p).max_level[stat],
        MobRef::Npc(n) => world.npc(n).max_level[stat],
    }
}

/// `Skills.setLevel(stat, level)` (Skills.java:106-122): a player's sent, an NPC's restoration resynced.
fn set_level(world: &mut GameWorld, m: MobRef, stat: usize, level: i32) -> Result<(), Fault> {
    match m {
        MobRef::Player(p) => experience::set_level(world, p, stat, level, true),
        MobRef::Npc(n) => {
            world.npc_mut(n).level[stat] = level.max(0);
            if stat != HITS {
                npc_stat_set(world, n);
            }
            Ok(())
        }
    }
}

/// `CombatFormula.calculateMagicDamage` (CombatFormula.java:58-62): U[0, floor(max)].
fn magic_damage(world: &mut GameWorld, p: PlayerId, max: f64) -> Result<i32, Fault> {
    let s = stream(world, MAGIC_DAMAGE, p);
    world.streams.next_int_below(s, max.floor() as i32 + 1)
}

/// An elemental spell's or Crumble Undead's damage, one draw on `magic-damage`. A maximum that is a whole number is
/// Jagex's: a real U[0, max + 1/2) floored, U[0, 2 max] halved, so the maximum comes up half as often as each lower
/// value, a deliberate deviation (design §2, U203). A maximum ending in .5 draws U[0, floor(max)], the same either
/// way. Fire blast's maximum comes up as often as the others in Jagex's recordings, as a power of 85 would, so it
/// draws U[0, floor(max)] too.
fn spell_damage(world: &mut GameWorld, p: PlayerId, spell_index: i32, max: f64) -> Result<i32, Fault> {
    let s = stream(world, MAGIC_DAMAGE, p);
    if max == max.floor() && spell_index != FIRE_BLAST {
        return Ok(world.streams.next_int_below(s, (max as i32).wrapping_mul(2).wrapping_add(1))? / 2);
    }
    world.streams.next_int_below(s, max.floor() as i32 + 1)
}
