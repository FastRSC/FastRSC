//! `ServerData`: one world's server data loaded whole: the defs, the locs, the skill extras and the collision map.
//! Each lookup by id answers as the server's `EntityHandler` getter for the same table: none for an id with no entry,
//! negative and out-of-range ids included, unless noted (EntityHandler.java:32 at df86308af).

use std::any::{Any, TypeId};
use std::collections::HashMap;
use std::io;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use crate::defs::{
    CookingDef, CraftingDef, DoorDefs, EquipmentTabItems, ExtraDefs, HerbSecondDef, ItemDef, ItemDefs, LogCutDef,
    MiningDef, NpcDef, NpcDefs, ObjectDef, ObjectDefs, ProductDef, RunecraftDef, SmeltingDef, SmithingDef, SpellDef,
    TileDefs, WoodcuttingDef, boundary_locs, ground_item_locs, npc_locs, object_tele_points, scenery_locs,
};
use crate::landscape::LandscapeSource;
use crate::log;
use crate::server_conf::ServerConf;
use crate::world::CollisionMap;
use crate::world_profile::WorldProfile;

const LOG: &str = "openrsc.gamedata.ServerData";

/// A fishing spot's command: the net it takes, the bait it spends, the fish it catches.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FishingDef {
    pub net_id: i32,
    pub bait_id: i32,
    pub fish: Vec<FishDef>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FishDef {
    pub fish_id: i32,
    pub required_level: i32,
    pub exp: i32,
}

/// Java's `at(arr, i)` over a table projected from `map`: none for a negative id.
fn at<T>(map: &HashMap<i32, T>, id: i32) -> Option<&T> {
    if id < 0 { None } else { map.get(&id) }
}

/// A static NPC spawn and its roam box, in tiles; `z` is the server's `y`.
///
/// `server_index` is the spawn's position in load order, which is the index a freshly booted members world gives it:
/// the server registers spawns in that order and each takes the lowest free index. A world that skips spawns at boot
/// (free-to-play, or rats during `mice_to_meet_you`) shifts the later indices, which this does not model
/// (WorldPopulator.java:142, EntityList.java:55 and WorldPopulator.java:113 at df86308af).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct NpcSpawn {
    pub server_index: i32,
    pub id: i32,
    pub start_x: i32,
    pub start_z: i32,
    pub min_x: i32,
    pub min_z: i32,
    pub max_x: i32,
    pub max_z: i32,
}

impl NpcSpawn {
    /// Whether tile `(x, z)` is inside the roam box grown by `pad` tiles on every side.
    pub fn within(&self, x: i32, z: i32, pad: i32) -> bool {
        x >= self.min_x - pad && x <= self.max_x + pad && z >= self.min_z - pad && z <= self.max_z + pad
    }
}

pub struct ServerData {
    world: WorldProfile,
    item_defs: ItemDefs,
    door_defs: DoorDefs,
    tile_defs: TileDefs,
    object_defs: ObjectDefs,
    npc_defs: NpcDefs,
    collision_map: CollisionMap,
    scenery_locs: Vec<scenery_locs::Loc>,
    boundary_locs: Vec<boundary_locs::Loc>,
    object_tele_points: Vec<object_tele_points::Point>,
    extra_defs: ExtraDefs,
    npc_locs: Vec<npc_locs::Spawn>,
    ground_item_locs: Vec<ground_item_locs::Spawn>,
    npc_spawns: Vec<NpcSpawn>,
    npc_server_indices_by_id: Vec<Vec<i32>>,
    kept: Kept,
}

/// What callers keep per instance ([`ServerData::kept`]), by its type.
#[derive(Default)]
struct Kept(Mutex<HashMap<TypeId, Arc<dyn Any + Send + Sync>>>);

impl ServerData {
    pub fn load(conf: &ServerConf, world: &WorldProfile, landscape: &LandscapeSource) -> io::Result<ServerData> {
        let t0 = Instant::now();
        log::info(LOG, || {
            format!("Loading game data from server conf tree {} for world {}", conf.root().display(), describe(world))
        });
        let defs = conf.defs();
        let item_defs = ItemDefs::load(&defs.join("ItemDefs.json"), Some(&defs.join("ItemDefsCustom.json")))?;
        log::info(LOG, || format!("Loaded {} item defs", item_defs.size()));
        let door_defs = DoorDefs::load_xml(&defs.join("DoorDef.xml"))?;
        let tile_defs = TileDefs::load_xml(&defs.join("TileDef.xml"))?;
        let object_defs = ObjectDefs::load_xml(&defs.join("GameObjectDef.xml"))?;
        let mut scenery = Vec::new();
        for p in world.scenery_locs(conf) {
            scenery.extend(scenery_locs::load(&p)?);
        }
        let mut boundaries = Vec::new();
        for p in world.boundary_locs(conf) {
            boundaries.extend(boundary_locs::load(&p)?);
        }
        let npc_defs = NpcDefs::load(Some(&defs.join("NpcDefs.json")), Some(&defs.join("NpcDefsCustom.json")))?;
        log::info(LOG, || format!("Loaded {} npc defs", npc_defs.size()));
        let mut loaded_npc_locs = Vec::new();
        for p in world.npc_locs(conf) {
            loaded_npc_locs.extend(npc_locs::load(&p)?);
        }
        let npc_locs = world.apply_npc_fixups(loaded_npc_locs);
        log::info(LOG, || format!("Loaded {} npc spawns", npc_locs.len()));
        // A spawn replaces any earlier one on its tile, and goes last (WorldPopulator.java:379 at df86308af).
        let mut by_tile: Vec<ground_item_locs::Spawn> = Vec::new();
        for p in world.ground_item_locs(conf) {
            for s in ground_item_locs::load(&p)? {
                by_tile.retain(|t| (t.x, t.z) != (s.x, s.z));
                by_tile.push(s);
            }
        }
        log::info(LOG, || format!("Loaded {} ground item spawns", by_tile.len()));
        let tele_points_xml = conf.extras().join("ObjectTelePoints.xml");
        let tele_points =
            if tele_points_xml.exists() { object_tele_points::load(&tele_points_xml)? } else { Vec::new() };
        let extra_defs = ExtraDefs::load(conf)?;
        log::info(LOG, || format!("Loaded skill extras: {}", extra_defs.summary()));
        log::info(LOG, || format!("Loading collision from {}", landscape.describe()));
        let collision_map = CollisionMap::new(landscape, &door_defs, &tile_defs, &scenery, &object_defs, &boundaries)?;
        log::info(LOG, || {
            format!(
                "Loaded collision map ({}x{}) \u{2014} {} scenery, {} boundary locs in {}ms",
                collision_map.width(),
                collision_map.height(),
                scenery.len(),
                boundaries.len(),
                t0.elapsed().as_millis()
            )
        });
        Ok(ServerData::assemble(
            world.clone(),
            item_defs,
            door_defs,
            tile_defs,
            object_defs,
            npc_defs,
            collision_map,
            scenery,
            boundaries,
            tele_points,
            extra_defs,
            npc_locs,
            by_tile,
        ))
    }

    #[allow(clippy::too_many_arguments)]
    pub fn assemble(
        world: WorldProfile,
        item_defs: ItemDefs,
        door_defs: DoorDefs,
        tile_defs: TileDefs,
        object_defs: ObjectDefs,
        npc_defs: NpcDefs,
        collision_map: CollisionMap,
        scenery_locs: Vec<scenery_locs::Loc>,
        boundary_locs: Vec<boundary_locs::Loc>,
        object_tele_points: Vec<object_tele_points::Point>,
        extra_defs: ExtraDefs,
        npc_locs: Vec<npc_locs::Spawn>,
        ground_item_locs: Vec<ground_item_locs::Spawn>,
    ) -> ServerData {
        let t0 = Instant::now();
        // An equipment-tab server makes some items wearable as it loads them (EntityHandler.java:462 at df86308af).
        let item_defs = if world.rules().equipment_tab { EquipmentTabItems::apply(&item_defs) } else { item_defs };
        let (npc_spawns, npc_server_indices_by_id) = index_npc_spawns(&npc_locs);
        log::info(LOG, || {
            format!(
                "Projected server data ({} items, {} npcs, {} spawns, {} spells) in {}ms",
                item_defs.size(),
                npc_defs.size(),
                npc_spawns.len(),
                extra_defs.spells.len(),
                t0.elapsed().as_millis()
            )
        });
        ServerData {
            world,
            item_defs,
            door_defs,
            tile_defs,
            object_defs,
            npc_defs,
            collision_map,
            scenery_locs,
            boundary_locs,
            object_tele_points,
            extra_defs,
            npc_locs,
            ground_item_locs,
            npc_spawns,
            npc_server_indices_by_id,
            kept: Kept::default(),
        }
    }

    /// The `T` kept for this instance, `make` of it on the first ask: what Java keeps in a `WeakHashMap` keyed by the
    /// `ServerData` (`AllTransports.REGISTRIES`, `Banks.WORLDS`), which lives as long as the instance does. `make` runs
    /// outside the lock, so it may ask for another type's; of two threads making one, the first kept wins.
    pub fn kept<T: Any + Send + Sync>(&self, make: impl FnOnce(&ServerData) -> T) -> Arc<T> {
        let key = TypeId::of::<T>();
        if let Some(v) = self.kept.0.lock().unwrap_or_else(|e| e.into_inner()).get(&key) {
            return Arc::clone(v).downcast::<T>().unwrap_or_else(|_| unreachable!("kept by its own type"));
        }
        let made: Arc<dyn Any + Send + Sync> = Arc::new(make(self));
        let v = Arc::clone(self.kept.0.lock().unwrap_or_else(|e| e.into_inner()).entry(key).or_insert(made));
        v.downcast::<T>().unwrap_or_else(|_| unreachable!("kept by its own type"))
    }

    /// This data with `npc_locs` for its NPC spawns, each at its position as its [`NpcSpawn::server_index`]; every
    /// other definition, and the collision map, is this data's. A spawn whose id is no NPC's holds its index for an NPC
    /// that never enters the world.
    pub fn with_npc_locs(mut self, npc_locs: Vec<npc_locs::Spawn>) -> ServerData {
        let (npc_spawns, npc_server_indices_by_id) = index_npc_spawns(&npc_locs);
        self.npc_locs = npc_locs;
        self.npc_spawns = npc_spawns;
        self.npc_server_indices_by_id = npc_server_indices_by_id;
        // A new instance in Java: nothing kept of the old one carries over.
        self.kept = Kept::default();
        self
    }

    pub fn item(&self, item_id: i32) -> Option<&ItemDef> {
        self.item_defs.get(item_id)
    }

    pub fn is_stackable(&self, item_id: i32) -> bool {
        self.item(item_id).is_some_and(|d| d.stackable)
    }

    /// Whether any quantity of `item_id` takes one inventory slot when withdrawn: a stackable, or, on a world with bank
    /// notes, an item the bank can hand out as notes. False for an unknown id (Bank.java:476 at df86308af).
    pub fn rides_as_stack(&self, item_id: i32) -> bool {
        self.item(item_id).is_some_and(|d| d.stackable || (self.world.rules().bank_notes && d.bank_noteable()))
    }

    /// Whether `item_id` is withdrawn as notes: it [rides as a stack](Self::rides_as_stack) but does not stack itself.
    pub fn rides_as_notes(&self, item_id: i32) -> bool {
        self.item(item_id).is_some_and(|d| !d.stackable && self.world.rules().bank_notes && d.bank_noteable())
    }

    pub fn npc(&self, npc_id: i32) -> Option<&NpcDef> {
        self.npc_defs.get(npc_id)
    }

    pub fn object(&self, scenery_id: i32) -> Option<&ObjectDef> {
        self.object_defs.get(scenery_id)
    }

    /// See [`DoorDefs::is_generic_free_door`].
    pub fn is_generic_free_door(&self, boundary_id: i32) -> bool {
        self.door_defs.is_generic_free_door(boundary_id)
    }

    /// See [`ObjectDefs::is_generic_free_door`].
    pub fn is_generic_free_scenery_door(&self, scenery_id: i32) -> bool {
        self.object_defs.is_generic_free_door(scenery_id)
    }

    pub fn world(&self) -> &WorldProfile {
        &self.world
    }

    pub fn item_defs(&self) -> &ItemDefs {
        &self.item_defs
    }

    pub fn door_defs(&self) -> &DoorDefs {
        &self.door_defs
    }

    pub fn tile_defs(&self) -> &TileDefs {
        &self.tile_defs
    }

    pub fn object_defs(&self) -> &ObjectDefs {
        &self.object_defs
    }

    pub fn npc_defs(&self) -> &NpcDefs {
        &self.npc_defs
    }

    pub fn collision_map(&self) -> &CollisionMap {
        &self.collision_map
    }

    pub fn scenery_locs(&self) -> &[scenery_locs::Loc] {
        &self.scenery_locs
    }

    pub fn boundary_locs(&self) -> &[boundary_locs::Loc] {
        &self.boundary_locs
    }

    pub fn object_tele_points(&self) -> &[object_tele_points::Point] {
        &self.object_tele_points
    }

    pub fn extra_defs(&self) -> &ExtraDefs {
        &self.extra_defs
    }

    /// The NPC spawns in load order, after [`WorldProfile::apply_npc_fixups`].
    pub fn npc_locs(&self) -> &[npc_locs::Spawn] {
        &self.npc_locs
    }

    /// The ground items the server spawns at start-up, at most one per tile.
    pub fn ground_item_locs(&self) -> &[ground_item_locs::Spawn] {
        &self.ground_item_locs
    }

    /// Whether the server spawns item `item_id` on tile `(x, z)`.
    pub fn is_ground_item_spawn(&self, item_id: i32, x: i32, z: i32) -> bool {
        self.ground_item_locs.iter().rev().find(|s| s.x == x && s.z == z).is_some_and(|s| s.id == item_id)
    }

    /// In load order, so a spawn's position in the list is its [`NpcSpawn::server_index`].
    pub fn npc_spawns(&self) -> &[NpcSpawn] {
        &self.npc_spawns
    }

    pub fn npc_spawn_by_server_index(&self, server_index: i32) -> Option<&NpcSpawn> {
        usize::try_from(server_index).ok().and_then(|i| self.npc_spawns.get(i))
    }

    /// The static spawn of a live NPC: the one at `server_index` when it is NPC `npc_id` and its roam box holds
    /// `(x, z)`, else the spawn of `npc_id` whose roam box holds it, nearest in index, else the one at `server_index`
    /// if it is that NPC. The server registers spawns in load order, so a switch this world's conf has off that keeps
    /// or skips spawns at boot, such as a seasonal event, moves every later index. None when no spawn fits
    /// (WorldPopulator.java:142, WorldPopulator.java:133 and WorldPopulator.java:283 at df86308af).
    pub fn npc_spawn_of(&self, server_index: i32, npc_id: i32, x: i32, z: i32) -> Option<&NpcSpawn> {
        let at = self.npc_spawn_by_server_index(server_index);
        let same = at.filter(|a| a.id == npc_id);
        if let Some(a) = same.filter(|a| a.within(x, z, 0)) {
            return Some(a);
        }
        let mut best: Option<&NpcSpawn> = None;
        for &i in self.npc_server_indices_of(npc_id) {
            let s = &self.npc_spawns[i as usize];
            if s.within(x, z, 0)
                && best.is_none_or(|b| (i - server_index).abs() < (b.server_index - server_index).abs())
            {
                best = Some(s);
            }
        }
        best.or(same)
    }

    /// The server index of every static spawn of NPC `npc_id`, ascending; empty when it has none.
    pub fn npc_server_indices_of(&self, npc_id: i32) -> &[i32] {
        usize::try_from(npc_id).ok().and_then(|i| self.npc_server_indices_by_id.get(i)).map_or(&[], Vec::as_slice)
    }

    /// The spell at position `spell_id` of `SpellDef.xml`, the id the server looks spells up by
    /// (EntityHandler.java:1027 at df86308af).
    pub fn spell(&self, spell_id: i32) -> Option<&SpellDef> {
        usize::try_from(spell_id).ok().and_then(|i| self.extra_defs.spells.get(i))
    }

    /// Hits healed by eating `item_id`; 0 when it is not edible (EntityHandler.java:845 at df86308af).
    pub fn heal_for(&self, item_id: i32) -> i32 {
        if item_id < 0 {
            return 0;
        }
        self.extra_defs.edible_heals.get(&item_id).copied().unwrap_or(0)
    }

    pub fn mining(&self, scenery_id: i32) -> Option<&MiningDef> {
        if scenery_id < 0 {
            return None;
        }
        self.extra_defs.mining.get(&scenery_id)
    }

    pub fn woodcutting(&self, scenery_id: i32) -> Option<&WoodcuttingDef> {
        if scenery_id < 0 {
            return None;
        }
        self.extra_defs.woodcutting.get(&scenery_id)
    }

    pub fn cooking(&self, raw_item_id: i32) -> Option<&CookingDef> {
        at(&self.extra_defs.cooking, raw_item_id)
    }

    pub fn smelting(&self, ore_id: i32) -> Option<&SmeltingDef> {
        at(&self.extra_defs.smelting, ore_id)
    }

    /// The fish the spot's `command_index`th command catches.
    pub fn fishing(&self, spot_scenery_id: i32, command_index: i32) -> Option<FishingDef> {
        let spots = at(&self.extra_defs.fishing, spot_scenery_id)?;
        let s = usize::try_from(command_index).ok().and_then(|i| spots.get(i))?;
        Some(FishingDef {
            net_id: s.net_id,
            bait_id: s.bait_id,
            fish: s
                .fish
                .iter()
                .map(|f| FishDef { fish_id: f.fish_id, required_level: f.required_level, exp: f.exp })
                .collect(),
        })
    }

    /// The first smithing def that makes `item_id`.
    pub fn smithing(&self, item_id: i32) -> Option<&SmithingDef> {
        if item_id < 0 {
            return None;
        }
        self.extra_defs.smithing.iter().find(|d| d.item_id == item_id)
    }

    pub fn runecraft(&self, altar_scenery_id: i32) -> Option<&RunecraftDef> {
        at(&self.extra_defs.runecraft, altar_scenery_id)
    }

    pub fn crafting(&self, id: i32) -> Option<&CraftingDef> {
        at(&self.extra_defs.crafting, id)
    }

    pub fn gem(&self, uncut_id: i32) -> Option<&ProductDef> {
        at(&self.extra_defs.gems, uncut_id)
    }

    pub fn herb(&self, herb_id: i32) -> Option<&ProductDef> {
        at(&self.extra_defs.herbs, herb_id)
    }

    /// The first def that mixes `second_id` into `unfinished_id`.
    pub fn herb_second(&self, second_id: i32, unfinished_id: i32) -> Option<&HerbSecondDef> {
        if second_id < 0 {
            return None;
        }
        self.extra_defs.herb_seconds.iter().find(|h| h.second_id == second_id && h.unfinished_id == unfinished_id)
    }

    pub fn un_ident_herb(&self, unident_id: i32) -> Option<&ProductDef> {
        at(&self.extra_defs.unident_herbs, unident_id)
    }

    pub fn log_cut(&self, log_id: i32) -> Option<&LogCutDef> {
        at(&self.extra_defs.log_cut, log_id)
    }

    pub fn bow_string(&self, unstrung_id: i32) -> Option<&ProductDef> {
        at(&self.extra_defs.bow_strings, unstrung_id)
    }

    /// Item id to hits healed, for every edible item.
    pub fn edible_heals(&self) -> &std::collections::HashMap<i32, i32> {
        &self.extra_defs.edible_heals
    }

    /// The wear types wielding one of `wield_type` takes off; none for a type with no entry.
    pub fn affected_types(&self, wield_type: i32) -> &[i32] {
        if wield_type < 0 {
            return &[];
        }
        self.extra_defs.affected_types.get(&wield_type).map_or(&[], Vec::as_slice)
    }

    /// Whether wielding `new_item_id` takes worn `worn_item_id` off, decided as the server does for one pair: the
    /// incoming item's affected types name the worn item's wear type. False for the same id, and when either id is
    /// unknown or not wearable (Item.java:243 at df86308af).
    pub fn displaces(&self, new_item_id: i32, worn_item_id: i32) -> bool {
        if new_item_id == worn_item_id {
            return false;
        }
        let (Some(incoming), Some(worn)) = (self.item(new_item_id), self.item(worn_item_id)) else { return false };
        if !incoming.wearable || !worn.wearable {
            return false;
        }
        self.affected_types(incoming.wearable_id).contains(&worn.wearable_id)
    }
}

/// The spawns in load order, each its position as its server index, and each NPC id's indices.
fn index_npc_spawns(npc_locs: &[npc_locs::Spawn]) -> (Vec<NpcSpawn>, Vec<Vec<i32>>) {
    let mut spawns = Vec::with_capacity(npc_locs.len());
    let mut max_spawn_id = -1;
    for (i, s) in npc_locs.iter().enumerate() {
        spawns.push(NpcSpawn {
            server_index: i as i32,
            id: s.id,
            start_x: s.start.x,
            start_z: s.start.z,
            min_x: s.min.x,
            min_z: s.min.z,
            max_x: s.max.x,
            max_z: s.max.z,
        });
        max_spawn_id = max_spawn_id.max(s.id);
    }
    let mut by_id = vec![Vec::new(); (max_spawn_id + 1) as usize];
    for s in &spawns {
        if s.id >= 0 {
            by_id[s.id as usize].push(s.server_index);
        }
    }
    (spawns, by_id)
}

/// `WorldProfile.toString()`. Java's features are a `Set.copyOf`, whose order is the JVM run's; here they go in
/// declaration order.
fn describe(world: &WorldProfile) -> String {
    let features: Vec<&str> = world.features().iter().map(|f| f.java_name()).collect();
    format!(
        "WorldProfile[{} map={} locs={}{} [{}]]",
        world.name(),
        world.based_map_data(),
        world.location_data(),
        if world.member_world() { " members" } else { " f2p" },
        features.join(", ")
    )
}
