//! `World` (model/world/World.java), as content reaches it: a view over the engine's world, and what the facade's
//! world keeps of its own.

use crate::api::constants::npc_drops::NpcDrops;
use crate::api::content::clan::clan_manager::ClanManager;
use crate::api::content::market::market::Market;
use crate::api::external::game_object_loc::GameObjectLoc;
use crate::api::model::container::item::Item;
use crate::api::model::entity::game_object::GameObject;
use crate::api::model::entity::ground_item::GroundItem;
use crate::api::model::entity::npc::npc::Npc;
use crate::api::model::entity::player::player::Player;
use crate::api::model::point::Point;
use crate::api::model::world::region::region_manager::RegionManager;
use crate::api::model::world::region::tile_value::TileValue;
use crate::api::model::world::world::World;
use crate::api::server::Server;
use crate::api::util::rsc::message_type::MessageType;
use crate::cx::Cx;
use crate::eng::api::external::game_object_loc;
use crate::eng::api::model::entity::game_object;
use crate::eng::api::model::entity::player::player::server_message;
use crate::eng::api::model::world::region::tile_value;
use crate::eng::api::plugins::functions::{delayed_event_ticks, delayed_spawn_object, register_object};
use crate::eng::handles::{self, Tag};
use crate::eng::{engine, world};
use crate::fault::{Fault, Result};
use crate::lang::List;
use fastrsc_server::event::{EventId, WorldEvent};
use fastrsc_server::model::game_world::NPC_CAPACITY;
use fastrsc_server::model::{GameWorld, NpcId};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;

/// What the facade's `World` keeps of its own: content's event state, which only its commands set
/// (World.java:87-95), and each scenery tile's pending respawn with the id it puts back (U237).
pub(crate) struct WorldState {
    pub pending_scenery_respawns: RefCell<HashMap<i64, (EventId, i32)>>,
    event: Cell<bool>,
    event_x: Cell<i32>,
    event_y: Cell<i32>,
    event_combat_min: Cell<i32>,
    event_combat_max: Cell<i32>,
    members_wild_start: Cell<i32>,
    members_wild_max: Cell<i32>,
    god_spells_start: Cell<i32>,
    god_spells_max: Cell<i32>,
    event_chest_radius: Cell<i32>,
    event_chest: Cell<Option<GameObject>>,
}

impl crate::cx::Statics for WorldState {
    fn init(_cx: &Cx) -> Result<Self> {
        Ok(WorldState {
            pending_scenery_respawns: RefCell::default(),
            event: Cell::new(false),
            event_x: Cell::new(-1),
            event_y: Cell::new(-1),
            event_combat_min: Cell::new(-1),
            event_combat_max: Cell::new(-1),
            members_wild_start: Cell::new(48),
            members_wild_max: Cell::new(56),
            god_spells_start: Cell::new(1),
            god_spells_max: Cell::new(5),
            event_chest_radius: Cell::new(4),
            event_chest: Cell::new(None),
        })
    }
}

pub(crate) fn handle() -> World {
    World(handles::make(Tag::World, 0))
}

fn check(this: World) -> Result<()> {
    if handles::is(this.0, Tag::World) { Ok(()) } else { Err(Fault::null()) }
}

fn state<R>(cx: &Cx, this: World, f: impl FnOnce(&WorldState) -> R) -> Result<R> {
    check(this)?;
    Ok(f(&*cx.statics::<WorldState>()?))
}

pub fn world_event(cx: &Cx, this: World) -> Result<bool> {
    state(cx, this, |s| s.event.get())
}

pub fn world_set_event(cx: &Cx, this: World, value: bool) -> Result<()> {
    state(cx, this, |s| s.event.set(value))
}

pub fn world_event_x(cx: &Cx, this: World) -> Result<i32> {
    state(cx, this, |s| s.event_x.get())
}

pub fn world_set_event_x(cx: &Cx, this: World, value: i32) -> Result<()> {
    state(cx, this, |s| s.event_x.set(value))
}

pub fn world_event_y(cx: &Cx, this: World) -> Result<i32> {
    state(cx, this, |s| s.event_y.get())
}

pub fn world_set_event_y(cx: &Cx, this: World, value: i32) -> Result<()> {
    state(cx, this, |s| s.event_y.set(value))
}

pub fn world_event_combat_min(cx: &Cx, this: World) -> Result<i32> {
    state(cx, this, |s| s.event_combat_min.get())
}

pub fn world_set_event_combat_min(cx: &Cx, this: World, value: i32) -> Result<()> {
    state(cx, this, |s| s.event_combat_min.set(value))
}

pub fn world_event_combat_max(cx: &Cx, this: World) -> Result<i32> {
    state(cx, this, |s| s.event_combat_max.get())
}

pub fn world_set_event_combat_max(cx: &Cx, this: World, value: i32) -> Result<()> {
    state(cx, this, |s| s.event_combat_max.set(value))
}

pub fn world_members_wild_start(cx: &Cx, this: World) -> Result<i32> {
    state(cx, this, |s| s.members_wild_start.get())
}

pub fn world_set_members_wild_start(cx: &Cx, this: World, value: i32) -> Result<()> {
    state(cx, this, |s| s.members_wild_start.set(value))
}

pub fn world_members_wild_max(cx: &Cx, this: World) -> Result<i32> {
    state(cx, this, |s| s.members_wild_max.get())
}

pub fn world_set_members_wild_max(cx: &Cx, this: World, value: i32) -> Result<()> {
    state(cx, this, |s| s.members_wild_max.set(value))
}

pub fn world_god_spells_start(cx: &Cx, this: World) -> Result<i32> {
    state(cx, this, |s| s.god_spells_start.get())
}

pub fn world_set_god_spells_start(cx: &Cx, this: World, value: i32) -> Result<()> {
    state(cx, this, |s| s.god_spells_start.set(value))
}

pub fn world_god_spells_max(cx: &Cx, this: World) -> Result<i32> {
    state(cx, this, |s| s.god_spells_max.get())
}

pub fn world_set_god_spells_max(cx: &Cx, this: World, value: i32) -> Result<()> {
    state(cx, this, |s| s.god_spells_max.set(value))
}

pub fn world_event_chest_radius(cx: &Cx, this: World) -> Result<i32> {
    state(cx, this, |s| s.event_chest_radius.get())
}

pub fn world_set_event_chest_radius(cx: &Cx, this: World, value: i32) -> Result<()> {
    state(cx, this, |s| s.event_chest_radius.set(value))
}

pub fn world_event_chest(cx: &Cx, this: World) -> Result<Option<GameObject>> {
    state(cx, this, |s| s.event_chest.get())
}

pub fn world_set_event_chest(cx: &Cx, this: World, value: Option<GameObject>) -> Result<()> {
    crate::regions::escaped();
    state(cx, this, |s| s.event_chest.set(value))
}

pub fn world_get_server(_cx: &Cx, this: World) -> Result<Server> {
    check(this)?;
    Ok(crate::eng::api::server::handle())
}

/// The engine's game time, for time elapsed within this world (reference World.now, Server.java:1481-1485).
pub fn world_game_time(cx: &Cx, this: World) -> Result<i64> {
    check(this)?;
    Ok(world(cx, |w| w.game_time()))
}

/// The engine's wall time, for what time it is and every time stored or read after a session.
pub fn world_wall_time(cx: &Cx, this: World) -> Result<i64> {
    check(this)?;
    Ok(world(cx, |w| w.wall_time()))
}

/// `World.getPlayers`: the players in the world by index, as upstream's list iterates its slots
/// (EntityList.java:101-107).
pub fn world_get_players(cx: &Cx, this: World) -> Result<List<Player>> {
    check(this)?;
    Ok(List::from_vec(world(cx, |w| w.roster.by_index_now()).into_iter().map(handles::player).collect()))
}

/// `World.getPlayer(usernameHash)`: the online player, or null (World.java:270-272).
pub fn world_get_player(cx: &Cx, this: World, username_hash: i64) -> Result<Option<Player>> {
    check(this)?;
    Ok(world(cx, |w| w.first_online_by_index(username_hash)).map(handles::player))
}

/// `World.countPlayers`: the players in the world's list (World.java:174-176).
pub fn world_count_players(cx: &Cx, this: World) -> Result<i32> {
    check(this)?;
    Ok(world(cx, |w| w.roster.by_index_now().len() as i32))
}

/// World.java:332-343: the first player at or past `pid`, wrapping at `max_players`, that is not at `excludePid`;
/// null with nobody online.
pub fn world_get_next_player(cx: &Cx, this: World, pid: i32, exclude_pid: i32) -> Result<Option<Player>> {
    check(this)?;
    world(cx, |w| {
        let by_index = w.roster.by_index_now();
        if by_index.is_empty() {
            return Ok(None);
        }
        let max = w.config.game.max_players;
        let mut pid_search = pid;
        while pid_search < pid.wrapping_add(max) {
            let pid_search_mod = crate::lang::num::irem(pid_search, max)?;
            if pid_search_mod != exclude_pid
                && let Some(p) = by_index.iter().find(|p| w.player(**p).index == pid_search_mod)
            {
                return Ok(Some(handles::player(*p)));
            }
            pid_search = pid_search.wrapping_add(1);
        }
        Ok(None)
    })
}

/// World.java:320-327, the reference's draw on its world's `random-player` stream (reference World.java:326-336):
/// one of the occupied indices; null with nobody online.
pub fn world_get_random_player(cx: &Cx, this: World) -> Result<Option<Player>> {
    check(this)?;
    Ok(world(cx, |w| {
        let by_index = w.roster.by_index_now();
        if by_index.is_empty() {
            return None;
        }
        let s = w.streams.stream("random-player", 0);
        let random_index = (w.streams.next_double(s) * by_index.len() as f64) as usize;
        Some(handles::player(by_index[random_index]))
    }))
}

/// World.java:204-210: the NPC at that index, or null.
pub fn world_get_npc_i32(cx: &Cx, this: World, idx: i32) -> Result<Option<Npc>> {
    check(this)?;
    let Some(idx) = usize::try_from(idx).ok().filter(|i| *i < NPC_CAPACITY) else { return Ok(None) };
    Ok(world(cx, |w| w.npcs[idx]).map(handles::npc))
}

/// World.java:212-221: the first NPC in index order (EntityList.java:100-106) of that id in the box, not removed
/// and not respawning.
pub fn world_get_npc(
    cx: &Cx,
    this: World,
    id: i32,
    min_x: i32,
    max_x: i32,
    min_y: i32,
    max_y: i32,
) -> Result<Option<Npc>> {
    check(this)?;
    Ok(world(cx, |w| w.first_npc(id, min_x, max_x, min_y, max_y)).map(handles::npc))
}

/// World.java:235-242: the first registered NPC of the id in index order, respawning ones included.
pub fn world_get_npc_by_id(cx: &Cx, this: World, id: i32) -> Result<Option<Npc>> {
    check(this)?;
    Ok(world(cx, |w| w.npcs.iter().flatten().copied().find(|n| w.npc(*n).id == id)).map(handles::npc))
}

/// Whether the NPC is in the world's list, at its own index.
fn listed(w: &GameWorld, n: NpcId) -> bool {
    usize::try_from(w.npc(n).index).ok().and_then(|i| w.npcs.get(i)).is_some_and(|at| *at == Some(n))
}

/// World.java:389-391: in the world's NPC list (`EntityList.contains`, EntityList.java:62-97), by the engine's NPC
/// itself.
pub fn world_has_npc(cx: &Cx, this: World, n: Option<Npc>) -> Result<bool> {
    check(this)?;
    let n = handles::npc_id(n.ok_or_else(Fault::null)?)?;
    Ok(world(cx, |w| listed(w, n) || w.npcs[..w.npc_count].contains(&Some(n))))
}

/// World.java:660-670: into the world's list, the engine's lowest free index.
pub fn world_register_npc(cx: &Cx, this: World, n: Npc) -> Result<Npc> {
    check(this)?;
    let id = handles::npc_id(n)?;
    engine(cx, |w| w.add_npc(id))?;
    Ok(n)
}

/// World.java:853-858: out of the world's list, if in it, and removed, never to respawn (the engine's); one never
/// registered leaves the region its construction put it in (`superRemove`, Entity.java:171-177).
pub fn world_unregister_npc(cx: &Cx, this: World, n: Option<Npc>) -> Result<()> {
    check(this)?;
    let n = handles::npc_id(n.ok_or_else(Fault::null)?)?;
    engine(cx, |w| {
        if listed(w, n) {
            return w.unregister_npc(n);
        }
        w.regions.remove(&mut w.npc_arena, n);
        w.npc_mut(n).mob.removed = true;
        Ok(())
    })
}

/// World.java:863-880, the engine's logout of a player still in the world: the server's hook
/// (`GameWorld::unregister_player`), run at once. A player already logging out is left to the logout under way.
pub fn world_unregister_player(cx: &Cx, this: World, player: Option<Player>) -> Result<()> {
    check(this)?;
    let p = handles::player_id(player.ok_or_else(Fault::null)?)?;
    engine(cx, |w| {
        let hook = w.unregister_player.clone();
        hook(w, p)
    })
}

/// World.java:498-582: the engine's `SceneryChanges.register` of the object's own location, the world's object then
/// the one content made (`GameObject.registered`).
pub fn world_register_game_object(cx: &Cx, this: World, o: Option<GameObject>) -> Result<()> {
    check(this)?;
    let o = o.ok_or_else(Fault::null)?;
    let loc = game_object::loc(cx, o)?;
    let perm_id = game_object::perm_id(cx, o)?;
    let owner = game_object::game_object_get_owner(cx, o)?;
    let made = engine(cx, |w| register_object(w, loc, perm_id, owner))?;
    game_object::registered(cx, o, made)
}

fn unregistered() -> fastrsc_server::fault::Fault {
    fastrsc_server::not_built::unreachable(
        "content unregisters only objects of the world or ones it registered first (World.java:783-847)",
    )
}

/// World.java:783-847: the engine's `SceneryChanges.unregister`; content unregisters only objects of the world or
/// ones it registered first.
pub fn world_unregister_game_object(cx: &Cx, this: World, o: Option<GameObject>) -> Result<()> {
    check(this)?;
    let Some(o) = game_object::engine_object(cx, o.ok_or_else(Fault::null)?)? else {
        return Err(Fault::from(unregistered()));
    };
    engine(cx, |w| w.unregister_scenery(o))
}

/// World.java:735-738.
pub fn world_replace_game_object(cx: &Cx, this: World, old: Option<GameObject>, new: Option<GameObject>) -> Result<()> {
    world_unregister_game_object(cx, this, old)?;
    world_register_game_object(cx, this, new)
}

/// World.java:178-184: a `SingleEvent` that unregisters the object.
pub fn world_delayed_remove_object(cx: &Cx, this: World, object_: GameObject, delay: i32) -> Result<()> {
    check(this)?;
    let engine_object = game_object::engine_object_later(cx, object_)?;
    world(cx, |w| {
        let ticks = delayed_event_ticks(w, delay);
        w.add_event(WorldEvent::of("Delayed Remove Object", ticks, move |w: &mut GameWorld| match engine_object() {
            Some(o) => w.unregister_scenery(o),
            None => Err(unregistered()),
        }));
    });
    Ok(())
}

/// World.java:200-202.
pub fn world_delayed_spawn_object(cx: &Cx, this: World, loc: GameObjectLoc, respawn_time: i32) -> Result<()> {
    world_delayed_spawn_object_game_object_loc_i32_bool(cx, this, loc, respawn_time, false)
}

/// World.java:189-198 ([`delayed_spawn_object`]).
pub fn world_delayed_spawn_object_game_object_loc_i32_bool(
    cx: &Cx,
    this: World,
    loc: GameObjectLoc,
    respawn_time: i32,
    force_full_block: bool,
) -> Result<()> {
    check(this)?;
    let l = game_object_loc::get(cx, loc)?;
    let state = cx.statics::<WorldState>()?;
    world(cx, |w| delayed_spawn_object(&state, w, l.loc, l.perm_id, l.owner.clone(), respawn_time, force_full_block));
    Ok(())
}

/// World.java:937-939.
pub fn world_within_world(_cx: &Cx, this: World, x: i32, y: i32) -> Result<bool> {
    check(this)?;
    Ok(fastrsc_world::map::world_area::within_world(x, y))
}

/// World.java:949-952: not past `restrict_item_id` where it is set.
pub fn world_can_yield(cx: &Cx, this: World, item: Item) -> Result<bool> {
    check(this)?;
    let restrict = world(cx, |w| w.config.game.restrict_item_id);
    let id = crate::eng::objects::item(cx, item)?.item.id();
    Ok(!(restrict >= 0 && restrict < id))
}

/// World.java:641-643: 200 ticks.
pub fn world_register_item(cx: &Cx, this: World, i: GroundItem) -> Result<()> {
    let delay = world(cx, |w| w.config.game.game_tick.wrapping_mul(200));
    world_register_item_ground_item_i32(cx, this, i, delay)
}

/// World.java:645-658: a world spawn stays, any other item is taken away by a `SingleEvent` of `delayTime` ms.
pub fn world_register_item_ground_item_i32(cx: &Cx, this: World, i: GroundItem, delay_time: i32) -> Result<()> {
    check(this)?;
    let g = handles::ground_item_id(i).ok_or_else(Fault::null)?;
    world(cx, |w| {
        if w.ground.get(g).loc.is_none() {
            let ticks = (f64::from(delay_time) / f64::from(w.config.game.game_tick)).ceil() as i64;
            w.register_item(g, ticks);
        }
    });
    Ok(())
}

/// World.java:846-848.
pub fn world_unregister_item(cx: &Cx, this: World, i: Option<GroundItem>) -> Result<()> {
    check(this)?;
    i.ok_or_else(Fault::null)?.remove(cx)
}

/// World.java:754-760: to every player, with global chat on.
pub fn world_send_world_announcement(cx: &Cx, this: World, msg: &str) -> Result<()> {
    check(this)?;
    if world(cx, |w| w.config.custom.want_global_chat) {
        let line = format!("@gre@[Global] @whi@{msg}");
        for p in world(cx, |w| w.roster.by_index_now()) {
            engine(cx, |w| server_message(w, p, MessageType::QUEST, &line))?;
        }
    }
    Ok(())
}

/// One of the world's parts, made at its first use and kept (World.java:576-581, 683-688).
fn part<T: crate::handle::HandleType>(this: World, tag: Tag) -> Result<T> {
    if !handles::is(this.0, Tag::World) {
        return Err(Fault::null());
    }
    Ok(T::of(handles::make(tag, 0)))
}

pub fn world_get_region_manager(_cx: &Cx, this: World) -> Result<Option<RegionManager>> {
    part(this, Tag::RegionManager).map(Some)
}

pub fn world_get_clan_manager(_cx: &Cx, this: World) -> Result<Option<ClanManager>> {
    part(this, Tag::ClanManager).map(Some)
}

/// `getNpcDrops` (World.java:583-585).
pub fn world_get_npc_drops(_cx: &Cx, _this: World) -> Result<NpcDrops> {
    Err(Fault::from(fastrsc_server::not_built::unreachable(
        "::droptest, the only caller, is refused before its plugin runs (UnsupportedCommands)",
    )))
}

/// `getMarket` (World.java:693-700): null on a world with no market.
pub fn world_get_market(cx: &Cx, this: World) -> Result<Option<Market>> {
    let market: Market = part(this, Tag::Market)?;
    Ok(world(cx, |w| w.market.is_some()).then_some(market))
}

/// `getTile(x, y)` (World.java:520-531): the tile as it is now, null off the world.
pub fn world_get_tile(cx: &Cx, this: World, x: i32, y: i32) -> Result<Option<TileValue>> {
    part::<World>(this, Tag::World)?;
    if !fastrsc_world::map::world_area::within_world(x, y) {
        return Ok(None);
    }
    let tile = world(cx, |w| tile_value::Tile {
        traversal_mask: w.collision.traversal_mask(x, y) as i8,
        projectile_allowed: w.collision.projectile_allowed(x, y),
        overlay: w.landscape().overlay(x, y),
    });
    Ok(Some(cx.content().heap.alloc(tile)))
}

pub fn world_get_tile_point(cx: &Cx, this: World, point: Option<Point>) -> Result<Option<TileValue>> {
    let point = point.ok_or_else(Fault::null)?;
    world_get_tile(cx, this, point.get_x(cx)?, point.get_y(cx)?)
}

/// `getFishingTrawler(player)` (World.java:661-673): the game of the boat the player is aboard, the east boat's
/// first.
pub fn world_get_fishing_trawler(
    cx: &Cx,
    _this: World,
    player: Option<Player>,
) -> Result<Option<crate::api::content::minigame::fishingtrawler::fishing_trawler::FishingTrawler>> {
    crate::eng::api::content::minigame::fishingtrawler::fishing_trawler::of_player(cx, player)
}

/// `getFishingTrawler(boat)` (World.java:646-659): the boat's game, or a new one in the event handler when it has
/// none or its game is over.
pub fn world_get_fishing_trawler_trawler_boat(
    cx: &Cx,
    _this: World,
    boat: crate::api::content::minigame::fishingtrawler::fishing_trawler::TrawlerBoat,
) -> Result<Option<crate::api::content::minigame::fishingtrawler::fishing_trawler::FishingTrawler>> {
    crate::eng::api::content::minigame::fishingtrawler::fishing_trawler::of_boat(cx, boat).map(Some)
}

/// `getCombatOdyssey` (World.java:564-572): the tiers, which a world without the odyssey has none of. Those of a
/// world with it are `defs/extras/CombatOdyssey.json`'s, read at the first call and kept.
pub fn world_get_combat_odyssey(
    cx: &Cx,
    _this: World,
) -> Result<Option<crate::api::content::minigame::combatodyssey::combat_odyssey_data::CombatOdysseyData>> {
    if world(cx, |w| w.config.custom.want_combat_odyssey) {
        return crate::eng::api::content::minigame::combatodyssey::combat_odyssey_data::loaded(cx).map(Some);
    }
    part(_this, Tag::CombatOdyssey).map(Some)
}

/// `World.addEntryToSnapshots` (World.java:166-168): kept for the abuse report (ReportHandler.java:36-60), stamped
/// as it is added.
pub fn world_add_entry_to_snapshots(
    cx: &Cx,
    _this: World,
    snapshot: crate::api::model::snapshot::snapshot::Snapshot,
) -> Result<()> {
    let (owner, message) = {
        let content = cx.content();
        let s = content.heap.get::<crate::eng::objects::SnapshotObj>(snapshot.0)?;
        (s.owner.clone(), s.message.clone())
    };
    world(cx, |w| {
        let now = w.wall_time();
        w.snapshots.add(&owner, message.as_deref(), now);
    });
    Ok(())
}

/// The calendar day of the world's clock in the host's time zone (World.java:557-559).
pub fn world_today(cx: &Cx, this: World) -> Result<crate::ext::java::time::local_date::LocalDate> {
    check(this)?;
    let d = world(cx, |w| fastrsc_server::calendar::local_date(w.wall_time(), (w.zone.rules)(w.wall_time())));
    Ok(crate::eng::ext::java::time::local_date::of(cx, d))
}

/// `engine()`: the engine's world.
pub fn world_engine(_cx: &Cx, this: World) -> Result<crate::ext::fastrsc::server::model::game_world::GameWorld> {
    check(this)?;
    Ok(crate::eng::ext::fastrsc::server::model::game_world::handle())
}

/// `World.getQuests` (World.java:377-379): in the order they were registered; a copy for a caller that reads it.
pub fn world_get_quests(
    cx: &Cx,
    this: World,
) -> Result<crate::lang::List<std::rc::Rc<dyn crate::api::plugins::quest_interface::QuestInterface>>> {
    check(this)?;
    Ok(crate::lang::List::from_vec(cx.content().registered.quests()))
}

/// `World.addGlobalMessage` (World.java:477-480): the engine's queue for this world's global-message phase, and
/// every other world's.
pub fn world_add_global_message(
    cx: &Cx,
    _this: World,
    private_message: crate::api::model::global_message::GlobalMessage,
) -> Result<()> {
    let line = cx.content().heap.get::<crate::eng::api::model::global_message::Line>(private_message.0)?;
    let p = handles::player_id(line.player)?;
    world(cx, |w| fastrsc_server::player::global_chat::add(w, p, &line.message));
    Ok(())
}

/// `World.getWorldLoader` (World.java:545-551): the world's landscape loader, for `::reloadworld`.
pub fn world_get_world_loader(cx: &Cx, this: World) -> Result<Option<crate::api::io::world_loader::WorldLoader>> {
    part::<World>(this, Tag::World)?;
    Ok(Some(cx.content().heap.alloc(crate::eng::api::io::world_loader::Loader)))
}
