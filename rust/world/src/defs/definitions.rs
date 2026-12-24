use super::{
    ArrowHeadDef, BoundaryDef, BowStringDef, CerterDef, CookingDef, CraftingDef, DartTipDef, FiremakingDef, FishingDef,
    GemDef, HarvestingDef, HerbDef, HerbSecondDef, ItemDef, LogCutDef, MiningDef, NpcDef, PerfectCookingDef, PrayerDef,
    RunecraftDef, SceneryDef, SmeltingDef, SmithingDef, SpellDef, TelePoint, TileDef, UnidentifiedHerbDef,
    WoodcuttingDef,
};
use crate::ordered::{OrderedMap, OrderedSet};
use crate::shape::record;

record! {
    /// Every definition `EntityHandler.load` reads (`EntityHandler.java:156-224`), one component per field of
    /// upstream's `EntityHandler`, named after it.
    ///
    /// Items and NPCs are lists in load order, and upstream looks them up by position (`EntityHandler.java:834-912`):
    /// an item's `id` field is not where it is found. The keyed maps are lookups only; nothing upstream walks them in
    /// an order that shows.
    ///
    /// `items_patch` and `npcs_patch`: the patch definitions for configs older than 85, applied to `items` and `npcs`
    /// by position; empty otherwise
    ///
    /// `npc_names`: the NPC names, from `npcs_patch` for configs older than 85, else from `npcs`
    /// (`EntityHandler.java:337-344`)
    pub struct Definitions {
        pub items: Vec<ItemDef>,
        pub items_patch: Vec<ItemDef>,
        pub npcs: Vec<NpcDef>,
        pub npcs_patch: Vec<NpcDef>,
        pub npc_names: OrderedSet<String>,
        pub npc_names_lower_case: OrderedSet<String>,
        pub doors: Vec<BoundaryDef>,
        pub game_objects: Vec<SceneryDef>,
        pub prayers: Vec<PrayerDef>,
        pub spells: Vec<SpellDef>,
        pub tiles: Vec<TileDef>,
        pub herb_seconds: Vec<HerbSecondDef>,
        pub dart_tips: OrderedMap<i32, DartTipDef>,
        pub gems: OrderedMap<i32, GemDef>,
        pub log_cut: OrderedMap<i32, LogCutDef>,
        pub bow_string: OrderedMap<i32, BowStringDef>,
        pub arrow_heads: OrderedMap<i32, ArrowHeadDef>,
        pub firemaking: OrderedMap<i32, FiremakingDef>,
        pub item_affected_types: OrderedMap<i32, Vec<i32>>,
        pub item_un_ident_herb: OrderedMap<i32, UnidentifiedHerbDef>,
        pub item_herb: OrderedMap<i32, HerbDef>,
        pub item_edible_heals: OrderedMap<i32, i32>,
        pub item_cooking: OrderedMap<i32, CookingDef>,
        pub item_perfect_cooking: OrderedMap<i32, PerfectCookingDef>,
        pub item_smelting: OrderedMap<i32, SmeltingDef>,
        pub item_smithing: Vec<SmithingDef>,
        pub item_crafting: OrderedMap<i32, CraftingDef>,
        pub object_mining: OrderedMap<i32, MiningDef>,
        pub object_woodcutting: OrderedMap<i32, WoodcuttingDef>,
        pub object_runecraft: OrderedMap<i32, RunecraftDef>,
        pub object_fishing: OrderedMap<i32, Vec<FishingDef>>,
        pub object_harvesting: OrderedMap<i32, HarvestingDef>,
        pub object_tele_points: OrderedMap<i64, TelePoint>,
        pub certers: OrderedMap<i32, CerterDef>,
    }
}

fn at<T>(list: &[T], index: i32) -> Option<&T> {
    usize::try_from(index).ok().and_then(|i| list.get(i))
}

impl Definitions {
    /// `EntityHandler.getItemDef`: by position in load order, `None` outside the list.
    pub fn item(&self, index: i32) -> Option<&ItemDef> {
        at(&self.items, index)
    }

    /// `EntityHandler.getNpcDef`: by position in load order, `None` outside the list.
    pub fn npc(&self, index: i32) -> Option<&NpcDef> {
        at(&self.npcs, index)
    }

    /// `EntityHandler.getDoorDef`.
    pub fn boundary(&self, id: i32) -> Option<&BoundaryDef> {
        at(&self.doors, id)
    }

    /// `EntityHandler.getGameObjectDef`.
    pub fn scenery(&self, id: i32) -> Option<&SceneryDef> {
        at(&self.game_objects, id)
    }

    /// `EntityHandler.getTileDef`.
    pub fn tile(&self, id: i32) -> Option<&TileDef> {
        at(&self.tiles, id)
    }

    /// The key `object_tele_points` holds a tile's tele point under.
    pub fn tile_key(x: i32, y: i32) -> i64 {
        (x as i64) << 32 | (y as i64 & 0xFFFF_FFFF)
    }
}
