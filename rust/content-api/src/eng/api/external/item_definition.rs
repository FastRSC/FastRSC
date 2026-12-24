//! `ItemDefinition` (external/ItemDefinition.java) over the world image's record.

use crate::api::external::item_definition::ItemDefinition;
use crate::cx::Cx;
use crate::eng::handles::{self, Tag};
use crate::eng::world;
use crate::fault::{Fault, Result};
use crate::lang::Arr;
use fastrsc_world::defs::ItemDef;

fn read<R>(cx: &Cx, this: ItemDefinition, f: impl FnOnce(&ItemDef) -> R) -> Result<R> {
    if !handles::is(this.0, Tag::ItemDef) {
        return Err(Fault::null());
    }
    let id = handles::payload(this.0) as i32;
    world(cx, |w| w.image.definitions.item(id).map(f)).ok_or_else(Fault::null)
}

pub fn item_definition_get_name(cx: &Cx, this: ItemDefinition) -> Result<String> {
    read(cx, this, |d| d.name.clone())?.ok_or_else(Fault::null)
}

pub fn item_definition_is_stackable(cx: &Cx, this: ItemDefinition) -> Result<bool> {
    read(cx, this, |d| d.is_stackable)
}

pub fn item_definition_get_command(cx: &Cx, this: ItemDefinition) -> Result<Option<Arr<String>>> {
    read(cx, this, |d| d.command.clone().map(Arr::from_vec))
}

/// `getWieldPosition` is the JSON's `wearSlot`.
pub fn item_definition_get_wield_position(cx: &Cx, this: ItemDefinition) -> Result<i32> {
    read(cx, this, |d| d.worn_item_index)
}

pub fn item_definition_get_appearance_id(cx: &Cx, this: ItemDefinition) -> Result<i32> {
    read(cx, this, |d| d.appearance_id)
}

pub fn item_definition_get_wearable_id(cx: &Cx, this: ItemDefinition) -> Result<i32> {
    read(cx, this, |d| d.wearable_id)
}

pub fn item_definition_get_armour_bonus(cx: &Cx, this: ItemDefinition) -> Result<i32> {
    read(cx, this, |d| d.armour_bonus as i32)
}

pub fn item_definition_get_weapon_aim_bonus(cx: &Cx, this: ItemDefinition) -> Result<i32> {
    read(cx, this, |d| d.weapon_aim_bonus)
}

pub fn item_definition_get_weapon_power_bonus(cx: &Cx, this: ItemDefinition) -> Result<i32> {
    read(cx, this, |d| d.weapon_power_bonus)
}

pub fn item_definition_get_magic_bonus(cx: &Cx, this: ItemDefinition) -> Result<i32> {
    read(cx, this, |d| d.magic_bonus)
}

pub fn item_definition_get_prayer_bonus(cx: &Cx, this: ItemDefinition) -> Result<i32> {
    read(cx, this, |d| d.prayer_bonus)
}

/// ItemDefinition.java:470: not stackable, and tradable unless the definition makes it noteable.
pub fn item_definition_is_noteable(cx: &Cx, this: ItemDefinition) -> Result<bool> {
    read(cx, this, |d| !d.is_stackable && (!d.is_untradable || d.is_noteable))
}

/// ItemDefinition.java:305-307.
pub fn item_definition_is_wieldable(cx: &Cx, this: ItemDefinition) -> Result<bool> {
    read(cx, this, |d| d.is_wearable)
}

/// ItemDefinition.java:394-396.
pub fn item_definition_get_required_skill_index(cx: &Cx, this: ItemDefinition) -> Result<i32> {
    read(cx, this, |d| d.required_skill_index)
}

/// ItemDefinition.java:433-435: the armour and the aim twice; the power is not counted.
pub fn item_definition_get_melee_bonus(cx: &Cx, this: ItemDefinition) -> Result<i64> {
    read(cx, this, |d| {
        d.armour_bonus.wrapping_add(i64::from(d.weapon_aim_bonus)).wrapping_add(i64::from(d.weapon_aim_bonus))
    })
}

/// ItemDefinition.java:293-295.
pub fn item_definition_is_untradable(cx: &Cx, this: ItemDefinition) -> Result<bool> {
    read(cx, this, |d| d.is_untradable)
}

/// ItemDefinition.java:351-353: the definition's own id field, which need not be its place in the table.
pub fn item_definition_get_id(cx: &Cx, this: ItemDefinition) -> Result<i32> {
    read(cx, this, |d| d.id)
}
