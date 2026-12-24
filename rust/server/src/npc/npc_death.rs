//! An NPC's death: `Npc.killedBy` (Npc.java:299-384), the kill trigger, the experience split over its damagers
//! (`handleXpDistribution`, :665-786), the drop pass (`dropItems`, :389-470, and `DropTable.rollItem`,
//! content/DropTable.java:139-210) on (`npc-drop`, the NPC), and `Npc.remove`.

use crate::action::actions;
use crate::combat::{gear, npc_name, poison};
use crate::content::{Datum, Trigger, TriggerKind};
use crate::fault::Fault;
use crate::model::npc::{self, Damagers};
use crate::model::player::player::INVENTORY_SIZE;
use crate::model::player::{CacheValue, Player};
use crate::model::{GameWorld, MobRef, NpcId, PlayerId};
use crate::not_built;
use crate::player::experience;
use crate::rng::{StreamId, purpose};
use fastrsc_world::drops::{Accessor, Drop, DropTable, Kind, NpcDrops};

const KING_BLACK_DRAGON: i32 = 477;
/// `Npc.removeHandledInPlugin` (Npc.java:48-59): the plugin removes these, the tutorial rat aside.
const REMOVE_HANDLED_IN_PLUGIN: [i32; 10] = [473, 35, 96, 315, 276, 364, 401, 822, 827, 828];
const RAT_TUTORIAL: i32 = 473;

const COINS: i32 = 10;
const BONES: i32 = 20;
const RAW_CHICKEN: i32 = 133;
const ASHES: i32 = 181;
const BIG_BONES: i32 = 413;
const BAT_BONES: i32 = 604;
const DRAGON_BONES: i32 = 814;
const LIFE_RUNE: i32 = 37;
const UNHOLY_SYMBOL_MOULD: i32 = 1026;
const RING_OF_SPLENDOR: i32 = 1315;
const RING_OF_WEALTH: i32 = 1318;
const RING_OF_AVARICE: i32 = 1319;
const DRAGON_2_HANDED_SWORD: i32 = 1346;
const CROWN_OF_THE_HERBALIST: i32 = 1513;
const CROWN_OF_THE_OCCULT: i32 = 1514;
const OBSERVATORY_QUEST: i32 = 42;
/// `Formulae.isGeneralMeat` (Formulae.java:594-597).
const GENERAL_MEAT: [i32; 5] = [132, 133, 502, 503, 504];
/// `Formulae.unidentifiedHerbs` (Formulae.java:57-73).
const UNIDENTIFIED_HERBS: [i32; 16] = [165, 435, 436, 437, 438, 439, 440, 441, 442, 443, 933, 815, 817, 819, 821, 823];
/// `Skill.RANGED`.
const RANGED: usize = 4;
/// `RING_OF_WEALTH_BOOST_NUMERATOR`, `_DENOMINATOR` (DropTable.java:32-33).
const WEALTH_NUMERATOR: i32 = 1;
const WEALTH_DENOMINATOR: i32 = 128;

/// `NpcDeath.Players.give`: `Items.inventoryAdd`, sent, unless the world was given another.
fn give(world: &mut GameWorld, p: PlayerId, item: Item) -> Result<bool, Fault> {
    match world.give.clone() {
        Some(give) => give(world, p, item.id, item.amount, item.noted),
        None => crate::player::items::inventory_add(world, p, item.id, item.amount, item.noted, true),
    }
}

/// `Npc.killedBy(mob)` (Npc.java:299-384) for a kill in combat.
pub fn killed_by(world: &mut GameWorld, n: NpcId, mob: Option<MobRef>) -> Result<(), Fault> {
    let Some(mob) = mob else {
        // No opponent (poison out of a fight): the NPC is cured and lives on (Npc.java:297-301).
        poison::cure(world, MobRef::Npc(n));
        world.npc_mut(n).death_listeners.clear();
        return Ok(());
    };
    if world.npc(n).mob.killed {
        return Ok(());
    }
    let owner = match mob {
        MobRef::Player(p) => world.online_player(world.player(p).username_hash),
        MobRef::Npc(_) => None,
    };
    // An NPC killer counts only through a related player, which no core NPC has (Npc.java:309-315).
    poison::cure(world, MobRef::Npc(n));
    let (Some(owner), MobRef::Player(killer)) = (owner, mob) else {
        world.npc_mut(n).death_listeners.clear();
        return world.remove_npc(n);
    };
    world.dispatch(&Trigger { kind: TriggerKind::KillNpc, player: owner, data: &[Datum::Npc(n)] })?;
    let id = world.npc(n).id;
    if REMOVE_HANDLED_IN_PLUGIN.contains(&id) {
        if id == RAT_TUTORIAL {
            world.remove_npc(n)?;
        }
        return Ok(());
    }
    world.player_mut(owner).can_range_again = world.tick();
    let blocked = world.tracked_blocked_damage(owner, MobRef::Npc(n));
    if blocked > 0 {
        actions::quest_message(world, owner, &format!("@dcy@Your defense cape blocked {blocked} damage!"))?;
    }
    world.player_mut(owner).last_npc_killed_id = id;
    let loot_owner = xp_distribution(world, n, mob)?;
    let Some(owner) = world.online_player(loot_owner) else {
        // `new Player(world, usernameHash)`: a loot owner who is not in the world, with nothing carried.
        let name = fastrsc_prelogin::usernames::hash_to_username(loot_owner);
        let offline = world.make_player(Player::new(name, loot_owner, world.skills.count(), 0));
        drop_items(world, n, offline)?;
        world.npc_mut(n).death_listeners.clear();
        return world.remove_npc(n);
    };
    actions::sound(world, owner, "victory")?;
    let player = world.player_mut(owner);
    player.npc_kills = player.npc_kills.wrapping_add(1);
    if world.config.kills.npc_kill_logging {
        log_npc_kill(world, n, owner)?;
    }
    let player = world.player(owner);
    let kills = crate::protocol::outbound::NpcKills {
        total: player.npc_kills,
        recent_npc_id: player.last_npc_killed_id,
        recent_kills: player.kills().get(&player.last_npc_killed_id).copied().unwrap_or(0),
    };
    actions::send(world, owner, kills)?;
    drop_items(world, n, owner)?;
    // The killer as it hit, not the loot owner (Npc.java:371-373).
    for listener in world.npc(n).death_listeners.clone() {
        listener(world, killer, n)?;
    }
    world.npc_mut(n).death_listeners.clear();
    world.remove_npc(n)
}

fn log_npc_kill(world: &mut GameWorld, n: NpcId, owner: PlayerId) -> Result<(), Fault> {
    let player = world.player(owner);
    let kills = &world.config.kills;
    if player.cache.contains_key("npc_kc_messages")
        && player.cache_bool("npc_kc_messages", false)
        && kills.npc_kill_messages
    {
        // The list is one string, so the test is a substring's (ServerConfiguration.java:149).
        let named = !kills.npc_kill_messages_filter || kills.npc_kill_messages_npcs.contains(&npc_name(world, n));
        add_npc_kill(world, n, owner, named)
    } else {
        add_npc_kill(world, n, owner, false)
    }
}

/// `Player.addNpcKill` (Player.java:3660-3665).
fn add_npc_kill(world: &mut GameWorld, n: NpcId, p: PlayerId, send_update: bool) -> Result<(), Fault> {
    let id = world.npc(n).id;
    let kills = world.player(p).kills().get(&id).map_or(1, |k| k.wrapping_add(1));
    world.player_mut(p).put_kills(id, kills);
    if send_update {
        let name = npc_name(world, n);
        actions::message(world, p, &format!("Your {name} kill count is: @red@{kills}@whi@."))?;
    }
    Ok(())
}

/// The damagers of a map in its order, each with its damage capped at the definition's hits (`get*DamageInfoBy`)
/// and its hash.
fn damage_infos(damagers: &Damagers, def_hits: i32) -> Vec<(i64, i32, i64)> {
    damagers.iter().map(|(key, v)| (*key, v[0].min(i64::from(def_hits)) as i32, v[1])).collect()
}

/// `handleXpDistribution` (Npc.java:665-786): each melee damager in the world its share by combat style, then the
/// ranged damagers theirs; the loot goes to whoever did the most damage across the three maps in melee, ranged,
/// magic order, the first in `HashMap` order winning a tie, else to the one who finished it off. Returns the loot
/// owner's username hash.
fn xp_distribution(world: &mut GameWorld, n: NpcId, attacker: MobRef) -> Result<i64, Fault> {
    let total_combat_xp = combat_level(world, n).wrapping_mul(2).wrapping_add(20);
    let mut hash_with_most_damage = match attacker {
        MobRef::Player(p) => world.player(p).username_hash,
        MobRef::Npc(_) => 0,
    };
    let mut current_highest_damage = 0;
    if world.config.retro.wants_kill_stealing && attacker.is_player() {
        return Err(Fault::not_built("wants_kill_stealing's experience and loot are not modelled"));
    }
    let def_hits = world.npc_def(n).hits;
    for (key, damage, hash) in damage_infos(&world.npc(n).combat_damagers, def_hits) {
        if damage > current_highest_damage {
            hash_with_most_damage = hash;
            current_highest_damage = damage;
        }
        if let Some(player) = world.online_player(key) {
            let total_xp = ((f64::from(total_combat_xp) / f64::from(def_hits)) * f64::from(damage)) as i32;
            let dist = melee_distribution(world.player(player).combat_style);
            experience::award_split(world, player, &dist, total_xp, true)?;
            world.reset_tracked_damage(player, MobRef::Npc(n));
        }
    }
    for (key, damage, hash) in damage_infos(&world.npc(n).range_damagers, def_hits) {
        if damage > current_highest_damage {
            hash_with_most_damage = hash;
            current_highest_damage = damage;
        }
        if let Some(player) = world.online_player(key) {
            // Four times the melee share, less what each hit already gave where hits give ranged experience.
            let max_total_xp =
                ((f64::from(total_combat_xp.wrapping_mul(4)) / f64::from(def_hits)) * f64::from(damage)) as i32;
            let already_given_xp =
                if world.config.retro.ranged_gives_xp_hit { 16_i32.wrapping_mul(damage) / 3 } else { 0 };
            let remainder_xp = max_total_xp.wrapping_sub(already_given_xp);
            if remainder_xp > 0 {
                experience::award(world, player, RANGED, remainder_xp, true, false)?;
                experience::send_one_stat(world, player, RANGED)?;
            }
        }
    }
    // Magic damage only claims the loot: each spell gave its own experience as it landed.
    for (_, damage, hash) in damage_infos(&world.npc(n).mage_damagers, def_hits) {
        if damage > current_highest_damage {
            hash_with_most_damage = hash;
            current_highest_damage = damage;
        }
    }
    Ok(hash_with_most_damage)
}

/// The style's split: controlled one each to attack, defense and strength; the others three to theirs; hits one.
fn melee_distribution(combat_style: i32) -> [i32; 4] {
    let mut dist = [0; 4];
    match combat_style {
        0 => {
            dist[0] = 1;
            dist[1] = 1;
            dist[2] = 1;
        }
        1 => dist[2] = 3,
        2 => dist[0] = 3,
        3 => dist[1] = 3,
        _ => {}
    }
    dist[3] = 1;
    dist
}

/// `Formulae.getCombatlevel(npc, maxStats, true)` (Formulae.java:400-444): an NPC's maximum stats, hits counting
/// half; an NPC has no magic or prayer, and its ranged counts where the mask says.
pub fn combat_level(world: &GameWorld, n: NpcId) -> i32 {
    let account_ranged = world.config.game.combat_level_non_melee_mask & 0x1;
    let range = world.npc_def(n).ranged.wrapping_mul(account_ranged);
    let max = &world.npc(n).max_level;
    let attack = f64::from(2_i32.wrapping_mul(max[npc::ATTACK].wrapping_add(max[npc::STRENGTH])));
    let defense = f64::from(2_i32.wrapping_mul(max[npc::DEFENSE]).wrapping_add(max[npc::HITS]));
    let ranged = f64::from(2_i32.wrapping_mul(range));
    let level = if attack < ranged * 1.5 { (2.0 * defense + 3.0 * ranged) / 14.0 } else { (attack + defense) / 7.0 };
    level.floor() as i32
}

/// A drop in a roll's result: `new Item(id, amount, noted)`.
#[derive(Clone, Copy, Debug)]
pub struct Item {
    pub id: i32,
    pub amount: i32,
    pub noted: bool,
}

/// `DropTable.clone(description)` (DropTable.java:74-88): the entries copied, the total summed anew as they are
/// added, the accessors and the drop-table id left behind.
struct Working {
    drops: Vec<Drop>,
    total_weight: i32,
}

impl Working {
    fn of(t: &DropTable) -> Result<Working, Fault> {
        let mut w = Working { drops: Vec::new(), total_weight: 0 };
        for d in t.drops() {
            if d.kind == Kind::Nothing && d.weight < 0 {
                return Err(not_built::unreachable(
                    "no drop table of a world upstream boots has a negative empty weight: upstream exits on one \
                     (DropTable.java:105)",
                ));
            }
            w.drops.push(*d);
            w.total_weight = w.total_weight.wrapping_add(d.weight);
        }
        Ok(w)
    }
}

/// One death's drop pass: the NPC, the loot owner and the NPC's stream.
struct Pass<'a> {
    n: Option<NpcId>,
    owner: PlayerId,
    rng: StreamId,
    drops: &'static NpcDrops,
    /// The tables a table drop's id names: the world's, or the ones content built.
    arena: &'a [DropTable],
}

/// `DropTable.rollItem` of a table content built, `root` of `arena`, for `owner` on the stream `rng`: the roll an
/// NPC's table gets, with no NPC.
pub fn roll_table(
    world: &mut GameWorld,
    arena: &[DropTable],
    root: usize,
    owner: PlayerId,
    rng: StreamId,
    ring_of_wealth: bool,
) -> Result<Vec<Item>, Fault> {
    let pass = Pass { n: None, owner, rng, drops: world.image.drops, arena };
    let t = &arena[root];
    pass.roll_item(world, t.drops(), t.total_weight(), t.drop_table_id(), ring_of_wealth)
}

/// `dropItems`, in the `npc-drop` scope; the crowns draw on the owner's own streams.
fn drop_items(world: &mut GameWorld, n: NpcId, owner: PlayerId) -> Result<(), Fault> {
    let index = i64::from(world.npc(n).index);
    let drops = world.image.drops;
    let rng = world.streams.stream(purpose::NPC_DROP, index);
    let pass = Pass { n: Some(n), owner, rng, drops, arena: &drops.arena };
    let id = world.npc(n).id;
    let custom = &world.config.custom;
    if custom.want_custom_sprites && !custom.want_openpk_points && id == KING_BLACK_DRAGON {
        pass.king_black_dragon_drop(world)?;
    }
    let bones = pass.bones_drop(world, id);
    if bones != -1 {
        // The occult crown destroys a bone of a tier its "bone_conf" bits pick, for the experience (Npc.java:396-417).
        let mut destroy_bones = false;
        if pass.crown(world, CROWN_OF_THE_OCCULT, purpose::CROWN_OCCULT, "occultcrown") {
            let cache = &world.player(owner).cache;
            let conf = if cache.contains_key("bone_conf") { cache.int("bone_conf", 7) } else { 7 };
            destroy_bones = bit_set(conf, bone_tier(bones) + 1);
        }
        if !destroy_bones {
            pass.drop(world, bones, 1, false);
        } else {
            pass.give_bones_experience(world, bones)?;
            actions::quest_message(world, owner, "Your crown shines and the bone gets destroyed")?;
            pass.use_crown_charge(world, CROWN_OF_THE_OCCULT, "occultcrown")?;
        }
    }
    let Some(table) = pass.drops.table(id) else {
        // Npc.java:420-426: with the listeners cleared, an NPC loot event's prize on it is not given (:371-373).
        world.npc_mut(n).death_listeners.clear();
        return world.remove_npc(n);
    };
    let mut working = Working::of(table)?;
    for item in pass.invariable_items(world, &mut working)? {
        if !world_allows_drop(world, item.id)? {
            continue;
        }
        pass.drop(world, item.id, item.amount, false);
    }
    let ring_of_wealth = world.config.custom.want_new_rare_drop_tables && gear::equipped(world, owner, RING_OF_WEALTH);
    if working.total_weight > 0 {
        for item in pass.roll_item(world, &working.drops, working.total_weight, "", ring_of_wealth)? {
            if !world_allows_drop(world, item.id)? {
                continue;
            }
            if gear::def(world, item.id)?.is_stackable {
                pass.drop_stack_item(world, item.id, item.amount)?;
            } else {
                pass.drop_standard_item(world, item)?;
            }
        }
    }
    Ok(())
}

/// `DataConversions.random(low, high)`: `low + nextInt(high - low + 1)`.
fn random(world: &mut GameWorld, s: StreamId, low: i32, high: i32) -> Result<i32, Fault> {
    Ok(low.wrapping_add(world.streams.next_int_below(s, high.wrapping_sub(low).wrapping_add(1))?))
}

/// `DropTable.rollAccess` (DropTable.java:312-323): a ring of wealth adds 1/128 to the chance.
fn roll_access(
    world: &mut GameWorld,
    accessors: &[Accessor],
    npc_id: i32,
    ring_of_wealth: bool,
    rng: StreamId,
) -> Result<bool, Fault> {
    for a in accessors {
        if a.npc_id == npc_id {
            let (numerator, denominator) = if ring_of_wealth {
                (
                    WEALTH_NUMERATOR
                        .wrapping_mul(a.denominator)
                        .wrapping_add(WEALTH_DENOMINATOR.wrapping_mul(a.numerator)),
                    WEALTH_DENOMINATOR.wrapping_mul(a.denominator),
                )
            } else {
                (a.numerator, a.denominator)
            };
            return Ok(random(world, rng, 1, denominator)? <= numerator);
        }
    }
    Ok(false)
}

/// `worldAllowsDrop` (Npc.java:472-483).
fn world_allows_drop(world: &GameWorld, id: i32) -> Result<bool, Fault> {
    let restrict = world.config.game.restrict_item_id;
    if restrict >= 0 && id > restrict {
        return Ok(false);
    }
    let def = gear::def(world, id)?;
    if world.config.retro.only_basic_runes && def.name.as_deref().unwrap_or("").ends_with("-Rune") && id >= LIFE_RUNE {
        return Ok(false);
    }
    Ok(world.config.game.member_world || !def.is_members_only)
}

/// `MathUtil.isKthBitSet` (MathUtil.java:13-16).
pub fn bit_set(number: i32, k: i32) -> bool {
    (fastrsc_java::number::ishr(number, i64::from(k.wrapping_sub(1))) & 1) > 0
}

/// `getBoneTier` (Npc.java:477-488).
pub fn bone_tier(id: i32) -> i32 {
    match id {
        BIG_BONES => 1,
        DRAGON_BONES => 2,
        _ => 0,
    }
}

/// `getHerbTier` (Npc.java:490-507): ranarr, irit and avantoe, then kwuarm, cadantine and dwarf weed.
pub fn herb_tier(id: i32) -> i32 {
    match id {
        438..=440 => 1,
        441..=443 => 2,
        _ => 0,
    }
}

/// The experience each prayer skill gets for a destroyed bone, 0 for a bone the crown has no rate for.
pub fn crown_bone_xp(bone: i32, old_pray_xp: bool) -> i32 {
    let xp = match bone {
        BONES => 2 * 15,
        BAT_BONES => 2 * 18,
        BIG_BONES => 2 * 50,
        DRAGON_BONES => 2 * 240,
        _ => 0,
    };
    xp / if old_pray_xp { 3 } else { 2 }
}

impl Pass<'_> {
    /// The NPC that died; a table content rolls has none, and reaches nothing that asks.
    fn npc(&self) -> NpcId {
        self.n.expect("an NPC's death")
    }

    /// `calculateCustomKingBlackDragonDrop` (Npc.java:509-541).
    fn king_black_dragon_drop(&self, world: &mut GameWorld) -> Result<(), Fault> {
        let (Some(kbd), Some(bad_luck)) = (self.drops.kbd_custom, self.drops.bad_luck.as_ref()) else {
            return Err(not_built::unreachable(
                "custom_sprites without want_custom_quests or want_openpk_points, which leaves the KBD's rare table \
                 null (NpcDrops.java:62-66), is refused at a live boot (UnsupportedSettings)",
            ));
        };
        let kbd = self.drops.get(kbd);
        let ring_of_wealth = gear::equipped(world, self.owner, RING_OF_WEALTH);
        let key = format!("bl_{}_{DRAGON_2_HANDED_SWORD}", kbd.drop_table_id());
        if bad_luck.mitigates(kbd.drop_table_id(), DRAGON_2_HANDED_SWORD) {
            let count = world.player(self.owner).cache_int(&key, 0).wrapping_add(1);
            world.player_mut(self.owner).cache.put(key.clone(), CacheValue::Int(count));
        }
        let npc_id = world.npc(self.npc()).id;
        if roll_access(world, kbd.accessors(), npc_id, ring_of_wealth, self.rng)? {
            for item in self.roll_item(world, kbd.drops(), kbd.total_weight(), kbd.drop_table_id(), ring_of_wealth)? {
                self.drop(world, item.id, item.amount, false);
                self.drop_log(world, item.id, item.amount)?;
                if item.id == DRAGON_2_HANDED_SWORD {
                    actions::message(world, self.owner, "Congratulations! You have received a dragon 2-Handed Sword!")?;
                    if bad_luck.mitigates(kbd.drop_table_id(), item.id) {
                        world.player_mut(self.owner).cache.remove(&key);
                    }
                }
            }
        }
        Ok(())
    }

    /// `getBonesDrop` (Npc.java:562-586): -1 for `ItemId.NOTHING`.
    fn bones_drop(&self, world: &GameWorld, npc_id: i32) -> i32 {
        let bone_item = |id: i32| if world.config.retro.only_regular_bones { BONES } else { id };
        let d = self.drops;
        if d.big_boned.contains(&npc_id) {
            bone_item(BIG_BONES)
        } else if d.bat_boned.contains(&npc_id) {
            bone_item(BAT_BONES)
        } else if d.dragons.contains(&npc_id) {
            bone_item(DRAGON_BONES)
        } else if d.ashes.contains(&npc_id) {
            ASHES
        } else if !d.boneless.contains(&npc_id) {
            bone_item(BONES)
        } else {
            -1
        }
    }

    /// `DropTable.handleRingOfAvarice` (DropTable.java:241-264): worn, a stackable drop goes onto the stack carried,
    /// else onto the same item worn in the equipment tab (no update sent), else into a free slot; a full inventory
    /// gets the line and the drop falls.
    fn ring_of_avarice(&self, world: &mut GameWorld, item: Item) -> Result<bool, Fault> {
        let owner = self.owner;
        if !gear::equipped(world, owner, RING_OF_AVARICE) || !gear::def(world, item.id)?.is_stackable {
            return Ok(false);
        }
        if world.player(owner).inventory.iter().any(|carried| carried.id() == item.id) {
            // Onto the stack carried; one only noted wants a slot, and a full inventory drops it, as upstream's add
            // (DropTable.java:247).
            let _ = give(world, owner, item)?;
            return Ok(true);
        }
        if world.config.custom.want_equipment_tab
            && let Some(worn) = world.player(owner).equipment.iter().flatten().find(|i| i.id() == item.id)
        {
            worn.set_amount(worn.amount().wrapping_add(item.amount));
            world.audit_moved(owner, crate::audit::audit_log::EQUIPMENT, item.id, false, i64::from(item.amount));
            return Ok(true);
        }
        if INVENTORY_SIZE > world.player(owner).inventory.len() {
            let _ = give(world, owner, item)?;
            return Ok(true);
        }
        actions::message(world, owner, "Your ring of Avarice tried to activate, but your inventory was full.")?;
        Ok(false)
    }

    /// `dropStackItem` (Npc.java:592-611).
    fn drop_stack_item(&self, world: &mut GameWorld, id: i32, mut amount: i32) -> Result<(), Fault> {
        if id == COINS && gear::equipped(world, self.owner, RING_OF_SPLENDOR) {
            // Formulae.getSplendorBoost (Formulae.java:708-711): nine times the coins, at most 1,000 more.
            amount = amount.wrapping_add(amount.wrapping_mul(9).min(1000));
            actions::message(world, self.owner, "Your ring of splendor shines brightly!")?;
        }
        self.drop_log(world, id, amount)?;
        if self.ring_of_avarice(world, Item { id, amount, noted: false })? {
            return Ok(());
        }
        self.drop(world, id, amount, false);
        Ok(())
    }

    /// `dropStandardItem` (Npc.java:613-656): one ground item per unit, or the whole of a noted stack.
    fn drop_standard_item(&self, world: &mut GameWorld, item: Item) -> Result<(), Fault> {
        self.drop_log(world, item.id, item.amount)?;
        let (amount, times) = if item.noted { (item.amount, 1) } else { (1, item.amount) };
        for _ in 0..times {
            if item.id == -1 {
                continue;
            }
            if gear::def(world, item.id)?.is_members_only && !world.config.game.member_world {
                continue;
            }
            // The herbalist crown destroys a herb of a tier its "herb_conf" bits pick (Npc.java:640-656).
            let mut destroy_herbs = false;
            if UNIDENTIFIED_HERBS.contains(&item.id)
                && self.crown(world, CROWN_OF_THE_HERBALIST, purpose::CROWN_HERBALIST, "herbalistcrown")
            {
                let cache = &world.player(self.owner).cache;
                let conf = if cache.contains_key("herb_conf") { cache.int("herb_conf", 7) } else { 7 };
                destroy_herbs = bit_set(conf, herb_tier(item.id) + 1);
            }
            if !destroy_herbs {
                self.drop(world, item.id, amount, item.noted);
            } else {
                if let Some(herb) = world.image.definitions.item_un_ident_herb.get(&item.id) {
                    let (skill, exp) = (world.skills.index("Herblaw"), herb.exp);
                    experience::award(world, self.owner, skill_index(skill)?, exp, true, false)?;
                }
                actions::quest_message(world, self.owner, "Your crown shines and the herb gets destroyed")?;
                self.use_crown_charge(world, CROWN_OF_THE_HERBALIST, "herbalistcrown")?;
            }
        }
        Ok(())
    }

    fn drop(&self, world: &mut GameWorld, id: i32, amount: i32, noted: bool) {
        let at = &world.npc(self.npc()).mob;
        let (x, y) = (at.x, at.y);
        world.drop_item(id, amount, noted, Some(self.owner), x, y, true, 200);
    }

    /// `addDropLog` (GameDatabase.java:784-791) for each item rolled (Npc.java:523-532, :600-607, :619-626): the
    /// `droplogs` row by the loot owner's character, written before a ring of avarice or a crown takes the item.
    fn drop_log(&self, world: &mut GameWorld, id: i32, amount: i32) -> Result<(), Fault> {
        use crate::persist::game_log_row::{Table, Value};
        let owner = world.player(self.owner).database_id();
        let npc = world.npc(self.npc()).id;
        let values = vec![Value::Int(id), Value::Long(owner), Value::Int(amount), Value::Int(npc)];
        world.game_log_row(Table::Droplogs, Some(self.owner), None, values);
        Ok(())
    }

    /// `EnchantedCrowns.shouldActivate` for the occult and herbalist crowns (EnchantedCrowns.java:23-48, :176-192):
    /// on a custom-sprites world, worn, one U[1,99] roll on the wearer's stream, 4 or under with a charge left.
    fn crown(&self, world: &mut GameWorld, crown: i32, purpose: &'static str, cache_key: &str) -> bool {
        if !world.config.custom.want_custom_sprites || !gear::equipped(world, self.owner, crown) {
            return false;
        }
        let hash = world.player(self.owner).username_hash;
        let s = world.streams.stream(purpose, hash);
        let roll = (world.streams.next_double(s) * 99.0) as i32 + 1;
        if roll <= 4 {
            let player = world.player(self.owner);
            return player.cache.contains_key(cache_key) && 5_i32.wrapping_sub(player.cache_int(cache_key, 0)) > 0;
        }
        false
    }

    /// `EnchantedCrowns.giveBonesExperience` (EnchantedCrowns.java:199-236): a bone's prayer experience, in both
    /// prayers where good and evil are split, divided by three with old prayer experience, else by two.
    fn give_bones_experience(&self, world: &mut GameWorld, bone: i32) -> Result<(), Fault> {
        let xp = crown_bone_xp(bone, world.config.retro.old_pray_xp);
        if xp == 0 {
            return actions::message(world, self.owner, "Nothing interesting happens");
        }
        let skills: &[&str] =
            if world.config.retro.divided_good_evil { &["PrayGood", "PrayEvil"] } else { &["Prayer"] };
        for skill in skills {
            let index = skill_index(world.skills.index(skill))?;
            experience::award(world, self.owner, index, xp, true, false)?;
        }
        Ok(())
    }

    /// `EnchantedCrowns.useCharge` for the herbalist and occult crowns (EnchantedCrowns.java:44-142): worn with a
    /// count, the count up, its fifth use clearing it; a crown with no count is left as it is.
    fn use_crown_charge(&self, world: &mut GameWorld, crown: i32, key: &str) -> Result<(), Fault> {
        let p = self.owner;
        if !world.config.custom.want_custom_sprites
            || !gear::equipped(world, p, crown)
            || !world.player(p).cache.contains_key(key)
        {
            return Ok(());
        }
        let uses = world.player(p).cache_int(key, 0);
        if uses.wrapping_add(1) == 5 {
            world.player_mut(p).cache.remove(key);
            actions::message(world, p, "Your crown has used its last charge")?;
            actions::message(world, p, "You need to recharge it to continue having its effects")?;
        } else {
            world.player_mut(p).cache.put(key, CacheValue::Int(uses.wrapping_add(1)));
        }
        Ok(())
    }

    /// `invariableItems` (DropTable.java:212-239): every weight-0 item, raw chicken for any meat before config 50,
    /// each taken out of the table as it drops.
    fn invariable_items(&self, world: &mut GameWorld, t: &mut Working) -> Result<Vec<Item>, Fault> {
        let mut items = Vec::new();
        let mut at = 0;
        while at < t.drops.len() {
            let d = t.drops[at];
            if d.weight == 0 && d.id != -1 {
                let meat = world.config.game.based_config_data < 50 && GENERAL_MEAT.contains(&d.id);
                let item = Item { id: if meat { RAW_CHICKEN } else { d.id }, amount: d.amount, noted: d.noted };
                t.drops.remove(at);
                if self.ring_of_avarice(world, item)? {
                    continue;
                }
                items.push(item);
            } else {
                at += 1;
            }
        }
        Ok(items)
    }

    /// `rollItem` (DropTable.java:139-210). One draw, then the first entry whose running sum passes it. An item
    /// skipped there (weight 0, a members item on a free world, the unholy mould for a player who wants symbols)
    /// passes the hit to the next entry; bad-luck mitigation raises one entry's threshold without moving the sum.
    /// Nothing rolls again under a ring of wealth; a table rolls a clone of itself, or each of its own tables when
    /// it holds nothing else.
    fn roll_item(
        &self,
        world: &mut GameWorld,
        drops: &[Drop],
        total_weight: i32,
        drop_table_id: &str,
        ring_of_wealth: bool,
    ) -> Result<Vec<Item>, Fault> {
        let owner = self.owner;
        let hit = random(world, self.rng, 0, total_weight.wrapping_sub(1))?;
        let mut sum = 0_i32;
        let mut items = Vec::new();
        for drop in drops {
            sum = sum.wrapping_add(drop.weight);
            let mut threshold = sum;
            if world.config.custom.want_custom_quests {
                let bad_luck = self.drops.bad_luck.as_ref().ok_or_else(Fault::null_pointer)?;
                if drop.kind == Kind::Item && bad_luck.mitigates(drop_table_id, drop.id) {
                    let kills = world.player(owner).cache_int(&format!("bl_{drop_table_id}_{}", drop.id), 0);
                    threshold = threshold.wrapping_add(bad_luck.modifier(drop_table_id, drop.id, kills));
                }
            }
            if threshold <= hit {
                continue;
            }
            match drop.kind {
                Kind::Nothing => {
                    if ring_of_wealth {
                        items.extend(self.roll_item(world, drops, total_weight, drop_table_id, false)?);
                    }
                }
                Kind::Item => {
                    if drop.weight == 0 {
                        continue;
                    }
                    if gear::def(world, drop.id)?.is_members_only && !world.config.game.member_world {
                        continue;
                    }
                    if drop.id == UNHOLY_SYMBOL_MOULD && want_unholy_symbols(world, owner) {
                        continue;
                    }
                    if world.config.kills.valuable_drop_messages {
                        valuable_drop(world, drop.id, drop.amount, drop.weight, total_weight, owner)?;
                    }
                    items.push(Item { id: drop.id, amount: drop.amount, noted: drop.noted });
                }
                Kind::Table => {
                    let table = &self.arena[drop.table.ok_or_else(Fault::null_pointer)?];
                    let mut new_table = Working::of(table)?;
                    let invariable = self.invariable_items(world, &mut new_table)?;
                    // A table holding only tables: a special case, perhaps only the chaos druids' (:183-187).
                    let only_tables = invariable.is_empty() && new_table.total_weight == 0;
                    items.extend(invariable);
                    if new_table.total_weight > 0 {
                        let add = self.roll_item(world, &new_table.drops, new_table.total_weight, "", false)?;
                        if !add.is_empty() && ring_of_wealth && table.rare() {
                            actions::quest_message(world, owner, "@ora@Your ring of wealth shines brightly!")?;
                            actions::sound(world, owner, "foundgem")?;
                        }
                        items.extend(add);
                    } else if only_tables {
                        for sub in &new_table.drops {
                            if sub.kind == Kind::Table {
                                let t = &self.arena[sub.table.ok_or_else(Fault::null_pointer)?];
                                items.extend(self.roll_item(
                                    world,
                                    t.drops(),
                                    t.total_weight(),
                                    t.drop_table_id(),
                                    ring_of_wealth,
                                )?);
                            }
                        }
                    }
                }
            }
            break;
        }
        Ok(items)
    }
}

/// A skill the world has, by its index; -1 for none is an index out of bounds.
fn skill_index(index: i32) -> Result<usize, Fault> {
    usize::try_from(index).map_err(|_| Fault::index_out_of_bounds(format!("Index {index} out of bounds")))
}

/// `Player.wantUnholySymbols` (Player.java:3923-3934): a quest stage defaults to 0, so anyone who has not finished
/// the Observatory quest wants them.
fn want_unholy_symbols(world: &GameWorld, p: PlayerId) -> bool {
    let player = world.player(p);
    if player.quests().get(&OBSERVATORY_QUEST).copied().unwrap_or(0) > -1 {
        return true;
    }
    world.config.custom.want_custom_quests
        && player.cache.contains_key("want_unholy_symbol_drops")
        && player.cache_bool("want_unholy_symbol_drops", false)
}

/// `checkValuableDrop` (DropTable.java:266-292), the owner told; the live feed's row is the store's, which is not
/// built.
fn valuable_drop(
    world: &mut GameWorld,
    id: i32,
    amount: i32,
    weight: i32,
    weight_total: i32,
    owner: PlayerId,
) -> Result<(), Fault> {
    let ratio = f64::from(weight) / f64::from(weight_total);
    let d = gear::def(world, id)?;
    let (name, price) = (d.name.clone().unwrap_or_default(), d.default_price);
    let kills = &world.config.kills;
    if id != -1
        && amount > 0
        && (ratio > kills.valuable_drop_ratio || (kills.valuable_drop_extras && kills.valuable_drops.contains(&name)))
    {
        let (line, fed) = if amount > 1 {
            (
                format!("@red@Valuable drop: {amount} x {name} ({} coins)", price.wrapping_mul(amount)),
                format!("has obtained {amount} x {name}!"),
            )
        } else {
            (format!("@red@Valuable drop: {name} ({price} coins)"), format!("has obtained a {name}!"))
        };
        actions::message(world, owner, &line)?;
        let username = world.player(owner).username.clone();
        world.game_log(crate::persist::game_log_row::Table::LiveFeeds, Some(owner), None, &[&username, &fed]);
    }
    Ok(())
}
