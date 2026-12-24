//! `ItemHerbDef` (external/ItemHerbDef.java) over the world image's record.

use crate::api::external::item_herb_def::ItemHerbDef;
use crate::cx::Cx;
use crate::eng::handles::{self, Tag};
use crate::eng::world;
use crate::fault::{Fault, Result};
use fastrsc_world::defs::HerbDef;

pub(crate) fn def<R>(cx: &Cx, this: ItemHerbDef, f: impl FnOnce(&HerbDef) -> R) -> Result<R> {
    if !handles::is(this.0, Tag::HerbDef) {
        return Err(Fault::null());
    }
    let id = handles::payload(this.0) as i32;
    world(cx, |w| w.image.definitions.item_herb.get(&id).map(f)).ok_or_else(Fault::null)
}

pub fn item_herb_def_get_exp(cx: &Cx, this: ItemHerbDef) -> Result<i32> {
    def(cx, this, |d| d.exp)
}

pub fn item_herb_def_get_potion_id(cx: &Cx, this: ItemHerbDef) -> Result<i32> {
    def(cx, this, |d| d.potion_id)
}

pub fn item_herb_def_get_req_level(cx: &Cx, this: ItemHerbDef) -> Result<i32> {
    def(cx, this, |d| d.required_lvl)
}
