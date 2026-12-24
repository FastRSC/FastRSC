//! The reference's test fixture commands, `::testreset` and `::setcachekey` (reference
//! plugins/com/openrsc/server/plugins/authentic/commands/TestSetup.java, cited below as TestSetup.java);
//! `fastrsc.server.player.TestSetup`. Only an admin reaches them, with the test capability on
//! ([`super::commands::TestSetup`]). A fixture never raises the issuer above what upstream's own staff commands
//! allow: `::setgroup` gives no group above the issuer's (Event.java:1036-1041), so neither does `"group"`.

use super::json::{self, Object, Value};
use super::player_events::cache_int;
use super::{experience, items, skulls, walking};
use crate::action::actions;
use crate::combat::poison;
use crate::content::ItemSource;
use crate::event::WorldEvent;
use crate::fault::{Fault, Kind};
use crate::login::skill_table::{self, HITS};
use crate::login::{saves, world_entry};
use crate::model::game_world::NPC_CAPACITY;
use crate::model::player::player::{EQUIPMENT_SLOTS, INVENTORY_SIZE};
use crate::model::player::player_cache::RESUMABLE_CROSSING;
use crate::model::player::{CacheValue, ItemRef};
use crate::model::{GameWorld, MobRef, PlayerId, regions};
use crate::protocol::outbound;
use crate::view;
use fastrsc_java::{number, string as jstr};
use fastrsc_world::map::world_area;
use fastrsc_world::spawn::{NpcLoc, SceneryLoc};

/// `Group.GROUP_NAMES`' ids (Group.java:20-32).
const GROUPS: [i32; 9] = [0, 1, 2, 3, 5, 7, 8, 9, 10];
/// The cache keys the clean slate keeps (TestSetup.java:676-692).
const KEEP_EXACT: [&str; 11] = [
    "bank_pin",
    "client_version",
    "openpk_points",
    "onexp_mode",
    "tutorial",
    "tutorial_appearance",
    "global_mute",
    "shadow_mute",
    "p_block_invites",
    "party_block_invites",
    "charge_remaining",
];
const KEEP_PREFIX: [&str; 3] = ["setting_", "want_", "show_"];
/// A cannon's scenery at each stage.
const CANNON: [i32; 4] = [943, 946, 947, 948];

fn array_index(index: i64, length: usize) -> Fault {
    Fault::index_out_of_bounds(format!("Index {index} out of bounds for length {length}"))
}

/// `onSetCacheKey` (TestSetup.java:112-121).
pub fn set_cache_key(world: &mut GameWorld, p: PlayerId, args: &[String]) -> Result<(), Fault> {
    if args.is_empty() {
        return items::message(world, p, "@red@setcachekey: <key> [<key> ...]");
    }
    for key in args {
        world.player_mut(p).cache.put(key.clone(), CacheValue::Bool(true));
    }
    items::message(world, p, &format!("@gre@setcachekey OK: {} = true", args.join(", ")))
}

/// `onTestReset` (TestSetup.java:123-320), off a content's plugin task: no quest's reward can wait there.
pub fn test_reset(world: &mut GameWorld, p: PlayerId, args: &[String]) -> Result<(), Fault> {
    match test_reset_start(world, p, args)? {
        None => Ok(()),
        Some(_) => Err(crate::not_built::unreachable(
            "a quest's reward waits only in the fixture's plugin task, which a content runs",
        )),
    }
}

/// What is left of a `::testreset` while a quest's reward it completes waits ("done", TestSetup.java:542-549).
pub struct Reset {
    p: PlayerId,
    json: Object,
    ack_tag: String,
    group: i32,
    do_reset: bool,
    bank_wiped: i32,
    quests_reset: i32,
    flags_reset: i32,
    bank_added: i32,
    quests_set: i32,
    quests_done: i32,
}

impl crate::action::Waiting for Reset {
    fn resume(&mut self, world: &mut GameWorld) -> Result<bool, Fault> {
        self.finish(world)
    }
}

/// `onTestReset` (TestSetup.java:123-320): what is left of it when a quest's reward waits, none when it has run.
pub fn test_reset_start(world: &mut GameWorld, p: PlayerId, args: &[String]) -> Result<Option<Box<Reset>>, Fault> {
    if args.is_empty() {
        return items::message(
            world,
            p,
            "@red@testreset: expects a single JSON object, e.g. {\"tp\":[122,648],\"stats\":50}",
        )
        .map(|()| None);
    }
    let json = match json::object(jstr::trim(&args.join(" "))) {
        Ok(json) => json,
        Err(e) if e.exception == json::JSON_EXCEPTION => {
            let why = e.message.unwrap_or_default();
            return items::message(world, p, &format!("@red@testreset: invalid JSON: {why}")).map(|()| None);
        }
        Err(e) => return Err(e),
    };
    let get = |key: &str| json.get(&key.to_string());
    let ack_tag = get("ack").map_or(String::new(), |ack| format!(" [ack:{}]", ack.java_string()));
    let group = match get("group") {
        Some(g) => json::get_int(g)?,
        None => -1,
    };
    if group >= 0 && !GROUPS.contains(&group) {
        return items::message(world, p, &format!("@red@testreset FAILED{ack_tag}: no group {group}")).map(|()| None);
    }
    if group >= 0 && group < world.player(p).group_id {
        return items::message(world, p, &format!("@red@testreset FAILED{ack_tag}: group {group} is above yours"))
            .map(|()| None);
    }
    let do_reset = !matches!(get("reset"), Some(Value::Bool(false)));
    let mut bank_wiped = 0;
    let mut quests_reset = 0;
    let mut flags_reset = 0;
    if do_reset {
        wipe_inventory(world, p)?;
        if wipe_equipment(world, p)? > 0 {
            wipe_inventory(world, p)?;
        }
        bank_wiped = wipe_bank(world, p)?;
        set_fatigue(world, p, 0)?;
        // Mob.cure (Mob.java:896-908).
        poison::cure(world, MobRef::Player(p));
        // Player.removeSkull (Player.java:2570-2577): the appearance counts as changed either way.
        skulls::remove_skull(world, p);
        tear_down_cannon(world, p)?;
        // Player.resetCombatEvent: only a player in combat (Player.java:946-951).
        if world.player(p).mob.in_combat() {
            world.reset_combat(MobRef::Player(p))?;
        }
        let now = world.game_time();
        let player = world.player_mut(p);
        player.mob.combat_timer = now - 60_000;
        player.last_shot = 0;
        quests_reset = reset_quest_stages(world, p)?;
        flags_reset = reset_cache_flags(world, p);
    }
    if let Some(tp) = get("tp") {
        let tp = json::get_array(tp)?;
        let x = json::get_int(json::at(tp, 0)?)?;
        let y = json::get_int(json::at(tp, 1)?)?;
        teleport(world, p, x, y)?;
    }
    let mut touched_skills = false;
    if let Some(stats) = get("stats") {
        let level = json::get_int(stats)?;
        for skill in 0..world.skills.count() {
            let target = if skill == HITS { level.max(10) } else { level };
            set_level_to(world, p, skill as i32, target)?;
            set_level(world, p, skill as i32, target)?;
        }
        touched_skills = true;
    }
    if let Some(skills) = get("skills") {
        for (key, value) in json::get_object(skills)?.iter() {
            let skill = resolve_skill(world, key)?;
            if skill < 0 {
                continue;
            }
            let level = json::get_int(value)?;
            set_level_to(world, p, skill, level)?;
            set_level(world, p, skill, level)?;
        }
        touched_skills = true;
    }
    if let Some(xp) = get("xp") {
        for (key, value) in json::get_object(xp)?.iter() {
            let skill = resolve_skill(world, key)?;
            if skill >= 0 {
                set_experience(world, p, skill, json::get_int(value)?)?;
            }
        }
        touched_skills = true;
    }
    if let Some(cur) = get("cur") {
        for (key, value) in json::get_object(cur)?.iter() {
            let skill = resolve_skill(world, key)?;
            if skill >= 0 {
                set_level(world, p, skill, json::get_int(value)?)?;
            }
        }
        touched_skills = true;
    }
    if touched_skills {
        experience::send_stats(world, p)?;
    }
    let mut bank_added = 0;
    if let Some(bank) = get("bank") {
        for o in json::get_array(bank)? {
            let Some((id, amount)) = stack(o)? else { continue };
            let _ = items::bank_add(world, p, id, amount, true)?;
            bank_added += 1;
        }
    }
    let mut quests_set = 0;
    if let Some(quests) = get("quests") {
        for (key, value) in json::get_object(quests)?.iter() {
            let Ok(id) = number::parse_int(key, 10) else { continue };
            let stage = json::get_int(value)?;
            update_quest_stage(world, p, id, stage)?;
            quests_set += 1;
        }
    }
    let mut reset = Box::new(Reset {
        p,
        json,
        ack_tag,
        group,
        do_reset,
        bank_wiped,
        quests_reset,
        flags_reset,
        bank_added,
        quests_set,
        quests_done: 0,
    });
    Ok(if reset.finish(world)? { None } else { Some(reset) })
}

impl Reset {
    /// From the quests to complete on: false while a reward waits, which the next call takes up.
    fn finish(&mut self, world: &mut GameWorld) -> Result<bool, Fault> {
        let p = self.p;
        let get = |key: &str| self.json.get(&key.to_string());
        let (ack_tag, group, do_reset) = (&self.ack_tag, self.group, self.do_reset);
        let (bank_wiped, quests_reset, flags_reset) = (self.bank_wiped, self.quests_reset, self.flags_reset);
        let (bank_added, quests_set) = (self.bank_added, self.quests_set);
        if let Some(done) = get("done") {
            // applyQuestComplete (reference TestSetup.java:542-549): sendQuestComplete, which runs the quest's own
            // reward in this plugin task, which the reward's wait pauses.
            let done = json::get_array(done)?;
            while let Some(o) = done.get(self.quests_done as usize) {
                let quest = json::get_int(o)?;
                if !world.quest_complete(p, quest)? {
                    return Ok(false);
                }
                self.quests_done += 1;
            }
        }
        let quests_done = self.quests_done;
        if do_reset || quests_set > 0 || quests_done > 0 {
            saves::calculate_quest_points(world, p);
            experience::send_stats(world, p)?;
        }
        let cache_set = match get("cache") {
            Some(cache) => apply_cache(world, p, json::get_object(cache)?)?,
            None => 0,
        };
        let mut refused: Vec<i32> = Vec::new();
        let worn_added = match get("worn") {
            Some(worn) => add_worn_items(world, p, json::get_array(worn)?, &mut refused)?,
            None => 0,
        };
        let inv_added = match get("inv") {
            Some(inv) => add_inventory_items(world, p, json::get_array(inv)?)?,
            None => 0,
        };
        if let Some(fatigue) = get("fatigue") {
            let pct = json::get_int(fatigue)?.clamp(0, 100);
            set_fatigue(world, p, pct * 1500)?;
        }
        let npcs_spawned = match get("spawnNpc") {
            Some(spawns) => spawn_npcs(world, p, json::get_array(spawns)?)?,
            None => 0,
        };
        let mut npcs_removed = match get("removeNpc") {
            Some(indices) => remove_npcs(world, json::get_array(indices)?)?,
            None => 0,
        };
        npcs_removed += match get("removeNpcId") {
            Some(ids) => remove_npc_ids(world, p, json::get_array(ids)?)?,
            None => 0,
        };
        let scenery_added = match get("addScenery") {
            Some(scenery) => add_scenery(world, p, json::get_array(scenery)?)?,
            None => 0,
        };
        let scenery_removed = match get("removeScenery") {
            Some(scenery) => remove_scenery(world, json::get_array(scenery)?)?,
            None => 0,
        };
        if group >= 0 {
            // Player.setGroupID: the appearance carries the group (Player.java:1985-1988).
            let player = world.player_mut(p);
            player.group_id = group;
            let hash = player.username_hash;
            world.social.backbone.socials_changed(hash);
            world.player_mut(p).appearance_changed = true;
        }
        let mut msg = format!("@gre@testreset OK{ack_tag}");
        msg.push_str(if do_reset { " (reset)" } else { " (additive)" });
        if do_reset {
            msg.push_str(&format!(" wiped {bank_wiped} bank, reset {quests_reset} quests + {flags_reset} flags;"));
        }
        msg.push_str(&format!(
            " inv+{inv_added} worn+{worn_added} bank+{bank_added} quests={quests_set} done={quests_done} \
             cache={cache_set} npc+{npcs_spawned}/-{npcs_removed} scenery+{scenery_added}/-{scenery_removed}"
        ));
        if group >= 0 {
            msg.push_str(&format!(" group={group}"));
        }
        if !refused.is_empty() {
            let ids: Vec<String> = refused.iter().map(i32::to_string).collect();
            msg.push_str(&format!(" worn refused [{}]", ids.join(", ")));
        }
        // With an ack the line waits for a 0-delay event, which runs in the next tick's event phase, after this tick's
        // position update (TestSetup.java:303-315). The event keeps the player until it has run.
        if get("ack").is_some() {
            world.hold_player(p);
            let mut summary = Some(msg);
            world.add_event(WorldEvent::of("testreset ack", 0, move |w: &mut GameWorld| {
                let Some(summary) = summary.take() else { return Ok(()) };
                let sent = items::message(w, p, &summary);
                w.release_player(p);
                sent
            }));
        } else {
            items::message(world, p, &msg)?;
        }
        Ok(true)
    }
}

/// An `[id, amount?]` entry, the amount 1 where none is given; none for an entry the fixtures skip.
fn stack(o: &Value) -> Result<Option<(i32, i32)>, Fault> {
    let e = json::get_array(o)?;
    let id = json::get_int(json::at(e, 0)?)?;
    let amount = if e.len() > 1 { json::get_int(&e[1])? } else { 1 };
    Ok((id >= 0 && amount > 0).then_some((id, amount)))
}

// The clean slate (TestSetup.java:324-385).

fn wipe_inventory(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    while !world.player(p).inventory.is_empty() {
        let first = world.player(p).inventory.get(0)?.clone();
        items::inventory_remove_whole(world, p, &first, true)?;
    }
    Ok(())
}

fn wipe_equipment(world: &mut GameWorld, p: PlayerId) -> Result<i32, Fault> {
    if !world.config.custom.want_equipment_tab {
        return Ok(0);
    }
    let mut taken = 0;
    for slot in 0..EQUIPMENT_SLOTS {
        let Some(i) = world.player(p).equipment[slot].clone() else { continue };
        // unequipItem(request) updates the client (Equipment.java:157-159).
        if items::unequip(world, p, &i, ItemSource::Equipment, true, false)? {
            taken += 1;
        }
    }
    Ok(taken)
}

fn wipe_bank(world: &mut GameWorld, p: PlayerId) -> Result<i32, Fault> {
    let mut wiped = 0;
    while !world.player(p).bank.is_empty() {
        let bank = &world.player(p).bank;
        let last = bank.get(bank.len() - 1)?;
        let (id, amount) = (last.id(), last.amount());
        let _ = items::bank_remove(world, p, id, amount, true)?;
        wiped += 1;
    }
    Ok(wiped)
}

/// `Player.setFatigue` (Player.java:1286-1293): sent only on a world with fatigue.
fn set_fatigue(world: &mut GameWorld, p: PlayerId, fatigue: i32) -> Result<(), Fault> {
    if world.config.game.want_fatigue {
        world.player_mut(p).fatigue = fatigue;
        actions::send(world, p, outbound::Fatigue { server_fatigue: fatigue })
    } else {
        world.player_mut(p).fatigue = 0;
        Ok(())
    }
}

/// `tearDownCannon` (TestSetup.java:735-749): the firing stopped (`resetCannonEvent`, Player.java:598-603), then the
/// scenery at the cached cannon tile unregistered if it is a cannon at any stage (943, 946, 947, 948). Cannon keys
/// with nothing of the kind there leave the world as it is; the keys themselves go with the cache flags. The
/// coordinates are read as `Cache.getInt` reads them, which throws on a value that is no number.
fn tear_down_cannon(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    if let Some(e) = world.player_mut(p).cannon_event.take() {
        world.stop_event(e);
        world.events.release(e);
    }
    let player = world.player(p);
    if !player.cache.contains_key("cannon_x") || !player.cache.contains_key("cannon_y") {
        return Ok(());
    }
    let cx = cache_int(player, "cannon_x")?;
    let cy = cache_int(player, "cannon_y")?;
    regions::checked_region_of(cx, cy)?;
    if let Some(cannon) = world.scenery_changes.scenery_at(&world.regions, cx, cy)
        && CANNON.contains(&world.scenery_changes.get(cannon).id())
    {
        world.unregister_scenery(cannon)?;
    }
    Ok(())
}

/// `resetQuestStages` (TestSetup.java:387-396), in the stage map's own order.
fn reset_quest_stages(world: &mut GameWorld, p: PlayerId) -> Result<i32, Fault> {
    let mut reset = 0;
    for id in world.player(p).quest_iteration_order() {
        if world.player(p).quests().get(&id).copied() != Some(0) {
            update_quest_stage(world, p, id, 0)?;
            reset += 1;
        }
    }
    Ok(reset)
}

/// `resetCacheFlags` (TestSetup.java:694-712).
fn reset_cache_flags(world: &mut GameWorld, p: PlayerId) -> i32 {
    let player = world.player_mut(p);
    // The crossing record is the running crossing's, which writes it at its next step and removes it as it ends;
    // upstream's cache never holds it, so it is neither removed nor counted here.
    let remove: Vec<String> = player
        .cache
        .keys()
        .filter(|key| {
            !KEEP_EXACT.contains(key)
                && *key != RESUMABLE_CROSSING
                && !KEEP_PREFIX.iter().any(|prefix| key.starts_with(prefix))
        })
        .map(str::to_string)
        .collect();
    for key in &remove {
        player.cache.remove(key);
    }
    // Upstream's cache holds the mute's end as mute_expires, which goes with the other keys; global_mute and
    // shadow_mute are kept (TestSetup.java:676-692).
    if player.flags.mute_expires.is_some() {
        player.flags.mute_expires = None;
        return remove.len() as i32 + 1;
    }
    remove.len() as i32
}

// The fields.

/// A skill's place in the player's arrays, which a skill past them is out of.
fn slot(world: &GameWorld, skill: i32) -> Result<usize, Fault> {
    let count = world.skills.count();
    usize::try_from(skill).ok().filter(|s| *s < count).ok_or_else(|| array_index(i64::from(skill), count))
}

/// `Player.teleport(x, y, false)` (Player.java:2932-2950). A tile off the map throws as the player's region is
/// taken, the player already on it.
fn teleport(world: &mut GameWorld, p: PlayerId, x: i32, y: i32) -> Result<(), Fault> {
    walking::teleport(world, p, x, y, false)
}

/// `Skills.setLevelTo` (Skills.java:368-381): experience for the level, max and current to it.
fn set_level_to(world: &mut GameWorld, p: PlayerId, skill: i32, level: i32) -> Result<(), Fault> {
    let xp = skill_table::checked_experience_for_level(level)?;
    let skill = slot(world, skill)?;
    let player = world.player_mut(p);
    player.xp[skill] = i64::from(xp);
    player.max_level[skill] = level;
    player.level[skill] = level;
    Ok(())
}

fn set_level(world: &mut GameWorld, p: PlayerId, skill: i32, level: i32) -> Result<(), Fault> {
    let skill = slot(world, skill)?;
    experience::set_level(world, p, skill, level, true)
}

fn resolve_skill(world: &GameWorld, key: &str) -> Result<i32, Fault> {
    match number::parse_int(key, 10) {
        Ok(skill) => Ok(skill),
        Err(_) => Ok(world.skills.index(&jstr::to_lower_case(key))),
    }
}

/// `Player.updateQuestStage` (Player.java:2851-2857).
fn update_quest_stage(world: &mut GameWorld, p: PlayerId, id: i32, stage: i32) -> Result<(), Fault> {
    if world.config.custom.want_openpk_points {
        return Ok(());
    }
    world.player_mut(p).set_quest_stage(id, stage)?;
    world_entry::send_quest_info(world, p, id, stage)
}

/// `applyCache` (TestSetup.java:520-549), in the JSON object's hash order.
fn apply_cache(world: &mut GameWorld, p: PlayerId, cache: &Object) -> Result<i32, Fault> {
    let mut count = 0;
    for (key, v) in cache.iter() {
        let value = match v {
            Value::Bool(b) => CacheValue::Bool(*b),
            Value::Object(m) if m.contains_key(&"long".to_string()) => {
                // `((Number) m.get("long")).longValue()`.
                let long = m.get(&"long".to_string()).expect("checked above");
                match (long.long_value(), long.class_name()) {
                    (Some(l), _) => CacheValue::Long(l),
                    (None, Some(class)) => {
                        return Err(Fault::new(
                            Kind::Runtime,
                            "java.lang.ClassCastException",
                            Some(format!(
                                "class {class} cannot be cast to class java.lang.Number ({class} and \
                                 java.lang.Number are in module java.base of loader 'bootstrap')"
                            )),
                        ));
                    }
                    (None, None) => return Err(Fault::null_pointer()),
                }
            }
            Value::Int(_) | Value::Long(_) | Value::Double(_) => {
                let l = v.long_value().expect("a number");
                match i32::try_from(l) {
                    Ok(i) => CacheValue::Int(i),
                    Err(_) => CacheValue::Long(l),
                }
            }
            other => CacheValue::Str(other.java_string()),
        };
        world.player_mut(p).cache.put(key.clone(), value);
        count += 1;
    }
    Ok(count)
}

/// `addWornItems` (TestSetup.java:449-488).
fn add_worn_items(world: &mut GameWorld, p: PlayerId, list: &[Value], refused: &mut Vec<i32>) -> Result<i32, Fault> {
    let mut worn: Vec<i32> = Vec::new();
    for o in list {
        let Some((id, amount)) = stack(o)? else { continue };
        let d = items::def(world, id).ok_or_else(Fault::null_pointer)?;
        let wearable = d.is_wearable && (world.config.game.member_world || !d.is_members_only);
        let stackable = d.is_stackable;
        if !wearable || world.player(p).inventory.len() >= INVENTORY_SIZE {
            refused.push(id);
            continue;
        }
        let _ = items::inventory_add(world, p, id, if stackable { amount } else { 1 }, false, true)?;
        let slot = items::last_index_by_id(world.player(p), id, false);
        let item: Option<ItemRef> =
            if slot < 0 { None } else { Some(world.player(p).inventory.get(slot as usize)?.clone()) };
        match item {
            Some(item) if items::equip(world, p, &item, ItemSource::Inventory, true, false)? => worn.push(id),
            _ => refused.push(id),
        }
    }
    let mut count = 0;
    for id in worn {
        if items::has_equipped(world, p, id) {
            count += 1;
        } else {
            refused.push(id);
        }
    }
    Ok(count)
}

/// `Skills.setExperience` (Skills.java:132-151): the level moves with the experience, current and max alike.
fn set_experience(world: &mut GameWorld, p: PlayerId, skill: i32, exp: i32) -> Result<(), Fault> {
    let skill = slot(world, skill)?;
    let limit = world.config.game.player_level_limit;
    let player = world.player_mut(p);
    let old_level = player.max_level[skill];
    player.xp[skill] = i64::from(exp);
    let new_level = skill_table::level_for_experience(exp, 1, limit);
    if old_level != new_level {
        player.level[skill] = player.level[skill].wrapping_add(new_level.wrapping_sub(old_level));
        player.max_level[skill] = player.max_level[skill].wrapping_add(new_level.wrapping_sub(old_level));
        player.appearance_changed = true;
    }
    experience::send_stat(world, p, skill)
}

// NPCs and scenery (TestSetup.java:583-675).

/// `applySpawnNpc`: `[id, radius?, time?]` at the player's tile, gone after `time` minutes.
fn spawn_npcs(world: &mut GameWorld, p: PlayerId, spawns: &[Value]) -> Result<i32, Fault> {
    let mut count = 0;
    for o in spawns {
        let e = json::get_array(o)?;
        let id = json::get_int(json::at(e, 0)?)?;
        let radius = if e.len() > 1 { json::get_int(&e[1])? } else { 1 };
        let time = if e.len() > 2 { json::get_int(&e[2])? } else { 10 };
        if world.image.definitions.npc(id).is_none() {
            continue;
        }
        let (x, y) = (world.player(p).mob.x, world.player(p).mob.y);
        let n = world.register_npc(NpcLoc {
            id,
            start_x: x,
            start_y: y,
            min_x: x.wrapping_sub(radius),
            max_x: x.wrapping_add(radius),
            min_y: y.wrapping_sub(radius),
            max_y: y.wrapping_add(radius),
        })?;
        world.npc_mut(n).should_respawn = false;
        // A SingleEvent's delay is milliseconds, run after as many ticks rounded up (DelayedEvent.java:15-17).
        let ticks = (f64::from(time) * 60000.0 / f64::from(world.game_tick)).ceil() as i64;
        // The event keeps the NPC until it has run.
        world.hold_mob(Some(MobRef::Npc(n)));
        world.add_event(WorldEvent::of("Test Spawn NPC", ticks, move |w: &mut GameWorld| {
            let removed = w.remove_npc(n);
            w.release_mob(Some(MobRef::Npc(n)));
            removed
        }));
        count += 1;
    }
    Ok(count)
}

/// `applyRemoveNpc`: by server index; `EntityList.get` throws past its capacity.
fn remove_npcs(world: &mut GameWorld, indices: &[Value]) -> Result<i32, Fault> {
    let mut count = 0;
    for o in indices {
        let index = json::get_int(o)?;
        let at = usize::try_from(index)
            .ok()
            .filter(|i| *i < NPC_CAPACITY)
            .ok_or_else(|| array_index(i64::from(index), NPC_CAPACITY))?;
        let Some(n) = world.npcs[at] else { continue };
        world.unregister_npc(n)?;
        count += 1;
    }
    Ok(count)
}

/// `applyRemoveNpcId`: every NPC of each id in the player's view (`RegionManager.getLocalNpcs`).
fn remove_npc_ids(world: &mut GameWorld, p: PlayerId, ids: &[Value]) -> Result<i32, Fault> {
    let mut count = 0;
    for o in ids {
        let id = json::get_int(o)?;
        for n in view::npcs_in_view(world, p) {
            if world.npc(n).id == id {
                world.unregister_npc(n)?;
                count += 1;
            }
        }
    }
    Ok(count)
}

/// `applyAddScenery`: `[id, x?, y?]`, the player's tile by default, direction 0.
fn add_scenery(world: &mut GameWorld, p: PlayerId, scenery: &[Value]) -> Result<i32, Fault> {
    let mut count = 0;
    for o in scenery {
        let e = json::get_array(o)?;
        let id = json::get_int(json::at(e, 0)?)?;
        let x = if e.len() > 1 { json::get_int(&e[1])? } else { world.player(p).mob.x };
        let y = if e.len() > 2 { json::get_int(&e[2])? } else { world.player(p).mob.y };
        if !world_area::within_world(x, y) || world.image.definitions.scenery(id).is_none() {
            continue;
        }
        world.register_scenery(SceneryLoc { id, x, y, direction: 0, r#type: 0 })?;
        count += 1;
    }
    Ok(count)
}

/// `applyRemoveScenery`: `[x, y]`, the first object of either kind on the tile.
fn remove_scenery(world: &mut GameWorld, scenery: &[Value]) -> Result<i32, Fault> {
    let mut count = 0;
    for o in scenery {
        let e = json::get_array(o)?;
        let x = json::get_int(json::at(e, 0)?)?;
        let y = json::get_int(json::at(e, 1)?)?;
        regions::checked_region_of(x, y)?;
        let Some(obj) = world.scenery_changes.at(&world.regions, x, y) else { continue };
        world.unregister_scenery(obj)?;
        count += 1;
    }
    Ok(count)
}

/// `addInventoryItems` (TestSetup.java:418-441): a stack at once, else one slot at a time.
fn add_inventory_items(world: &mut GameWorld, p: PlayerId, list: &[Value]) -> Result<i32, Fault> {
    let mut count = 0;
    for o in list {
        let Some((id, amount)) = stack(o)? else { continue };
        let stackable = items::def(world, id).ok_or_else(Fault::null_pointer)?.is_stackable;
        if stackable {
            let _ = items::inventory_add(world, p, id, amount, false, true)?;
        } else {
            let free = INVENTORY_SIZE as i32 - world.player(p).inventory.len() as i32;
            for _ in 0..amount.min(free) {
                let _ = items::inventory_add(world, p, id, 1, false, true)?;
            }
        }
        count += 1;
    }
    Ok(count)
}
