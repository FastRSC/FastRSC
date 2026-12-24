//! `ItemCraftingDef` (external/ItemCraftingDef.java) over the world image's record.

use crate::api::external::item_crafting_def::ItemCraftingDef;
use crate::cx::Cx;
use crate::eng::handles::{self, Tag};
use crate::eng::world;
use crate::fault::{Fault, Result};
use fastrsc_world::defs::CraftingDef;

pub(crate) fn def<R>(cx: &Cx, this: ItemCraftingDef, f: impl FnOnce(&CraftingDef) -> R) -> Result<R> {
    if !handles::is(this.0, Tag::CraftingDef) {
        return Err(Fault::null());
    }
    let id = handles::payload(this.0) as i32;
    world(cx, |w| w.image.definitions.item_crafting.get(&id).map(f)).ok_or_else(Fault::null)
}

pub fn item_crafting_def_item_id(cx: &Cx, this: ItemCraftingDef) -> Result<i32> {
    def(cx, this, |d| d.item_id)
}

pub fn item_crafting_def_get_exp(cx: &Cx, this: ItemCraftingDef) -> Result<i32> {
    def(cx, this, |d| d.exp)
}

pub fn item_crafting_def_get_item_id(cx: &Cx, this: ItemCraftingDef) -> Result<i32> {
    def(cx, this, |d| d.item_id)
}

pub fn item_crafting_def_get_req_level(cx: &Cx, this: ItemCraftingDef) -> Result<i32> {
    def(cx, this, |d| d.required_lvl)
}

pub fn item_crafting_def_get_req_gem(cx: &Cx, this: ItemCraftingDef) -> Result<i32> {
    def(cx, this, |d| d.gem_id)
}
