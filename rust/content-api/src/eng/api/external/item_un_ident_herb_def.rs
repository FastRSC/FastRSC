//! `ItemUnIdentHerbDef` (external/ItemUnIdentHerbDef.java) over the world image's record.

use crate::api::external::item_un_ident_herb_def::ItemUnIdentHerbDef;
use crate::cx::Cx;
use crate::eng::handles::{self, Tag};
use crate::eng::world;
use crate::fault::{Fault, Result};
use fastrsc_world::defs::UnidentifiedHerbDef;

pub(crate) fn def<R>(cx: &Cx, this: ItemUnIdentHerbDef, f: impl FnOnce(&UnidentifiedHerbDef) -> R) -> Result<R> {
    if !handles::is(this.0, Tag::UnIdentHerbDef) {
        return Err(Fault::null());
    }
    let id = handles::payload(this.0) as i32;
    world(cx, |w| w.image.definitions.item_un_ident_herb.get(&id).map(f)).ok_or_else(Fault::null)
}

pub fn item_un_ident_herb_def_get_exp(cx: &Cx, this: ItemUnIdentHerbDef) -> Result<i32> {
    def(cx, this, |d| d.exp)
}

pub fn item_un_ident_herb_def_get_level_required(cx: &Cx, this: ItemUnIdentHerbDef) -> Result<i32> {
    def(cx, this, |d| d.required_lvl)
}

pub fn item_un_ident_herb_def_get_new_id(cx: &Cx, this: ItemUnIdentHerbDef) -> Result<i32> {
    def(cx, this, |d| d.new_id)
}
