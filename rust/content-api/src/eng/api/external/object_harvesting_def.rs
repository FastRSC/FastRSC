//! `ObjectHarvestingDef` (external/ObjectHarvestingDef.java) over the world image's record.

use crate::api::external::object_harvesting_def::ObjectHarvestingDef;
use crate::cx::Cx;
use crate::eng::handles::{self, Tag};
use crate::eng::world;
use crate::fault::{Fault, Result};
use fastrsc_world::defs::HarvestingDef;

pub(crate) fn def<R>(cx: &Cx, this: ObjectHarvestingDef, f: impl FnOnce(&HarvestingDef) -> R) -> Result<R> {
    if !handles::is(this.0, Tag::HarvestingDef) {
        return Err(Fault::null());
    }
    let id = handles::payload(this.0) as i32;
    world(cx, |w| w.image.definitions.object_harvesting.get(&id).map(f)).ok_or_else(Fault::null)
}

pub fn object_harvesting_def_get_exp(cx: &Cx, this: ObjectHarvestingDef) -> Result<i32> {
    def(cx, this, |d| d.exp)
}

pub fn object_harvesting_def_get_exhaust(cx: &Cx, this: ObjectHarvestingDef) -> Result<i32> {
    def(cx, this, |d| d.exhaust)
}

pub fn object_harvesting_def_get_prod_id(cx: &Cx, this: ObjectHarvestingDef) -> Result<i32> {
    def(cx, this, |d| d.prod_id)
}

pub fn object_harvesting_def_get_req_level(cx: &Cx, this: ObjectHarvestingDef) -> Result<i32> {
    def(cx, this, |d| d.required_lvl)
}

pub fn object_harvesting_def_get_respawn_time(cx: &Cx, this: ObjectHarvestingDef) -> Result<i32> {
    def(cx, this, |d| d.respawn_time)
}
