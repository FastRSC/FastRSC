use crate::api::constants::spells::Spells;
use crate::api::external::certer_def::CerterDef;
use crate::api::external::firemaking_def::FiremakingDef;
use crate::api::external::game_object_def::GameObjectDef;
use crate::api::external::item_arrow_head_def::ItemArrowHeadDef;
use crate::api::external::item_bow_string_def::ItemBowStringDef;
use crate::api::external::item_crafting_def::ItemCraftingDef;
use crate::api::external::item_dart_tip_def::ItemDartTipDef;
use crate::api::external::item_definition::ItemDefinition;
use crate::api::external::item_gem_def::ItemGemDef;
use crate::api::external::item_herb_def::ItemHerbDef;
use crate::api::external::item_herb_second::ItemHerbSecond;
use crate::api::external::item_log_cut_def::ItemLogCutDef;
use crate::api::external::item_smithing_def::ItemSmithingDef;
use crate::api::external::npc_def::NPCDef;
use crate::api::external::object_fishing_def::ObjectFishingDef;
use crate::api::external::object_harvesting_def::ObjectHarvestingDef;
use crate::api::external::object_mining_def::ObjectMiningDef;
use crate::api::external::object_runecraft_def::ObjectRunecraftDef;
use crate::api::external::object_woodcutting_def::ObjectWoodcuttingDef;
use crate::api::external::spell_def::SpellDef;
use crate::api::model::point::Point;
use crate::api::model::tele_point::TelePoint;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.external.EntityHandler`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct EntityHandler(pub Handle);
handle!(EntityHandler);
impl EntityHandler {
    pub fn items(self, cx: &Cx) -> Result<List<ItemDefinition>> {
        crate::eng::api::external::entity_handler::entity_handler_items(cx, self)
    }
    pub fn get_certer_def(self, cx: &Cx, _id: i32) -> Result<Option<CerterDef>> {
        crate::eng::api::external::entity_handler::entity_handler_get_certer_def(cx, self, _id)
    }
    pub fn get_crafting_def(self, cx: &Cx, _id: i32) -> Result<Option<ItemCraftingDef>> {
        crate::eng::api::external::entity_handler::entity_handler_get_crafting_def(cx, self, _id)
    }
    pub fn get_firemaking_def(self, cx: &Cx, _id: i32) -> Result<Option<FiremakingDef>> {
        crate::eng::api::external::entity_handler::entity_handler_get_firemaking_def(cx, self, _id)
    }
    pub fn get_game_object_def(self, cx: &Cx, _id: i32) -> Result<Option<GameObjectDef>> {
        crate::eng::api::external::entity_handler::entity_handler_get_game_object_def(cx, self, _id)
    }
    pub fn get_item_arrow_head_def(self, cx: &Cx, _id: i32) -> Result<Option<ItemArrowHeadDef>> {
        crate::eng::api::external::entity_handler::entity_handler_get_item_arrow_head_def(cx, self, _id)
    }
    pub fn get_item_bow_string_def(self, cx: &Cx, _id: i32) -> Result<Option<ItemBowStringDef>> {
        crate::eng::api::external::entity_handler::entity_handler_get_item_bow_string_def(cx, self, _id)
    }
    pub fn get_item_dart_tip_def(self, cx: &Cx, _id: i32) -> Result<Option<ItemDartTipDef>> {
        crate::eng::api::external::entity_handler::entity_handler_get_item_dart_tip_def(cx, self, _id)
    }
    pub fn get_item_def(self, cx: &Cx, _id: i32) -> Result<Option<ItemDefinition>> {
        crate::eng::api::external::entity_handler::entity_handler_get_item_def(cx, self, _id)
    }
    pub fn get_item_gem_def(self, cx: &Cx, _id: i32) -> Result<Option<ItemGemDef>> {
        crate::eng::api::external::entity_handler::entity_handler_get_item_gem_def(cx, self, _id)
    }
    pub fn get_item_herb_def(self, cx: &Cx, _id: i32) -> Result<Option<ItemHerbDef>> {
        crate::eng::api::external::entity_handler::entity_handler_get_item_herb_def(cx, self, _id)
    }
    pub fn get_item_herb_second(self, cx: &Cx, _second_id: i32, _unfinished_id: i32) -> Result<Option<ItemHerbSecond>> {
        crate::eng::api::external::entity_handler::entity_handler_get_item_herb_second(
            cx,
            self,
            _second_id,
            _unfinished_id,
        )
    }
    pub fn get_item_log_cut_def(self, cx: &Cx, _id: i32) -> Result<Option<ItemLogCutDef>> {
        crate::eng::api::external::entity_handler::entity_handler_get_item_log_cut_def(cx, self, _id)
    }
    pub fn get_npc_def(self, cx: &Cx, _id: i32) -> Result<Option<NPCDef>> {
        crate::eng::api::external::entity_handler::entity_handler_get_npc_def(cx, self, _id)
    }
    pub fn get_npc_name_lower_case(self, cx: &Cx, _name: &str) -> Result<String> {
        crate::eng::api::external::entity_handler::entity_handler_get_npc_name_lower_case(cx, self, _name)
    }
    pub fn get_object_fishing_def(self, cx: &Cx, _id: i32, _click: i32) -> Result<Option<ObjectFishingDef>> {
        crate::eng::api::external::entity_handler::entity_handler_get_object_fishing_def(cx, self, _id, _click)
    }
    pub fn get_object_harvesting_def(self, cx: &Cx, _id: i32) -> Result<Option<ObjectHarvestingDef>> {
        crate::eng::api::external::entity_handler::entity_handler_get_object_harvesting_def(cx, self, _id)
    }
    pub fn get_object_mining_def(self, cx: &Cx, _id: i32) -> Result<Option<ObjectMiningDef>> {
        crate::eng::api::external::entity_handler::entity_handler_get_object_mining_def(cx, self, _id)
    }
    pub fn get_object_runecraft_def(self, cx: &Cx, _id: i32) -> Result<Option<ObjectRunecraftDef>> {
        crate::eng::api::external::entity_handler::entity_handler_get_object_runecraft_def(cx, self, _id)
    }
    pub fn get_object_tele_point(
        self,
        cx: &Cx,
        _location: Option<Point>,
        _command: Option<&str>,
    ) -> Result<Option<TelePoint>> {
        crate::eng::api::external::entity_handler::entity_handler_get_object_tele_point(cx, self, _location, _command)
    }
    pub fn get_object_woodcutting_def(self, cx: &Cx, _id: i32) -> Result<Option<ObjectWoodcuttingDef>> {
        crate::eng::api::external::entity_handler::entity_handler_get_object_woodcutting_def(cx, self, _id)
    }
    pub fn get_smithing_def(self, cx: &Cx, _id: i32) -> Result<Option<ItemSmithingDef>> {
        crate::eng::api::external::entity_handler::entity_handler_get_smithing_def(cx, self, _id)
    }
    pub fn get_spell_def(self, cx: &Cx, _spell_enum: Spells) -> Result<Option<SpellDef>> {
        crate::eng::api::external::entity_handler::entity_handler_get_spell_def(cx, self, _spell_enum)
    }
}
