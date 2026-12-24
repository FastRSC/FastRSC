//! `EntityHandler` (external/EntityHandler.java): the world image's definitions, by id. A definition's handle is
//! its id, so two lookups of one id are one object, as the Java facade's per-id views are.

use crate::api::constants::spells::Spells;
use crate::api::external::certer_def::CerterDef;
use crate::api::external::entity_handler::EntityHandler;
use crate::api::external::firemaking_def::FiremakingDef;
use crate::api::external::game_object_def::GameObjectDef;
use crate::api::external::item_arrow_head_def::ItemArrowHeadDef;
use crate::api::external::item_bow_string_def::ItemBowStringDef;
use crate::api::external::item_cooking_def::ItemCookingDef;
use crate::api::external::item_crafting_def::ItemCraftingDef;
use crate::api::external::item_dart_tip_def::ItemDartTipDef;
use crate::api::external::item_definition::ItemDefinition;
use crate::api::external::item_gem_def::ItemGemDef;
use crate::api::external::item_herb_def::ItemHerbDef;
use crate::api::external::item_herb_second::ItemHerbSecond;
use crate::api::external::item_log_cut_def::ItemLogCutDef;
use crate::api::external::item_smithing_def::ItemSmithingDef;
use crate::api::external::item_un_ident_herb_def::ItemUnIdentHerbDef;
use crate::api::external::npc_def::NPCDef;
use crate::api::external::object_fishing_def::ObjectFishingDef;
use crate::api::external::object_harvesting_def::ObjectHarvestingDef;
use crate::api::external::object_mining_def::ObjectMiningDef;
use crate::api::external::object_runecraft_def::ObjectRunecraftDef;
use crate::api::external::object_woodcutting_def::ObjectWoodcuttingDef;
use crate::api::external::spell_def::SpellDef;
use crate::api::model::point::Point;
use crate::api::model::tele_point::TelePoint;
use crate::cx::Cx;
use crate::eng::api::model::{point, tele_point};
use crate::eng::engine;
use crate::eng::handles::{self, Tag};
use crate::eng::world;
use crate::fault::Throwable;
use crate::fault::{Fault, Result};
use crate::lang::List;
use fastrsc_world::defs::Definitions;

fn handler(this: EntityHandler) -> Result<()> {
    if handles::is(this.0, Tag::EntityHandler) { Ok(()) } else { Err(Fault::null()) }
}

/// The handle of the definition at `id`, which the caller found.
fn at<T: crate::handle::HandleType>(tag: Tag, id: i32) -> T {
    T::of(handles::make(tag, id as u64))
}

pub(crate) fn item_def(id: i32) -> ItemDefinition {
    at(Tag::ItemDef, id)
}

pub fn entity_handler_get_item_def(cx: &Cx, this: EntityHandler, id: i32) -> Result<Option<ItemDefinition>> {
    handler(this)?;
    Ok(world(cx, |w| w.image.definitions.item(id).is_some()).then(|| item_def(id)))
}

pub fn entity_handler_get_npc_def(cx: &Cx, this: EntityHandler, id: i32) -> Result<Option<NPCDef>> {
    handler(this)?;
    Ok(world(cx, |w| w.image.definitions.npc(id).is_some()).then(|| at(Tag::NpcDef, id)))
}

pub fn entity_handler_get_game_object_def(cx: &Cx, this: EntityHandler, id: i32) -> Result<Option<GameObjectDef>> {
    handler(this)?;
    Ok(world(cx, |w| w.image.definitions.scenery(id).is_some()).then(|| at(Tag::SceneryDef, id)))
}

/// `EntityHandler.getNpcNameLowerCase`: the name where an NPC has it, else the empty string.
pub fn entity_handler_get_npc_name_lower_case(cx: &Cx, this: EntityHandler, name: &str) -> Result<String> {
    handler(this)?;
    let known = world(cx, |w| w.image.definitions.npc_names_lower_case.contains(&name.to_string()));
    Ok(if known { name.to_string() } else { String::new() })
}

/// A skilling definition by its key: null for a key the table lacks.
fn keyed<T: crate::handle::HandleType>(
    cx: &Cx,
    tag: Tag,
    id: i32,
    has: impl FnOnce(&Definitions, i32) -> bool,
) -> Option<T> {
    world(cx, |w| has(&w.image.definitions, id)).then(|| T::of(handles::make(tag, u64::from(id as u32))))
}

pub fn entity_handler_get_certer_def(cx: &Cx, this: EntityHandler, id: i32) -> Result<Option<CerterDef>> {
    handler(this)?;
    Ok(keyed(cx, Tag::CerterDef, id, |d, id| d.certers.contains_key(&id)))
}

pub fn entity_handler_get_crafting_def(cx: &Cx, this: EntityHandler, id: i32) -> Result<Option<ItemCraftingDef>> {
    handler(this)?;
    Ok(keyed(cx, Tag::CraftingDef, id, |d, id| d.item_crafting.contains_key(&id)))
}

pub fn entity_handler_get_firemaking_def(cx: &Cx, this: EntityHandler, id: i32) -> Result<Option<FiremakingDef>> {
    handler(this)?;
    Ok(keyed(cx, Tag::FiremakingDef, id, |d, id| d.firemaking.contains_key(&id)))
}

pub fn entity_handler_get_item_arrow_head_def(
    cx: &Cx,
    this: EntityHandler,
    id: i32,
) -> Result<Option<ItemArrowHeadDef>> {
    handler(this)?;
    Ok(keyed(cx, Tag::ArrowHeadDef, id, |d, id| d.arrow_heads.contains_key(&id)))
}

pub fn entity_handler_get_item_bow_string_def(
    cx: &Cx,
    this: EntityHandler,
    id: i32,
) -> Result<Option<ItemBowStringDef>> {
    handler(this)?;
    Ok(keyed(cx, Tag::BowStringDef, id, |d, id| d.bow_string.contains_key(&id)))
}

pub fn entity_handler_get_item_dart_tip_def(cx: &Cx, this: EntityHandler, id: i32) -> Result<Option<ItemDartTipDef>> {
    handler(this)?;
    Ok(keyed(cx, Tag::DartTipDef, id, |d, id| d.dart_tips.contains_key(&id)))
}

pub fn entity_handler_get_item_gem_def(cx: &Cx, this: EntityHandler, id: i32) -> Result<Option<ItemGemDef>> {
    handler(this)?;
    Ok(keyed(cx, Tag::GemDef, id, |d, id| d.gems.contains_key(&id)))
}

pub fn entity_handler_get_item_herb_def(cx: &Cx, this: EntityHandler, id: i32) -> Result<Option<ItemHerbDef>> {
    handler(this)?;
    Ok(keyed(cx, Tag::HerbDef, id, |d, id| d.item_herb.contains_key(&id)))
}

pub fn entity_handler_get_item_log_cut_def(cx: &Cx, this: EntityHandler, id: i32) -> Result<Option<ItemLogCutDef>> {
    handler(this)?;
    Ok(keyed(cx, Tag::LogCutDef, id, |d, id| d.log_cut.contains_key(&id)))
}

pub fn entity_handler_get_object_harvesting_def(
    cx: &Cx,
    this: EntityHandler,
    id: i32,
) -> Result<Option<ObjectHarvestingDef>> {
    handler(this)?;
    Ok(keyed(cx, Tag::HarvestingDef, id, |d, id| d.object_harvesting.contains_key(&id)))
}

pub fn entity_handler_get_object_mining_def(cx: &Cx, this: EntityHandler, id: i32) -> Result<Option<ObjectMiningDef>> {
    handler(this)?;
    Ok(keyed(cx, Tag::MiningDef, id, |d, id| d.object_mining.contains_key(&id)))
}

pub fn entity_handler_get_object_runecraft_def(
    cx: &Cx,
    this: EntityHandler,
    id: i32,
) -> Result<Option<ObjectRunecraftDef>> {
    handler(this)?;
    Ok(keyed(cx, Tag::RunecraftDef, id, |d, id| d.object_runecraft.contains_key(&id)))
}

/// `getObjectTelePoint` (EntityHandler.java:968-977): the tile's tele point, for its own command or any command when
/// none is named; a point with no command of its own throws on a named one, as `equalsIgnoreCase` of null does.
pub fn entity_handler_get_object_tele_point(
    cx: &Cx,
    this: EntityHandler,
    location: Option<Point>,
    command: Option<&str>,
) -> Result<Option<TelePoint>> {
    handler(this)?;
    let (x, y) = point::xy(location.ok_or_else(Fault::null)?)?;
    let Some(t) = world(cx, |w| w.image.definitions.object_tele_points.get(&Definitions::tile_key(x, y)).cloned())
    else {
        return Ok(None);
    };
    if let Some(command) = command {
        let own = t.command.as_deref().ok_or_else(Fault::null)?;
        if !fastrsc_java::string::equals_ignore_case(own, command) {
            return Ok(None);
        }
    }
    Ok(Some(tele_point::made(cx, i32::from(t.x), i32::from(t.y), t.command)))
}

pub fn entity_handler_get_object_woodcutting_def(
    cx: &Cx,
    this: EntityHandler,
    id: i32,
) -> Result<Option<ObjectWoodcuttingDef>> {
    handler(this)?;
    Ok(keyed(cx, Tag::WoodcuttingDef, id, |d, id| d.object_woodcutting.contains_key(&id)))
}

pub fn entity_handler_get_item_un_ident_herb_def(
    cx: &Cx,
    this: EntityHandler,
    id: i32,
) -> Result<Option<ItemUnIdentHerbDef>> {
    handler(this)?;
    Ok(keyed(cx, Tag::UnIdentHerbDef, id, |d, id| d.item_un_ident_herb.contains_key(&id)))
}

pub fn entity_handler_get_item_cooking_def(cx: &Cx, this: EntityHandler, id: i32) -> Result<Option<ItemCookingDef>> {
    handler(this)?;
    Ok(keyed(cx, Tag::CookingDef, id, |d, id| d.item_cooking.contains_key(&id)))
}

/// `getObjectFishingDef` (EntityHandler.java:105-117): the spot's way for the click, null for no spot.
pub fn entity_handler_get_object_fishing_def(
    cx: &Cx,
    this: EntityHandler,
    id: i32,
    click: i32,
) -> Result<Option<ObjectFishingDef>> {
    handler(this)?;
    let Some(ways) = world(cx, |w| w.image.definitions.object_fishing.get(&id).map(Vec::len)) else { return Ok(None) };
    match usize::try_from(click) {
        Ok(k) if k < ways => Ok(Some(crate::eng::api::external::object_fishing_def::way(id, k))),
        _ => Err(Fault::with(
            Throwable::ArrayIndexOutOfBoundsException,
            format!("Index {click} out of bounds for length {ways}"),
        )),
    }
}

/// `getItemHerbSecond` (EntityHandler.java:224-231): the first record of the pair.
pub fn entity_handler_get_item_herb_second(
    cx: &Cx,
    this: EntityHandler,
    second_id: i32,
    unfinished_id: i32,
) -> Result<Option<ItemHerbSecond>> {
    handler(this)?;
    let found = world(cx, |w| {
        w.image
            .definitions
            .herb_seconds
            .iter()
            .position(|d| d.second_id == second_id && d.unfinished_id == unfinished_id)
    });
    Ok(found.map(|at| ItemHerbSecond(handles::make(Tag::HerbSecondDef, at as u64))))
}

/// `getSmithingDef` (EntityHandler.java:252-257): null off the list.
pub fn entity_handler_get_smithing_def(cx: &Cx, this: EntityHandler, id: i32) -> Result<Option<ItemSmithingDef>> {
    handler(this)?;
    let count = world(cx, |w| w.image.definitions.item_smithing.len());
    Ok(usize::try_from(id)
        .ok()
        .filter(|at| *at < count)
        .map(|at| ItemSmithingDef(handles::make(Tag::SmithingDef, at as u64))))
}

/// `getSpellDef(Spells)` (EntityHandler.java:268-270): the spell named as the constant, null for none.
pub fn entity_handler_get_spell_def(cx: &Cx, this: EntityHandler, spell_enum: Spells) -> Result<Option<SpellDef>> {
    handler(this)?;
    let found = engine(cx, |w| fastrsc_server::player::magic::spell_def_named(w, spell_enum.name()))?;
    Ok(found.map(|(at, _)| SpellDef(handles::make(Tag::SpellDef, at as u64))))
}

/// `items`: every item's definition, by id; one list for the world, as the definitions never change.
struct Items(List<ItemDefinition>);

impl crate::cx::Statics for Items {
    fn init(cx: &Cx) -> Result<Items> {
        let count = world(cx, |w| w.image.definitions.items.len());
        Ok(Items(List::from_vec((0..count as i32).map(item_def).collect())))
    }
}

pub fn entity_handler_items(cx: &Cx, this: EntityHandler) -> Result<List<ItemDefinition>> {
    handler(this)?;
    Ok(cx.statics::<Items>()?.0.clone())
}
