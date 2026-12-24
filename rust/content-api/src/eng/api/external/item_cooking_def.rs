//! `ItemCookingDef` (external/ItemCookingDef.java) over the world image's record.

use crate::api::external::item_cooking_def::ItemCookingDef;
use crate::cx::Cx;
use crate::eng::handles::{self, Tag};
use crate::eng::world;
use crate::fault::{Fault, Result};
use fastrsc_world::defs::CookingDef;

pub(crate) fn def<R>(cx: &Cx, this: ItemCookingDef, f: impl FnOnce(&CookingDef) -> R) -> Result<R> {
    if !handles::is(this.0, Tag::CookingDef) {
        return Err(Fault::null());
    }
    let id = handles::payload(this.0) as i32;
    world(cx, |w| w.image.definitions.item_cooking.get(&id).map(f)).ok_or_else(Fault::null)
}

pub fn item_cooking_def_get_burned_id(cx: &Cx, this: ItemCookingDef) -> Result<i32> {
    def(cx, this, |d| d.burned_id)
}

pub fn item_cooking_def_get_cooked_id(cx: &Cx, this: ItemCookingDef) -> Result<i32> {
    def(cx, this, |d| d.cooked_id)
}

pub fn item_cooking_def_get_exp(cx: &Cx, this: ItemCookingDef) -> Result<i32> {
    def(cx, this, |d| d.exp)
}

pub fn item_cooking_def_get_req_level(cx: &Cx, this: ItemCookingDef) -> Result<i32> {
    def(cx, this, |d| d.required_lvl)
}
