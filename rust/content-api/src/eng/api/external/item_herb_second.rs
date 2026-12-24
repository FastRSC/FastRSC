//! `ItemHerbSecond` (external/ItemHerbSecond.java) over the world image's record.

use crate::api::external::item_herb_second::ItemHerbSecond;
use crate::cx::Cx;
use crate::eng::handles::{self, Tag};
use crate::eng::world;
use crate::fault::{Fault, Result};
use fastrsc_world::defs::HerbSecondDef;

fn def<R>(cx: &Cx, this: ItemHerbSecond, f: impl FnOnce(&HerbSecondDef) -> R) -> Result<R> {
    if !handles::is(this.0, Tag::HerbSecondDef) {
        return Err(Fault::null());
    }
    let at = handles::payload(this.0) as usize;
    world(cx, |w| w.image.definitions.herb_seconds.get(at).map(f)).ok_or_else(Fault::null)
}

pub fn item_herb_second_get_exp(cx: &Cx, this: ItemHerbSecond) -> Result<i32> {
    def(cx, this, |d| d.exp)
}

pub fn item_herb_second_get_potion_id(cx: &Cx, this: ItemHerbSecond) -> Result<i32> {
    def(cx, this, |d| d.potion_id)
}

pub fn item_herb_second_get_req_level(cx: &Cx, this: ItemHerbSecond) -> Result<i32> {
    def(cx, this, |d| d.required_lvl)
}

pub fn item_herb_second_get_second_id(cx: &Cx, this: ItemHerbSecond) -> Result<i32> {
    def(cx, this, |d| d.second_id)
}

pub fn item_herb_second_get_unfinished_id(cx: &Cx, this: ItemHerbSecond) -> Result<i32> {
    def(cx, this, |d| d.unfinished_id)
}
