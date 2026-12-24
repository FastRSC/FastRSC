//! `ItemDartTipDef` (external/ItemDartTipDef.java) over the world image's record.

use crate::api::external::item_dart_tip_def::ItemDartTipDef;
use crate::cx::Cx;
use crate::eng::handles::{self, Tag};
use crate::eng::world;
use crate::fault::{Fault, Result};
use fastrsc_world::defs::DartTipDef;

pub(crate) fn def<R>(cx: &Cx, this: ItemDartTipDef, f: impl FnOnce(&DartTipDef) -> R) -> Result<R> {
    if !handles::is(this.0, Tag::DartTipDef) {
        return Err(Fault::null());
    }
    let id = handles::payload(this.0) as i32;
    world(cx, |w| w.image.definitions.dart_tips.get(&id).map(f)).ok_or_else(Fault::null)
}

pub fn item_dart_tip_def_get_dart_id(cx: &Cx, this: ItemDartTipDef) -> Result<i32> {
    def(cx, this, |d| d.dart_id)
}

pub fn item_dart_tip_def_get_exp(cx: &Cx, this: ItemDartTipDef) -> Result<i32> {
    def(cx, this, |d| d.exp)
}

pub fn item_dart_tip_def_get_req_level(cx: &Cx, this: ItemDartTipDef) -> Result<i32> {
    def(cx, this, |d| d.required_lvl)
}
