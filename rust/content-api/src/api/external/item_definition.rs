#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.external.ItemDefinition`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ItemDefinition(pub Handle);
handle!(ItemDefinition);
impl ItemDefinition {
    pub fn get_appearance_id(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::item_definition::item_definition_get_appearance_id(cx, self)
    }
    pub fn get_armour_bonus(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::item_definition::item_definition_get_armour_bonus(cx, self)
    }
    pub fn get_command(self, cx: &Cx) -> Result<Option<Arr<String>>> {
        crate::eng::api::external::item_definition::item_definition_get_command(cx, self)
    }
    pub fn get_id(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::item_definition::item_definition_get_id(cx, self)
    }
    pub fn get_magic_bonus(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::item_definition::item_definition_get_magic_bonus(cx, self)
    }
    pub fn get_melee_bonus(self, cx: &Cx) -> Result<i64> {
        crate::eng::api::external::item_definition::item_definition_get_melee_bonus(cx, self)
    }
    pub fn get_name(self, cx: &Cx) -> Result<String> {
        crate::eng::api::external::item_definition::item_definition_get_name(cx, self)
    }
    pub fn get_prayer_bonus(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::item_definition::item_definition_get_prayer_bonus(cx, self)
    }
    pub fn get_required_skill_index(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::item_definition::item_definition_get_required_skill_index(cx, self)
    }
    pub fn get_weapon_aim_bonus(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::item_definition::item_definition_get_weapon_aim_bonus(cx, self)
    }
    pub fn get_weapon_power_bonus(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::item_definition::item_definition_get_weapon_power_bonus(cx, self)
    }
    pub fn get_wearable_id(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::item_definition::item_definition_get_wearable_id(cx, self)
    }
    pub fn get_wield_position(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::item_definition::item_definition_get_wield_position(cx, self)
    }
    pub fn is_noteable(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::external::item_definition::item_definition_is_noteable(cx, self)
    }
    pub fn is_stackable(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::external::item_definition::item_definition_is_stackable(cx, self)
    }
    pub fn is_untradable(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::external::item_definition::item_definition_is_untradable(cx, self)
    }
    pub fn is_wieldable(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::external::item_definition::item_definition_is_wieldable(cx, self)
    }
}
