//! `ItemLogCutDef` (external/ItemLogCutDef.java) over the world image's record.

use crate::api::external::item_log_cut_def::ItemLogCutDef;
use crate::cx::Cx;
use crate::eng::handles::{self, Tag};
use crate::eng::world;
use crate::fault::{Fault, Result};
use fastrsc_world::defs::LogCutDef;

pub(crate) fn def<R>(cx: &Cx, this: ItemLogCutDef, f: impl FnOnce(&LogCutDef) -> R) -> Result<R> {
    if !handles::is(this.0, Tag::LogCutDef) {
        return Err(Fault::null());
    }
    let id = handles::payload(this.0) as i32;
    world(cx, |w| w.image.definitions.log_cut.get(&id).map(f)).ok_or_else(Fault::null)
}

pub fn item_log_cut_def_get_longbow_exp(cx: &Cx, this: ItemLogCutDef) -> Result<i32> {
    def(cx, this, |d| d.longbow_exp)
}

pub fn item_log_cut_def_get_longbow_id(cx: &Cx, this: ItemLogCutDef) -> Result<i32> {
    def(cx, this, |d| d.longbow_id)
}

pub fn item_log_cut_def_get_longbow_lvl(cx: &Cx, this: ItemLogCutDef) -> Result<i32> {
    def(cx, this, |d| d.longbow_lvl)
}

pub fn item_log_cut_def_get_shaft_exp(cx: &Cx, this: ItemLogCutDef) -> Result<i32> {
    def(cx, this, |d| d.shaft_amount.wrapping_mul(2))
}

pub fn item_log_cut_def_get_shaft_lvl(cx: &Cx, this: ItemLogCutDef) -> Result<i32> {
    def(cx, this, |d| d.shaft_lvl)
}

pub fn item_log_cut_def_get_shortbow_exp(cx: &Cx, this: ItemLogCutDef) -> Result<i32> {
    def(cx, this, |d| d.shortbow_exp)
}

pub fn item_log_cut_def_get_shortbow_id(cx: &Cx, this: ItemLogCutDef) -> Result<i32> {
    def(cx, this, |d| d.shortbow_id)
}

pub fn item_log_cut_def_get_shortbow_lvl(cx: &Cx, this: ItemLogCutDef) -> Result<i32> {
    def(cx, this, |d| d.shortbow_lvl)
}
