//! `FiremakingDef` (external/FiremakingDef.java) over the world image's record.

use crate::api::external::firemaking_def::FiremakingDef;
use crate::cx::Cx;
use crate::eng::handles::{self, Tag};
use crate::eng::world;
use crate::fault::{Fault, Result};
use fastrsc_world::defs::FiremakingDef as Record;

pub(crate) fn def<R>(cx: &Cx, this: FiremakingDef, f: impl FnOnce(&Record) -> R) -> Result<R> {
    if !handles::is(this.0, Tag::FiremakingDef) {
        return Err(Fault::null());
    }
    let id = handles::payload(this.0) as i32;
    world(cx, |w| w.image.definitions.firemaking.get(&id).map(f)).ok_or_else(Fault::null)
}

pub fn firemaking_def_get_exp(cx: &Cx, this: FiremakingDef) -> Result<i32> {
    def(cx, this, |d| d.exp)
}

pub fn firemaking_def_get_length(cx: &Cx, this: FiremakingDef) -> Result<i32> {
    def(cx, this, |d| d.length.wrapping_mul(1000))
}

pub fn firemaking_def_get_required_level(cx: &Cx, this: FiremakingDef) -> Result<i32> {
    def(cx, this, |d| d.level)
}
