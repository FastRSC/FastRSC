//! A player's death (`fastrsc.server.player.Death`): `Player.killedBy` (Player.java:2194-2328) and
//! `Inventory.dropOnDeath` (Inventory.java:423-558). The items kept and dropped, the bones, the respawn at the
//! world's spawn point, the stats made whole, the skull taken off and the death's packets.

use super::player_events::cache_int;
use super::{experience, items, parties, skulls, walking};
use crate::action::actions;
use crate::combat::{self, poison};
use crate::event::{Body, Dedup, EventId, GameEvent};
use crate::fault::Fault;
use crate::login::world_entry;
use crate::model::mob::NO_DAMAGE;
use crate::model::player::{CacheValue, ItemRef};
use crate::model::{GameWorld, MobRef, PlayerId};
use crate::npc::npc_ai;
use crate::persist::game_log_row::Table;
use crate::protocol::outbound::{Built, IronMan, KillAnnouncement, ServerMessage};
use fastrsc_prelogin::usernames::hash_to_username;
use std::collections::BTreeMap;
use std::rc::Rc;

/// `ItemId.BONES`, `NpcId.PETER_SKIPPIN`, `Quests.FAMILY_CREST`.
const BONES: i32 = 20;
const PETER_SKIPPIN: i32 = 822;
const FAMILY_CREST: i32 = 23;
/// `Gauntlets`: steel, goldsmithing, cooking, chaos, by the cache's `famcrest_gauntlets`.
const GAUNTLETS: [i32; 4] = [698, 699, 700, 701];
/// `ItemId.PHOENIX_CROSSBOW`, `CROSSBOW`.
const PHOENIX_CROSSBOW: i32 = 59;
const CROSSBOW: i32 = 60;
/// `Prayers.PROTECT_ITEMS`.
const PROTECT_ITEMS: usize = 8;
const HITS: usize = 3;
/// `IronmanMode`: Ironman, Ultimate, Hardcore.
const IRONMAN: i32 = 1;
const ULTIMATE: i32 = 2;
const HARDCORE: i32 = 3;
/// The death pile's `registerItem` delay, `GAME_TICK * 1000` ms: a thousand ticks.
const PILE_TICKS: i64 = 1000;

/// What a death does to a player.
pub type Hook = Rc<dyn Fn(&mut GameWorld, PlayerId) -> Result<(), Fault>>;
/// A player's death by a mob, or by none.
pub type Killed = Rc<dyn Fn(&mut GameWorld, PlayerId, Option<MobRef>) -> Result<(), Fault>>;

/// What a player's death hands on, which whoever builds the world sets.
#[derive(Default)]
pub struct Deaths {
    /// `Combat.deaths` for a player: none is [`killed_by`].
    pub player: Option<Killed>,
    /// `Player.skipTutorial` (Player.java:4105-4139), for the tutorial's skip by Peter Skippin.
    pub tutorial_skip: Option<Hook>,
    /// `Duel.dropOnDeath`: the stake to the opponent, both saved (Duel.java:169-203).
    pub duel_drop: Option<Hook>,
}

fn hook(world: &mut GameWorld, p: PlayerId, hook: Option<Hook>, member: &str) -> Result<(), Fault> {
    match hook {
        Some(run) => run(world, p),
        None => {
            let dead = crate::not_built::who(world, Some(MobRef::Player(p)));
            world.contain(Fault::not_built(format!("{member}: not wired to a player's death")), &dead, "a death")
        }
    }
}

struct ResetKilled {
    p: PlayerId,
}

impl Body for ResetKilled {
    fn run(&mut self, id: EventId, world: &mut GameWorld) -> Result<(), Fault> {
        world.player_mut(self.p).mob.killed = false;
        world.stop_event(id);
        Ok(())
    }
}

/// `Player.killedBy(mob)`; `mob` none for a death with no opponent (poison, the desert's heat).
pub fn killed_by(world: &mut GameWorld, p: PlayerId, mob: Option<MobRef>) -> Result<(), Fault> {
    let me = MobRef::Player(p);
    if !world.player(p).logged_in || world.player(p).mob.killed {
        return Ok(());
    }
    world.player_mut(p).mob.killed = true;
    items::play_sound(world, p, "death")?;
    // ActionSender.sendDied: the bank hidden, then the death (ActionSender.java:247-251).
    actions::send(world, p, Built { opcode: 203, payload: Vec::new() })?;
    actions::send(world, p, Built { opcode: 83, payload: Vec::new() })?;
    if world.player(p).in_bounds(190, 720, 240, 770) {
        let Some(mob) = mob else {
            // Upstream's mob.isNpc() dereferences no opponent (Player.java:2204-2205): the death stops here, the
            // player left marked killed, as the caller's handler logs it.
            return Err(Fault::new(
                crate::fault::Kind::Runtime,
                "java.lang.NullPointerException",
                Some("a death on tutorial island with no opponent".to_string()),
            ));
        };
        if let MobRef::Npc(n) = mob
            && world.npc(n).id == PETER_SKIPPIN
        {
            // Cabbage's tutorial skip: no death, the fight ended, hits full and the tutorial skipped
            // (Player.java:2203-2213).
            world.player_mut(p).mob.killed = false;
            if world.player(p).mob.in_combat() {
                combat::reset_combat_event(world, me)?;
            }
            world.set_last_opponent(me, None);
            let full = world.player(p).max_level[HITS];
            experience::set_level(world, p, HITS, full, true)?;
            world.player_mut(p).mob.busy = false;
            let skip = world.deaths.tutorial_skip.clone();
            return hook(world, p, skip, "Player.skipTutorial");
        }
    }
    world.player_mut(p).attacked_by.clear();
    let now = world.wall_time();
    world.player_mut(p).cache.put("last_death", CacheValue::Long(now));
    let killer = match mob {
        Some(MobRef::Player(k)) => Some(k),
        _ => None,
    };
    if let Some(killer) = killer {
        let line = format!("You have defeated {}!", world.player(p).username);
        items::message(world, killer, &line)?;
        items::play_sound(world, killer, "victory")?;
        let (kx, ky) = (world.player(killer).mob.x, world.player(killer).mob.y);
        if npc_ai::in_wilderness(kx, ky) {
            let kill_type = match world.player(killer).mob.kill_type {
                0 => {
                    let weapon = equipped_weapon(world, killer)?;
                    if weapon == -1 || weapon == PHOENIX_CROSSBOW || weapon == CROSSBOW { 16 } else { weapon }
                }
                2 => -2,
                _ => -1,
            };
            if world.config.custom.want_kill_feed {
                let victim = hash_to_username(world.player(p).username_hash);
                let attacker = hash_to_username(world.player(killer).username_hash);
                for other in world.roster.by_index_now() {
                    let feed = KillAnnouncement { victim: victim.clone(), attacker: attacker.clone(), kill_type };
                    actions::send(world, other, feed)?;
                }
            }
            let k = world.player_mut(killer);
            k.pk_kills = k.pk_kills.wrapping_add(1);
            let me = world.player_mut(p);
            me.pk_deaths = me.pk_deaths.wrapping_add(1);
            let killer_name = world.player(killer).username.clone();
            let line = format!("has PKed {}", world.player(p).username);
            world.game_log(Table::LiveFeeds, Some(killer), Some(p), &[&killer_name, &line]);
        }
        let blocked = world.tracked_blocked_damage(killer, me);
        if blocked > 0 {
            let line = format!("@dcy@Your defense cape blocked {blocked} damage!");
            actions::send(world, killer, ServerMessage { icon: 0, r#type: 3, message: line })?;
        }
        // Player.java:2264-2269: everyone's tally of this player's hits goes.
        for other in world.roster.by_index_now() {
            if world.tracked_damage_from(other, me) != -1 {
                world.reset_tracked_damage(other, me);
            }
        }
    }
    let (x, y) = (world.player(p).mob.x, world.player(p).mob.y);
    world.drop_item(BONES, 1, false, killer, x, y, false, 200);
    if world.player(p).duel.active || killer.is_some_and(|k| world.player(k).duel.active) {
        let drop = world.deaths.duel_drop.clone();
        hook(world, p, drop, "Duel.dropOnDeath")?;
    } else if !world.player(p).has_elevated_privileges() {
        drop_on_death(world, p, mob)?;
    }
    if world.player(p).iron_man == HARDCORE {
        // updateHCIronman(Ironman): the rank lost, sent, and the live feed's row (Player.java:512-515, :2281-2285).
        let me = world.player_mut(p);
        me.iron_man = IRONMAN;
        me.iron_man_hc_death = IRONMAN;
        let sent = IronMan { interface_id: 2, action: 0, r#type: me.iron_man, restriction: me.iron_man_restriction };
        let username = me.username.clone();
        actions::send(world, p, sent)?;
        world.game_log(Table::LiveFeeds, Some(p), None, &[&username, "has died and lost the HC Ironman Rank!"]);
    }
    if world.player(p).mob.in_combat() {
        combat::reset_combat_event(world, me)?;
    }
    world.set_last_opponent(me, None);
    let cache = &world.player(p).cache;
    if cache.contains_key("death_location_x") || cache.contains_key("death_location_y") {
        // Nothing in upstream sets either key; a fixture's cache can (Player.java:2292-2294).
        let x = cache_int(world.player(p), "death_location_x")?;
        let y = cache_int(world.player(p), "death_location_y")?;
        respawn_at(world, p, x, y)?;
    } else {
        let (x, y) = (world.config.custom.respawn_location_x, world.config.custom.respawn_location_y);
        respawn_at(world, p, x, y)?;
    }
    world_entry::send_world_info(world, p)?;
    world_entry::send_equipment_stats(world, p)?;
    world_entry::send_inventory(world, p)?;
    actions::reset_path(world, p)?;
    // The party is told before the cure and after the levels are back (Player.java:2305-2314).
    let party = world.config.party.want_parties && world.player(p).party.is_some();
    if party {
        parties::update(world, p)?;
    }
    poison::cure(world, me);
    // Skills.normalize: every level to its maximum, then the whole table; the prayer drain's count is kept,
    // a deliberate deviation (design §2, U200).
    let player = world.player_mut(p);
    player.level = player.max_level.clone();
    let stats = world_entry::stats(&world.config, world.player(p))?;
    actions::send(world, p, stats)?;
    if party {
        parties::update(world, p)?;
    }
    // UpdateFlags.reset (UpdateFlags.java:169-181), then removeSkull's appearance change.
    let player = world.player_mut(p);
    player.action_bubble = -1;
    player.mob.damage_update = NO_DAMAGE;
    player.mob.projectile = None;
    player.mob.chat = None;
    player.mob.plugin_chat = false;
    player.appearance_changed = false;
    skulls::remove_skull(world, p);
    let hash = world.player(p).username_hash;
    let event = GameEvent::new(Some(me), "Reset Killed", Dedup::AllowMultiple, 5, Box::new(ResetKilled { p }));
    world.add_event(event.of_player(hash));
    Ok(())
}

/// `Player.setLocation(point, true)` (Player.java:2953-2967), then `Mob.setLocation` (Mob.java:667-677).
fn respawn_at(world: &mut GameWorld, p: PlayerId, x: i32, y: i32) -> Result<(), Fault> {
    walking::morph_walk(world, p, x, y)?;
    let now = world.game_time();
    let player = world.player_mut(p);
    player.appearance_changed = true;
    player.mob.teleporting = true;
    player.last_moved = now;
    player.warned_to_move = false;
    player.mob.x = x;
    player.mob.y = y;
    world.regions.moved_player(&mut world.players, p);
    Ok(())
}

fn worn(world: &GameWorld, p: PlayerId, item: &ItemRef) -> bool {
    world.player(p).equipment.iter().flatten().any(|e| Rc::ptr_eq(e, item))
}

/// `Player.getEquippedWeaponID` (Player.java:2330-2344): the weapon slot's item, -1 for none.
fn equipped_weapon(world: &GameWorld, p: PlayerId) -> Result<i32, Fault> {
    let player = world.player(p);
    if world.config.custom.want_equipment_tab {
        return Ok(player.equipment[4].as_ref().map_or(-1, |i| i.id()));
    }
    for i in player.inventory.iter() {
        if i.wielded() && items::def(world, i.id()).ok_or_else(Fault::null_pointer)?.worn_item_index == 4 {
            return Ok(i.id());
        }
    }
    Ok(-1)
}

/// `Inventory.dropOnDeath(mob)`: the worn items on a tab world, then the inventory, by default price high to low (a
/// stack or a note always lost, at -1), each price's items by id then amount. Three kept unless skulled or an
/// ultimate iron man, a fourth with Protect Items, each count ending early at a stackable item; a note at the list's
/// end can be kept. The rest go to the ground for a thousand ticks: an untradable item to its owner, the rest to the
/// world after a death to an NPC or nothing, else to the killer (the dead player if the killer is an iron man).
pub fn drop_on_death(world: &mut GameWorld, p: PlayerId, mob: Option<MobRef>) -> Result<(), Fault> {
    let player = world.player(p);
    let worn_items: Vec<ItemRef> = if world.config.custom.want_equipment_tab {
        player.equipment.iter().flatten().cloned().collect()
    } else {
        Vec::new()
    };
    let inventory: Vec<ItemRef> = player.inventory.iter().cloned().collect();
    let all = death_list(world, &worn_items, &inventory)?;
    let protect = player.prayers.get(PROTECT_ITEMS).copied().unwrap_or(false);
    let keep_three = !player.skulled() && player.iron_man != ULTIMATE;
    let kept = kept_count(world, &all, keep_three, protect)?;
    let mut death_log = DeathLog::new(world, p, mob, false)?;
    let (x, y) = (player.mob.x, player.mob.y);
    let hash = player.username_hash;
    for item in &all[kept..] {
        let (id, amount, noted) = (item.id(), item.amount(), item.noted());
        if worn(world, p, item) {
            // A worn entry comes off the equipment itself, never from a carried stack of its id. A deliberate deviation (design §2, D-death-drops-worn-ammo).
            if items::equipment_remove(world, p, item, amount, true)? == -1 {
                continue;
            }
        } else if !items::carried_remove(world, p, id, amount, noted, false)? {
            continue;
        }
        let def = items::def(world, id).ok_or_else(Fault::null_pointer)?;
        let untradable = def.is_untradable;
        death_log.dropped(id, def.name.as_deref(), amount);
        if untradable {
            let g = world.drop_item(id, amount, noted, Some(p), x, y, false, PILE_TICKS);
            world.left(g, p, crate::audit::audit_log::DEATH);
            continue;
        }
        let Some(MobRef::Player(killer)) = mob else {
            let g = world.drop_item(id, amount, noted, None, x, y, false, PILE_TICKS);
            world.left(g, p, crate::audit::audit_log::DEATH);
            world.ground.get_mut(g).killed_by_mob = hash;
            continue;
        };
        let owner = if world.player(killer).iron_man == 0 { killer } else { p };
        let g = world.drop_item(id, amount, noted, Some(owner), x, y, false, PILE_TICKS);
        world.left(g, p, crate::audit::audit_log::DEATH);
        let killer_hash = world.player(killer).username_hash;
        let item = world.ground.get_mut(g);
        item.player_kill = true;
        item.killer_hash = killer_hash;
    }
    let killer = match mob {
        Some(MobRef::Player(k)) => Some(k),
        _ => None,
    };
    world.game_log(Table::GenericLogs, Some(p), killer, &[&death_log.message()]);
    let player = world.player(p);
    if player.quests().get(&FAMILY_CREST).copied().unwrap_or(0) == -1
        && let Some(CacheValue::Int(which)) = player.cache.get("famcrest_gauntlets")
    {
        let id = usize::try_from(*which).ok().and_then(|w| GAUNTLETS.get(w)).copied().unwrap_or(GAUNTLETS[0]);
        if !player.bank.iter().any(|i| i.id() == id) && !carries(world, p, id) {
            // A death leaves the pack room; Inventory.java:547 reads no answer either.
            let _ = items::inventory_add(world, p, id, 1, false, false)?;
        }
    }
    world_entry::send_inventory(world, p)?;
    world_entry::send_equipment_stats(world, p)?;
    world.player_mut(p).appearance_changed = true;
    Ok(())
}

/// `DeathLog` (DeathLog.java:16-64): the `generic_logs` row of a death or a lost duel, made before the drops
/// (Inventory.java:491, Duel.java:170) and queued after them (Inventory.java:537-538, Duel.java:195-196). The killer
/// is its `toString` as the log is made (Player.java:2991-2993, Npc.java:913-915), "null" for none, so the "World"
/// of :53-56 is never written; the tile is the death's (Point.java:398-400); each item removed is listed with its
/// amount in US digit groups (DataConversions.java:668-671), and the list keeps its last comma, since :48 drops the
/// shortened copy.
pub struct DeathLog {
    head: String,
    dropped: String,
}

impl DeathLog {
    pub fn new(world: &GameWorld, killed: PlayerId, killer: Option<MobRef>, duel: bool) -> Result<DeathLog, Fault> {
        let by = match killer {
            None => "null".to_string(),
            Some(MobRef::Player(k)) => {
                let k = world.player(k);
                format!("[Player:{}:{} @ ({}, {})]", k.index, k.username, k.mob.x, k.mob.y)
            }
            Some(MobRef::Npc(n)) => {
                let name = world.npc_def(n).name.clone().unwrap_or_else(|| "null".to_string());
                let n = world.npc(n);
                format!("[NPC:{}:{name} @ ({}, {})]", n.index, n.mob.x, n.mob.y)
            }
        };
        let k = world.player(killed);
        let head =
            format!("{} was killed (duel:{duel}) by {by} on ({}, {}) and dropped ", k.username, k.mob.x, k.mob.y);
        Ok(DeathLog { head, dropped: String::new() })
    }

    pub fn dropped(&mut self, id: i32, name: Option<&str>, amount: i32) {
        self.dropped.push_str(&format!("([id:{id}] {} x {}),", name.unwrap_or("null"), grouped(amount)));
    }

    pub fn message(&self) -> String {
        format!("{}{}", self.head, if self.dropped.is_empty() { "Nothing" } else { &self.dropped })
    }
}

/// `NumberFormat.getNumberInstance(Locale.US).format(amount)`.
fn grouped(amount: i32) -> String {
    let digits = i64::from(amount).abs().to_string();
    let mut out = String::new();
    if amount < 0 {
        out.push('-');
    }
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// The death list (Inventory.java:426-470): the worn items, then the inventory, keyed by default price high to low,
/// a stack or a note at -1, each key's items by id then amount, worn before carried at a tie.
fn death_list(world: &GameWorld, worn: &[ItemRef], inventory: &[ItemRef]) -> Result<Vec<ItemRef>, Fault> {
    let mut by_value: BTreeMap<std::cmp::Reverse<i32>, Vec<ItemRef>> = BTreeMap::new();
    for item in worn.iter().chain(inventory) {
        by_value.entry(std::cmp::Reverse(value(world, item)?)).or_default().push(item.clone());
    }
    let mut all = Vec::new();
    for (_, mut list) in by_value {
        list.sort_by_key(|i| (i.id(), i.amount()));
        all.extend(list);
    }
    Ok(all)
}

fn stackable(world: &GameWorld, id: i32) -> Result<bool, Fault> {
    Ok(items::def(world, id).ok_or_else(Fault::null_pointer)?.is_stackable)
}

/// How many of the death list's first items are kept (Inventory.java:472-489): up to three, a fourth with Protect
/// Items; each stops at an item whose definition stacks, which is lost, but not at a note of an item that does not
/// stack.
fn kept_count(world: &GameWorld, all: &[ItemRef], keep_three: bool, protect: bool) -> Result<usize, Fault> {
    let mut next = 0;
    if keep_three {
        let mut kept = 1;
        while kept <= 3 && next < all.len() {
            if stackable(world, all[next].id())? {
                break;
            }
            next += 1;
            kept += 1;
        }
    }
    if protect && next < all.len() && !stackable(world, all[next].id())? {
        next += 1;
    }
    Ok(next)
}

/// The death list's key: -1 for a stack or a note, which are always lost; else the default price.
fn value(world: &GameWorld, item: &ItemRef) -> Result<i32, Fault> {
    let def = items::def(world, item.id()).ok_or_else(Fault::null_pointer)?;
    Ok(if def.is_stackable || item.noted() { -1 } else { def.default_price })
}

/// `CarriedItems.hasCatalogID(id)`: an unnoted one in the inventory, or one worn (CarriedItems.java:46-64).
fn carries(world: &GameWorld, p: PlayerId, id: i32) -> bool {
    let player = world.player(p);
    player.inventory.iter().any(|i| i.id() == id && !i.noted()) || items::equipment_slot_of(player, id) != -1
}
